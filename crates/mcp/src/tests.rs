use std::sync::Mutex;

use axum::body::Body;
use axum::http::Request;
use talus_core::crypto::KdfParams;
use talus_core::device::MemoryStore;
use tower::ServiceExt;

use super::*;

const PORT: u16 = 47999;

struct FakeHost {
    vault: Mutex<Option<Arc<Vault>>>,
    clipboard: Mutex<Option<String>>,
    approve: bool,
    asked: Mutex<Vec<String>>,
}

impl Host for FakeHost {
    fn vault(&self) -> Option<Arc<Vault>> {
        self.vault.lock().unwrap().clone()
    }
    fn copy_secret(&self, s: &str) -> Result<u32, String> {
        *self.clipboard.lock().unwrap() = Some(s.to_string());
        Ok(20)
    }
    fn approve(&self, r: &ApprovalRequest) -> bool {
        self.asked.lock().unwrap().push(r.what.clone());
        self.approve
    }
}

struct Fixture {
    _dir: tempfile::TempDir,
    host: Arc<FakeHost>,
    vault: Arc<Vault>,
    work_id: String,
    home_id: String,
}

fn fixture(approve: bool) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let (v, _) = Vault::create(
        dir.path(),
        "abacus zoom ladder pillow",
        &MemoryStore::default(),
        KdfParams::new_fast_for_tests(),
    )
    .unwrap();
    let v = Arc::new(v);
    let add = |site: &str, tag: &str| {
        let p = EntryPatch {
            site: Some(site.into()),
            login: Some("ana".into()),
            tags: Some(vec![tag.into()]),
            fields: Some(vec![
                Field {
                    name: "PIN".into(),
                    value: "4921".into(),
                    secret: true,
                },
                Field {
                    name: "Plan".into(),
                    value: "Pro".into(),
                    secret: false,
                },
            ]),
            ..Default::default()
        };
        match change::apply(&v, &Actor::User, None, Change::AddEntry(p)).unwrap() {
            Outcome::Entry(e) => e.id,
            _ => unreachable!(),
        }
    };
    let work_id = add("jira.example.com", "work");
    let home_id = add("bank.example", "home");
    let host = Arc::new(FakeHost {
        vault: Mutex::new(Some(v.clone())),
        clipboard: Mutex::new(None),
        approve,
        asked: Mutex::new(vec![]),
    });
    Fixture {
        _dir: dir,
        host,
        vault: v,
        work_id,
        home_id,
    }
}

fn token(v: &Vault, scope: Scope) -> String {
    match change::apply(
        v,
        &Actor::User,
        None,
        Change::CreateToken {
            name: "claude".into(),
            scope,
            expires_days: None,
        },
    )
    .unwrap()
    {
        Outcome::Token { secret, .. } => secret,
        _ => unreachable!(),
    }
}

async fn rpc(
    f: &Fixture,
    bearer: &str,
    method: &str,
    params: Value,
    origin: Option<&str>,
) -> (StatusCode, Value) {
    let mut req = Request::post("/mcp")
        .header("host", format!("127.0.0.1:{PORT}"))
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {bearer}"));
    if let Some(o) = origin {
        req = req.header("origin", o);
    }
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }).to_string();
    let res = router(f.host.clone(), PORT)
        .oneshot(req.body(Body::from(body)).unwrap())
        .await
        .unwrap();
    let status = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), 1 << 20)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn tool(f: &Fixture, bearer: &str, name: &str, args: Value) -> (bool, String) {
    let (_, v) = rpc(
        f,
        bearer,
        "tools/call",
        json!({ "name": name, "arguments": args }),
        None,
    )
    .await;
    let r = &v["result"];
    (
        r["isError"].as_bool().unwrap_or(true),
        r["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
    )
}

#[tokio::test]
async fn bad_token_locked_and_foreign_origin_are_refused() {
    let f = fixture(true);
    let (s, _) = rpc(&f, "tls_nope", "tools/list", json!({}), None).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let t = token(&f.vault, Scope::default());
    let (s, _) = rpc(
        &f,
        &t,
        "tools/list",
        json!({}),
        Some("https://evil.example"),
    )
    .await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) = rpc(
        &f,
        &t,
        "tools/list",
        json!({}),
        Some("http://localhost.evil.com"),
    )
    .await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    *f.host.vault.lock().unwrap() = None;
    let (s, _) = rpc(&f, &t, "tools/list", json!({}), None).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED, "locked looks like a bad token");
}

