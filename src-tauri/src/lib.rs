//! Talus desktop shell: thin commands over `talus-core`, the clipboard, auto-lock and the MCP host.

mod state;

use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use state::{Decision, McpStatus, Shared};
use talus_core::change::{self, Change, EntryPatch, Outcome};
use talus_core::crypto::KdfParams;
use talus_core::diceware::{self, RolledWord};
use talus_core::entries::{self, EntrySummary};
use talus_core::model::{Actor, AuditEvent, Entry, Scope, Settings, TokenInfo};
use talus_core::rebuild::Recipe;
use talus_core::{Error, Vault, vault};
use tauri::{Manager, State};

type S<'a> = State<'a, Arc<Shared>>;
type R<T> = Result<T, String>;

fn msg(e: Error) -> String {
    e.to_string()
}

/// Run blocking core work off the UI thread.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> R<T> + Send + 'static) -> R<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| format!("internal error: {e}"))?
}

fn open(s: &Shared) -> R<Arc<Vault>> {
    s.touch();
    s.current().ok_or_else(|| msg(Error::Locked))
}

#[derive(Serialize)]
struct Status {
    exists: bool,
    unlocked: bool,
    dir: String,
    vault_id: Option<String>,
    created_at: Option<String>,
}

#[tauri::command]
fn status(s: S<'_>) -> Status {
    let v = s.current();
    Status {
        exists: vault::exists(&s.dir),
        unlocked: v.is_some(),
        dir: s.dir.display().to_string(),
        vault_id: v.as_ref().map(|v| v.id()),
        created_at: v.as_ref().map(|v| v.created_at()),
    }
}

#[tauri::command]
fn touch(s: S<'_>) {
    s.touch();
}

#[derive(Serialize)]
struct Rolled {
    words: Vec<RolledWord>,
    bits: f64,
}

#[tauri::command]
fn dice_generate(words: usize) -> R<Rolled> {
    Ok(Rolled {
        words: diceware::generate(words).map_err(msg)?,
        bits: diceware::bits(words),
    })
}

#[tauri::command]
fn dice_from_rolls(rolls: String) -> R<Rolled> {
    let words = diceware::from_rolls(&rolls).map_err(msg)?;
    let bits = diceware::bits(words.len());
    Ok(Rolled { words, bits })
}

#[tauri::command]
async fn create_vault(s: S<'_>, phrase: String) -> R<String> {
    let sh = s.inner().clone();
    let (v, kit) = blocking(move || {
        Vault::create(&sh.dir, &phrase, &sh.store, KdfParams::new_default()).map_err(msg)
    })
    .await?;
    *s.vault.write().expect("lock") = Some(Arc::new(v));
    s.touch();
    state::sync_mcp(s.inner());
    Ok(kit)
}

#[tauri::command]
async fn unlock(s: S<'_>, phrase: String, kit: Option<String>) -> R<()> {
    let sh = s.inner().clone();
    let v =
        blocking(move || Vault::unlock(&sh.dir, &phrase, &sh.store, kit.as_deref()).map_err(msg))
            .await?;
    let v = Arc::new(v);
    *s.vault.write().expect("lock") = Some(v.clone());
    s.touch();
    state::sync_mcp(s.inner());
    let sh = s.inner().clone();
    tauri::async_runtime::spawn_blocking(move || sh.auto_backup(&v));
    Ok(())
}

#[tauri::command]
fn lock(s: S<'_>) {
    s.lock("manual");
}

#[tauri::command]
fn list_entries(s: S<'_>, query: String, tag: Option<String>) -> R<Vec<EntrySummary>> {
    Ok(entries::list(&*open(&s)?, &query, tag.as_deref(), None))
}

#[tauri::command]
fn get_entry(s: S<'_>, id: String) -> R<Entry> {
    entries::get(&*open(&s)?, &id)
        .map(|e| e.for_display())
        .map_err(msg)
}

#[tauri::command]
fn list_tags(s: S<'_>) -> R<Vec<(String, usize)>> {
    Ok(entries::tags(&*open(&s)?))
}

fn entry_of(o: Outcome) -> R<Entry> {
    match o {
        Outcome::Entry(e) => Ok(e.for_display()),
        _ => Err("unexpected result".into()),
    }
}

