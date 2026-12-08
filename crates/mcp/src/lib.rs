//! MCP server (Streamable HTTP, JSON responses) on 127.0.0.1 for AI agents.
//!
//! Every request needs `Authorization: Bearer tls_...`. The token's scope decides what exists for the
//! caller. Agents never receive a password by default: `copy_password` asks the app to put it on the
//! clipboard, and `reveal_*` waits for the user to approve in the app. Every tool call is audited.

use std::net::SocketAddr;
use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use serde_json::{Value, json};
use talus_core::change::{self, Change, EntryPatch, Outcome};
use talus_core::model::{Actor, Entry, Field, Scope, Token};
use talus_core::rebuild::Recipe;
use talus_core::{Vault, diceware, entries};

const PROTOCOL: &str = "2025-06-18";

/// What the agent asks to see.
#[derive(Clone, Debug)]
pub struct ApprovalRequest {
    pub kind: ApprovalKind,
    pub token_id: String,
    pub token_name: String,
    pub entry_id: String,
    pub entry_title: String,
    /// Reveal: "password" or "field: <name>". Change: what the change does.
    pub what: String,
}

/// What the agent asks for. Grants ("allow for 10 minutes") are kept per token and per kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ApprovalKind {
    /// See a password or a secret field.
    Reveal,
    /// Change which password an entry has (rotate, or a new site, login or recipe).
    ChangePassword,
}

/// The app side: the open vault, the clipboard, and the user's approval.
pub trait Host: Send + Sync + 'static {
    /// The unlocked vault, or `None` while locked.
    fn vault(&self) -> Option<Arc<Vault>>;
    /// Put a secret on the clipboard (out of clipboard history) and clear it later. Returns seconds until cleared.
    fn copy_secret(&self, secret: &str) -> Result<u32, String>;
    /// Ask the user in the app. Blocks until they answer or a timeout (then `false`).
    fn approve(&self, req: &ApprovalRequest) -> bool;
    /// An agent changed or used an entry: the app refreshes its views.
    fn changed(&self) {}
}

#[derive(Clone)]
struct AppState {
    host: Arc<dyn Host>,
    port: u16,
}

pub fn router(host: Arc<dyn Host>, port: u16) -> Router {
    Router::new()
        .route(
            "/mcp",
            post(handle).get(|| async { StatusCode::METHOD_NOT_ALLOWED }),
        )
        .with_state(AppState { host, port })
}

/// Bind on 127.0.0.1 and serve until the task is aborted.
pub async fn serve(host: Arc<dyn Host>, port: u16) -> std::io::Result<()> {
    let listener = tokio::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], port))).await?;
    axum::serve(listener, router(host, port)).await
}

fn rpc_error(id: &Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

/// Refuse browsers on other sites (DNS rebinding): Host must be loopback, Origin absent or loopback.
fn local_request(h: &HeaderMap, port: u16) -> bool {
    let host_ok = h
        .get("host")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|host| {
            host == format!("127.0.0.1:{port}") || host == format!("localhost:{port}")
        });
    let origin_ok = h
        .get("origin")
        .is_none_or(|v| v.to_str().is_ok_and(loopback_origin));
    host_ok && origin_ok
}

fn loopback_origin(origin: &str) -> bool {
    let Some(rest) = origin
        .strip_prefix("http://")
        .or_else(|| origin.strip_prefix("https://"))
    else {
        return false;
    };
    let host = rest.split(':').next().unwrap_or_default();
    let port = &rest[host.len()..];
    let port_ok = port.is_empty()
        || port.strip_prefix(':').is_some_and(|p| {
            !p.is_empty() && p.len() <= 5 && p.bytes().all(|b| b.is_ascii_digit())
        });
    port_ok
        && ["127.0.0.1", "localhost"]
            .iter()
            .any(|h| host.eq_ignore_ascii_case(h))
}

