import { open as openDialog } from '@tauri-apps/plugin-dialog';
import { ArchiveRestore, Check, Dices, FolderOpen, HardDriveDownload, ShieldAlert, Siren } from 'lucide-react';
import { useEffect, useState } from 'react';
import { Button, Dialog, Field, Input, Pill } from '@/components/ui';
import { api, type Settings } from '@/lib/api';
import { useApp } from '@/lib/store';
import { useToast } from '@/lib/toast';
import { message, relative } from '@/lib/utils';

const DAY = 86_400_000;

export function backupTone(last: string | null): { tone: 'green' | 'amber' | 'red'; text: string } {
  if (!last) return { tone: 'red', text: 'Never backed up' };
  const age = Date.now() - new Date(last).getTime();
  if (age > 7 * DAY) return { tone: 'amber', text: `Last backup ${relative(last)}` };
  return { tone: 'green', text: `Backed up ${relative(last)}` };
}

/** Backups block for Settings: status, folder, back up now, restore. */
export function Backups({ settings, onSettings, row: Row }: { settings: Settings; onSettings(s: Settings): void; row: (p: { title: string; text: string; children: React.ReactNode }) => React.ReactNode }) {
  const { version, refresh } = useApp();
  const toast = useToast();
  const [st, setSt] = useState<{ folder: string; custom: boolean; last: string | null } | null>(null);
  const [restorePath, setRestorePath] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    void api.backupStatus().then(setSt);
  }, [version]);
  if (!st) return null;
  const tone = backupTone(st.last);

  const chooseFolder = async () => {
    const dir = await openDialog({ directory: true, title: 'Folder for Talus backups (a USB drive or a synced folder is best)' });
    if (typeof dir === 'string') onSettings({ ...settings, backup_dir: dir });
  };
  const now = async () => {
    setBusy(true);
    try {
      await api.backupNow();
      refresh();
      toast('Backup written');
    } catch (e) {
      toast(message(e), 'error');
    } finally {
      setBusy(false);
    }
  };
  const pickRestore = async () => {
    const f = await openDialog({ title: 'Choose a Talus backup', filters: [{ name: 'Talus vault or backup', extensions: ['talus'] }] });
    if (typeof f === 'string') setRestorePath(f);
  };

  return (
    <>
      <Row title="Backups" text="A copy of the encrypted vault, written once a day while Talus is open. The newest 10 are kept.">
        <Pill tone={tone.tone}>{tone.text}</Pill>
        <Button disabled={busy} onClick={() => void now()}><HardDriveDownload /> Back up now</Button>
      </Row>
      <Row title="Backup folder" text={st.custom ? st.folder : `${st.folder} (next to the vault: choose a USB drive or a synced folder so a dead disk does not take both)`}>
        {st.custom && <Button variant="ghost" onClick={() => onSettings({ ...settings, backup_dir: null })}>Use default</Button>}
        <Button onClick={() => void chooseFolder()}><FolderOpen /> Choose…</Button>
      </Row>
      <Row title="Restore a backup" text="Replace the vault with a backup. The current vault is kept next to it, never deleted.">
        <Button onClick={() => void pickRestore()}><ArchiveRestore /> Restore…</Button>
      </Row>
      <Dialog open={!!restorePath} onOpenChange={(o) => !o && setRestorePath(null)} title="Restore this backup?" description={<>Talus locks, puts <span className="font-mono text-[12px]">{restorePath?.split(/[\\/]/).at(-1)}</span> in place of the vault, and keeps the current vault next to it. Unlock with the phrase the backup was made with.</>}>
        <div className="flex justify-end gap-2">
          <Button onClick={() => setRestorePath(null)}>Cancel</Button>
          <Button variant="primary" onClick={async () => { if (!restorePath) return; try { await api.restoreBackup(restorePath); setRestorePath(null); } catch (e) { toast(message(e), 'error'); } }}><ArchiveRestore /> Restore and lock</Button>
        </div>
      </Dialog>
    </>
  );
}

