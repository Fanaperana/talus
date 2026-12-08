//! The one way state changes. Each `Change` has an audit name; agents may only make entry changes.

use serde::Deserialize;

use crate::crypto::Key;
use crate::model::{Actor, Body, Entry, Field, PastPassword, Scope, Settings, Token, TokenInfo};
use crate::rebuild::{self, Recipe};
use crate::vault::Vault;
use crate::{Error, Result};

/// Fields to set on an entry. `None` leaves a field as it is.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct EntryPatch {
    pub title: Option<String>,
    pub site: Option<String>,
    pub login: Option<String>,
    pub email: Option<String>,
    pub url: Option<String>,
    pub notes: Option<String>,
    pub tags: Option<Vec<String>>,
    pub fields: Option<Vec<Field>>,
    pub recipe: Option<Recipe>,
    /// A password the user already has ("I have one"). Kept encrypted as the entry's own password until the user
    /// switches the site to a rebuilt one. Agents cannot send it (the MCP server never fills it in).
    #[serde(default)]
    pub password: Option<OwnPassword>,
}

/// A typed password. `Debug` never prints it, and it is wiped when dropped.
#[derive(Clone, Default, Deserialize)]
#[serde(transparent)]
pub struct OwnPassword(pub String);

impl std::fmt::Debug for OwnPassword {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OwnPassword(..)")
    }
}

impl Drop for OwnPassword {
    fn drop(&mut self) {
        zeroize::Zeroize::zeroize(&mut self.0);
    }
}

/// An own password must be 1..=500 characters with no control characters. `None` or empty means "not given".
fn own_password(p: &EntryPatch) -> Result<Option<String>> {
    let Some(pw) = p
        .password
        .as_ref()
        .map(|x| x.0.as_str())
        .filter(|x| !x.is_empty())
    else {
        return Ok(None);
    };
    if pw.chars().count() > MAX_TEXT {
        return Err(Error::Invalid(format!(
            "the password is longer than {MAX_TEXT} characters"
        )));
    }
    if pw.chars().any(char::is_control) {
        return Err(Error::Invalid(
            "the password has a control character".into(),
        ));
    }
    Ok(Some(pw.to_string()))
}

#[derive(Clone, Debug)]
pub enum Change {
    AddEntry(EntryPatch),
    UpdateEntry {
        id: String,
        patch: EntryPatch,
    },
    DeleteEntry {
        id: String,
    },
    /// Bump the counter: a new password, same recipe.
    RotatePassword {
        id: String,
    },
    /// Record that the password was copied or shown.
    MarkUsed {
        id: String,
    },
    SetSettings(Settings),
    CreateToken {
        name: String,
        scope: Scope,
        /// Days until it stops working; `None` never expires.
        expires_days: Option<u32>,
    },
    RevokeToken {
        id: String,
    },
    /// Add entries from another password manager's export. Rows whose site and login already exist are skipped.
    Import(Vec<crate::import::ImportRow>),
    /// The user changed the site to the rebuilt password: forget the imported one.
    SwitchToRebuilt {
        id: String,
    },
    /// Make an earlier password (from the entry's history) current again. The current one moves to history.
    RestorePassword {
        id: String,
        index: usize,
    },
    /// Erase an entry's earlier passwords.
    ForgetHistory {
        id: String,
    },
}

impl Change {
    pub fn audit_name(&self) -> &'static str {
        match self {
            Change::AddEntry(_) => "entry.add",
            Change::UpdateEntry { .. } => "entry.update",
            Change::DeleteEntry { .. } => "entry.delete",
            Change::RotatePassword { .. } => "entry.rotate",
            Change::MarkUsed { .. } => "entry.used",
            Change::SetSettings(_) => "settings.set",
            Change::CreateToken { .. } => "token.create",
            Change::RevokeToken { .. } => "token.revoke",
            Change::Import(_) => "entry.import",
            Change::SwitchToRebuilt { .. } => "entry.switch",
            Change::RestorePassword { .. } => "entry.restore",
            Change::ForgetHistory { .. } => "entry.forget_history",
        }
    }

    fn target(&self) -> Option<&str> {
        match self {
            Change::UpdateEntry { id, .. }
            | Change::DeleteEntry { id }
            | Change::RotatePassword { id }
            | Change::MarkUsed { id }
            | Change::RevokeToken { id }
            | Change::SwitchToRebuilt { id }
            | Change::RestorePassword { id, .. }
            | Change::ForgetHistory { id } => Some(id),
            _ => None,
        }
    }

    fn user_only(&self) -> bool {
        matches!(
            self,
            Change::SetSettings(_)
                | Change::CreateToken { .. }
                | Change::RevokeToken { .. }
                | Change::Import(_)
                | Change::RestorePassword { .. }
                | Change::ForgetHistory { .. }
        )
    }
}

