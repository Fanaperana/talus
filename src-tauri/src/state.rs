//! App state shared by commands, the auto-lock timer and the MCP host.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::{Duration, Instant};

use serde::Serialize;
use talus_core::Vault;
use talus_core::device::KeyringStore;
use talus_mcp::{ApprovalKind, ApprovalRequest, Host};
use tauri::{AppHandle, Emitter, Manager};

const APPROVAL_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Deny,
    Once,
    TenMinutes,
}

#[derive(Clone, Serialize)]
pub struct ApprovalEvent {
    pub id: String,
    /// "reveal" or "change".
    pub kind: &'static str,
    pub token_name: String,
    pub entry_title: String,
    pub what: String,
    pub expires_in_s: u64,
}

#[derive(Clone, Serialize, Default)]
pub struct McpStatus {
    pub running: bool,
    pub port: u16,
    pub error: Option<String>,
}

pub struct Shared {
    pub dir: PathBuf,
    pub store: KeyringStore,
    pub vault: RwLock<Option<Arc<Vault>>>,
    pub last_activity: Mutex<Instant>,
    /// Hash of the secret we last put on the clipboard, with a generation number.
    clip: Mutex<(u64, Option<[u8; 32]>)>,
    approvals: Mutex<HashMap<String, mpsc::Sender<Decision>>>,
    /// token id → until when reveals are approved.
    grants: Mutex<HashMap<String, Instant>>,
    pub mcp: Mutex<(Option<tauri::async_runtime::JoinHandle<()>>, McpStatus)>,
    pub app: OnceLock<AppHandle>,
}

impl Shared {
    pub fn new(dir: PathBuf) -> Arc<Self> {
        Arc::new(Shared {
            dir,
            store: KeyringStore,
            vault: RwLock::new(None),
            last_activity: Mutex::new(Instant::now()),
            clip: Mutex::new((0, None)),
            approvals: Mutex::new(HashMap::new()),
            grants: Mutex::new(HashMap::new()),
            mcp: Mutex::new((None, McpStatus::default())),
            app: OnceLock::new(),
        })
    }

    pub fn current(&self) -> Option<Arc<Vault>> {
        self.vault.read().expect("lock").clone()
    }

    pub fn touch(&self) {
        *self.last_activity.lock().expect("lock") = Instant::now();
    }

    pub fn emit<S: Serialize + Clone>(&self, event: &str, payload: S) {
        if let Some(app) = self.app.get() {
            let _ = app.emit(event, payload);
        }
    }

    /// Forget the vault, deny waiting approvals, drop grants, clear our clipboard secret.
    pub fn lock(&self, reason: &str) {
        let was = self.vault.write().expect("lock").take();
        for (_, tx) in self.approvals.lock().expect("lock").drain() {
            let _ = tx.send(Decision::Deny);
        }
        self.grants.lock().expect("lock").clear();
        self.clear_clipboard_now();
        if was.is_some() {
            self.emit("locked", reason.to_string());
        }
    }

    /// Copy a secret out of clipboard history and clear it after `secs` if it is still ours.
    pub fn copy_secret(self: &Arc<Self>, text: &str, secs: u32) -> Result<u32, String> {
        let mut cb = arboard::Clipboard::new().map_err(|e| format!("clipboard: {e}"))?;
        let set = cb.set();
        #[cfg(windows)]
        let set = {
            use arboard::SetExtWindows;
            set.exclude_from_history()
                .exclude_from_cloud()
                .exclude_from_monitoring()
        };
        set.text(text.to_string())
            .map_err(|e| format!("clipboard: {e}"))?;
        let gen_now = {
            let mut c = self.clip.lock().expect("lock");
            c.0 += 1;
            c.1 = Some(*blake3::hash(text.as_bytes()).as_bytes());
            c.0
        };
        let me = self.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(u64::from(secs)));
            if me.clip.lock().expect("lock").0 == gen_now {
                me.clear_clipboard_now();
            }
        });
        Ok(secs)
    }

    /// Plain copy (logins, emails): normal clipboard, not cleared.
    pub fn copy_plain(&self, text: &str) -> Result<(), String> {
        arboard::Clipboard::new()
            .and_then(|mut c| c.set_text(text.to_string()))
            .map_err(|e| format!("clipboard: {e}"))
    }

    fn clear_clipboard_now(&self) {
        let mut c = self.clip.lock().expect("lock");
        let Some(hash) = c.1.take() else { return };
        if let Ok(mut cb) = arboard::Clipboard::new() {
            // Only clear if the user has not copied something else since.
            if cb
                .get_text()
                .is_ok_and(|t| *blake3::hash(t.as_bytes()).as_bytes() == hash)
            {
                let _ = cb.clear();
                drop(c);
                self.emit("clipboard-cleared", ());
            }
        }
    }

    /// Drop every "allow for 10 minutes" grant (after a key recovery).
    pub fn lock_grants(&self) {
        self.grants.lock().expect("lock").clear();
    }

    /// Run the daily backup if it is due; tell the UI if it failed (for example a removed USB drive).
    pub fn auto_backup(&self, v: &Vault) {
        match talus_core::backup::auto(v) {
            Ok(Some(_)) => self.emit("backup-done", ()),
            Ok(None) => {}
            Err(e) => self.emit("backup-failed", e.to_string()),
        }
    }

    pub fn answer(&self, id: &str, d: Decision) -> bool {
        self.approvals
            .lock()
            .expect("lock")
            .remove(id)
            .is_some_and(|tx| tx.send(d).is_ok())
    }

    pub fn clipboard_secs(&self) -> u32 {
        self.current()
            .map_or(20, |v| v.read(|b| b.settings.clipboard_clear_s))
    }
}

