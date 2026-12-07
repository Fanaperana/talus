import { FileUp, FolderOpen, KeyRound, Lock, ShieldCheck, Siren } from 'lucide-react';
import { Backups, RecoverDialog } from './safety';
import { useEffect, useState } from 'react';
import { RecipeEditor } from '@/components/recipe';
import { PageFrame } from '@/components/shell';
import { Button, Dialog, Field, Input, SectionLabel } from '@/components/ui';
import { api, type Settings as S, type Status } from '@/lib/api';
import { useApp } from '@/lib/store';
import { useToast } from '@/lib/toast';
import { message } from '@/lib/utils';

function Row({ title, text, children }: { title: string; text: string; children: React.ReactNode }): React.ReactNode {
  return (
    <div className="flex items-center gap-2 border-b border-border py-2.5 last:border-b-0">
      <div className="mr-2 min-w-0 flex-1"><div className="text-[13px] font-medium">{title}</div><div className="text-[12px] text-muted-foreground">{text}</div></div>
      {children}
    </div>
  );
}

/**
 * A whole number in lo..hi. Keeps the typed text while editing (clamping each keystroke made "4" in the port field
 * jump to 1024, so a port could not be typed) and clamps on blur. `live` applies valid values while typing; the port
 * waits for blur or Enter, since every applied port restarts the MCP server.
 */
function NumInput({ value, lo, hi, live = true, onChange, className, label }: { value: number; lo: number; hi: number; live?: boolean; onChange(n: number): void; className: string; label: string }) {
  const [text, setText] = useState(String(value));
  useEffect(() => setText(String(value)), [value]);
  // Reads the field itself: a number input can show "" (rejected text) while the state still holds the last number.
  const commit = (el: HTMLInputElement) => {
    const n = Math.max(lo, Math.min(hi, Math.round(Number(el.value)) || lo));
    el.value = String(n);
    setText(String(n));
    if (n !== value) onChange(n);
  };
  return (
    <Input
      type="number"
      min={lo}
      max={hi}
      value={text}
      onChange={(e) => {
        setText(e.target.value);
        const n = Number(e.target.value);
        if (live && Number.isInteger(n) && n >= lo && n <= hi && n !== value) onChange(n);
      }}
      onBlur={(e) => commit(e.currentTarget)}
      onKeyDown={(e) => { if (e.key === 'Enter') commit(e.currentTarget); }}
      className={className}
      aria-label={label}
    />
  );
}

