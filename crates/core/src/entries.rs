//! Reads: plain functions over an unlocked vault.

use serde::Serialize;
use zeroize::Zeroizing;

use crate::model::{Entry, Scope};
use crate::rebuild::{self, Inputs, Recipe};
use crate::vault::Vault;
use crate::{Error, Result};

#[derive(Clone, Debug, Serialize)]
pub struct EntrySummary {
    pub id: String,
    pub title: String,
    pub site: String,
    pub login: String,
    pub email: String,
    pub url: String,
    pub tags: Vec<String>,
    pub recipe_kind: &'static str,
    pub bits: f64,
    pub counter: u32,
    pub field_count: usize,
    pub updated_at: String,
    pub password_changed_at: String,
    pub last_used: Option<String>,
    /// Still using a password imported from another manager.
    pub imported: bool,
}

impl From<&Entry> for EntrySummary {
    fn from(e: &Entry) -> Self {
        EntrySummary {
            id: e.id.clone(),
            title: e.title.clone(),
            site: e.site.clone(),
            login: e.login.clone(),
            email: e.email.clone(),
            url: e.url.clone(),
            tags: e.tags.clone(),
            recipe_kind: match e.recipe {
                Recipe::Words { .. } => "words",
                Recipe::Chars { .. } => "chars",
            },
            bits: e.recipe.bits(),
            counter: e.counter,
            field_count: e.fields.len(),
            updated_at: e.updated_at.clone(),
            password_changed_at: e.password_changed_at.clone(),
            last_used: e.last_used.clone(),
            imported: e.legacy.is_some(),
        }
    }
}

/// Lower-case words of a text, for prefix search.
/// Split on spaces and ASCII punctuation only, so emoji and combining marks (Thai tone marks) stay inside words.
pub fn words(s: &str) -> Vec<String> {
    s.split(|c: char| c.is_whitespace() || c.is_ascii_punctuation())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

fn matches(e: &Entry, want: &[String]) -> bool {
    let have: Vec<String> = [&e.title, &e.site, &e.login, &e.email, &e.url]
        .into_iter()
        .flat_map(|s| words(s))
        .chain(e.tags.iter().flat_map(|t| words(t)))
        .collect();
    want.iter()
        .all(|w| have.iter().any(|h| h.contains(w.as_str())))
}

/// Entries where every query word appears inside a word of the entry and the tag, newest first. `scope` limits an agent.
pub fn list(v: &Vault, query: &str, tag: Option<&str>, scope: Option<&Scope>) -> Vec<EntrySummary> {
    let want = words(query);
    v.read(|b| {
        let mut out: Vec<EntrySummary> = b
            .entries
            .iter()
            .filter(|e| scope.is_none_or(|s| s.allows(e)))
            .filter(|e| tag.is_none_or(|t| e.tags.iter().any(|x| x.eq_ignore_ascii_case(t))))
            .filter(|e| matches(e, &want))
            .map(EntrySummary::from)
            .collect();
        out.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        out
    })
}

pub fn get(v: &Vault, id: &str) -> Result<Entry> {
    v.read(|b| b.entries.iter().find(|e| e.id == id).cloned())
        .ok_or_else(|| Error::NotFound(format!("no entry with id {id}")))
}

/// Tags in use, with counts, by name.
pub fn tags(v: &Vault) -> Vec<(String, usize)> {
    v.read(|b| {
        let mut m = std::collections::BTreeMap::<String, usize>::new();
        for t in b.entries.iter().flat_map(|e| e.tags.iter()) {
            *m.entry(t.clone()).or_default() += 1;
        }
        m.into_iter().collect()
    })
}

/// The password to use for an entry today: the imported one while the entry has one, else the rebuilt one.
pub fn password(v: &Vault, id: &str) -> Result<Zeroizing<String>> {
    let e = get(v, id)?;
    if let Some(l) = &e.legacy {
        return Ok(Zeroizing::new(l.clone()));
    }
    rebuilt(v, id)
}

/// An earlier password of an entry (index 0 = the most recent), to sign in before changing it back.
pub fn previous(v: &Vault, id: &str, index: usize) -> Result<Zeroizing<String>> {
    let e = get(v, id)?;
    let h = e
        .history
        .get(index)
        .ok_or_else(|| Error::NotFound("no such earlier password".into()))?;
    if let Some(l) = &h.legacy {
        return Ok(Zeroizing::new(l.clone()));
    }
    v.read(|b| {
        rebuild::password(
            &b.seed,
            &Inputs {
                site: &h.site,
                login: &h.login,
                counter: h.counter,
                recipe: &h.recipe,
            },
        )
    })
}

/// The rebuilt password of an entry, even while it still uses an imported one (the switch dialog shows it).
pub fn rebuilt(v: &Vault, id: &str) -> Result<Zeroizing<String>> {
    let e = get(v, id)?;
    v.read(|b| {
        rebuild::password(
            &b.seed,
            &Inputs {
                site: &e.site,
                login: &e.login,
                counter: e.counter,
                recipe: &e.recipe,
            },
        )
    })
}

/// The password an entry would get with these inputs (the edit form shows it live).
pub fn preview(
    v: &Vault,
    site: &str,
    login: &str,
    counter: u32,
    recipe: &Recipe,
) -> Result<Zeroizing<String>> {
    v.read(|b| {
        rebuild::password(
            &b.seed,
            &Inputs {
                site,
                login,
                counter,
                recipe,
            },
        )
    })
}