#[tauri::command]
fn save_entry(s: S<'_>, id: Option<String>, patch: EntryPatch) -> R<Entry> {
    let v = open(&s)?;
    let c = match id {
        Some(id) => Change::UpdateEntry { id, patch },
        None => Change::AddEntry(patch),
    };
    entry_of(change::apply(&v, &Actor::User, None, c).map_err(msg)?)
}

#[tauri::command]
fn delete_entry(s: S<'_>, id: String) -> R<()> {
    change::apply(&*open(&s)?, &Actor::User, None, Change::DeleteEntry { id })
        .map(|_| ())
        .map_err(msg)
}

#[tauri::command]
fn rotate_password(s: S<'_>, id: String) -> R<Entry> {
    entry_of(
        change::apply(
            &*open(&s)?,
            &Actor::User,
            None,
            Change::RotatePassword { id },
        )
        .map_err(msg)?,
    )
}

/// Copy an entry's password. Returns the seconds until the clipboard is cleared.
#[tauri::command]
fn copy_password(s: S<'_>, id: String) -> R<u32> {
    let v = open(&s)?;
    let pw = entries::password(&v, &id).map_err(msg)?;
    let secs = s.inner().copy_secret(&pw, s.clipboard_secs())?;
    let _ = change::apply(&v, &Actor::User, None, Change::MarkUsed { id: id.clone() });
    v.audit(&Actor::User, "entry.copy", Some(&id), None);
    Ok(secs)
}

/// Copy a secret custom field (cleared like a password) or a plain value (not cleared).
#[tauri::command]
fn copy_field(s: S<'_>, id: String, name: String) -> R<Option<u32>> {
    let v = open(&s)?;
    let e = entries::get(&v, &id).map_err(msg)?;
    let f = e
        .fields
        .iter()
        .find(|f| f.name == name)
        .ok_or_else(|| format!("no field {name}"))?;
    if f.secret {
        v.audit(&Actor::User, "field.copy", Some(&id), None);
        return s
            .inner()
            .copy_secret(&f.value, s.clipboard_secs())
            .map(Some);
    }
    s.copy_plain(&f.value).map(|()| None)
}

#[tauri::command]
fn copy_text(s: S<'_>, text: String) -> R<()> {
    s.touch();
    s.copy_plain(&text)
}

/// Copy a secret that is not in the vault (a generated phrase): out of history, cleared later.
#[tauri::command]
fn copy_secret_text(s: S<'_>, text: String) -> R<u32> {
    s.touch();
    s.inner().copy_secret(&text, s.clipboard_secs())
}

#[tauri::command]
fn reveal_password(s: S<'_>, id: String) -> R<String> {
    let v = open(&s)?;
    let pw = entries::password(&v, &id).map_err(msg)?;
    v.audit(&Actor::User, "entry.reveal", Some(&id), None);
    Ok(pw.to_string())
}

#[derive(Serialize)]
struct Preview {
    password: String,
    bits: f64,
}

#[tauri::command]
fn preview_password(
    s: S<'_>,
    site: String,
    login: String,
    counter: u32,
    recipe: Recipe,
) -> R<Preview> {
    let v = open(&s)?;
    let pw = entries::preview(&v, &site, &login, counter, &recipe).map_err(msg)?;
    Ok(Preview {
        password: pw.to_string(),
        bits: recipe.bits(),
    })
}

/// Read a Google Passwords / Chrome CSV and say what would be imported. Nothing is written.
#[tauri::command]
fn import_preview(s: S<'_>, csv: String) -> R<talus_core::import::Preview> {
    open(&s)?;
    let (rows, without) = talus_core::import::parse_google_csv(&csv).map_err(msg)?;
    Ok(talus_core::import::preview(&rows, without))
}

#[derive(Serialize)]
struct ImportResult {
    added: usize,
    duplicates: usize,
    skipped: usize,
}