#[derive(Debug)]
pub enum Outcome {
    Entry(Box<Entry>),
    /// The token secret is shown once.
    Token {
        info: TokenInfo,
        secret: String,
    },
    /// How many rows were added and how many were already in the vault.
    Imported {
        added: usize,
        duplicates: usize,
        /// Rows Talus could not take (a control character, an over-long field).
        skipped: usize,
    },
    Done,
}

const MAX_TEXT: usize = 500;
const MAX_NOTES: usize = 20_000;

/// Notes and field values may hold line breaks and tabs, but no other control character.
fn check_text(label: &str, v: &str) -> Result<()> {
    if v.chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err(Error::Invalid(format!(
            "{label}: control characters are not allowed"
        )));
    }
    Ok(())
}

fn clean_line(label: &str, s: &str) -> Result<String> {
    let t = s.trim();
    if t.chars().count() > MAX_TEXT {
        return Err(Error::Invalid(format!(
            "{label} is longer than {MAX_TEXT} characters"
        )));
    }
    if t.chars().any(char::is_control) {
        return Err(Error::Invalid(format!("{label} has a control character")));
    }
    Ok(t.to_string())
}

fn clean_tags(tags: &[String]) -> Result<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for t in tags {
        let t = clean_line("a tag", t.trim().trim_start_matches('#'))?
            .to_lowercase()
            .replace(' ', "-");
        if !t.is_empty() && !out.contains(&t) {
            out.push(t);
        }
    }
    Ok(out)
}

fn apply_patch(e: &mut Entry, p: &EntryPatch) -> Result<bool> {
    let before = (e.site.clone(), e.login.clone(), e.recipe.clone());
    if let Some(v) = &p.title {
        e.title = clean_line("the title", v)?;
    }
    if let Some(v) = &p.site {
        e.site = clean_line("the site", v)?;
    }
    if let Some(v) = &p.login {
        e.login = clean_line("the login", v)?;
    }
    if let Some(v) = &p.email {
        e.email = clean_line("the email", v)?;
    }
    if let Some(v) = &p.url {
        e.url = clean_line("the URL", v)?;
    }
    if let Some(v) = &p.notes {
        if v.chars().count() > MAX_NOTES {
            return Err(Error::Invalid(format!(
                "notes are longer than {MAX_NOTES} characters"
            )));
        }
        check_text("notes", v)?;
        e.notes.clone_from(v);
    }
    if let Some(v) = &p.tags {
        e.tags = clean_tags(v)?;
    }
    if let Some(fields) = &p.fields {
        let mut out = Vec::new();
        for f in fields {
            let name = clean_line("a field name", &f.name)?;
            if name.is_empty() {
                return Err(Error::Invalid("every field needs a name".into()));
            }
            if f.value.chars().count() > MAX_NOTES {
                return Err(Error::Invalid(format!("field {name} is too long")));
            }
            check_text(&format!("field {name}"), &f.value)?;
            out.push(Field {
                name,
                value: f.value.clone(),
                secret: f.secret,
            });
        }
        e.fields = out;
    }
    if let Some(r) = &p.recipe {
        r.check()?;
        e.recipe = r.clone();
    }
    if e.site.is_empty() {
        return Err(Error::Invalid(
            "an entry needs a site (it builds the password)".into(),
        ));
    }
    if e.title.is_empty() {
        e.title.clone_from(&e.site);
    }
    Ok(before != (e.site.clone(), e.login.clone(), e.recipe.clone()))
}

/// How many earlier passwords an entry keeps.
pub const HISTORY_MAX: usize = 10;

/// Remember the entry's current password (its inputs, or the imported one) before it changes.
fn remember(e: &mut Entry, reason: &str, by: &str, now: &str) {
    e.history.insert(
        0,
        PastPassword {
            site: e.site.clone(),
            login: e.login.clone(),
            counter: e.counter,
            recipe: e.recipe.clone(),
            legacy: e.legacy.take(),
            was_imported: false,
            until: now.to_string(),
            reason: reason.into(),
            by: by.into(),
        },
    );
    for mut old in e.history.drain(HISTORY_MAX.min(e.history.len())..) {
        old.wipe();
    }
}

