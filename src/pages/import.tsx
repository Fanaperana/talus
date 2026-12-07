import { ArrowRightLeft, Check, Copy, ExternalLink, FileUp, KeyRound, ShieldAlert, Trash2 } from 'lucide-react';
import { openUrl } from '@tauri-apps/plugin-opener';
import { useEffect, useRef, useState } from 'react';
import { Button, Dialog } from '@/components/ui';
import { api, type Entry, type ImportPreview, type ImportResult } from '@/lib/api';
import { useToast } from '@/lib/toast';
import { cn, message, plural } from '@/lib/utils';

function Steps({ items }: { items: React.ReactNode[] }) {
  return (
    <ol className="space-y-1.5 text-[13px]">
      {items.map((t, i) => (
        <li key={i} className="flex gap-2">
          <span className="flex size-5 shrink-0 items-center justify-center rounded bg-muted font-heading text-[11px] font-bold tabular-nums text-muted-foreground">{i + 1}</span>
          <span className="pt-px">{t}</span>
        </li>
      ))}
    </ol>
  );
}

/** Import a Google Passwords / Chrome CSV export. The file is read here and sent to the core; nothing else keeps it. */
export function ImportDialog({ open, onOpenChange, onDone }: { open: boolean; onOpenChange(v: boolean): void; onDone(r: ImportResult): void }) {
  const toast = useToast();
  const [csv, setCsv] = useState('');
  const [fileName, setFileName] = useState('');
  const [preview, setPreview] = useState<ImportPreview | null>(null);
  const [result, setResult] = useState<ImportResult | null>(null);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState('');
  const [drag, setDrag] = useState(false);
  const input = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (!open) {
      // Drop the file contents from memory as soon as the dialog closes.
      setCsv('');
      setFileName('');
      setPreview(null);
      setResult(null);
      setErr('');
    }
  }, [open]);

  const read = async (f: File | undefined) => {
    if (!f) return;
    setErr('');
    try {
      const text = await f.text();
      const p = await api.importPreview(text);
      setCsv(text);
      setFileName(f.name);
      setPreview(p);
    } catch (e) {
      setErr(message(e));
      setCsv('');
      setFileName(f.name);
      setPreview(null);
    }
  };

  const commit = async () => {
    setBusy(true);
    try {
      const r = await api.importCommit(csv);
      setCsv('');
      setResult(r);
      onDone(r);
    } catch (e) {
      toast(message(e), 'error');
    } finally {
      setBusy(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange} title={result ? 'Import done' : 'Import from Google Passwords'} width={600}
      description={result ? undefined : 'Your logins come in with their current passwords. Switch each site to a Talus password when you next use it.'}>
      {result ? (
        <div className="space-y-3">
          <div className="grid grid-cols-3 gap-2 text-center">
            {[[result.added, 'added', 'text-green'], [result.duplicates, 'already here', 'text-muted-foreground'], [result.skipped, 'skipped', result.skipped ? 'text-amber' : 'text-muted-foreground']].map(([n, l, tone]) => (
              <div key={l as string} className="rounded-lg border border-border bg-card p-3">
                <div className={cn('font-heading text-[20px] font-bold tabular-nums', tone as string)}>{n}</div>
                <div className="text-[12px] text-muted-foreground">{l}</div>
              </div>
            ))}
          </div>
          {preview && preview.without_password > 0 && (
            <div className="text-[12px] text-muted-foreground">{plural(preview.without_password, 'login')} without a password left out.</div>
          )}
          <div className="flex gap-2 rounded-lg bg-red-soft px-3 py-2.5 text-[12.5px] text-red">
            <Trash2 className="mt-0.5 size-3.5 shrink-0" />
            <span><b>Delete the CSV file now</b> ({fileName}) and empty the Recycle Bin. It holds every password in plain text. Talus has not kept a copy.</span>
          </div>
          <div className="flex justify-end"><Button variant="primary" onClick={() => onOpenChange(false)}><Check /> Done</Button></div>
        </div>
      ) : (
        <div className="space-y-3">
          <Steps items={[
            <>Open <b>passwords.google.com</b> (or Chrome: Settings → Passwords and autofill → Google Password Manager).</>,
            <>Go to <b>Settings → Export passwords</b>, confirm, and save the CSV file.</>,
            <>Choose the file below. It is read on this computer only.</>,
          ]} />
          <button
            type="button"
            onClick={() => input.current?.click()}
            onDragOver={(e) => { e.preventDefault(); setDrag(true); }}
            onDragLeave={() => setDrag(false)}
            onDrop={(e) => { e.preventDefault(); setDrag(false); void read(e.dataTransfer.files[0]); }}
            className={cn('flex h-20 w-full flex-col items-center justify-center gap-1 rounded-lg border border-dashed text-[13px] transition-colors', drag ? 'border-signal bg-signal-soft' : 'border-border hover:bg-hover')}
          >
            <FileUp className="size-5 text-faint" />
            {fileName ? <span className="font-medium">{fileName}</span> : <span className="text-muted-foreground">Choose or drop <b>Google Passwords.csv</b></span>}
          </button>
          <input ref={input} type="file" accept=".csv,text/csv" className="hidden" aria-label="CSV file" onChange={(e) => { void read(e.target.files?.[0]); e.target.value = ''; }} />
          {err && <div className="rounded-md bg-red-soft px-2.5 py-1.5 text-[12.5px] text-red">{err}</div>}
          {preview && (
            <>
              <div className="text-[12px] text-muted-foreground">
                <b className="text-foreground tabular-nums">{plural(preview.rows.length, 'login')}</b> found
                {preview.without_password > 0 && <>, {preview.without_password} without a password left out</>}. Logins already in Talus (same site and username) are skipped.
              </div>
              <div className="max-h-52 overflow-y-auto rounded-lg border border-border">
                {preview.rows.map((r, i) => (
                  <div key={i} className="flex h-8 items-center gap-3 border-b border-border px-3 text-[13px] last:border-b-0">
                    <KeyRound className="size-3.5 shrink-0 text-amber" />
                    <span className="w-44 shrink-0 truncate">{r.title}</span>
                    <span className="w-44 shrink-0 truncate text-muted-foreground">{r.site}</span>
                    <span className="min-w-0 flex-1 truncate text-muted-foreground">{r.login}</span>
                  </div>
                ))}
              </div>
            </>
          )}
          <div className="flex justify-end gap-2">
            <Button onClick={() => onOpenChange(false)}>Cancel</Button>
            <Button variant="primary" disabled={!preview || preview.rows.length === 0 || busy} onClick={() => void commit()}>
              {busy ? 'Importing…' : preview ? `Import ${plural(preview.rows.length, 'login')}` : 'Import'}
            </Button>
          </div>
        </div>
      )}
    </Dialog>
  );
}