#[tokio::test]
async fn read_only_token_sees_details_never_secrets() {
    let f = fixture(true);
    let t = token(&f.vault, Scope::default());
    let (_, list) = rpc(&f, &t, "tools/list", json!({}), None).await;
    let names: Vec<&str> = list["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "search_entries",
            "get_entry",
            "list_tags",
            "generate_passphrase"
        ]
    );

    let (err, text) = tool(&f, &t, "get_entry", json!({ "id": f.work_id })).await;
    assert!(!err, "{text}");
    assert!(text.contains("jira.example.com") && text.contains("Pro") && !text.contains("4921"));
    let pw = entries::password(&f.vault, &f.work_id).unwrap();
    assert!(!text.contains(pw.as_str()));

    let (err, text) = tool(&f, &t, "copy_password", json!({ "id": f.work_id })).await;
    assert!(err && text.contains("may not"), "{text}");
    let (err, _) = tool(&f, &t, "add_entry", json!({ "site": "x.com" })).await;
    assert!(err);
}

#[tokio::test]
async fn copy_puts_the_password_on_the_clipboard_only() {
    let f = fixture(true);
    let t = token(
        &f.vault,
        Scope {
            copy: true,
            ..Default::default()
        },
    );
    let (err, text) = tool(&f, &t, "copy_password", json!({ "id": f.work_id })).await;
    assert!(!err, "{text}");
    let pw = entries::password(&f.vault, &f.work_id).unwrap();
    assert_eq!(
        f.host.clipboard.lock().unwrap().as_deref(),
        Some(pw.as_str())
    );
    assert!(!text.contains(pw.as_str()), "the agent does not see it");
    assert!(
        entries::get(&f.vault, &f.work_id)
            .unwrap()
            .last_used
            .is_some()
    );
}

#[tokio::test]
async fn reveal_needs_approval() {
    let f = fixture(false);
    let t = token(
        &f.vault,
        Scope {
            reveal: true,
            ..Default::default()
        },
    );
    let (err, text) = tool(&f, &t, "reveal_password", json!({ "id": f.work_id })).await;
    assert!(err && text.contains("did not approve"));
    let (err, _) = tool(
        &f,
        &t,
        "reveal_field",
        json!({ "id": f.work_id, "name": "pin" }),
    )
    .await;
    assert!(err);
    assert_eq!(*f.host.asked.lock().unwrap(), ["password", "field: PIN"]);

    let g = fixture(true);
    let t = token(
        &g.vault,
        Scope {
            reveal: true,
            ..Default::default()
        },
    );
    let (err, text) = tool(
        &g,
        &t,
        "reveal_field",
        json!({ "id": g.work_id, "name": "PIN" }),
    )
    .await;
    assert!(!err && text.contains("4921"), "{text}");
    let pw = entries::password(&g.vault, &g.work_id).unwrap();
    let (_, text) = tool(&g, &t, "reveal_password", json!({ "id": g.work_id })).await;
    assert!(text.contains(pw.as_str()));
}