/// After a suspected compromise: every entry keeps its current password as an old one (so logins keep
/// working until each site is switched), the seed is replaced, and every agent token is revoked.
pub(crate) fn reseed(b: &mut Body) -> Result<()> {
    let now = crate::now();
    let seed = b.seed.clone();
    let built = |site: &str, login: &str, counter: u32, recipe: &Recipe| -> Result<String> {
        Ok(rebuild::password(
            &seed,
            &rebuild::Inputs {
                site,
                login,
                counter,
                recipe,
            },
        )?
        .to_string())
    };
    for e in &mut b.entries {
        if e.legacy.is_none() {
            e.legacy = Some(built(&e.site, &e.login, e.counter, &e.recipe)?);
        }
        for h in &mut e.history {
            if h.legacy.is_none() {
                h.legacy = Some(built(&h.site, &h.login, h.counter, &h.recipe)?);
            }
        }
        e.updated_at.clone_from(&now);
    }
    for t in &mut b.tokens {
        t.revoked = true;
    }
    b.seed = Key::random();
    Ok(())
}

fn forget_legacy(e: &mut Entry) {
    if let Some(l) = e.legacy.as_mut() {
        zeroize::Zeroize::zeroize(l);
    }
    e.legacy = None;
}

fn find<'a>(entries: &'a mut [Entry], id: &str, scope: Option<&Scope>) -> Result<&'a mut Entry> {
    entries
        .iter_mut()
        .find(|e| e.id == id && scope.is_none_or(|s| s.allows(e)))
        .ok_or_else(|| Error::NotFound(format!("no entry with id {id}")))
}

