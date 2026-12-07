//! Agent tokens: `tls_` + 32 base32 characters (160 bits). Only a keyed hash is stored.

use crate::crypto;
use crate::model::Token;
use crate::vault::Vault;
use crate::{Error, Result};

const PREFIX: &str = "tls_";

pub(crate) fn new_secret() -> String {
    let b: [u8; 20] = crypto::random_bytes();
    format!("{PREFIX}{}", hex::encode(b))
}

pub(crate) fn hash(v: &Vault, secret: &str) -> String {
    blake3::keyed_hash(&v.token_key().0, secret.trim().as_bytes())
        .to_hex()
        .to_string()
}

/// The token for a bearer secret, if it exists and is not revoked. Records `last_used`.
pub fn verify(v: &Vault, secret: &str) -> Result<Token> {
    let denied = || Error::Denied("missing, invalid or revoked token".into());
    if !secret.trim().starts_with(PREFIX) {
        return Err(denied());
    }
    let h = hash(v, secret);
    let found = v
        .read(|b| {
            b.tokens
                .iter()
                .find(|t| {
                    crypto::ct_eq(t.hash.as_bytes(), h.as_bytes()) && !t.revoked && !t.is_expired()
                })
                .cloned()
        })
        .ok_or_else(denied)?;
    let now = crate::now();
    let _ = v.write(|b| {
        if let Some(t) = b.tokens.iter_mut().find(|t| t.id == found.id) {
            t.last_used = Some(now);
        }
        Ok(())
    });
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::change::{Change, Outcome, apply};
    use crate::model::{Actor, Scope};

    #[test]
    fn create_verify_revoke() {
        let (_d, v, _s) = crate::vault::test_vault();
        let Outcome::Token { info, secret } = apply(
            &v,
            &Actor::User,
            None,
            Change::CreateToken {
                name: "claude".into(),
                scope: Scope {
                    copy: true,
                    ..Default::default()
                },
                expires_days: None,
            },
        )
        .unwrap() else {
            panic!()
        };
        assert!(secret.starts_with(PREFIX));
        assert_eq!(verify(&v, &secret).unwrap().id, info.id);
        assert!(verify(&v, "tls_wrong").is_err());
        assert!(verify(&v, "").is_err());
        let stored = v.read(|b| serde_json::to_string(&b.tokens).unwrap());
        assert!(!stored.contains(&secret), "the secret is not stored");
        apply(&v, &Actor::User, None, Change::RevokeToken { id: info.id }).unwrap();
        assert!(verify(&v, &secret).is_err());
    }
}