export function Settings({ onImport }: { onImport(): void }) {
  const { version, refresh } = useApp();
  const toast = useToast();
  const [s, setS] = useState<S | null>(null);
  const [status, setStatus] = useState<Status | null>(null);
  const [kitOpen, setKitOpen] = useState(false);
  const [phraseOpen, setPhraseOpen] = useState(false);
  const [phrase, setPhrase] = useState('');
  const [next, setNext] = useState('');
  const [kit, setKit] = useState('');
  const [busy, setBusy] = useState(false);
  const [recoverOpen, setRecoverOpen] = useState(false);
  useEffect(() => {
    void api.getSettings().then(setS);
    void api.status().then(setStatus);
  }, [version]);
  if (!s) return null;
  const save = async (n: S) => {
    setS(n);
    try {
      await api.setSettings(n);
      refresh();
    } catch (e) {
      toast(message(e), 'error');
    }
  };

  return (
    <PageFrame title="Settings">
      <div className="min-h-0 flex-1 overflow-y-auto">
        <div className="mx-auto max-w-[760px] px-6 py-5">
          <SectionLabel>Safety</SectionLabel>
          <Row title="Lock after idle" text="Minutes without using Talus. Agents count as idle.">
            <NumInput value={s.auto_lock_min} lo={1} hi={240} onChange={(auto_lock_min) => void save({ ...s, auto_lock_min })} className="w-20 tabular-nums" label="Lock after minutes" />
          </Row>
          <Row title="Clear copied secrets after" text="Seconds. Copied secrets are also kept out of Windows clipboard history.">
            <NumInput value={s.clipboard_clear_s} lo={5} hi={300} onChange={(clipboard_clear_s) => void save({ ...s, clipboard_clear_s })} className="w-20 tabular-nums" label="Clear clipboard seconds" />
          </Row>
          <Row title="MCP port" text="Local port for agents. Change it if another app uses it.">
            <NumInput value={s.mcp_port} lo={1024} hi={65535} live={false} onChange={(mcp_port) => void save({ ...s, mcp_port })} className="w-24 tabular-nums" label="MCP port" />
          </Row>

          <div className="mt-5"><SectionLabel>New entries</SectionLabel></div>
          <div className="rounded-lg border border-border p-3"><RecipeEditor value={s.default_recipe} onChange={(default_recipe) => void save({ ...s, default_recipe })} /></div>

          <div className="mt-5"><SectionLabel>Keys</SectionLabel></div>
          <Row title="Change phrase" text="Your passwords stay the same: they come from the vault seed, not from the phrase.">
            <Button onClick={() => { setPhrase(''); setNext(''); setPhraseOpen(true); }}><KeyRound /> Change…</Button>
          </Row>
          <Row title="Recovery kit" text="Show the device key again, to move the vault to another computer.">
            <Button onClick={() => { setPhrase(''); setKit(''); setKitOpen(true); }}><ShieldCheck /> Show…</Button>
          </Row>
          <Row title="Import from Google Passwords" text="Bring in a CSV export from Google Password Manager or Chrome.">
            <Button onClick={onImport}><FileUp /> Import…</Button>
          </Row>
          <Row title="Vault folder" text={status?.dir ?? ''}>
            <FolderOpen className="size-4 text-faint" />
          </Row>
          <div className="mt-5"><SectionLabel>Backups</SectionLabel></div>
          <Backups settings={s} onSettings={(n) => void save(n)} row={Row} />

          <div className="mt-5"><SectionLabel>Danger zone</SectionLabel></div>
          <Row title="Recover from a compromise" text="New phrase, device key, data key and seed. All agent tokens are revoked. Logins keep working until you switch each site.">
            <Button variant="danger" onClick={() => setRecoverOpen(true)}><Siren /> Recover…</Button>
          </Row>
          <Row title="Lock now" text="Forget the keys in memory. Ctrl+L does the same.">
            <Button onClick={() => void api.lock()}><Lock /> Lock</Button>
          </Row>
        </div>
      </div>

      <Dialog open={kitOpen} onOpenChange={setKitOpen} title="Recovery kit" description="Type your phrase to see the device key.">
        {kit ? (
          <div className="space-y-3">
            <div className="rounded-lg border border-border bg-muted px-3 py-2.5 text-center font-mono text-[14px] font-bold tabular-nums">{kit}</div>
            <div className="flex justify-end"><Button variant="primary" onClick={() => { setKit(''); setKitOpen(false); }}>Done</Button></div>
          </div>
        ) : (
          <form className="space-y-3" onSubmit={async (e) => { e.preventDefault(); setBusy(true); try { setKit(await api.showKit(phrase)); } catch (err) { toast(message(err), 'error'); } finally { setBusy(false); setPhrase(''); } }}>
            <Input autoFocus type="password" value={phrase} onChange={(e) => setPhrase(e.target.value)} placeholder="Your phrase" className="font-mono" aria-label="Phrase" />
            <div className="flex justify-end"><Button type="submit" variant="primary" disabled={busy || !phrase}>{busy ? 'Checking…' : 'Show kit'}</Button></div>
          </form>
        )}
      </Dialog>

      <Dialog open={phraseOpen} onOpenChange={setPhraseOpen} title="Change phrase" description="Roll a new one in the Generator first. Use at least 6 words.">
        <form className="space-y-3" onSubmit={async (e) => { e.preventDefault(); setBusy(true); try { await api.changePhrase(phrase, next); toast('Phrase changed'); setPhraseOpen(false); } catch (err) { toast(message(err), 'error'); } finally { setBusy(false); } }}>
          <Field label="Current phrase"><Input autoFocus type="password" value={phrase} onChange={(e) => setPhrase(e.target.value)} className="font-mono" aria-label="Current phrase" /></Field>
          <Field label="New phrase"><Input value={next} onChange={(e) => setNext(e.target.value)} className="font-mono" aria-label="New phrase" /></Field>
          <div className="flex justify-end"><Button type="submit" variant="primary" disabled={busy || !phrase || next.trim().split(/\s+/).length < 6}>{busy ? 'Changing…' : 'Change phrase'}</Button></div>
        </form>
      </Dialog>
      <RecoverDialog open={recoverOpen} onOpenChange={setRecoverOpen} />
    </PageFrame>
  );
}
