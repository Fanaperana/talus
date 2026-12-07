//! The data inside the encrypted body.

use serde::{Deserialize, Serialize};
use zeroize::Zeroize;

use crate::crypto::Key;
use crate::rebuild::Recipe;

/// A custom detail. `secret` fields are hidden in lists and from agents unless revealed.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub value: String,
    #[serde(default)]
    pub secret: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    pub id: String,
    pub title: String,
    /// Host or name the password is built for, e.g. "github.com".
    pub site: String,
    #[serde(default)]
    pub login: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub fields: Vec<Field>,
    pub recipe: Recipe,
    /// Bumped to change the password.
    pub counter: u32,
    pub created_at: String,
    pub updated_at: String,
    pub password_changed_at: String,
    #[serde(default)]
    pub last_used: Option<String>,
    /// A password imported from another manager, kept (encrypted, like everything in the body) until
    /// the user switches the site to the rebuilt password. Never sent to the UI or to agents as such.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legacy: Option<String>,
    /// For the UI only: true while `legacy` holds an imported password.
    #[serde(default, skip_deserializing)]
    pub imported: bool,
    /// Earlier passwords, newest first (at most 10), so a rotation or an edit can be undone.
    #[serde(default)]
    pub history: Vec<PastPassword>,
}

/// What an entry's password was before a change: the inputs that rebuild it, or the old imported one.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PastPassword {
    pub site: String,
    pub login: String,
    pub counter: u32,
    pub recipe: Recipe,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legacy: Option<String>,
    /// For the UI only: this one was an imported (or pre-recovery) password.
    #[serde(default, skip_deserializing)]
    pub was_imported: bool,
    /// When it stopped being the current password.
    pub until: String,
    /// "rotate", "edit", "restore" or "recover".
    pub reason: String,
    /// Who made the change: "you" or "agent:<name>".
    pub by: String,
}

impl PastPassword {
    pub(crate) fn wipe(&mut self) {
        if let Some(l) = self.legacy.as_mut() {
            l.zeroize();
        }
        self.legacy = None;
    }
}

impl Entry {
    /// A copy safe to hand to the UI: the imported password is replaced by the `imported` flag.
    pub fn for_display(&self) -> Entry {
        let mut e = self.clone();
        e.imported = e.legacy.is_some();
        if let Some(l) = e.legacy.as_mut() {
            l.zeroize();
        }
        e.legacy = None;
        for h in &mut e.history {
            h.was_imported = h.legacy.is_some();
            h.wipe();
        }
        e
    }

    fn wipe(&mut self) {
        if let Some(l) = self.legacy.as_mut() {
            l.zeroize();
        }
        for h in &mut self.history {
            h.wipe();
        }
        for s in [
            &mut self.title,
            &mut self.site,
            &mut self.login,
            &mut self.email,
            &mut self.url,
            &mut self.notes,
        ] {
            s.zeroize();
        }
        for f in &mut self.fields {
            f.name.zeroize();
            f.value.zeroize();
        }
    }
}

/// What an agent token may do. Reading details (not secret fields) is always allowed.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Scope {
    /// Ask the app to copy a password to the clipboard (the agent never sees it).
    #[serde(default)]
    pub copy: bool,
    /// Ask to see a password or secret field; the user approves each time in the app.
    #[serde(default)]
    pub reveal: bool,
    /// Create, edit and rotate entries.
    #[serde(default)]
    pub write: bool,
    /// Only entries with one of these tags exist for the token. Empty: all entries.
    #[serde(default)]
    pub tags_any: Vec<String>,
}

impl Scope {
    pub fn allows(&self, e: &Entry) -> bool {
        self.tags_any.is_empty()
            || e.tags
                .iter()
                .any(|t| self.tags_any.iter().any(|s| s.eq_ignore_ascii_case(t)))
    }