/** After a suspected compromise: new phrase, device key, data key and seed; all tokens revoked. */
export function RecoverDialog({ open, onOpenChange }: { open: boolean; onOpenChange(v: boolean): void }) {
  const { refresh, go } = useApp();
  const toast = useToast();
  const [current, setCurrent] = useState('');
  const [next, setNext] = useState('');
  const [sure, setSure] = useState(false);
  const [busy, setBusy] = useState(false);
  const [kit, setKit] = useState('');
  const [check, setCheck] = useState('');
  useEffect(() => {
    if (open) { setCurrent(''); setNext(''); setSure(false); setKit(''); setCheck(''); }
  }, [open]);
  const roll = async () => setNext((await api.diceGenerate(7)).words.map((w) => w.word).join(' '));
  const go2 = async () => {
    setBusy(true);
    try {
      setKit(await api.recoverKeys(current, next));
      setCurrent('');
      refresh();
    } catch (e) {
      toast(message(e), 'error');
    } finally {
      setBusy(false);
    }
  };
  const last = kit.split('-').at(-1) ?? '';
  // Once the new kit is shown, only "Go to To switch" closes: Escape or the X closed it before it was confirmed.
  return (
    <Dialog open={open} onOpenChange={(o) => { if (!kit || o) onOpenChange(o); }} closable={!kit} title={kit ? 'New keys are in place' : 'Recover from a compromise'} width={560}
      description={kit ? undefined : 'Use this if malware may have run on this computer, or your phrase or recovery kit may have been seen.'}>
      {kit ? (
        <div className="space-y-3">
          <p className="text-[13px] text-muted-foreground">This is your <b className="text-foreground">new recovery kit</b>. The old phrase and the old kit no longer open the vault. Write this down with your new phrase.</p>
          <div className="rounded-lg border border-border bg-muted px-4 py-3 text-center font-mono text-[15px] font-bold tracking-wide tabular-nums">{kit}</div>
          <Field label="Type the last group to confirm you wrote it down">
            <Input value={check} onChange={(e) => setCheck(e.target.value)} className="w-32 font-mono uppercase" maxLength={4} aria-label="Last group" />
          </Field>
          <p className="text-[12.5px] text-muted-foreground">Next: every entry is in <b className="text-foreground">To switch</b>. Logins keep working with their current passwords; change each site to its new Talus password when you can.</p>
          <div className="flex justify-end">
            <Button variant="primary" disabled={check.toUpperCase() !== last} onClick={() => { onOpenChange(false); go({ page: 'entries', imported: true }); }}><Check /> Go to To switch</Button>
          </div>
        </div>
      ) : (
        <form className="space-y-3" onSubmit={(e) => { e.preventDefault(); void go2(); }}>
          <ul className="space-y-1 text-[12.5px]">
            {['A new phrase, device key, data key and seed replace the old ones.', 'Every agent token is revoked.', 'Logins keep their current passwords until you switch each site, so nothing breaks today.', 'Back up afterwards: older backups still open with the old phrase and kit.'].map((t) => (
              <li key={t} className="flex gap-2"><ShieldAlert className="mt-0.5 size-3.5 shrink-0 text-amber" />{t}</li>
            ))}
          </ul>
          <Field label="Current phrase"><Input autoFocus type="password" value={current} onChange={(e) => setCurrent(e.target.value)} className="font-mono" aria-label="Current phrase" /></Field>
          <Field label="New phrase" hint="At least 6 words. Write it down before you continue.">
            {/* Input on its own line: next to the button a 7-word phrase was cut off, and it must be written down whole. */}
            <div className="flex flex-col items-start gap-2">
              <Input value={next} onChange={(e) => setNext(e.target.value)} className="w-full font-mono" aria-label="New phrase" />
              <Button onClick={() => void roll()}><Dices /> Roll 7 words</Button>
            </div>
          </Field>
          <label className="flex items-center gap-2 text-[13px]"><input type="checkbox" checked={sure} onChange={(e) => setSure(e.target.checked)} className="accent-[var(--signal)]" /> I wrote down the new phrase</label>
          <div className="flex justify-end gap-2">
            <Button onClick={() => onOpenChange(false)}>Cancel</Button>
            <Button type="submit" variant="danger" disabled={busy || !sure || !current || next.trim().split(/\s+/).length < 6}><Siren /> {busy ? 'Replacing keys…' : 'Replace all keys'}</Button>
          </div>
        </form>
      )}
    </Dialog>
  );
}
