//! The device key: the second factor. 20 random bytes per vault, kept in the OS credential store
//! (Windows Credential Manager, macOS Keychain, Secret Service on Linux). It is shown to the user once
//! as a recovery kit: 8 groups of Crockford base32 plus a check group, e.g.
//! `7K2M-…-QX4D` (36 characters with dashes, 45 with the check).

use std::collections::HashMap;
use std::sync::Mutex;

use zeroize::Zeroizing;

use crate::{Error, Result};

pub const DEVICE_KEY_LEN: usize = 20;
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const SERVICE: &str = "io.sparsecore.talus";

pub type DeviceKey = Zeroizing<[u8; DEVICE_KEY_LEN]>;

/// Where device keys live. The app uses [`KeyringStore`]; tests use [`MemoryStore`].
pub trait DeviceStore: Send + Sync {
    fn get(&self, vault_id: &str) -> Result<Option<DeviceKey>>;
    fn put(&self, vault_id: &str, key: &[u8; DEVICE_KEY_LEN]) -> Result<()>;
    fn delete(&self, vault_id: &str) -> Result<()>;
}

pub struct KeyringStore;

impl KeyringStore {
    fn entry(vault_id: &str) -> Result<keyring::Entry> {
        keyring::Entry::new(SERVICE, vault_id).map_err(|e| Error::Store(e.to_string()))
    }
}

impl DeviceStore for KeyringStore {
    fn get(&self, vault_id: &str) -> Result<Option<DeviceKey>> {
        match Self::entry(vault_id)?.get_secret() {
            Ok(bytes) => {
                let arr: [u8; DEVICE_KEY_LEN] = bytes
                    .as_slice()
                    .try_into()
                    .map_err(|_| Error::Store("stored device key has the wrong length".into()))?;
                Ok(Some(Zeroizing::new(arr)))
            }
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(Error::Store(e.to_string())),
        }
    }

    fn put(&self, vault_id: &str, key: &[u8; DEVICE_KEY_LEN]) -> Result<()> {
        Self::entry(vault_id)?
            .set_secret(key)
            .map_err(|e| Error::Store(e.to_string()))
    }

    fn delete(&self, vault_id: &str) -> Result<()> {
        match Self::entry(vault_id)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(Error::Store(e.to_string())),
        }
    }
}

/// An in-memory store for tests and for a "this session only" device key.
#[derive(Default)]
pub struct MemoryStore(Mutex<HashMap<String, [u8; DEVICE_KEY_LEN]>>);

impl DeviceStore for MemoryStore {
    fn get(&self, vault_id: &str) -> Result<Option<DeviceKey>> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .get(vault_id)
            .map(|k| Zeroizing::new(*k)))
    }
    fn put(&self, vault_id: &str, key: &[u8; DEVICE_KEY_LEN]) -> Result<()> {
        self.0
            .lock()
            .expect("lock")
            .insert(vault_id.to_string(), *key);
        Ok(())
    }
    fn delete(&self, vault_id: &str) -> Result<()> {
        self.0.lock().expect("lock").remove(vault_id);
        Ok(())
    }
}

fn base32(bytes: &[u8]) -> String {
    let mut out = String::new();
    let (mut buf, mut bits) = (0u32, 0u32);
    for &b in bytes {
        buf = (buf << 8) | u32::from(b);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(char::from(ALPHABET[((buf >> bits) & 31) as usize]));
        }
    }
    if bits > 0 {
        out.push(char::from(ALPHABET[((buf << (5 - bits)) & 31) as usize]));
    }
    out
}

fn unbase32(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let (mut buf, mut bits) = (0u32, 0u32);
    for c in s.bytes() {
        let v = u32::try_from(ALPHABET.iter().position(|&a| a == c)?).ok()?;
        buf = (buf << 5) | v;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(u8::try_from((buf >> bits) & 0xff).ok()?);
        }
    }
    Some(out)
}

fn check_group(key: &[u8]) -> String {
    base32(&blake3::hash(key).as_bytes()[..3])[..4].to_string()
}

/// The recovery kit text for a device key: 8 groups of 4, then a 4-character check group.
pub fn encode(key: &[u8; DEVICE_KEY_LEN]) -> String {
    let body = base32(key);
    let mut groups: Vec<String> = body
        .as_bytes()
        .chunks(4)
        .map(|c| String::from_utf8_lossy(c).into_owned())
        .collect();
    groups.push(check_group(key));
    groups.join("-")
}

/// Read a typed recovery kit. Case, spaces and dashes do not matter; O reads as 0 and I/L as 1.
/// A typo is caught by the check group before any slow key derivation.
pub fn decode(typed: &str) -> Result<DeviceKey> {
    let clean: String = typed
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            u => u,
        })
        .collect();
    let bad = || Error::Invalid("that device key is not valid; check each group of four".into());
    if clean.len() != 36 {
        return Err(bad());
    }
    let bytes = unbase32(&clean[..32]).ok_or_else(bad)?;
    let arr: [u8; DEVICE_KEY_LEN] = bytes.as_slice().try_into().map_err(|_| bad())?;
    if check_group(&arr) != clean[32..] {
        return Err(bad());
    }
    Ok(Zeroizing::new(arr))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kit_round_trip_and_typos() {
        let k: [u8; 20] = crate::crypto::random_bytes();
        let kit = encode(&k);
        assert_eq!(kit.len(), 9 * 4 + 8);
        assert_eq!(*decode(&kit).unwrap(), k);
        assert_eq!(*decode(&kit.to_lowercase().replace('-', " ")).unwrap(), k);
        // Change one character: the check group catches it.
        let mut chars: Vec<char> = kit.chars().collect();
        chars[0] = if chars[0] == 'A' { 'B' } else { 'A' };
        assert!(decode(&chars.into_iter().collect::<String>()).is_err());
        assert!(decode("short").is_err());
    }

    #[test]
    fn memory_store() {
        let s = MemoryStore::default();
        assert!(s.get("v").unwrap().is_none());
        s.put("v", &[1; 20]).unwrap();
        assert_eq!(*s.get("v").unwrap().unwrap(), [1; 20]);
        s.delete("v").unwrap();
        assert!(s.get("v").unwrap().is_none());
    }
}
