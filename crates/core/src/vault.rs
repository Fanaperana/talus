//! The vault file (`vault.talus`, JSON) and the unlocked vault in memory.
//!
//! The file holds a plaintext header (format, id, date, Argon2 settings, the wrapped data key) and the
//! sealed body. Opening it needs the phrase AND the device key; see `docs/decisions/key-design.md`.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::crypto::{self, KdfParams, Key, Sealed};
use crate::device::{self, DEVICE_KEY_LEN, DeviceStore};
use crate::diceware::normalize_phrase;
use crate::model::{Actor, AuditEvent, Body, Settings};
use crate::{Error, Result};

pub const FILE_NAME: &str = "vault.talus";
const FORMAT: u32 = 1;
const AUDIT_MAX: usize = 2000;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct VaultFile {
    format: u32,
    id: String,
    created_at: String,
    kdf: KdfParams,
    wrapped: Sealed,
    body: Sealed,
}

pub struct Vault {
    path: PathBuf,
    file: Mutex<VaultFile>,
    /// Behind a lock because recovering from a compromise replaces it.
    dek: Mutex<Key>,
    body: Mutex<Body>,
}

impl std::fmt::Debug for Vault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Vault")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

/// A phrase must be at least 4 words or 16 characters. Generated phrases have 6 or more words.
pub fn check_phrase(phrase: &str) -> Result<()> {
    let n = normalize_phrase(phrase);
    if n.split(' ').count() < 4 && n.chars().count() < 16 {
        return Err(Error::Invalid(
            "the phrase needs at least 4 words (6 recommended)".into(),
        ));
    }
    Ok(())
}

fn kek(kdf: &KdfParams, phrase: &str, device: &[u8; DEVICE_KEY_LEN]) -> Result<Key> {
    let p = Zeroizing::new(normalize_phrase(phrase));
    let stretched = kdf.derive(p.as_bytes())?;
    let mut ikm = Zeroizing::new([0u8; 32 + DEVICE_KEY_LEN]);
    ikm[..32].copy_from_slice(&stretched.0);
    ikm[32..].copy_from_slice(device);
    Ok(Key(blake3::derive_key("talus/kek/v1", ikm.as_ref())))
}

fn dek_aad(id: &str) -> Vec<u8> {
    format!("talus/dek/v1|{id}").into_bytes()
}

fn body_aad(id: &str) -> Vec<u8> {
    format!("talus/body/v1|{id}").into_bytes()
}

fn read_file(path: &Path) -> Result<VaultFile> {
    let text =
        std::fs::read_to_string(path).map_err(|_| Error::NotFound("no vault here".into()))?;
    let f: VaultFile = serde_json::from_str(&text)
        .map_err(|e| Error::Corrupt(format!("cannot read the vault file: {e}")))?;
    if f.format != FORMAT {
        return Err(Error::Corrupt(format!(
            "vault format {} is not supported by this version",
            f.format
        )));
    }
    Ok(f)
}

