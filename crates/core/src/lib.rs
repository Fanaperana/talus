//! Talus core: diceware, rebuilt passwords, the two-factor vault, the change entry point and tokens.
//! No UI and no Tauri here.

pub mod backup;
pub mod change;
pub mod crypto;
pub mod device;
pub mod diceware;
pub mod entries;
mod error;
pub mod import;
pub mod model;
pub mod rebuild;
#[cfg(test)]
mod safety_tests;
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

/// RFC 3339 UTC time `days` from now, in the same shape as [`now`].
pub fn days_from_now(days: u32) -> String {
    (time::OffsetDateTime::now_utc() + time::Duration::days(i64::from(days)))
        .replace_nanosecond(0)
        .expect("0 is valid")
        .format(&time::format_description::well_known::Rfc3339)
        .expect("formats")
}

/// RFC 3339 UTC time `days` ago, in the same shape as [`now`].
pub fn days_ago(days: u32) -> String {
    (time::OffsetDateTime::now_utc() - time::Duration::days(i64::from(days)))
        .replace_nanosecond(0)
        .expect("0 is valid")
        .format(&time::format_description::well_known::Rfc3339)
        .expect("formats")
}