/** Walk the user through changing one imported password to its Talus password. */
export function SwitchDialog({ entry, open, onOpenChange, onDone }: { entry: Entry; open: boolean; onOpenChange(v: boolean): void; onDone(): void }) {
  const toast = useToast();
  const [copiedNew, setCopiedNew] = useState(false);
  useEffect(() => {
    if (open) setCopiedNew(false);
  }, [open]);
  const copyOld = () => api.copyPassword(entry.id).then((s) => toast(`Current password copied. Clears in ${s} s`), (e: unknown) => toast(message(e), 'error'));
  const copyNew = () => api.copyRebuilt(entry.id).then((s) => { setCopiedNew(true); toast(`New password copied. Clears in ${s} s`); }, (e: unknown) => toast(message(e), 'error'));
  const done = async () => {
    try {
      await api.switchToRebuilt(entry.id);
      toast(`${entry.title} now uses its Talus password`);
      onOpenChange(false);
      onDone();
    } catch (e) {
      toast(message(e), 'error');
    }
  };
  return (
    <Dialog open={open} onOpenChange={onOpenChange} title={`Switch ${entry.title} to a Talus password`} width={520}
      description="Afterwards Talus forgets the imported password and rebuilds this one when you need it.">
      <div className="space-y-3">
        <Steps items={[
          <span className="flex flex-wrap items-center gap-2">Sign in to {entry.site} and open its change-password page.
            {entry.url && /^https?:\/\//i.test(entry.url) && <button type="button" onClick={() => void openUrl(entry.url)} className="inline-flex items-center gap-1 text-blue hover:underline"><ExternalLink className="size-3" /> Open site</button>}</span>,
          <span className="flex flex-wrap items-center gap-2">Paste the current password where it asks for it. <Button size="sm" onClick={() => void copyOld()}><Copy /> Copy current</Button></span>,
          <span className="flex flex-wrap items-center gap-2">Paste the new password and save on the site. <Button size="sm" variant={copiedNew ? 'default' : 'primary'} onClick={() => void copyNew()}><Copy /> Copy new</Button></span>,
        ]} />
        <div className="flex gap-2 rounded-lg bg-amber-soft px-3 py-2 text-[12.5px] text-amber">
          <ShieldAlert className="mt-0.5 size-3.5 shrink-0" />
          Only confirm after the site accepted the new password. Until then, keep using the current one.
        </div>
        <div className="flex justify-end gap-2">
          <Button onClick={() => onOpenChange(false)}>Not now</Button>
          <Button variant="primary" disabled={!copiedNew} onClick={() => void done()}><ArrowRightLeft /> I changed it on the site</Button>
        </div>
      </div>
    </Dialog>
  );
}