/// Write atomically: a temp file next to it, then rename, so a crash never leaves half a vault.
fn write_file(path: &Path, f: &VaultFile) -> Result<()> {
    let tmp = path.with_extension("talus.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(f)?)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// Id and creation date of a vault file, without opening it (to check a backup before restoring).
pub fn inspect(path: &Path) -> Result<(String, String)> {
    let f = read_file(path)?;
    Ok((f.id, f.created_at))
}

pub fn exists(dir: &Path) -> bool {
    dir.join(FILE_NAME).is_file()
}

impl Vault {
    /// A new vault in `dir`. Returns the vault and the recovery kit to show once.
    pub fn create(
        dir: &Path,
        phrase: &str,
        store: &dyn DeviceStore,
        kdf: KdfParams,
    ) -> Result<(Vault, String)> {
        check_phrase(phrase)?;
        let path = dir.join(FILE_NAME);
        if path.exists() {
            return Err(Error::Invalid("a vault already exists here".into()));
        }
        std::fs::create_dir_all(dir)?;
        let id = uuid::Uuid::new_v4().to_string();
        let device: Zeroizing<[u8; DEVICE_KEY_LEN]> = Zeroizing::new(crypto::random_bytes());
        let dek = Key::random();
        let wrapped = crypto::seal(&kek(&kdf, phrase, &device)?, &dek.0, &dek_aad(&id));
        let body = Body {
            seed: Key::random(),
            entries: Vec::new(),
            tokens: Vec::new(),
            audit: Vec::new(),
            settings: Settings::default(),
            last_backup: None,
        };
        let file = VaultFile {
            format: FORMAT,
            id: id.clone(),
            created_at: crate::now(),
            kdf,
            wrapped,
            body: Sealed {
                nonce: vec![],
                ct: vec![],
            },
        };
        // The device key goes to the store first: a vault on disk without its key would be lost.
        store.put(&id, &device)?;
        let v = Vault {
            path,
            file: Mutex::new(file),
            dek: Mutex::new(dek),
            body: Mutex::new(body),
        };
        if let Err(e) = v.save() {
            let _ = store.delete(&id);
            return Err(e);
        }
        v.audit(&Actor::User, "vault.create", None, None);
        Ok((v, device::encode(&device)))
    }

    /// Open with the phrase and the device key from the store, or from a typed recovery kit (which is
    /// then saved to the store for next time).
    pub fn unlock(
        dir: &Path,
        phrase: &str,
        store: &dyn DeviceStore,
        kit: Option<&str>,
    ) -> Result<Vault> {
        let path = dir.join(FILE_NAME);
        let file = read_file(&path)?;
        let typed = kit
            .filter(|k| !k.trim().is_empty())
            .map(device::decode)
            .transpose()?;
        let device = match &typed {
            Some(k) => k.clone(),
            None => store.get(&file.id)?.ok_or(Error::NoDeviceKey)?,
        };
        let raw = crypto::open(
            &kek(&file.kdf, phrase, &device)?,
            &file.wrapped,
            &dek_aad(&file.id),
        )?;
        let dek = Key(raw
            .as_slice()
            .try_into()
            .map_err(|_| Error::Corrupt("data key length".into()))?);
        let plain = crypto::open(&dek, &file.body, &body_aad(&file.id))
            .map_err(|_| Error::Corrupt("the vault body failed its integrity check".into()))?;
        let body: Body = serde_json::from_slice(&plain)
            .map_err(|e| Error::Corrupt(format!("vault body: {e}")))?;
        if typed.is_some() {
            store.put(&file.id, &device)?;
        }
        let v = Vault {
            path,
            file: Mutex::new(file),
            dek: Mutex::new(dek),
            body: Mutex::new(body),
        };
        v.audit(
            &Actor::User,
            if typed.is_some() {
                "vault.unlock_with_kit"
            } else {
                "vault.unlock"
            },
            None,
            None,
        );
        Ok(v)
    }

    pub fn id(&self) -> String {
        self.file.lock().expect("lock").id.clone()
    }

    pub fn created_at(&self) -> String {
        self.file.lock().expect("lock").created_at.clone()
    }

    /// Seal the body and write the file.
    fn save(&self) -> Result<()> {
        let body = self.body.lock().expect("lock");
        self.save_locked(&body)
    }

    fn save_locked(&self, body: &Body) -> Result<()> {
        let mut file = self.file.lock().expect("lock");
        let plain = Zeroizing::new(serde_json::to_vec(body)?);
        let mut next = file.clone();
        next.body = crypto::seal(&self.dek.lock().expect("lock"), &plain, &body_aad(&next.id));
        write_file(&self.path, &next)?;
        *file = next;
        Ok(())
    }

    pub fn read<R>(&self, f: impl FnOnce(&Body) -> R) -> R {
        f(&self.body.lock().expect("lock"))
    }

    /// Change the body and save. If the save fails, the change is undone in memory too.
    pub(crate) fn write<R>(&self, f: impl FnOnce(&mut Body) -> Result<R>) -> Result<R> {
        let mut body = self.body.lock().expect("lock");
        let before = Zeroizing::new(serde_json::to_vec(&*body)?);
        let out = f(&mut body);
        let out = out.and_then(|v| self.save_locked(&body).map(|()| v));
        if out.is_err() {
            *body = serde_json::from_slice(&before)
                .map_err(|e| Error::Corrupt(format!("rollback: {e}")))?;
        }
        out
    }

    /// Append to the audit log and save. Best effort: a failed audit write never hides the result.
    pub fn audit(&self, actor: &Actor, action: &str, target: Option<&str>, error: Option<&str>) {
        let mut body = self.body.lock().expect("lock");
        body.audit.push(AuditEvent {
            at: crate::now(),
            actor: actor.label(),
            action: action.into(),
            target: target.map(Into::into),
            error: error.map(Into::into),
        });
        let over = body.audit.len().saturating_sub(AUDIT_MAX);
        body.audit.drain(..over);
        let _ = self.save_locked(&body);
    }

    /// Check a typed phrase against this vault (with this device's key).
    pub fn verify_phrase(&self, phrase: &str, store: &dyn DeviceStore) -> Result<()> {
        let file = self.file.lock().expect("lock").clone();
        let device = store.get(&file.id)?.ok_or(Error::NoDeviceKey)?;
        crypto::open(
            &kek(&file.kdf, phrase, &device)?,
            &file.wrapped,
            &dek_aad(&file.id),
        )
        .map(|_| ())
    }

    /// New phrase, same data key, same device key, same passwords.
    pub fn change_phrase(&self, current: &str, new: &str, store: &dyn DeviceStore) -> Result<()> {
        check_phrase(new)?;
        self.verify_phrase(current, store)?;
        let id = self.id();
        let device = store.get(&id)?.ok_or(Error::NoDeviceKey)?;
        let kdf = KdfParams::new_default_or_test(&self.file.lock().expect("lock").kdf);
        let wrapped = crypto::seal(
            &kek(&kdf, new, &device)?,
            &self.dek.lock().expect("lock").0,
            &dek_aad(&id),
        );
        {
            let mut file = self.file.lock().expect("lock");
            file.kdf = kdf;
            file.wrapped = wrapped;
        }
        self.save()?;
        self.audit(&Actor::User, "vault.change_phrase", None, None);
        Ok(())
    }

    /// The recovery kit again, after the phrase is typed.
    pub fn recovery_kit(&self, phrase: &str, store: &dyn DeviceStore) -> Result<String> {
        self.verify_phrase(phrase, store)?;
        let device = store.get(&self.id())?.ok_or(Error::NoDeviceKey)?;
        self.audit(&Actor::User, "vault.show_kit", None, None);
        Ok(device::encode(&device))
    }

    pub(crate) fn token_key(&self) -> Key {
        self.dek.lock().expect("lock").derive("talus/token/v1")
    }

    /// The vault file on disk (already encrypted; backups copy it as it is).
    pub fn file_path(&self) -> &Path {
        &self.path
    }

    /// Recover from a suspected compromise: a new phrase, a new device key, a new data key and a new
    /// seed. Every entry keeps working through its current password (kept as an old password until
    /// the user switches each site), and every agent token is revoked. Returns the new recovery kit.
    ///
    /// The vault gets a new id, so the new device key is stored under a new name and the old key is
    /// removed only after the new file is written: a crash at any point leaves a file whose key exists.
    pub fn rekey(&self, current: &str, new: &str, store: &dyn DeviceStore) -> Result<String> {
        check_phrase(new)?;
        if normalize_phrase(current) == normalize_phrase(new) {
            return Err(Error::Invalid(
                "choose a new phrase: the old one may be known".into(),
            ));
        }
        self.verify_phrase(current, store)?;
        let old_id = self.id();
        let new_id = uuid::Uuid::new_v4().to_string();
        let device: Zeroizing<[u8; DEVICE_KEY_LEN]> = Zeroizing::new(crypto::random_bytes());
        let dek = Key::random();
        let kdf = KdfParams::new_default_or_test(&self.file.lock().expect("lock").kdf);
        let wrapped = crypto::seal(&kek(&kdf, new, &device)?, &dek.0, &dek_aad(&new_id));

        let mut body = self.body.lock().expect("lock");
        let before = Zeroizing::new(serde_json::to_vec(&*body)?);
        let restore = |body: &mut Body| -> Result<()> {
            *body = serde_json::from_slice(&before)
                .map_err(|e| Error::Corrupt(format!("rollback: {e}")))?;
            Ok(())
        };
        crate::change::reseed(&mut body)?;
        let plain = Zeroizing::new(serde_json::to_vec(&*body)?);
        let mut file = self.file.lock().expect("lock");
        let mut next = file.clone();
        next.id.clone_from(&new_id);
        next.kdf = kdf;
        next.wrapped = wrapped;
        next.body = crypto::seal(&dek, &plain, &body_aad(&new_id));
        if let Err(e) = store.put(&new_id, &device) {
            restore(&mut body)?;
            return Err(e);
        }
        if let Err(e) = write_file(&self.path, &next) {
            let _ = store.delete(&new_id);
            restore(&mut body)?;
            return Err(e);
        }
        *file = next;
        *self.dek.lock().expect("lock") = dek;
        drop(file);
        drop(body);
        let _ = store.delete(&old_id);
        self.audit(&Actor::User, "vault.rekey", None, None);
        Ok(device::encode(&device))
    }
}

impl KdfParams {
    /// Fresh salt with the same cost as `like` when it is a test-sized setting, else the default.
    fn new_default_or_test(like: &KdfParams) -> KdfParams {
        if like.m_kib < 8 * 1024 {
            KdfParams::new_fast_for_tests()
        } else {
            KdfParams::new_default()
        }
    }
}

#[cfg(test)]
pub(crate) fn test_vault() -> (tempfile::TempDir, Vault, crate::device::MemoryStore) {
    let d = tempfile::tempdir().unwrap();
    let store = crate::device::MemoryStore::default();
    let (v, _) = Vault::create(
        d.path(),
        "abacus zoom ladder pillow",
        &store,
        KdfParams::new_fast_for_tests(),
    )
    .unwrap();
    (d, v, store)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::MemoryStore;

    const PHRASE: &str = "abacus zoom ladder pillow";

    #[test]
    fn create_unlock_and_both_factors_needed() {
        let (d, v, store) = test_vault();
        let id = v.id();
        drop(v);
        // Right phrase, typed differently.
        assert!(Vault::unlock(d.path(), "  ABACUS zoom  ladder pillow ", &store, None).is_ok());
        // Wrong phrase.
        assert!(matches!(
            Vault::unlock(d.path(), "abacus zoom ladder pillows", &store, None),
            Err(Error::BadKey)
        ));
        // Right phrase, but this device has no key.
        let empty = MemoryStore::default();
        assert!(matches!(
            Vault::unlock(d.path(), PHRASE, &empty, None),
            Err(Error::NoDeviceKey)
        ));
        // Right phrase, a different device key.
        empty.put(&id, &[7; 20]).unwrap();
        assert!(matches!(
            Vault::unlock(d.path(), PHRASE, &empty, None),
            Err(Error::BadKey)
        ));
    }

    #[test]
    fn recovery_kit_moves_the_vault_to_a_new_device() {
        let d = tempfile::tempdir().unwrap();
        let store = MemoryStore::default();
        let (v, kit) =
            Vault::create(d.path(), PHRASE, &store, KdfParams::new_fast_for_tests()).unwrap();
        let id = v.id();
        drop(v);
        let fresh = MemoryStore::default();
        let v = Vault::unlock(d.path(), PHRASE, &fresh, Some(&kit.to_lowercase())).unwrap();
        drop(v);
        assert!(
            fresh.get(&id).unwrap().is_some(),
            "the typed kit is remembered"
        );
        assert!(Vault::unlock(d.path(), PHRASE, &fresh, None).is_ok());
        // A typo in the kit is caught before key derivation.
        let mut bad = kit.clone();
        bad.replace_range(0..1, if kit.starts_with('A') { "B" } else { "A" });
        assert!(matches!(
            Vault::unlock(d.path(), PHRASE, &MemoryStore::default(), Some(&bad)),
            Err(Error::Invalid(_))
        ));
    }

    #[test]
    fn tampered_files_are_refused() {
        let (d, v, store) = test_vault();
        drop(v);
        let path = d.path().join(FILE_NAME);
        let original = std::fs::read_to_string(&path).unwrap();
        let mut f: serde_json::Value = serde_json::from_str(&original).unwrap();
        // Flip one byte of the body.
        let ct = f["body"]["ct"].as_str().unwrap().to_string();
        let flipped = format!(
            "{}{}",
            if ct.starts_with('0') { "1" } else { "0" },
            &ct[1..]
        );
        f["body"]["ct"] = serde_json::json!(flipped);
        std::fs::write(&path, serde_json::to_vec(&f).unwrap()).unwrap();
        assert!(matches!(
            Vault::unlock(d.path(), PHRASE, &store, None),
            Err(Error::Corrupt(_))
        ));
        // Swap the id (the AAD): the data key no longer opens.
        let mut f: serde_json::Value = serde_json::from_str(&original).unwrap();
        let id = f["id"].as_str().unwrap().to_string();
        store
            .put("other-id", &store.get(&id).unwrap().unwrap())
            .unwrap();
        f["id"] = serde_json::json!("other-id");
        std::fs::write(&path, serde_json::to_vec(&f).unwrap()).unwrap();
        assert!(Vault::unlock(d.path(), PHRASE, &store, None).is_err());
        // Garbage and a future format.
        std::fs::write(&path, b"not json").unwrap();
        assert!(matches!(
            Vault::unlock(d.path(), PHRASE, &store, None),
            Err(Error::Corrupt(_))
        ));
        let mut f: serde_json::Value = serde_json::from_str(&original).unwrap();
        f["format"] = serde_json::json!(99);
        std::fs::write(&path, serde_json::to_vec(&f).unwrap()).unwrap();
        assert!(matches!(
            Vault::unlock(d.path(), PHRASE, &store, None),
            Err(Error::Corrupt(_))
        ));
    }

    #[test]
    fn nothing_secret_in_the_file() {
        let (d, v, _store) = test_vault();
        let seed_hex = v.read(|b| hex::encode(b.seed.0));
        drop(v);
        let text = std::fs::read_to_string(d.path().join(FILE_NAME)).unwrap();
        assert!(!text.contains(&seed_hex));
        assert!(!text.contains("abacus"));
    }

    #[test]
    fn change_phrase_keeps_everything() {
        let (d, v, store) = test_vault();
        let seed = v.read(|b| b.seed.0);
        assert!(
            v.change_phrase(
                "wrong phrase here now",
                "new phrase with five words",
                &store
            )
            .is_err()
        );
        assert!(v.change_phrase(PHRASE, "two", &store).is_err());
        v.change_phrase(PHRASE, "new phrase with five words", &store)
            .unwrap();
        drop(v);
        assert!(Vault::unlock(d.path(), PHRASE, &store, None).is_err());
        let v = Vault::unlock(d.path(), "new phrase with five words", &store, None).unwrap();
        assert_eq!(
            v.read(|b| b.seed.0),
            seed,
            "passwords do not change with the phrase"
        );
    }

    #[test]
    fn create_refuses_weak_phrase_and_existing_vault() {
        let d = tempfile::tempdir().unwrap();
        let store = MemoryStore::default();
        assert!(
            Vault::create(
                d.path(),
                "too short",
                &store,
                KdfParams::new_fast_for_tests()
            )
            .is_err()
        );
        Vault::create(d.path(), PHRASE, &store, KdfParams::new_fast_for_tests()).unwrap();
        assert!(Vault::create(d.path(), PHRASE, &store, KdfParams::new_fast_for_tests()).is_err());
    }

    #[test]
    fn failed_write_rolls_back() {
        let (_d, v, _s) = test_vault();
        let n = v.read(|b| b.audit.len());
        let r: Result<()> = v.write(|b| {
            b.settings.auto_lock_min = 99;
            Err(Error::Invalid("no".into()))
        });
        assert!(r.is_err());
        assert_eq!(
            v.read(|b| (b.settings.auto_lock_min, b.audit.len())),
            (5, n)
        );
    }
}