async fn handle(
    State(st): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<Value>,
) -> Response {
    if !local_request(&headers, st.port) {
        return (StatusCode::FORBIDDEN, "only local clients may connect").into_response();
    }
    let id = req.get("id").cloned().unwrap_or(Value::Null);
    let method = req
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    if method.starts_with("notifications/") {
        return StatusCode::ACCEPTED.into_response();
    }
    // Locked looks exactly like a bad token: a caller without a token learns nothing.
    let denied = || {
        (
            StatusCode::UNAUTHORIZED,
            Json(rpc_error(
                &id,
                -32002,
                "missing, invalid or revoked token, or the vault is locked",
            )),
        )
            .into_response()
    };
    let Some(vault) = st.host.vault() else {
        return denied();
    };
    let bearer = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .unwrap_or_default()
        .trim()
        .to_string();
    let v2 = vault.clone();
    let token =
        match tokio::task::spawn_blocking(move || talus_core::tokens::verify(&v2, &bearer)).await {
            Ok(Ok(t)) => t,
            _ => return denied(),
        };
    let params = req.get("params").cloned().unwrap_or(Value::Null);
    let host = st.host.clone();
    let out = tokio::task::spawn_blocking(move || {
        dispatch(host.as_ref(), &vault, &token, &method, &params)
    })
    .await;
    let body = match out {
        Ok(Ok(result)) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Ok(Err((code, msg))) => rpc_error(&id, code, &msg),
        Err(_) => rpc_error(&id, -32603, "internal error"),
    };
    Json(body).into_response()
}

type RpcResult = Result<Value, (i64, String)>;

fn dispatch(
    host: &dyn Host,
    vault: &Vault,
    token: &Token,
    method: &str,
    params: &Value,
) -> RpcResult {
    match method {
        "initialize" => Ok(json!({
            "protocolVersion": params.get("protocolVersion").and_then(Value::as_str).unwrap_or(PROTOCOL),
            "capabilities": { "tools": { "listChanged": false } },
            "serverInfo": { "name": "talus", "version": env!("CARGO_PKG_VERSION") },
            "instructions": format!(
                "Talus password vault. Passwords are rebuilt, never stored, and you do not see them by default: use copy_password to put one on the user's clipboard. Your access: {}.",
                token.scope.describe()
            ),
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools(&token.scope) })),
        "tools/call" => {
            let name = params
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            let actor = Actor::Agent {
                token_id: token.id.clone(),
                name: token.name.clone(),
            };
            let result = call(host, vault, token, &actor, name, &args);
            if result.is_ok()
                && matches!(
                    name,
                    "add_entry"
                        | "update_entry"
                        | "rotate_password"
                        | "copy_password"
                        | "reveal_password"
                )
            {
                host.changed();
            }
            // Writes are audited by `change::apply`; audit the rest here.
            if !matches!(name, "add_entry" | "update_entry" | "rotate_password") {
                vault.audit(
                    &actor,
                    &format!("mcp.{name}"),
                    args.get("id").and_then(Value::as_str),
                    result.as_ref().err().map(String::as_str),
                );
            }
            Ok(match result {
                Ok(v) => {
                    json!({ "content": [{ "type": "text", "text": serde_json::to_string_pretty(&v).unwrap_or_default() }], "isError": false })
                }
                Err(msg) => {
                    json!({ "content": [{ "type": "text", "text": msg }], "isError": true })
                }
            })
        }
        _ => Err((-32601, format!("unknown method {method}"))),
    }
}

fn obj(props: &Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": props, "required": required })
}

fn entry_props(with_id: bool) -> Value {
    let mut p = json!({
        "title": { "type": "string" },
        "site": { "type": "string", "description": "Host or name the password is built for, e.g. github.com. Changing it changes the password." },
        "login": { "type": "string", "description": "Username. Changing it changes the password." },
        "email": { "type": "string" }, "url": { "type": "string" }, "notes": { "type": "string" },
        "tags": { "type": "array", "items": { "type": "string" } },
        "fields": { "type": "array", "items": { "type": "object", "properties": { "name": { "type": "string" }, "value": { "type": "string" }, "secret": { "type": "boolean" } }, "required": ["name", "value"] } },
        "recipe": { "type": "object", "description": "{kind:'words', count:3-12, separator:'-', capitalize, digits, symbol} or {kind:'chars', length:8-128, lower, upper, digits, symbols}" }
    });
    if with_id {
        p["id"] = json!({ "type": "string" });
    }
    p
}