/// Apply a change for an actor. `scope` is the agent's scope (entries outside it do not exist).
pub fn apply(v: &Vault, actor: &Actor, scope: Option<&Scope>, change: Change) -> Result<Outcome> {
    if matches!(actor, Actor::Agent { .. }) && change.user_only() {
        return Err(Error::Denied(
            "only you can change settings and tokens, in the app".into(),
        ));
    }
    let name = change.audit_name();
    let target = change.target().map(str::to_string);
    let by = actor.label();
    let res = v.write(|b| {
        let now = crate::now();
        match change {
            Change::AddEntry(p) => {
                let mut e = Entry {
                    id: uuid::Uuid::new_v4().to_string(),
                    title: String::new(),
                    site: String::new(),
                    login: String::new(),
                    email: String::new(),
                    url: String::new(),
                    notes: String::new(),
                    tags: Vec::new(),
                    fields: Vec::new(),
                    recipe: b.settings.default_recipe.clone(),
                    counter: 0,
                    created_at: now.clone(),
                    updated_at: now.clone(),
                    password_changed_at: now,
                    last_used: None,
                    legacy: None,
                    imported: false,
                    history: Vec::new(),
                };
                apply_patch(&mut e, &p)?;
                e.legacy = own_password(&p)?;
                if let Some(s) = scope.filter(|s| !s.tags_any.is_empty()) {
                    // An agent limited to some tags can only add entries it can still see.
                    if !s.allows(&e) {
                        e.tags.push(s.tags_any[0].to_lowercase());
                    }
                }
                b.entries.push(e.clone());
                Ok(Outcome::Entry(Box::new(e)))
            }
            Change::UpdateEntry { id, patch } => {
                let e = find(&mut b.entries, &id, scope)?;
                let before = e.clone();
                let pw_changed = apply_patch(e, &patch)?;
                if scope.is_some_and(|s| !s.allows(e)) {
                    return Err(Error::Denied(
                        "that change would move the entry out of your access".into(),
                    ));
                }
                // An entry that still uses an imported password keeps it through edits.
                if pw_changed && before.legacy.is_none() {
                    // Remember the password as it was before the edit.
                    let (site, login, recipe) = (e.site.clone(), e.login.clone(), e.recipe.clone());
                    e.site.clone_from(&before.site);
                    e.login.clone_from(&before.login);
                    e.recipe = before.recipe.clone();
                    remember(e, "edit", &by, &now);
                    (e.site, e.login, e.recipe) = (site, login, recipe);
                    e.password_changed_at.clone_from(&now);
                }
                // "I have one": the typed password becomes current; the previous one goes to history
                // (unless this same edit already recorded it).
                if let Some(pw) = own_password(&patch)?
                    && e.legacy.as_deref() != Some(pw.as_str())
                {
                    if !(pw_changed && before.legacy.is_none()) {
                        remember(e, "replace", &by, &now);
                    }
                    e.legacy = Some(pw);
                    e.password_changed_at = now;
                }
                // Only a real change moves the entry up the list (an agent edit that only carried an ignored field
                // must not).
                if *e != before {
                    e.updated_at = crate::now();
                }
                Ok(Outcome::Entry(Box::new(e.clone())))
            }
            Change::DeleteEntry { id } => {
                find(&mut b.entries, &id, scope)?;
                b.entries.retain(|e| e.id != id);
                Ok(Outcome::Done)
            }
            Change::RotatePassword { id } => {
                let e = find(&mut b.entries, &id, scope)?;
                let next = e
                    .counter
                    .checked_add(1)
                    .ok_or_else(|| Error::Invalid("counter is at its limit".into()))?;
                // The current password (rebuilt or imported) goes to history, so a rotation can be undone.
                remember(e, "rotate", &by, &now);
                e.counter = next;
                e.updated_at.clone_from(&now);
                e.password_changed_at = now;
                Ok(Outcome::Entry(Box::new(e.clone())))
            }
            Change::SwitchToRebuilt { id } => {
                let e = find(&mut b.entries, &id, scope)?;
                if e.legacy.is_none() {
                    return Err(Error::Invalid(
                        "this entry already uses its Talus password".into(),
                    ));
                }
                forget_legacy(e);
                e.updated_at.clone_from(&now);
                e.password_changed_at = now;
                Ok(Outcome::Entry(Box::new(e.clone())))
            }
            Change::RestorePassword { id, index } => {
                let e = find(&mut b.entries, &id, scope)?;
                if index >= e.history.len() {
                    return Err(Error::NotFound("no such earlier password".into()));
                }
                let mut past = e.history.remove(index);
                remember(e, "restore", &by, &now);
                e.site = std::mem::take(&mut past.site);
                e.login = std::mem::take(&mut past.login);
                e.counter = past.counter;
                e.recipe = past.recipe.clone();
                e.legacy = past.legacy.take();
                e.updated_at.clone_from(&now);
                e.password_changed_at = now;
                Ok(Outcome::Entry(Box::new(e.clone())))
            }
            Change::ForgetHistory { id } => {
                let e = find(&mut b.entries, &id, scope)?;
                for h in &mut e.history {
                    h.wipe();
                }
                e.history.clear();
                Ok(Outcome::Entry(Box::new(e.clone())))
            }
            Change::Import(rows) => {
                let mut seen: std::collections::HashSet<(String, String)> = b
                    .entries
                    .iter()
                    .map(|e| (rebuild::canonical(&e.site), rebuild::canonical(&e.login)))
                    .collect();
                let (mut added, mut duplicates, mut skipped) = (0, 0, 0);
                for r in rows {
                    if !seen.insert((rebuild::canonical(&r.site), rebuild::canonical(&r.login))) {
                        duplicates += 1;
                        continue;
                    }
                    let p = EntryPatch {
                        title: Some(r.title.clone()),
                        site: Some(r.site.clone()),
                        login: Some(r.login.clone()),
                        url: Some(r.url.clone()),
                        notes: Some(r.note.clone()),
                        tags: Some(vec!["imported".into()]),
                        ..Default::default()
                    };
                    let mut e = Entry {
                        id: uuid::Uuid::new_v4().to_string(),
                        title: String::new(),
                        site: String::new(),
                        login: String::new(),
                        email: String::new(),
                        url: String::new(),
                        notes: String::new(),
                        tags: Vec::new(),
                        fields: Vec::new(),
                        recipe: b.settings.default_recipe.clone(),
                        counter: 0,
                        created_at: now.clone(),
                        updated_at: now.clone(),
                        password_changed_at: now.clone(),
                        last_used: None,
                        legacy: Some(r.password.to_string()),
                        imported: false,
                        history: Vec::new(),
                    };
                    if apply_patch(&mut e, &p).is_err() {
                        forget_legacy(&mut e);
                        skipped += 1;
                        continue;
                    }
                    if e.login.contains('@') {
                        e.email.clone_from(&e.login);
                    }
                    b.entries.push(e);
                    added += 1;
                }
                Ok(Outcome::Imported {
                    added,
                    duplicates,
                    skipped,
                })
            }
            Change::MarkUsed { id } => {
                find(&mut b.entries, &id, scope)?.last_used = Some(now);
                Ok(Outcome::Done)
            }
            Change::SetSettings(s) => {
                s.check()?;
                b.settings = s;
                Ok(Outcome::Done)
            }
            Change::CreateToken {
                name,
                scope: tscope,
                expires_days,
            } => {
                if expires_days.is_some_and(|d| !(1..=3650).contains(&d)) {
                    return Err(Error::Invalid("a token lasts 1 to 3650 days".into()));
                }
                let expires_at = expires_days.map(crate::days_from_now);
                let name = clean_line("the token name", &name)?;
                if name.is_empty() {
                    return Err(Error::Invalid("the token needs a name".into()));
                }
                let tags_any = clean_tags(&tscope.tags_any)?;
                let secret = crate::tokens::new_secret();
                let t = Token {
                    id: uuid::Uuid::new_v4().to_string(),
                    name,
                    hash: crate::tokens::hash(v, &secret),
                    scope: Scope { tags_any, ..tscope },
                    created_at: now,
                    last_used: None,
                    revoked: false,
                    expires_at,
                };
                let info = TokenInfo::from(&t);
                b.tokens.push(t);
                Ok(Outcome::Token { info, secret })
            }
            Change::RevokeToken { id } => {
                let t = b
                    .tokens
                    .iter_mut()
                    .find(|t| t.id == id)
                    .ok_or_else(|| Error::NotFound("no such token".into()))?;
                t.revoked = true;
                Ok(Outcome::Done)
            }
        }
    });
    if name != "entry.used" || res.is_err() {
        let err = res.as_ref().err().map(ToString::to_string);
        let target = target.or_else(|| match &res {
            Ok(Outcome::Entry(e)) => Some(e.id.clone()),
            Ok(Outcome::Token { info, .. }) => Some(info.id.clone()),
            _ => None,
        });
        v.audit(actor, name, target.as_deref(), err.as_deref());
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entries;
    use crate::vault::test_vault;

    fn add(v: &Vault, site: &str, tags: &[&str]) -> Entry {
        let p = EntryPatch {
            site: Some(site.into()),
            login: Some("ana".into()),
            tags: Some(tags.iter().map(|s| s.to_string()).collect()),
            ..Default::default()
        };
        match apply(v, &Actor::User, None, Change::AddEntry(p)).unwrap() {
            Outcome::Entry(e) => *e,
            o => panic!("{o:?}"),
        }
    }

    #[test]
    fn add_update_rotate_delete_and_audit() {
        let (_d, v, _s) = test_vault();
        let e = add(&v, "github.com", &["#Work", "work", "dev ops"]);
        assert_eq!(e.title, "github.com");
        assert_eq!(e.tags, ["work", "dev-ops"]);
        let p0 = entries::password(&v, &e.id).unwrap();

        // Details that do not feed the password leave it alone.
        let upd = EntryPatch {
            email: Some("ana@example.org".into()),
            notes: Some("2FA on phone".into()),
            ..Default::default()
        };
        apply(
            &v,
            &Actor::User,
            None,
            Change::UpdateEntry {
                id: e.id.clone(),
                patch: upd,
            },
        )
        .unwrap();
        assert_eq!(entries::password(&v, &e.id).unwrap(), p0);

        apply(
            &v,
            &Actor::User,
            None,
            Change::RotatePassword { id: e.id.clone() },
        )
        .unwrap();
        let p1 = entries::password(&v, &e.id).unwrap();
        assert_ne!(p1, p0);

        apply(
            &v,
            &Actor::User,
            None,
            Change::DeleteEntry { id: e.id.clone() },
        )
        .unwrap();
        assert!(entries::get(&v, &e.id).is_err());

        let actions: Vec<String> = v.read(|b| b.audit.iter().map(|a| a.action.clone()).collect());
        for a in ["entry.add", "entry.update", "entry.rotate", "entry.delete"] {
            assert!(actions.contains(&a.to_string()), "{a} in {actions:?}");
        }
    }

    #[test]
    fn invalid_input_is_refused_and_not_saved() {
        let (_d, v, _s) = test_vault();
        let r = apply(
            &v,
            &Actor::User,
            None,
            Change::AddEntry(EntryPatch {
                title: Some("no site".into()),
                ..Default::default()
            }),
        );
        assert!(matches!(r, Err(Error::Invalid(_))));
        let bad = EntryPatch {
            site: Some("x.com".into()),
            fields: Some(vec![Field {
                name: " ".into(),
                value: "v".into(),
                secret: false,
            }]),
            ..Default::default()
        };
        assert!(apply(&v, &Actor::User, None, Change::AddEntry(bad)).is_err());
        assert!(
            apply(
                &v,
                &Actor::User,
                None,
                Change::AddEntry(EntryPatch {
                    site: Some("a\u{0}b".into()),
                    ..Default::default()
                })
            )
            .is_err()
        );
        assert_eq!(v.read(|b| b.entries.len()), 0);
        assert!(
            v.read(|b| b.audit.iter().any(|a| a.error.is_some())),
            "failures are audited"
        );
    }

    #[test]
    fn agents_cannot_touch_settings_tokens_or_out_of_scope_entries() {
        let (_d, v, _s) = test_vault();
        let work = add(&v, "jira.example.com", &["work"]);
        let home = add(&v, "bank.example", &["home"]);
        let agent = Actor::Agent {
            token_id: "t".into(),
            name: "claude".into(),
        };
        let scope = Scope {
            write: true,
            tags_any: vec!["work".into()],
            ..Default::default()
        };
        assert!(matches!(
            apply(
                &v,
                &agent,
                Some(&scope),
                Change::SetSettings(Settings::default())
            ),
            Err(Error::Denied(_))
        ));
        assert!(matches!(
            apply(
                &v,
                &agent,
                Some(&scope),
                Change::CreateToken {
                    name: "x".into(),
                    scope: Scope::default(),
                    expires_days: None,
                }
            ),
            Err(Error::Denied(_))
        ));
        assert!(matches!(
            apply(
                &v,
                &agent,
                Some(&scope),
                Change::DeleteEntry {
                    id: home.id.clone()
                }
            ),
            Err(Error::NotFound(_))
        ));
        assert!(
            apply(
                &v,
                &agent,
                Some(&scope),
                Change::RotatePassword {
                    id: work.id.clone()
                }
            )
            .is_ok()
        );
        // Moving an entry out of its scope is refused; adding one puts it inside.
        let out = EntryPatch {
            tags: Some(vec!["home".into()]),
            ..Default::default()
        };
        assert!(matches!(
            apply(
                &v,
                &agent,
                Some(&scope),
                Change::UpdateEntry {
                    id: work.id.clone(),
                    patch: out
                }
            ),
            Err(Error::Denied(_))
        ));
        let Outcome::Entry(e) = apply(
            &v,
            &agent,
            Some(&scope),
            Change::AddEntry(EntryPatch {
                site: Some("new.example".into()),
                ..Default::default()
            }),
        )
        .unwrap() else {
            panic!()
        };
        assert_eq!(e.tags, ["work"]);
        assert_eq!(entries::list(&v, "", None, Some(&scope)).len(), 2);
        assert!(v.read(|b| b.audit.iter().any(|a| a.actor == "agent:claude")));
    }

    #[test]
    fn search_matches_inside_words() {
        let (_d, v, _s) = test_vault();
        add(&v, "github.com", &["work"]);
        add(&v, "bank.example", &["home"]);
        assert_eq!(entries::list(&v, "git", None, None).len(), 1);
        assert_eq!(
            entries::list(&v, "ank", None, None).len(),
            1,
            "inside a word: bank"
        );
        assert_eq!(entries::list(&v, "ana", None, None).len(), 2);
        assert_eq!(entries::list(&v, "ana wor", None, None).len(), 1);
        assert_eq!(entries::list(&v, "", Some("home"), None).len(), 1);
        assert_eq!(
            entries::tags(&v),
            vec![("home".to_string(), 1), ("work".to_string(), 1)]
        );
    }

    #[test]
    fn nothing_secret_in_the_audit_log() {
        let (_d, v, _s) = test_vault();
        let e = add(&v, "github.com", &[]);
        let pw = entries::password(&v, &e.id).unwrap();
        let p = EntryPatch {
            fields: Some(vec![Field {
                name: "PIN".into(),
                value: "4921-secret".into(),
                secret: true,
            }]),
            ..Default::default()
        };
        apply(
            &v,
            &Actor::User,
            None,
            Change::UpdateEntry {
                id: e.id.clone(),
                patch: p,
            },
        )
        .unwrap();
        let log = v.read(|b| serde_json::to_string(&b.audit).unwrap());
        assert!(!log.contains(pw.as_str()) && !log.contains("4921-secret"));
    }
}
