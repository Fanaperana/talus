//! Talus core: diceware, rebuilt passwords, the two-factor vault, the change entry point and tokens.
//! No UI and no Tauri here.

pub mod change;
pub mod crypto;
pub mod device;
pub mod diceware;
pub mod entries;
mod error;
pub mod import;
pub mod model;
pub mod rebuild;
pub mod tokens;
pub mod vault;

pub use error::{Error, Result};
pub use vault::Vault;

/// The current time as RFC 3339 UTC, e.g. `2026-12-06T10:15:00Z`.
pub fn now() -> String {
    time::OffsetDateTime::now_utc()
        .replace_nanosecond(0)
        .expect("0 is valid")
        .format(&time::format_description::well_known::Rfc3339)
        .expect("formats")
}
