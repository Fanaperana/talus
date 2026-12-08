//! Tests for the fixes to the three weak points: undo of password changes, recovery after a
//! compromise, and expiring agent tokens.

use crate::change::{Change, EntryPatch, HISTORY_MAX, Outcome, apply};
use crate::device::DeviceStore;
use crate::entries;
use crate::model::{Actor, Entry, Scope};
use crate::vault::{Vault, test_vault};

const PHRASE: &str = "abacus zoom ladder pillow";
const NEW_PHRASE: &str = "cactus mosaic ember tulip velvet";

fn add(v: &Vault, site: &str) -> Entry {
    let p = EntryPatch {
        site: Some(site.into()),
        login: Some("mara".into()),
        ..Default::default()
    };
    match apply(v, &Actor::User, None, Change::AddEntry(p)).unwrap() {
        Outcome::Entry(e) => *e,
        o => panic!("{o:?}"),
    }
}

fn agent() -> Actor {
    Actor::Agent {
        token_id: "t".into(),
        name: "claude".into(),
    }
}

#[test]
fn a_rotation_by_an_agent_can_be_undone() {
    let (_d, v, _s) = test_vault();
    let e = add(&v, "github.com");
    let before = entries::password(&v, &e.id).unwrap();
    let scope = Scope {
        write: true,
        ..Default::default()
    };
    apply(
        &v,
        &agent(),
        Some(&scope),
        Change::RotatePassword { id: e.id.clone() },
    )
    .unwrap();
    assert_ne!(entries::password(&v, &e.id).unwrap(), before);
    let h = entries::get(&v, &e.id).unwrap().history;
    assert_eq!(
        (h.len(), h[0].reason.as_str(), h[0].by.as_str()),
        (1, "rotate", "agent:claude")
    );
    // The old password can still be read (to sign in) and restored.
    assert_eq!(entries::previous(&v, &e.id, 0).unwrap(), before);
    // Agents cannot restore; you can.
    assert!(
        apply(
            &v,
            &agent(),
            Some(&scope),
            Change::RestorePassword {
                id: e.id.clone(),
                index: 0
            }
        )
        .is_err()
    );
    apply(
        &v,
        &Actor::User,
        None,
        Change::RestorePassword {
            id: e.id.clone(),
            index: 0,
        },
    )
    .unwrap();
    assert_eq!(entries::password(&v, &e.id).unwrap(), before);
    assert_eq!(
        entries::get(&v, &e.id).unwrap().history[0].reason,
        "restore",
        "the undone one is kept too"
    );
}