fn tools(scope: &Scope) -> Vec<Value> {
    let id = json!({ "id": { "type": "string" } });
    let mut t = vec![
        json!({ "name": "search_entries", "description": "Find entries by words (each word may appear inside title, site, login, email or tags, e.g. 'bank' finds Nordbank) and/or a tag. Returns details, never passwords.",
            "inputSchema": obj(&json!({ "query": { "type": "string" }, "tag": { "type": "string" }, "limit": { "type": "integer" } }), &[]) }),
        json!({ "name": "get_entry", "description": "One entry's details: site, login, email, URL, notes, tags and custom fields. Secret fields are hidden.",
            "inputSchema": obj(&id, &["id"]) }),
        json!({ "name": "list_tags", "description": "Tags in use with counts.", "inputSchema": obj(&json!({}), &[]) }),
        json!({ "name": "generate_passphrase", "description": "A new diceware passphrase from the EFF list (default 6 words, about 77.5 bits), with its dice rolls. Not stored.",
            "inputSchema": obj(&json!({ "words": { "type": "integer" } }), &[]) }),
    ];
    if scope.copy {
        t.push(json!({ "name": "copy_password", "description": "Put an entry's password on the user's clipboard (kept out of clipboard history, cleared after a few seconds). You do not see it.",
            "inputSchema": obj(&id, &["id"]) }));
    }
    if scope.reveal {
        t.push(json!({ "name": "reveal_password", "description": "Return an entry's password as text. The user must approve in the Talus app; this waits up to 60 s for them.",
            "inputSchema": obj(&id, &["id"]) }));
        t.push(json!({ "name": "reveal_field", "description": "Return a secret custom field's value. Needs the user's approval in the app.",
            "inputSchema": obj(&json!({ "id": { "type": "string" }, "name": { "type": "string" } }), &["id", "name"]) }));
    }
    if scope.write {
        t.push(json!({ "name": "add_entry", "description": "Add an entry. Its password is built from site + login + recipe; use copy_password to give it to the user.",
            "inputSchema": obj(&entry_props(false), &["site"]) }));
        t.push(json!({ "name": "update_entry", "description": "Change an entry's details. Omitted fields stay as they are.",
            "inputSchema": obj(&entry_props(true), &["id"]) }));
        t.push(json!({ "name": "rotate_password", "description": "Give an entry a new password (the old one stops being rebuilt). The user must then change it on the site.",
            "inputSchema": obj(&id, &["id"]) }));
    }
    t
}

fn arg<'a>(a: &'a Value, k: &str) -> Option<&'a str> {
    a.get(k).and_then(Value::as_str)
}

fn need<'a>(a: &'a Value, k: &str) -> Result<&'a str, String> {
    arg(a, k)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("missing argument {k}"))
}

fn details(e: &Entry) -> Value {
    let fields: Vec<Value> = e
        .fields
        .iter()
        .map(|f| {
            if f.secret {
                json!({ "name": f.name, "secret": true, "value": "(hidden: use reveal_field)" })
            } else {
                json!({ "name": f.name, "value": f.value })
            }
        })
        .collect();
    json!({ "id": e.id, "title": e.title, "site": e.site, "login": e.login, "email": e.email, "url": e.url, "notes": e.notes, "tags": e.tags, "fields": fields,
        "password": { "kind": e.recipe, "bits": (e.recipe.bits() * 10.0).round() / 10.0, "changed": e.password_changed_at, "stored_not_rebuilt": e.legacy.is_some() }, "updated": e.updated_at, "last_used": e.last_used })
}

/// An entry the token may see, or "not found" (out-of-scope entries do not exist for it).
fn visible(vault: &Vault, scope: &Scope, id: &str) -> Result<Entry, String> {
    entries::get(vault, id)
        .ok()
        .filter(|e| scope.allows(e))
        .ok_or_else(|| format!("no entry with id {id}"))
}

