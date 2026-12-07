//! Backups: copies of the vault file as it is on disk. The file is already encrypted with the phrase
//! and the device key, so a backup is as safe as the vault, and restoring one needs the same two keys
//! (or the recovery kit of the vault it came from).

use std::path::{Path, PathBuf};

use crate::vault::{self, FILE_NAME, Vault};
use crate::{Error, Result};

/// How many automatic backups a folder keeps.
pub const KEEP: usize = 10;
const PREFIX: &str = "talus-backup-";

/// The folder backups go to: the chosen one, or `backups` next to the vault.
pub fn folder(v: &Vault) -> PathBuf {
    v.read(|b| b.settings.backup_dir.clone())
        .filter(|d| !d.trim().is_empty())
        .map_or_else(
            || {
                v.file_path()
                    .parent()
                    .map(|p| p.join("backups"))
                    .unwrap_or_default()
            },
            PathBuf::from,
        )
}

/// Copy the vault file into `dir` as `talus-backup-<date>-<time>.talus`, then keep only the newest
/// [`KEEP`] backups there. Returns the new file.
pub fn backup_to(v: &Vault, dir: &Path) -> Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let stamp = crate::now()
        .replace([':', '-'], "")
        .replace('T', "-")
        .trim_end_matches('Z')
        .to_string();
    // A zero-padded sequence keeps names in time order even within one second.
    let mut n = 1;
    let mut target = dir.join(format!("{PREFIX}{stamp}-{n:03}.talus"));
    while target.exists() {
        n += 1;
        target = dir.join(format!("{PREFIX}{stamp}-{n:03}.talus"));
    }
    // The vault is written by temp file + rename, so this copy is never half a write.
    let tmp = target.with_extension("talus.part");
    std::fs::copy(v.file_path(), &tmp)?;
    std::fs::rename(&tmp, &target)?;
    prune(dir)?;
    let now = crate::now();
    let _ = v.write(|b| {
        b.last_backup = Some(now);
        Ok(())
    });
    Ok(target)
}

/// Back up to the configured folder if the last backup is older than a day (or there is none).
pub fn auto(v: &Vault) -> Result<Option<PathBuf>> {
    let due = v
        .read(|b| b.last_backup.clone())
        .is_none_or(|last| last.as_str() <= crate::days_ago(1).as_str());
    if due {
        backup_to(v, &folder(v)).map(Some)
    } else {
        Ok(None)
    }
}

fn prune(dir: &Path) -> Result<()> {
    let mut ours: Vec<PathBuf> = std::fs::read_dir(dir)?
        .filter_map(std::result::Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.extension().is_some_and(|x| x == "talus")
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with(PREFIX))
        })
        .collect();
    // Names sort by time.
    ours.sort();
    let extra = ours.len().saturating_sub(KEEP);
    for old in ours.into_iter().take(extra) {
        std::fs::remove_file(old)?;
    }
    Ok(())
}

/// Put a backup in place of the vault in `vault_dir`. The current vault (if any) is kept next to it as
/// `vault.talus.before-restore-<time>`, never deleted. The vault must be locked by the caller.
pub fn restore(vault_dir: &Path, backup: &Path) -> Result<()> {
    vault::inspect(backup)
        .map_err(|_| Error::Invalid("that file is not a Talus vault or backup".into()))?;
    std::fs::create_dir_all(vault_dir)?;
    let current = vault_dir.join(FILE_NAME);
    if current.exists() {
        let stamp = crate::now().replace([':', '-'], "");
        std::fs::rename(
            &current,
            vault_dir.join(format!("{FILE_NAME}.before-restore-{stamp}")),
        )?;
    }
    let tmp = vault_dir.join(format!("{FILE_NAME}.tmp"));
    std::fs::copy(backup, &tmp)?;
    std::fs::rename(&tmp, &current)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::change::{Change, EntryPatch, apply};
    use crate::model::Actor;

    const PHRASE: &str = "abacus zoom ladder pillow";

    #[test]
    fn backup_restore_round_trip_and_keep_ten() {
        let (d, v, store) = crate::vault::test_vault();
        apply(
            &v,
            &Actor::User,
            None,
            Change::AddEntry(EntryPatch {
                site: Some("github.com".into()),
                ..Default::default()
            }),
        )
        .unwrap();
        let out = tempfile::tempdir().unwrap();
        let first = backup_to(&v, out.path()).unwrap();
        assert!(v.read(|b| b.last_backup.is_some()));
        for _ in 0..12 {
            backup_to(&v, out.path()).unwrap();
        }
        assert_eq!(
            std::fs::read_dir(out.path()).unwrap().count(),
            KEEP,
            "only the newest 10 stay"
        );
        assert!(!first.exists(), "the oldest was removed");

        // Lose an entry, then restore the backup.
        let newest = std::fs::read_dir(out.path())
            .unwrap()
            .map(|e| e.unwrap().path())
            .max()
            .unwrap();
        apply(
            &v,
            &Actor::User,
            None,
            Change::DeleteEntry {
                id: crate::entries::list(&v, "", None, None)[0].id.clone(),
            },
        )
        .unwrap();
        drop(v);
        restore(d.path(), &newest).unwrap();
        let v = Vault::unlock(d.path(), PHRASE, &store, None).unwrap();
        assert_eq!(crate::entries::list(&v, "", None, None).len(), 1);
        assert!(
            std::fs::read_dir(d.path()).unwrap().any(|e| e
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains("before-restore")),
            "the replaced vault is kept"
        );
    }

    #[test]
    fn restore_refuses_other_files_and_auto_runs_once_a_day() {
        let (d, v, _s) = crate::vault::test_vault();
        let junk = d.path().join("junk.talus");
        std::fs::write(&junk, b"{}").unwrap();
        assert!(restore(d.path(), &junk).is_err());
        assert!(auto(&v).unwrap().is_some(), "first auto backup runs");
        assert!(auto(&v).unwrap().is_none(), "not again the same day");
        assert!(folder(&v).ends_with("backups"));
    }
}