#[tauri::command]
async fn import_commit(s: S<'_>, csv: String) -> R<ImportResult> {
    let v = open(&s)?;
    blocking(move || {
        let (rows, _) = talus_core::import::parse_google_csv(&csv).map_err(msg)?;
        match change::apply(&v, &Actor::User, None, Change::Import(rows)).map_err(msg)? {
            Outcome::Imported {
                added,
                duplicates,
                skipped,
            } => Ok(ImportResult {
                added,
                duplicates,
                skipped,
            }),
            _ => Err("unexpected result".into()),
        }
    })
    .await
}

/// Copy the rebuilt password of an entry that still uses an imported one (to paste in the site's
/// "change password" form).
#[tauri::command]
fn copy_rebuilt(s: S<'_>, id: String) -> R<u32> {
    let v = open(&s)?;
    let pw = entries::rebuilt(&v, &id).map_err(msg)?;
    v.audit(&Actor::User, "entry.copy_new", Some(&id), None);
    s.inner().copy_secret(&pw, s.clipboard_secs())
}

#[tauri::command]
fn switch_to_rebuilt(s: S<'_>, id: String) -> R<Entry> {
    entry_of(
        change::apply(
            &*open(&s)?,
            &Actor::User,
            None,
            Change::SwitchToRebuilt { id },
        )
        .map_err(msg)?,
    )
}

/// Copy an earlier password (to sign in before changing it back), cleared like any secret.
#[tauri::command]
fn copy_previous(s: S<'_>, id: String, index: usize) -> R<u32> {
    let v = open(&s)?;
    let pw = entries::previous(&v, &id, index).map_err(msg)?;
    v.audit(&Actor::User, "entry.copy_previous", Some(&id), None);
    s.inner().copy_secret(&pw, s.clipboard_secs())
}

#[tauri::command]
fn restore_password(s: S<'_>, id: String, index: usize) -> R<Entry> {
    entry_of(
        change::apply(
            &*open(&s)?,
            &Actor::User,
            None,
            Change::RestorePassword { id, index },
        )
        .map_err(msg)?,
    )
}

#[tauri::command]
fn forget_history(s: S<'_>, id: String) -> R<Entry> {
    entry_of(
        change::apply(
            &*open(&s)?,
            &Actor::User,
            None,
            Change::ForgetHistory { id },
        )
        .map_err(msg)?,
    )
}

#[derive(Serialize)]
struct BackupStatus {
    folder: String,
    custom: bool,
    last: Option<String>,
}

#[tauri::command]
fn backup_status(s: S<'_>) -> R<BackupStatus> {
    let v = open(&s)?;
    Ok(BackupStatus {
        // One kind of slash on screen (TALUS_DIR may use '/', joins add '\').
        folder: talus_core::backup::folder(&v)
            .display()
            .to_string()
            .replace('/', std::path::MAIN_SEPARATOR_STR),
        custom: v.read(|b| b.settings.backup_dir.is_some()),
        last: v.read(|b| b.last_backup.clone()),
    })
}

/// Back up now to the backup folder. Returns the new file's path.
#[tauri::command]
async fn backup_now(s: S<'_>) -> R<String> {
    let v = open(&s)?;
    blocking(move || {
        let dir = talus_core::backup::folder(&v);
        let p = talus_core::backup::backup_to(&v, &dir).map_err(msg)?;
        v.audit(&Actor::User, "vault.backup", None, None);
        Ok(p.display().to_string())
    })
    .await
}

/// Replace the vault with a backup file. Locks first; the current vault is kept next to it.
#[tauri::command]
async fn restore_backup(s: S<'_>, path: String) -> R<()> {
    s.lock("restore");
    let dir = s.dir.clone();
    blocking(move || talus_core::backup::restore(&dir, std::path::Path::new(&path)).map_err(msg))
        .await
}

/// Recover from a suspected compromise. Returns the new recovery kit.
#[tauri::command]
async fn recover_keys(s: S<'_>, current: String, new: String) -> R<String> {
    let v = open(&s)?;
    let sh = s.inner().clone();
    let kit = blocking(move || v.rekey(&current, &new, &sh.store).map_err(msg)).await?;
    // "Allow for 10 minutes" grants belonged to the old tokens.
    s.lock_grants();
    Ok(kit)
}

#[tauri::command]
fn get_settings(s: S<'_>) -> R<Settings> {
    Ok(open(&s)?.read(|b| b.settings.clone()))
}

