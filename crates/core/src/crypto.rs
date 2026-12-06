//! Key derivation and authenticated encryption (Argon2id, BLAKE3, XChaCha20-Poly1305).
//! See `docs/decisions/key-design.md` for the whole key tree.

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, Zeroizing};

use crate::error::{Error, Result};

pub const KEY_LEN: usize = 32;
const NONCE_LEN: usize = 24;

/// A 32-byte secret that is wiped from memory when dropped.
#[derive(Clone, Zeroize)]
#[zeroize(drop)]
pub struct Key(pub [u8; KEY_LEN]);

impl Key {
    pub fn random() -> Self {
        Key(random_bytes())
    }

    /// A purpose-bound sub-key. Different contexts give unrelated keys.
    pub fn derive(&self, context: &str) -> Key {
        Key(blake3::derive_key(context, &self.0))
    }
}

impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Key(..)")
    }
}

pub fn random_bytes<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).expect("the OS random source failed");
    b
}

/// Argon2id parameters, stored with the vault so they can be raised later.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct KdfParams {
    pub m_kib: u32,
    pub t: u32,
    pub p: u32,
    #[serde(with = "hex_bytes")]
    pub salt: Vec<u8>,
}

impl KdfParams {
    /// 64 MiB, 3 passes: about 0.3-0.6 s on a desktop CPU.
    pub fn new_default() -> Self {
        KdfParams {
            m_kib: 64 * 1024,
            t: 3,
            p: 1,
            salt: random_bytes::<16>().to_vec(),
        }
    }

    /// Cheap parameters for tests only.
    pub fn new_fast_for_tests() -> Self {
        KdfParams {
            m_kib: 64,
            t: 1,
            p: 1,
            salt: random_bytes::<16>().to_vec(),
        }
    }

    /// The vault file is not trusted: refuse parameters that would exhaust memory or time (or are too
    /// weak) before Argon2 allocates anything. Tests may use 8 KiB; real vaults are created at 64 MiB.
    pub fn check(&self) -> Result<()> {
        const MAX_M_KIB: u32 = 2 * 1024 * 1024;
        let ok = (8..=MAX_M_KIB).contains(&self.m_kib)
            && (1..=10).contains(&self.t)
            && (1..=8).contains(&self.p)
            && (16..=64).contains(&self.salt.len());
        if ok {
            Ok(())
        } else {
            Err(Error::Corrupt(
                "key derivation settings out of the safe range".into(),
            ))
        }
    }

    pub fn derive(&self, secret: &[u8]) -> Result<Key> {
        self.check()?;
        let params = Params::new(self.m_kib, self.t, self.p, Some(KEY_LEN))
            .map_err(|e| Error::Corrupt(format!("kdf params: {e}")))?;
        let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
        let mut out = Zeroizing::new([0u8; KEY_LEN]);
        argon
            .hash_password_into(secret, &self.salt, out.as_mut())
            .map_err(|e| Error::Corrupt(format!("kdf: {e}")))?;
        Ok(Key(*out))
    }
}

/// A sealed value: nonce and ciphertext with its tag.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Sealed {
    #[serde(with = "hex_bytes")]
    pub nonce: Vec<u8>,
    #[serde(with = "hex_bytes")]
    pub ct: Vec<u8>,
}

pub fn seal(key: &Key, plaintext: &[u8], aad: &[u8]) -> Sealed {
    let cipher = XChaCha20Poly1305::new((&key.0).into());
    let nonce = random_bytes::<NONCE_LEN>();
    let ct = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .expect("encryption cannot fail for in-memory buffers");
    Sealed {
        nonce: nonce.to_vec(),
        ct,
    }
}

pub fn open(key: &Key, sealed: &Sealed, aad: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    if sealed.nonce.len() != NONCE_LEN {
        return Err(Error::Corrupt("bad nonce length".into()));
    }
    let cipher = XChaCha20Poly1305::new((&key.0).into());
    cipher
        .decrypt(
            XNonce::from_slice(&sealed.nonce),
            Payload {
                msg: &sealed.ct,
                aad,
            },
        )
        .map(Zeroizing::new)
        .map_err(|_| Error::BadKey)
}

/// Constant-time equality for secrets and hashes.
pub fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

pub(crate) mod hex_bytes {
    use serde::{Deserialize, Deserializer, Serializer};
    pub fn serialize<S: Serializer>(v: &[u8], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&hex::encode(v))
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        let s = String::deserialize(d)?;
        hex::decode(s).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crafted_kdf_params_are_refused_not_run() {
        let ok = KdfParams {
            m_kib: 64 * 1024,
            t: 3,
            p: 1,
            salt: vec![7; 16],
        };
        assert!(ok.check().is_ok());
        for bad in [
            KdfParams {
                m_kib: u32::MAX,
                ..ok.clone()
            },
            KdfParams {
                m_kib: 4,
                ..ok.clone()
            },
            KdfParams { t: 0, ..ok.clone() },
            KdfParams {
                t: 1000,
                ..ok.clone()
            },
            KdfParams {
                p: 64,
                ..ok.clone()
            },
            KdfParams {
                salt: vec![],
                ..ok.clone()
            },
        ] {
            assert!(
                matches!(bad.derive(b"x"), Err(Error::Corrupt(_))),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn seal_round_trip_and_tamper() {
        let k = Key::random();
        let s = seal(&k, b"secret", b"aad");
        assert_eq!(&open(&k, &s, b"aad").unwrap()[..], b"secret");
        assert!(open(&k, &s, b"other").is_err());
        assert!(open(&Key::random(), &s, b"aad").is_err());
        let mut flipped = s.clone();
        flipped.ct[0] ^= 1;
        assert!(open(&k, &flipped, b"aad").is_err());
    }

    #[test]
    fn kdf_is_deterministic_per_salt() {
        let p = KdfParams::new_fast_for_tests();
        assert_eq!(p.derive(b"pw").unwrap().0, p.derive(b"pw").unwrap().0);
        assert_ne!(p.derive(b"pw").unwrap().0, p.derive(b"pw2").unwrap().0);
    }

    #[test]
    fn ct_eq_works() {
        assert!(ct_eq(b"abc", b"abc"));
        assert!(!ct_eq(b"abc", b"abd"));
        assert!(!ct_eq(b"abc", b"ab"));
    }
}