#[test]
fn an_edit_that_changes_the_password_is_remembered() {
    let (_d, v, _s) = test_vault();
    let e = add(&v, "github.com");
    let before = entries::password(&v, &e.id).unwrap();
    let p = EntryPatch {
        login: Some("someone-else".into()),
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
    let now = entries::get(&v, &e.id).unwrap();
    assert_eq!(now.login, "someone-else");
    assert_eq!(
        (
            now.history[0].login.as_str(),
            now.history[0].reason.as_str()
        ),
        ("mara", "edit")
    );
    assert_eq!(entries::previous(&v, &e.id, 0).unwrap(), before);
    // A details-only edit adds nothing.
    let p = EntryPatch {
        notes: Some("hi".into()),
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
    assert_eq!(entries::get(&v, &e.id).unwrap().history.len(), 1);
}

#[test]
fn an_imported_password_survives_a_rotation_until_forgotten() {
    let (_d, v, _s) = test_vault();
    let (rows, _) = crate::import::parse_google_csv(
        "name,url,username,password\nBank,https://bank.example,u,OldBank!1\n",
    )
    .unwrap();
    apply(&v, &Actor::User, None, Change::Import(rows)).unwrap();
    let id = entries::list(&v, "bank", None, None)[0].id.clone();
    // Edits keep the imported password current.
    apply(
        &v,
        &Actor::User,
        None,
        Change::UpdateEntry {
            id: id.clone(),
            patch: EntryPatch {
                login: Some("u2".into()),
                ..Default::default()
            },
        },
    )
    .unwrap();
    assert_eq!(entries::password(&v, &id).unwrap().as_str(), "OldBank!1");
    // A rotation moves it into history instead of erasing it.
    apply(
        &v,
        &Actor::User,
        None,
        Change::RotatePassword { id: id.clone() },
    )
    .unwrap();
    assert_eq!(entries::previous(&v, &id, 0).unwrap().as_str(), "OldBank!1");
    let shown = serde_json::to_string(&entries::get(&v, &id).unwrap().for_display()).unwrap();
    assert!(
        !shown.contains("OldBank") && shown.contains("\"was_imported\":true"),
        "{shown}"
    );
    apply(
        &v,
        &Actor::User,
        None,
        Change::RestorePassword {
            id: id.clone(),
            index: 0,
        },
    )
    .unwrap();
    assert_eq!(entries::password(&v, &id).unwrap().as_str(), "OldBank!1");
    apply(
        &v,
        &Actor::User,
        None,
        Change::ForgetHistory { id: id.clone() },
    )
    .unwrap();
    assert!(entries::get(&v, &id).unwrap().history.is_empty());
}

#[test]
fn history_keeps_the_newest_ten() {
    let (_d, v, _s) = test_vault();
    let e = add(&v, "github.com");
    for _ in 0..13 {
        apply(
            &v,
            &Actor::User,
            None,
            Change::RotatePassword { id: e.id.clone() },
        )
        .unwrap();
    }
    let h = entries::get(&v, &e.id).unwrap().history;
    assert_eq!(h.len(), HISTORY_MAX);
    assert_eq!(h[0].counter, 12, "newest first");
    assert!(entries::previous(&v, &e.id, HISTORY_MAX).is_err());
}

#[test]
fn recovery_replaces_every_key_and_keeps_logins_working() {
    let (d, v, store) = test_vault();
    let e = add(&v, "github.com");
    let pw = entries::password(&v, &e.id).unwrap();
    let Outcome::Token { secret, .. } = apply(
        &v,
        &Actor::User,
        None,
        Change::CreateToken {
            name: "claude".into(),
            scope: Scope::default(),
            expires_days: None,
        },
    )
    .unwrap() else {
        panic!()
    };
    let old_id = v.id();
    let old_seed = v.read(|b| b.seed.0);
    assert!(
        v.rekey("wrong phrase is wrong", NEW_PHRASE, &store)
            .is_err()
    );
    assert!(
        v.rekey(PHRASE, PHRASE, &store).is_err(),
        "a new phrase is required"
    );
    let kit = v.rekey(PHRASE, NEW_PHRASE, &store).unwrap();

    assert_ne!(v.id(), old_id);
    assert!(
        store.get(&old_id).unwrap().is_none(),
        "the old device key is gone"
    );
    assert_ne!(v.read(|b| b.seed.0), old_seed);
    assert!(
        crate::tokens::verify(&v, &secret).is_err(),
        "tokens are revoked"
    );
    // Logins keep working with the current password, and the entry waits to be switched.
    assert_eq!(entries::password(&v, &e.id).unwrap(), pw);
    assert!(entries::list(&v, "", None, None)[0].imported);
    assert_ne!(
        entries::rebuilt(&v, &e.id).unwrap(),
        pw,
        "the switch gives a new-seed password"
    );

    drop(v);
    assert!(
        Vault::unlock(d.path(), PHRASE, &store, None).is_err(),
        "old phrase"
    );
    let v = Vault::unlock(d.path(), NEW_PHRASE, &store, None).unwrap();
    assert_eq!(entries::password(&v, &e.id).unwrap(), pw);
    drop(v);
    // The new kit opens it on a fresh device.
    let fresh = crate::device::MemoryStore::default();
    assert!(Vault::unlock(d.path(), NEW_PHRASE, &fresh, Some(&kit)).is_ok());
}

#[test]
fn expired_tokens_stop_working() {
    let (_d, v, _s) = test_vault();
    let Outcome::Token { info, secret } = apply(
        &v,
        &Actor::User,
        None,
        Change::CreateToken {
            name: "c".into(),
            scope: Scope::default(),
            expires_days: Some(30),
        },
    )
    .unwrap() else {
        panic!()
    };
    assert!(info.expires_at.is_some() && !info.expired);
    assert!(crate::tokens::verify(&v, &secret).is_ok());
    v.write(|b| {
        b.tokens[0].expires_at = Some(crate::days_ago(1));
        Ok(())
    })
    .unwrap();
    assert!(crate::tokens::verify(&v, &secret).is_err());
    assert!(
        apply(
            &v,
            &Actor::User,
            None,
            Change::CreateToken {
                name: "c".into(),
                scope: Scope::default(),
                expires_days: Some(0)
            }
        )
        .is_err()
    );
}

#[test]
fn search_keeps_emoji_and_thai_marks_inside_words() {
    let (_d, v, _s) = test_vault();
    let p = EntryPatch {
        title: Some("Café ☕ club".into()),
        site: Some("coffee.example".into()),
        ..Default::default()
    };
    apply(&v, &Actor::User, None, Change::AddEntry(p)).unwrap();
    let p = EntryPatch {
        title: Some("ธนาคารไทย".into()),
        site: Some("bank.th".into()),
        ..Default::default()
    };
    apply(&v, &Actor::User, None, Change::AddEntry(p)).unwrap();
    add(&v, "github.com");
    assert_eq!(
        entries::list(&v, "☕", None, None).len(),
        1,
        "an emoji query is a word, not nothing"
    );
    assert_eq!(entries::list(&v, "ไทย", None, None).len(), 1);
    assert_eq!(entries::list(&v, "café", None, None).len(), 1);
    assert_eq!(entries::words("a-b.c d"), ["a", "b", "c", "d"]);
}

#[test]
fn notes_and_field_values_refuse_control_characters_but_keep_line_breaks() {
    let (_d, v, _s) = test_vault();
    let e = add(&v, "github.com");
    let bad = EntryPatch {
        notes: Some("bell\u{7}".into()),
        ..Default::default()
    };
    assert!(
        apply(
            &v,
            &Actor::User,
            None,
            Change::UpdateEntry {
                id: e.id.clone(),
                patch: bad
            }
        )
        .is_err()
    );
    let bad = EntryPatch {
        fields: Some(vec![crate::model::Field {
            name: "PIN".into(),
            value: "1\u{0}2".into(),
            secret: true,
        }]),
        ..Default::default()
    };
    assert!(
        apply(
            &v,
            &Actor::User,
            None,
            Change::UpdateEntry {
                id: e.id.clone(),
                patch: bad
            }
        )
        .is_err()
    );
    let ok = EntryPatch {
        notes: Some("line one\r\nline two\tend".into()),
        ..Default::default()
    };
    apply(
        &v,
        &Actor::User,
        None,
        Change::UpdateEntry {
            id: e.id.clone(),
            patch: ok,
        },
    )
    .unwrap();
    assert!(entries::get(&v, &e.id).unwrap().notes.contains('\n'));
}

#[test]
fn an_own_password_is_kept_until_switched_and_replacing_it_is_undoable() {
    use crate::change::OwnPassword;
    let (_d, v, _s) = test_vault();
    // Add with a password the user already has.
    let p = EntryPatch {
        site: Some("mail.example".into()),
        login: Some("mara".into()),
        password: Some(OwnPassword("My-Old-Pass 1".into())),
        ..Default::default()
    };
    let Outcome::Entry(e) = apply(&v, &Actor::User, None, Change::AddEntry(p)).unwrap() else {
        panic!()
    };
    assert_eq!(
        entries::password(&v, &e.id).unwrap().as_str(),
        "My-Old-Pass 1"
    );
    assert!(
        entries::list(&v, "", None, None)[0].imported,
        "listed as To switch"
    );
    // Debug never shows it.
    let dbg = format!(
        "{:?}",
        EntryPatch {
            password: Some(OwnPassword("Secret!".into())),
            ..Default::default()
        }
    );
    assert!(!dbg.contains("Secret!"));
    // Replace it with another own password: the first goes to history.
    let p = EntryPatch {
        password: Some(OwnPassword("Newer-Pass 2".into())),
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
    assert_eq!(
        entries::password(&v, &e.id).unwrap().as_str(),
        "Newer-Pass 2"
    );
    assert_eq!(
        entries::previous(&v, &e.id, 0).unwrap().as_str(),
        "My-Old-Pass 1"
    );
    assert_eq!(
        entries::get(&v, &e.id).unwrap().history[0].reason,
        "replace"
    );
    // Same password again: nothing new in history. Empty: ignored.
    for same in ["Newer-Pass 2", ""] {
        let p = EntryPatch {
            password: Some(OwnPassword(same.into())),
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
    }
    assert_eq!(entries::get(&v, &e.id).unwrap().history.len(), 1);
    // A rebuilt entry given an own password: the rebuilt one is remembered.
    let r = add(&v, "github.com");
    let rebuilt = entries::password(&v, &r.id).unwrap();
    let p = EntryPatch {
        password: Some(OwnPassword("Typed!".into())),
        ..Default::default()
    };
    apply(
        &v,
        &Actor::User,
        None,
        Change::UpdateEntry {
            id: r.id.clone(),
            patch: p,
        },
    )
    .unwrap();
    assert_eq!(entries::password(&v, &r.id).unwrap().as_str(), "Typed!");
    assert_eq!(entries::previous(&v, &r.id, 0).unwrap(), rebuilt);
    // Control characters are refused; nothing in the audit log.
    let p = EntryPatch {
        password: Some(OwnPassword("a\u{7}b".into())),
        ..Default::default()
    };
    assert!(
        apply(
            &v,
            &Actor::User,
            None,
            Change::UpdateEntry {
                id: r.id.clone(),
                patch: p
            }
        )
        .is_err()
    );
    let log = v.read(|b| serde_json::to_string(&b.audit).unwrap());
    assert!(!log.contains("Typed!") && !log.contains("Old-Pass"));
}