#[tauri::command]
fn set_settings(s: S<'_>, settings: Settings) -> R<()> {
    change::apply(
        &*open(&s)?,
        &Actor::User,
        None,
        Change::SetSettings(settings),
    )
    .map_err(msg)?;
    state::sync_mcp(s.inner());
    Ok(())
}

#[tauri::command]
fn list_tokens(s: S<'_>) -> R<Vec<TokenInfo>> {
    Ok(open(&s)?.read(|b| b.tokens.iter().map(TokenInfo::from).collect()))
}

#[derive(Serialize)]
struct NewToken {
    info: TokenInfo,
    secret: String,
}

#[tauri::command]
fn create_token(s: S<'_>, name: String, scope: Scope, expires_days: Option<u32>) -> R<NewToken> {
    match change::apply(
        &*open(&s)?,
        &Actor::User,
        None,
        Change::CreateToken {
            name,
            scope,
            expires_days,
        },
    )
    .map_err(msg)?
    {
        Outcome::Token { info, secret } => Ok(NewToken { info, secret }),
        _ => Err("unexpected result".into()),
    }
}

#[tauri::command]
fn revoke_token(s: S<'_>, id: String) -> R<()> {
    change::apply(&*open(&s)?, &Actor::User, None, Change::RevokeToken { id })
        .map(|_| ())
        .map_err(msg)
}

#[tauri::command]
fn audit_log(s: S<'_>, limit: usize) -> R<Vec<AuditEvent>> {
    Ok(open(&s)?.read(|b| b.audit.iter().rev().take(limit).cloned().collect()))
}

#[tauri::command]
fn mcp_status(s: S<'_>) -> McpStatus {
    s.mcp.lock().expect("lock").1.clone()
}

#[tauri::command]
async fn change_phrase(s: S<'_>, current: String, new: String) -> R<()> {
    let v = open(&s)?;
    let sh = s.inner().clone();
    blocking(move || v.change_phrase(&current, &new, &sh.store).map_err(msg)).await
}

#[tauri::command]
async fn show_kit(s: S<'_>, phrase: String) -> R<String> {
    let v = open(&s)?;
    let sh = s.inner().clone();
    blocking(move || v.recovery_kit(&phrase, &sh.store).map_err(msg)).await
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Answer {
    Deny,
    Once,
    TenMinutes,
}

#[tauri::command]
fn answer_approval(s: S<'_>, id: String, answer: Answer) -> bool {
    s.touch();
    s.answer(
        &id,
        match answer {
            Answer::Deny => Decision::Deny,
            Answer::Once => Decision::Once,
            Answer::TenMinutes => Decision::TenMinutes,
        },
    )
}

/// The vault folder: `TALUS_DIR` if set (tests, portable use), else the app data folder.
fn vault_dir(app: &tauri::App) -> PathBuf {
    std::env::var_os("TALUS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| app.path().app_data_dir().expect("an app data folder"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(all(debug_assertions, feature = "mcp-bridge"))]
    let builder = builder.plugin(tauri_plugin_mcp_bridge::init_with_config(
        tauri_plugin_mcp_bridge::Config::localhost_only(),
    ));
    builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let shared = Shared::new(vault_dir(app));
            let _ = shared.app.set(app.handle().clone());
            state::start_auto_lock(shared.clone());
            app.manage(shared);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            status,
            touch,
            dice_generate,
            dice_from_rolls,
            create_vault,
            unlock,
            lock,
            list_entries,
            get_entry,
            list_tags,
            save_entry,
            delete_entry,
            rotate_password,
            copy_password,
            copy_field,
            copy_text,
            copy_secret_text,
            reveal_password,
            preview_password,
            get_settings,
            set_settings,
            list_tokens,
            create_token,
            revoke_token,
            audit_log,
            mcp_status,
            change_phrase,
            show_kit,
            answer_approval,
            import_preview,
            import_commit,
            copy_rebuilt,
            switch_to_rebuilt,
            copy_previous,
            restore_password,
            forget_history,
            backup_status,
            backup_now,
            restore_backup,
            recover_keys,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Talus");
}