fn patch(a: &Value) -> Result<EntryPatch, String> {
    let s = |k: &str| arg(a, k).map(str::to_string);
    Ok(EntryPatch {
        title: s("title"),
        site: s("site"),
        login: s("login"),
        email: s("email"),
        url: s("url"),
        notes: s("notes"),
        tags: a
            .get("tags")
            .map(|t| serde_json::from_value::<Vec<String>>(t.clone()))
            .transpose()
            .map_err(|e| format!("tags: {e}"))?,
        fields: a
            .get("fields")
            .map(|t| serde_json::from_value::<Vec<Field>>(t.clone()))
            .transpose()
            .map_err(|e| format!("fields: {e}"))?,
        recipe: a
            .get("recipe")
            .map(|t| serde_json::from_value::<Recipe>(t.clone()))
            .transpose()
            .map_err(|e| format!("recipe: {e}"))?,
        // Agents never set a password: only the user types one, in the app.
        password: None,
    })
}

/// What an update would do to the entry's password, if anything (in words for the approval dialog).
fn changes_password(e: &Entry, p: &EntryPatch) -> Option<String> {
    if e.legacy.is_some() {
        return None; // An imported password stays current through edits.
    }
    let c = talus_core::rebuild::canonical;
    let mut parts = Vec::new();
    if p.site.as_deref().is_some_and(|s| c(s) != c(&e.site)) {
        parts.push("site");
    }
    if p.login.as_deref().is_some_and(|s| c(s) != c(&e.login)) {
        parts.push("login");
    }
    if p.recipe.as_ref().is_some_and(|r| *r != e.recipe) {
        parts.push("recipe");
    }
    (!parts.is_empty()).then(|| format!("change its password (new {})", parts.join(", ")))
}

