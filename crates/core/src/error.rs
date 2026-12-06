use thiserror::Error;

/// Every failure the core can report. Messages are safe to show: they never hold a phrase, a key,
/// a password or the value of a secret field.
#[derive(Debug, Error)]
pub enum Error {
    #[error("wrong phrase or device key")]
    BadKey,
    /// The phrase may be right, but this device has no key for the vault. The UI asks for the recovery kit.
    #[error("this device has no key for the vault; type the device key from your recovery kit")]
    NoDeviceKey,
    #[error("the vault is locked")]
    Locked,
    #[error("not found: {0}")]
    NotFound(String),
    #[error("invalid input: {0}")]
    Invalid(String),
    #[error("access denied: {0}")]
    Denied(String),
    #[error("the vault file is damaged: {0}")]
    Corrupt(String),
    #[error("the device key store failed: {0}")]
    Store(String),
    #[error("file error: {0}")]
    Io(#[from] std::io::Error),
    #[error("data error: {0}")]
    Json(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, Error>;