#[tokio::test]
async fn tag_scope_hides_other_entries() {
    let f = fixture(true);
    let t = token(
        &f.vault,
        Scope {
            copy: true,
            reveal: true,
            write: true,
            tags_any: vec!["work".into()],
        },
    );
    let (_, text) = tool(&f, &t, "search_entries", json!({})).await;
    assert!(text.contains("jira") && !text.contains("bank"));
    for name in [
        "get_entry",
        "copy_password",
        "reveal_password",
        "rotate_password",
    ] {
        let (err, text) = tool(&f, &t, name, json!({ "id": f.home_id })).await;
        assert!(err && text.contains("no entry"), "{name}: {text}");
    }
    assert!(f.host.clipboard.lock().unwrap().is_none());
    let (_, text) = tool(&f, &t, "list_tags", json!({})).await;
    assert!(!text.contains("home"));
}

#[tokio::test]
async fn write_tools_go_through_change_apply_and_are_audited() {
    let f = fixture(true);
    let t = token(
        &f.vault,
        Scope {
            write: true,
            ..Default::default()
        },
    );
    let (err, text) = tool(&f, &t, "add_entry", json!({ "site": "new.example", "login": "bo", "tags": ["x"], "recipe": { "kind": "chars", "length": 24, "lower": true, "upper": true, "digits": true, "symbols": false } })).await;
    assert!(!err, "{text}");
    let id = serde_json::from_str::<Value>(&text).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let p0 = entries::password(&f.vault, &id).unwrap();
    assert_eq!(p0.chars().count(), 24);
    let (err, _) = tool(&f, &t, "rotate_password", json!({ "id": id })).await;
    assert!(!err);
    assert_ne!(entries::password(&f.vault, &id).unwrap(), p0);
    let (err, text) = tool(
        &f,
        &t,
        "add_entry",
        json!({ "site": "y.example", "recipe": { "kind": "chars", "length": 2 } }),
    )
    .await;
    assert!(err, "{text}");
    let actions: Vec<(String, String)> = f.vault.read(|b| {
        b.audit
            .iter()
            .map(|a| (a.actor.clone(), a.action.clone()))
            .collect()
    });
    assert!(actions.contains(&("agent:claude".into(), "entry.add".into())));
    assert!(actions.contains(&("agent:claude".into(), "entry.rotate".into())));
}

#[tokio::test]
async fn generate_passphrase_tool() {
    let f = fixture(true);
    let t = token(&f.vault, Scope::default());
    let (err, text) = tool(&f, &t, "generate_passphrase", json!({ "words": 7 })).await;
    assert!(!err);
    let v: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["passphrase"].as_str().unwrap().split(' ').count(), 7);
    assert_eq!(v["rolls"].as_array().unwrap().len(), 7);
}

#[tokio::test]
async fn password_changes_by_agents_need_approval() {
    let f = fixture(false);
    let t = token(
        &f.vault,
        Scope {
            write: true,
            ..Default::default()
        },
    );
    let before = entries::password(&f.vault, &f.work_id).unwrap();
    let (err, text) = tool(&f, &t, "rotate_password", json!({ "id": f.work_id })).await;
    assert!(err && text.contains("did not approve"), "{text}");
    let (err, _) = tool(
        &f,
        &t,
        "update_entry",
        json!({ "id": f.work_id, "login": "someone" }),
    )
    .await;
    assert!(err);
    assert_eq!(
        entries::password(&f.vault, &f.work_id).unwrap(),
        before,
        "nothing changed"
    );
    let denied: Vec<String> = f.vault.read(|b| {
        b.audit
            .iter()
            .filter(|e| {
                e.error
                    .as_deref()
                    .is_some_and(|x| x.contains("did not approve"))
            })
            .map(|e| e.action.clone())
            .collect()
    });
    assert_eq!(
        denied,
        ["mcp.rotate_password", "mcp.update_entry"],
        "denied writes are in the activity log"
    );
    // Details-only edits do not ask.
    let (err, text) = tool(
        &f,
        &t,
        "update_entry",
        json!({ "id": f.work_id, "notes": "hello", "site": "JIRA.example.com" }),
    )
    .await;
    assert!(!err, "{text}");
    assert_eq!(
        *f.host.asked.lock().unwrap(),
        [
            "give it a new password (rotate)",
            "change its password (new login)"
        ]
    );
}
