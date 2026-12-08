import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export interface RolledWord { word: string; dice: number[] }
export interface Rolled { words: RolledWord[]; bits: number }

export type Recipe =
  | { kind: 'words'; count: number; separator: string; capitalize: boolean; digits: boolean; symbol: boolean }
  | { kind: 'chars'; length: number; lower: boolean; upper: boolean; digits: boolean; symbols: boolean };

export interface Field { name: string; value: string; secret: boolean }

export interface Entry {
  id: string; title: string; site: string; login: string; email: string; url: string; notes: string;
  tags: string[]; fields: Field[]; recipe: Recipe; counter: number;
  created_at: string; updated_at: string; password_changed_at: string; last_used: string | null;
  /** Still using an old password (imported, or from before a key recovery). */
  imported: boolean;
  /** Earlier passwords, newest first. */
  history: PastPassword[];
}

export interface PastPassword { site: string; login: string; counter: number; recipe: Recipe; was_imported: boolean; until: string; reason: 'rotate' | 'edit' | 'restore' | string; by: string }

export interface EntrySummary {
  id: string; title: string; site: string; login: string; email: string; url: string; tags: string[];
  recipe_kind: 'words' | 'chars'; bits: number; counter: number; field_count: number;
  updated_at: string; password_changed_at: string; last_used: string | null; imported: boolean;
}

export interface EntryPatch {
  title?: string; site?: string; login?: string; email?: string; url?: string; notes?: string;
  tags?: string[]; fields?: Field[]; recipe?: Recipe;
  /** A password the user already has ("I have one"). Never sent by agents. */
  password?: string;
}

export interface Settings { auto_lock_min: number; clipboard_clear_s: number; default_recipe: Recipe; mcp_enabled: boolean; mcp_port: number; backup_dir: string | null }
export interface Scope { copy: boolean; reveal: boolean; write: boolean; tags_any: string[] }
export interface TokenInfo { id: string; name: string; scope: Scope; scope_text: string; created_at: string; last_used: string | null; revoked: boolean; expires_at: string | null; expired: boolean }
export interface AuditEvent { at: string; actor: string; action: string; target: string | null; error: string | null }
export interface Status { exists: boolean; unlocked: boolean; dir: string; vault_id: string | null; created_at: string | null }
export interface McpStatus { running: boolean; port: number; error: string | null }
export interface ImportPreview { rows: { title: string; site: string; login: string }[]; without_password: number }
export interface ImportResult { added: number; duplicates: number; skipped: number }
export interface ApprovalEvent { id: string; kind: 'reveal' | 'change'; token_name: string; entry_title: string; what: string; expires_in_s: number }

/** Typed wrappers of every Tauri command. */
export const api = {
  status: () => invoke<Status>('status'),
  touch: () => invoke<void>('touch'),
  diceGenerate: (words: number) => invoke<Rolled>('dice_generate', { words }),
  diceFromRolls: (rolls: string) => invoke<Rolled>('dice_from_rolls', { rolls }),
  createVault: (phrase: string) => invoke<string>('create_vault', { phrase }),
  unlock: (phrase: string, kit?: string) => invoke<void>('unlock', { phrase, kit: kit || null }),
  lock: () => invoke<void>('lock'),
  listEntries: (query: string, tag?: string) => invoke<EntrySummary[]>('list_entries', { query, tag: tag ?? null }),
  getEntry: (id: string) => invoke<Entry>('get_entry', { id }),
  listTags: () => invoke<[string, number][]>('list_tags'),
  saveEntry: (id: string | null, patch: EntryPatch) => invoke<Entry>('save_entry', { id, patch }),
  deleteEntry: (id: string) => invoke<void>('delete_entry', { id }),
  rotatePassword: (id: string) => invoke<Entry>('rotate_password', { id }),
  copyPassword: (id: string) => invoke<number>('copy_password', { id }),
  copyField: (id: string, name: string) => invoke<number | null>('copy_field', { id, name }),
  copyText: (text: string) => invoke<void>('copy_text', { text }),
  copySecretText: (text: string) => invoke<number>('copy_secret_text', { text }),
  revealPassword: (id: string) => invoke<string>('reveal_password', { id }),
  previewPassword: (site: string, login: string, counter: number, recipe: Recipe) => invoke<{ password: string; bits: number }>('preview_password', { site, login, counter, recipe }),
  getSettings: () => invoke<Settings>('get_settings'),
  setSettings: (settings: Settings) => invoke<void>('set_settings', { settings }),
  listTokens: () => invoke<TokenInfo[]>('list_tokens'),
  createToken: (name: string, scope: Scope, expiresDays: number | null) => invoke<{ info: TokenInfo; secret: string }>('create_token', { name, scope, expiresDays }),
  revokeToken: (id: string) => invoke<void>('revoke_token', { id }),
  auditLog: (limit: number) => invoke<AuditEvent[]>('audit_log', { limit }),
  mcpStatus: () => invoke<McpStatus>('mcp_status'),
  changePhrase: (current: string, next: string) => invoke<void>('change_phrase', { current, new: next }),
  showKit: (phrase: string) => invoke<string>('show_kit', { phrase }),
  importPreview: (csv: string) => invoke<ImportPreview>('import_preview', { csv }),
  importCommit: (csv: string) => invoke<ImportResult>('import_commit', { csv }),
  copyRebuilt: (id: string) => invoke<number>('copy_rebuilt', { id }),
  switchToRebuilt: (id: string) => invoke<Entry>('switch_to_rebuilt', { id }),
  copyPrevious: (id: string, index: number) => invoke<number>('copy_previous', { id, index }),
  restorePassword: (id: string, index: number) => invoke<Entry>('restore_password', { id, index }),
  forgetHistory: (id: string) => invoke<Entry>('forget_history', { id }),
  backupStatus: () => invoke<{ folder: string; custom: boolean; last: string | null }>('backup_status'),
  backupNow: () => invoke<string>('backup_now'),
  restoreBackup: (path: string) => invoke<void>('restore_backup', { path }),
  recoverKeys: (current: string, next: string) => invoke<string>('recover_keys', { current, new: next }),
  answerApproval: (id: string, answer: 'deny' | 'once' | 'ten_minutes') => invoke<boolean>('answer_approval', { id, answer }),
};

export function on<T>(event: string, f: (payload: T) => void): () => void {
  let un: UnlistenFn | undefined;
  let dead = false;
  void listen<T>(event, (e) => f(e.payload)).then((u) => (dead ? u() : (un = u)));
  return () => {
    dead = true;
    un?.();
  };
}

export const bitsText = (b: number) => `${b.toFixed(1)} bits`;

/** Rough strength band for a number of bits. */
export function strength(bits: number): { label: string; tone: 'red' | 'amber' | 'green' | 'teal' } {
  if (bits < 50) return { label: 'Weak', tone: 'red' };
  if (bits < 70) return { label: 'Fair', tone: 'amber' };
  if (bits < 100) return { label: 'Strong', tone: 'green' };
  return { label: 'Very strong', tone: 'teal' };
}