    pub fn describe(&self) -> String {
        let mut p = vec![if self.tags_any.is_empty() {
            "all entries".to_string()
        } else {
            format!(
                "entries tagged {}",
                self.tags_any
                    .iter()
                    .map(|t| format!("#{t}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            )
        }];
        p.push("read details".into());
        if self.copy {
            p.push("copy passwords".into());
        }
        if self.reveal {
            p.push("reveal with approval".into());
        }
        if self.write {
            p.push("edit".into());
        }
        p.join(", ")
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Token {
    pub id: String,
    pub name: String,
    /// Keyed BLAKE3 hash of the secret (hex). The secret is shown once and never stored.
    pub hash: String,
    pub scope: Scope,
    pub created_at: String,
    #[serde(default)]
    pub last_used: Option<String>,
    #[serde(default)]
    pub revoked: bool,
    /// RFC 3339 UTC; after this the token stops working. `None`: never expires.
    #[serde(default)]
    pub expires_at: Option<String>,
}

/// A token as the UI sees it (no hash).
#[derive(Clone, Debug, Serialize)]
pub struct TokenInfo {
    pub id: String,
    pub name: String,
    pub scope: Scope,
    pub scope_text: String,
    pub created_at: String,
    pub last_used: Option<String>,
    pub revoked: bool,
    pub expires_at: Option<String>,
    /// Past its expiry date.
    pub expired: bool,
}

impl From<&Token> for TokenInfo {
    fn from(t: &Token) -> Self {
        TokenInfo {
            id: t.id.clone(),
            name: t.name.clone(),
            scope_text: t.scope.describe(),
            scope: t.scope.clone(),
            created_at: t.created_at.clone(),
            last_used: t.last_used.clone(),
            revoked: t.revoked,
            expires_at: t.expires_at.clone(),
            expired: t.is_expired(),
        }
    }
}

impl Token {
    /// RFC 3339 UTC strings of the same shape compare in time order.
    pub fn is_expired(&self) -> bool {
        self.expires_at
            .as_deref()
            .is_some_and(|e| e <= crate::now().as_str())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Actor {
    User,
    Agent { token_id: String, name: String },
}

impl Actor {
    pub fn label(&self) -> String {
        match self {
            Actor::User => "you".into(),
            Actor::Agent { name, .. } => format!("agent:{name}"),
        }
    }
}

/// One line of the audit log. Never holds a password, a secret value or a phrase.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct AuditEvent {
    pub at: String,
    pub actor: String,
    pub action: String,
    #[serde(default)]
    pub target: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Settings {
    pub auto_lock_min: u32,
    pub clipboard_clear_s: u32,
    pub default_recipe: Recipe,
    pub mcp_enabled: bool,
    pub mcp_port: u16,
    /// Where automatic backups go. `None`: a `backups` folder next to the vault.
    #[serde(default)]
    pub backup_dir: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            auto_lock_min: 5,
            clipboard_clear_s: 20,
            default_recipe: Recipe::default(),
            mcp_enabled: false,
            mcp_port: 47851,
            backup_dir: None,
        }
    }
}

impl Settings {
    pub fn check(&self) -> crate::Result<()> {
        if !(1..=240).contains(&self.auto_lock_min) {
            return Err(crate::Error::Invalid(
                "auto-lock is 1 to 240 minutes".into(),
            ));
        }
        if !(5..=300).contains(&self.clipboard_clear_s) {
            return Err(crate::Error::Invalid(
                "clipboard clearing is 5 to 300 seconds".into(),
            ));
        }
        if self.mcp_port < 1024 {
            return Err(crate::Error::Invalid(
                "the MCP port must be 1024 or higher".into(),
            ));
        }
        self.default_recipe.check()
    }
}

/// The decrypted body of a vault.
#[derive(Serialize, Deserialize)]
pub struct Body {
    #[serde(with = "key_hex")]
    pub seed: Key,
    #[serde(default)]
    pub entries: Vec<Entry>,
    #[serde(default)]
    pub tokens: Vec<Token>,
    #[serde(default)]
    pub audit: Vec<AuditEvent>,
    #[serde(default)]
    pub settings: Settings,
    /// When the last backup was written.
    #[serde(default)]
    pub last_backup: Option<String>,
}

impl Drop for Body {
    fn drop(&mut self) {
        for e in &mut self.entries {
            e.wipe();
        }
    }
}

mod key_hex {
    use super::Key;
    use serde::{Deserialize, Deserializer, Serializer};
    use zeroize::Zeroizing;

    pub fn serialize<S: Serializer>(k: &Key, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&Zeroizing::new(hex::encode(k.0)))
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Key, D::Error> {
        let s = Zeroizing::new(String::deserialize(d)?);
        let v = Zeroizing::new(hex::decode(s.as_str()).map_err(serde::de::Error::custom)?);
        let arr: [u8; 32] = v
            .as_slice()
            .try_into()
            .map_err(|_| serde::de::Error::custom("seed length"))?;
        Ok(Key(arr))
    }
}