fn call(
    host: &dyn Host,
    vault: &Vault,
    token: &Token,
    actor: &Actor,
    name: &str,
    a: &Value,
) -> Result<Value, String> {
    let scope = &token.scope;
    let deny = |what: &str| {
        Err(format!(
            "this token may not {what}; the user can widen it in Talus → Agents"
        ))
    };
    match name {
        "search_entries" => {
            let limit = a
                .get("limit")
                .and_then(Value::as_u64)
                .unwrap_or(25)
                .clamp(1, 200);
            let list = entries::list(
                vault,
                arg(a, "query").unwrap_or_default(),
                arg(a, "tag").filter(|t| !t.is_empty()),
                Some(scope),
            );
            let total = list.len();
            let items: Vec<Value> = list
                .into_iter()
                .take(usize::try_from(limit).unwrap_or(25))
                .map(|e| json!({ "id": e.id, "title": e.title, "site": e.site, "login": e.login, "email": e.email, "tags": e.tags }))
                .collect();
            Ok(json!({ "total": total, "entries": items }))
        }
        "get_entry" => Ok(details(&visible(vault, scope, need(a, "id")?)?)),
        "list_tags" => {
            let visible: Vec<Value> = entries::tags(vault)
                .into_iter()
                .filter(|(t, _)| {
                    scope.tags_any.is_empty()
                        || scope.tags_any.iter().any(|s| s.eq_ignore_ascii_case(t))
                })
                .map(|(t, n)| json!({ "tag": t, "entries": n }))
                .collect();
            Ok(json!(visible))
        }
        "generate_passphrase" => {
            let n =
                usize::try_from(a.get("words").and_then(Value::as_u64).unwrap_or(6)).unwrap_or(6);
            let words = diceware::generate(n).map_err(|e| e.to_string())?;
            let phrase = words
                .iter()
                .map(|w| w.word.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            let rolls: Vec<String> = words
                .iter()
                .map(|w| w.dice.iter().map(|d| char::from(b'0' + d)).collect())
                .collect();
            Ok(
                json!({ "passphrase": phrase, "rolls": rolls, "bits": (diceware::bits(n) * 10.0).round() / 10.0 }),
            )
        }
        "copy_password" => {
            if !scope.copy {
                return deny("copy passwords");
            }
            let e = visible(vault, scope, need(a, "id")?)?;
            let pw = entries::password(vault, &e.id).map_err(|e| e.to_string())?;
            let secs = host.copy_secret(&pw)?;
            let _ = change::apply(
                vault,
                actor,
                Some(scope),
                Change::MarkUsed { id: e.id.clone() },
            );
            Ok(json!({ "copied": true, "entry": e.title, "clears_in_seconds": secs }))
        }
        "reveal_password" | "reveal_field" => {
            if !scope.reveal {
                return deny("reveal secrets");
            }
            let e = visible(vault, scope, need(a, "id")?)?;
            let field = if name == "reveal_field" {
                let n = need(a, "name")?;
                Some(
                    e.fields
                        .iter()
                        .find(|f| f.name.eq_ignore_ascii_case(n))
                        .cloned()
                        .ok_or_else(|| format!("{} has no field {n}", e.title))?,
                )
            } else {
                None
            };
            let req = ApprovalRequest {
                kind: ApprovalKind::Reveal,
                token_id: token.id.clone(),
                token_name: token.name.clone(),
                entry_id: e.id.clone(),
                entry_title: e.title.clone(),
                what: field
                    .as_ref()
                    .map_or_else(|| "password".into(), |f| format!("field: {}", f.name)),
            };
            if !host.approve(&req) {
                return Err("the user did not approve this request".into());
            }
            match field {
                Some(f) => Ok(json!({ "entry": e.title, "field": f.name, "value": f.value })),
                None => {
                    let pw = entries::password(vault, &e.id).map_err(|e| e.to_string())?;
                    let _ = change::apply(
                        vault,
                        actor,
                        Some(scope),
                        Change::MarkUsed { id: e.id.clone() },
                    );
                    Ok(json!({ "entry": e.title, "password": pw.as_str() }))
                }
            }
        }
        "add_entry" | "update_entry" | "rotate_password" => {
            // Checks before the change (scope, visibility, approval). `change::apply` audits what it runs;
            // a write refused here must be audited here, or a denied rotation would leave no trace.
            let checked = (|| -> Result<Change, String> {
                if !scope.write {
                    return Err(
                        "this token may not edit entries; the user can widen it in Talus → Agents"
                            .into(),
                    );
                }
                // Changing which password an entry has could lock the user out of the site: ask first.
                if name != "add_entry" {
                    let e = visible(vault, scope, need(a, "id")?)?;
                    let what = if name == "rotate_password" {
                        Some("give it a new password (rotate)".to_string())
                    } else {
                        changes_password(&e, &patch(a)?)
                    };
                    if let Some(what) = what {
                        let req = ApprovalRequest {
                            kind: ApprovalKind::ChangePassword,
                            token_id: token.id.clone(),
                            token_name: token.name.clone(),
                            entry_id: e.id.clone(),
                            entry_title: e.title.clone(),
                            what,
                        };
                        if !host.approve(&req) {
                            return Err("the user did not approve this password change".into());
                        }
                    }
                }
                Ok(match name {
                    "add_entry" => Change::AddEntry(patch(a)?),
                    "update_entry" => Change::UpdateEntry {
                        id: need(a, "id")?.into(),
                        patch: patch(a)?,
                    },
                    _ => Change::RotatePassword {
                        id: need(a, "id")?.into(),
                    },
                })
            })();
            let c = match checked {
                Ok(c) => c,
                Err(e) => {
                    vault.audit(actor, &format!("mcp.{name}"), arg(a, "id"), Some(&e));
                    return Err(e);
                }
            };
            match change::apply(vault, actor, Some(scope), c).map_err(|e| e.to_string())? {
                Outcome::Entry(e) => Ok(details(&e)),
                _ => Ok(json!({ "ok": true })),
            }
        }
        _ => Err(format!("unknown tool {name}")),
    }
}

#[cfg(test)]
mod tests;