/// The MCP host: a thin wrapper so the server holds an `Arc<dyn Host>`.
pub struct McpHost(pub Arc<Shared>);

impl Host for McpHost {
    fn vault(&self) -> Option<Arc<Vault>> {
        self.0.current()
    }

    fn changed(&self) {
        self.0.emit("vault-changed", ());
    }

    fn copy_secret(&self, secret: &str) -> Result<u32, String> {
        let secs = self.0.clipboard_secs();
        let r = self.0.copy_secret(secret, secs);
        if r.is_ok() {
            self.0.emit("agent-copied", secs);
        }
        r
    }

    fn approve(&self, req: &ApprovalRequest) -> bool {
        if self
            .0
            .grants
            .lock()
            .expect("lock")
            .get(&grant_key(req))
            .is_some_and(|until| Instant::now() < *until)
        {
            return true;
        }
        let id = uuid::Uuid::new_v4().to_string();
        let (tx, rx) = mpsc::channel();
        self.0
            .approvals
            .lock()
            .expect("lock")
            .insert(id.clone(), tx);
        if let Some(w) = self.0.app.get().and_then(|a| a.get_webview_window("main")) {
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_focus();
        }
        self.0.emit(
            "approval",
            ApprovalEvent {
                id: id.clone(),
                kind: match req.kind {
                    ApprovalKind::Reveal => "reveal",
                    ApprovalKind::ChangePassword => "change",
                },
                token_name: req.token_name.clone(),
                entry_title: req.entry_title.clone(),
                what: req.what.clone(),
                expires_in_s: APPROVAL_TIMEOUT.as_secs(),
            },
        );
        let d = rx.recv_timeout(APPROVAL_TIMEOUT).unwrap_or(Decision::Deny);
        self.0.approvals.lock().expect("lock").remove(&id);
        self.0.emit("approval-closed", id);
        // Password changes are approved one at a time: never a time-based grant.
        if d == Decision::TenMinutes && req.kind == ApprovalKind::Reveal {
            self.0
                .grants
                .lock()
                .expect("lock")
                .insert(grant_key(req), Instant::now() + Duration::from_secs(600));
        }
        d != Decision::Deny
    }
}

/// Grants are per token and per kind: allowing reveals never allows password changes.
fn grant_key(req: &ApprovalRequest) -> String {
    format!("{}:{:?}", req.token_id, req.kind)
}

/// Start or stop the MCP server to match the vault's settings.
pub fn sync_mcp(shared: &Arc<Shared>) {
    let want = shared
        .current()
        .map(|v| v.read(|b| (b.settings.mcp_enabled, b.settings.mcp_port)));
    let mut m = shared.mcp.lock().expect("lock");
    let running_port = m.0.as_ref().map(|_| m.1.port);
    match want {
        Some((true, port)) if running_port == Some(port) => {}
        Some((true, port)) => {
            if let Some(h) = m.0.take() {
                h.abort();
            }
            let host: Arc<dyn Host> = Arc::new(McpHost(shared.clone()));
            let me = shared.clone();
            m.1 = McpStatus {
                running: true,
                port,
                error: None,
            };
            m.0 = Some(tauri::async_runtime::spawn(async move {
                if let Err(e) = talus_mcp::serve(host, port).await {
                    let mut m = me.mcp.lock().expect("lock");
                    m.1 = McpStatus {
                        running: false,
                        port,
                        error: Some(format!("cannot listen on 127.0.0.1:{port}: {e}")),
                    };
                    m.0 = None;
                }
            }));
        }
        // Locked or turned off. While locked the server would answer "denied" anyway; turning it off
        // only happens through settings, so keep it running across locks to keep agents configured.
        None => {}
        Some((false, _)) => {
            if let Some(h) = m.0.take() {
                h.abort();
            }
            m.1.running = false;
            m.1.error = None;
        }
    }
}

/// Lock after the vault's idle minutes. Runs for the life of the app.
pub fn start_auto_lock(shared: Arc<Shared>) {
    tauri::async_runtime::spawn(async move {
        let mut last_backup_check = Instant::now();
        loop {
            tokio::time::sleep(Duration::from_secs(5)).await;
            let Some(v) = shared.current() else { continue };
            // Daily automatic backup, checked every 10 minutes while unlocked.
            if last_backup_check.elapsed() >= Duration::from_secs(600) {
                last_backup_check = Instant::now();
                let (v2, me) = (v.clone(), shared.clone());
                let _ = tauri::async_runtime::spawn_blocking(move || me.auto_backup(&v2)).await;
            }
            let limit = Duration::from_secs(u64::from(v.read(|b| b.settings.auto_lock_min)) * 60);
            if shared.last_activity.lock().expect("lock").elapsed() >= limit {
                shared.lock("idle");
            }
        }
    });
}
