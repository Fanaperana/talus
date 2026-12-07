import { ArrowRightLeft, AtSign, History, Undo2, CalendarClock, Copy, Eye, EyeOff, Globe, Hash, KeyRound, Link, ListPlus, NotebookText, Pencil, Plus, RotateCw, ShieldCheck, Trash2, Type, User } from 'lucide-react';
import { openUrl } from '@tauri-apps/plugin-opener';
import { useCallback, useEffect, useRef, useState } from 'react';
import { DataTable, PeekPanel, type Column } from '@/components/data-table';
import { recipeBits, recipeText } from '@/components/recipe';
import { PageFrame, Stat } from '@/components/shell';
import { Button, Dialog, Input, Pill, Prop, SectionLabel, TagPill, Tip, toneText } from '@/components/ui';
import { api, bitsText, strength, type Entry, type EntrySummary } from '@/lib/api';
import { useApp } from '@/lib/store';
import { useToast } from '@/lib/toast';
import { cn, day, message, relative } from '@/lib/utils';
import { EntryForm } from './entry-form';
import { SwitchDialog } from './import';

/** A letter tile with a stable tint for an entry. */
function Avatar({ title }: { title: string }) {
  const tones = ['bg-blue-soft text-blue', 'bg-green-soft text-green', 'bg-purple-soft text-purple', 'bg-amber-soft text-amber', 'bg-teal-soft text-teal', 'bg-pink-soft text-pink'];
  let h = 0;
  for (const c of title) h = (h * 31 + c.charCodeAt(0)) | 0;
  return <span className={cn('flex size-5 shrink-0 items-center justify-center rounded font-heading text-[11px] font-bold uppercase', tones[Math.abs(h) % tones.length])}>{title.slice(0, 1) || '?'}</span>;
}

const REASON: Record<string, string> = { rotate: 'replaced by a new one', edit: 'changed by an edit', restore: 'replaced by a restore' };

const columns: Column<EntrySummary>[] = [
  { id: 'title', label: 'Name', icon: <Type />, width: 'minmax(220px,1fr)', render: (r) => <><Avatar title={r.title} /><span className="truncate">{r.title}</span>{r.title !== r.site && <span className="truncate text-[12px] text-faint">{r.site}</span>}</> },
  { id: 'login', label: 'Login', icon: <User />, width: '180px', wide: true, render: (r) => <span className="truncate text-muted-foreground">{r.login || r.email || '—'}</span> },
  { id: 'strength', label: 'Password', icon: <ShieldCheck />, width: '130px', render: (r) => { if (r.imported) return <Pill tone="amber" icon={ArrowRightLeft} title="Still uses its old password: switch it to a Talus password">To switch</Pill>; const s = strength(r.bits); return <Pill tone={s.tone} title={bitsText(r.bits)}>{s.label}</Pill>; } },
  { id: 'tags', label: 'Tags', icon: <Hash />, width: '170px', wide: true, render: (r) => r.tags.map((t) => <TagPill key={t} tag={t} />) },
  { id: 'used', label: 'Last used', icon: <CalendarClock />, width: '110px', wide: true, render: (r) => <span className="tabular-nums text-muted-foreground">{r.last_used ? relative(r.last_used) : 'Never'}</span> },
];

function CopyButton({ label, onCopy }: { label: string; onCopy(): void }) {
  return (
    <Tip label={label}>
      <Button variant="ghost" size="icon-sm" aria-label={label} onClick={onCopy}><Copy /></Button>
    </Tip>
  );
}

function Detail({ id, onEdit, onGone }: { id: string; onEdit(e: Entry): void; onGone(): void }) {
  const { version, refresh } = useApp();
  const toast = useToast();
  const [e, setE] = useState<Entry | null>(null);
  const [shown, setShown] = useState<string | null>(null);
  const [revealedFields, setRevealedFields] = useState<Set<string>>(new Set());
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [confirmRotate, setConfirmRotate] = useState(false);
  const [switching, setSwitching] = useState(false);
  const [restoring, setRestoring] = useState<number | null>(null);

  useEffect(() => {
    api.getEntry(id).then(setE, () => onGone());
    setShown(null);
    setRevealedFields(new Set());
  }, [id, version, onGone]);
  // Hide a revealed password after 30 s.
  useEffect(() => {
    if (!shown) return;
    const t = setTimeout(() => setShown(null), 30_000);
    return () => clearTimeout(t);
  }, [shown]);

  if (!e) return <div className="p-4 text-[13px] text-faint">Loading…</div>;
  const bits = recipeBits(e.recipe);
  const st = strength(bits);
  const copyPw = async () => {
    try {
      const s = await api.copyPassword(e.id);
      toast(`Password copied. Clears in ${s} s`);
      refresh();
    } catch (err) {
      toast(message(err), 'error');
    }
  };
  const plain = (text: string, what: string) => api.copyText(text).then(() => toast(`${what} copied`), (err: unknown) => toast(message(err), 'error'));

  return (
    <PeekPanel
      label={e.title}
      onClose={onGone}
      toolbar={<>
        <Tip label="Edit"><Button variant="ghost" size="icon-sm" aria-label="Edit" onClick={() => onEdit(e)}><Pencil /></Button></Tip>
        <Tip label="New password…"><Button variant="ghost" size="icon-sm" aria-label="New password" onClick={() => setConfirmRotate(true)}><RotateCw /></Button></Tip>
        <Tip label="Delete…"><Button variant="ghost" size="icon-sm" aria-label="Delete" onClick={() => setConfirmDelete(true)}><Trash2 /></Button></Tip>
      </>}
    >
      <div className="space-y-3 p-4">
        <div className="flex items-center gap-2.5">
          <span className="scale-150 origin-left"><Avatar title={e.title} /></span>
          <div className="ml-3 min-w-0">
            <div className="truncate font-heading text-[16px] font-bold">{e.title}</div>
            <div className="truncate text-[12.5px] text-muted-foreground">{e.site}</div>
          </div>
        </div>

        {e.imported && (
          <div className="flex items-center gap-2.5 rounded-lg bg-amber-soft px-3 py-2 text-[12.5px] text-amber">
            <ArrowRightLeft className="size-4 shrink-0" />
            <span className="min-w-0 flex-1">This entry still uses its old password (imported, or from before a key recovery). Talus keeps it until you switch the site.</span>
            <Button size="sm" onClick={() => setSwitching(true)}>Switch…</Button>
          </div>
        )}
        <div className="rounded-lg border border-border bg-card p-3 shadow-xs">
          <div className="flex items-center gap-2">
            <KeyRound className="size-4 text-signal" />
            <span className={cn('min-w-0 flex-1 truncate font-mono text-[14px] tabular-nums', !shown && 'tracking-widest text-faint')} data-testid="password">{shown ?? '••••••••••••••••'}</span>
            <Tip label={shown ? 'Hide' : 'Show for 30 s'}>
              <Button variant="ghost" size="icon-sm" aria-label={shown ? 'Hide password' : 'Show password'} onClick={async () => setShown(shown ? null : await api.revealPassword(e.id).catch(() => null))}>
                {shown ? <EyeOff /> : <Eye />}
              </Button>
            </Tip>
            <Button variant="primary" onClick={() => void copyPw()}><Copy /> Copy</Button>
          </div>
          <div className="mt-2 flex items-center gap-2 text-[11.5px] text-faint">
            {e.imported ? <span>Old password · after the switch: {recipeText(e.recipe)}</span> : <><span>{recipeText(e.recipe)}</span><span>·</span><span className="tabular-nums">{bitsText(bits)}</span></>}
          </div>
        </div>

        <div className="grid grid-cols-3 gap-2">
          {e.imported ? <Stat icon={ArrowRightLeft} label="Old password" value="To switch" tone="text-amber" onClick={() => setSwitching(true)} /> : <Stat icon={ShieldCheck} label={st.label} value={<span className="tabular-nums">{Math.round(bits)} bits</span>} tone={toneText[st.tone]} />}
          <Stat icon={RotateCw} label="Version" value={e.counter + 1} />
          <Stat icon={CalendarClock} label="Changed" value={relative(e.password_changed_at)} />
        </div>

        <SectionLabel>Details</SectionLabel>
        <Prop icon={Globe} label="Site">{e.site}</Prop>
        <Prop icon={User} label="Login">{e.login ? <><span className="truncate">{e.login}</span><CopyButton label="Copy login" onCopy={() => void plain(e.login, 'Login')} /></> : <span className="text-faint">Empty</span>}</Prop>
        <Prop icon={AtSign} label="Email">{e.email ? <><span className="truncate">{e.email}</span><CopyButton label="Copy email" onCopy={() => void plain(e.email, 'Email')} /></> : <span className="text-faint">Empty</span>}</Prop>
        <Prop icon={Link} label="URL">{e.url ? (/^https?:\/\//i.test(e.url) ? <button type="button" onClick={() => void openUrl(e.url)} className="truncate text-blue hover:underline" title={`Open ${e.url}`}>{e.url}</button> : <span className="truncate" title={e.url}>{e.url}</span>) : <span className="text-faint">Empty</span>}</Prop>
        <Prop icon={Hash} label="Tags">{e.tags.length ? e.tags.map((t) => <TagPill key={t} tag={t} />) : <span className="text-faint">Empty</span>}</Prop>
        <Prop icon={CalendarClock} label="Created">{day(e.created_at)}</Prop>
        {e.fields.length > 0 && <SectionLabel>Custom fields</SectionLabel>}
        {e.fields.map((f) => (
          <Prop key={f.name} icon={f.secret ? KeyRound : ListPlus} label={f.name}>
            <span className={cn('min-w-0 truncate', f.secret && !revealedFields.has(f.name) && 'tracking-widest text-faint')}>{f.secret && !revealedFields.has(f.name) ? '••••••••' : f.value}</span>
            {f.secret && (
              <Button variant="ghost" size="icon-sm" aria-label={`Show ${f.name}`} onClick={() => setRevealedFields((s) => { const n = new Set(s); if (n.has(f.name)) n.delete(f.name); else n.add(f.name); return n; })}>
                {revealedFields.has(f.name) ? <EyeOff /> : <Eye />}
              </Button>
            )}
            <CopyButton label={`Copy ${f.name}`} onCopy={() => api.copyField(e.id, f.name).then((s) => toast(s ? `${f.name} copied. Clears in ${s} s` : `${f.name} copied`), (err: unknown) => toast(message(err), 'error'))} />
          </Prop>
        ))}
        {e.history.length > 0 && (
          <>
            <SectionLabel right={<button type="button" className="text-[11.5px] text-faint hover:text-red" onClick={() => api.forgetHistory(e.id).then(() => { refresh(); toast('Earlier passwords erased'); }, (err: unknown) => toast(message(err), 'error'))}>Forget all</button>}>Earlier passwords</SectionLabel>
            <div className="overflow-hidden rounded-lg border border-border">
              {e.history.map((h, i) => (
                <div key={i} className="flex h-8 items-center gap-2 border-b border-border px-2.5 text-[12.5px] last:border-b-0">
                  <History className="size-3.5 shrink-0 text-faint" />
                  <span className="min-w-0 flex-1 truncate">
                    {h.was_imported ? 'Old password' : `Version ${h.counter + 1}`}
                    <span className="text-muted-foreground"> · {REASON[h.reason] ?? h.reason} by {h.by.startsWith('agent:') ? h.by.slice(6) : 'you'} · {relative(h.until)}</span>
                  </span>
                  <CopyButton label="Copy this earlier password" onCopy={() => api.copyPrevious(e.id, i).then((s) => toast(`Earlier password copied. Clears in ${s} s`), (err: unknown) => toast(message(err), 'error'))} />
                  <Button size="sm" variant="ghost" onClick={() => setRestoring(i)}><Undo2 /> Restore…</Button>
                </div>
              ))}
            </div>
          </>
        )}
        {e.notes && (
          <>
            <SectionLabel>Notes</SectionLabel>
            <div className="flex gap-2 rounded-lg bg-muted px-3 py-2 text-[12.5px] leading-relaxed whitespace-pre-wrap"><NotebookText className="mt-0.5 size-3.5 shrink-0 text-faint" />{e.notes}</div>
          </>
        )}
      </div>

      <Dialog open={restoring !== null} onOpenChange={(o) => !o && setRestoring(null)} title="Make this password current again?" description={<>Use this when a change was a mistake and the site still has the earlier password. The current password of <b>{e.title}</b> moves to Earlier passwords, so you can undo this too.</>}>
        <div className="flex justify-end gap-2">
          <Button onClick={() => setRestoring(null)}>Cancel</Button>
          <Button variant="primary" onClick={async () => { if (restoring === null) return; try { await api.restorePassword(e.id, restoring); setRestoring(null); refresh(); toast('Earlier password restored'); } catch (err) { toast(message(err), 'error'); } }}><Undo2 /> Restore</Button>
        </div>
      </Dialog>
      <SwitchDialog entry={e} open={switching} onOpenChange={setSwitching} onDone={refresh} />
      <Dialog open={confirmRotate} onOpenChange={setConfirmRotate} title="Make a new password?" description={<>Change it on the site right after, using the new one. The current password of <b>{e.title}</b> stays under Earlier passwords, so you can undo this.</>}>
        <div className="flex justify-end gap-2">
          <Button onClick={() => setConfirmRotate(false)}>Cancel</Button>
          <Button variant="primary" onClick={async () => { try { await api.rotatePassword(e.id); setConfirmRotate(false); refresh(); toast('New password ready'); } catch (err) { toast(message(err), 'error'); } }}><RotateCw /> New password</Button>
        </div>
      </Dialog>
      <Dialog open={confirmDelete} onOpenChange={setConfirmDelete} title={`Delete ${e.title}?`} description="The entry and its details are removed. Its password can be rebuilt only if you add the same site, login and recipe again.">
        <div className="flex justify-end gap-2">
          <Button onClick={() => setConfirmDelete(false)}>Cancel</Button>
          <Button variant="danger" onClick={async () => { try { await api.deleteEntry(e.id); setConfirmDelete(false); onGone(); refresh(); toast('Entry deleted'); } catch (err) { toast(message(err), 'error'); } }}><Trash2 /> Delete</Button>
        </div>
      </Dialog>
    </PeekPanel>
  );
}

export function Entries({ tag, imported, addSignal, onImport }: { tag?: string; imported?: boolean; addSignal: number; onImport(): void }) {
  const { version, refresh } = useApp();
  const [rows, setRows] = useState<EntrySummary[]>([]);
  const [loaded, setLoaded] = useState(false);
  const [query, setQuery] = useState('');
  const [peek, setPeek] = useState<string | undefined>();
  const [form, setForm] = useState<{ open: boolean; entry: Entry | null }>({ open: false, entry: null });
  const search = useRef<HTMLInputElement>(null);

  useEffect(() => {
    api.listEntries(query, tag).then((r) => { setRows(imported ? r.filter((x) => x.imported) : r); setLoaded(true); }, () => setLoaded(true));
  }, [query, tag, imported, version]);
  useEffect(() => {
    if (addSignal) setForm({ open: true, entry: null });
  }, [addSignal]);
  const close = useCallback(() => setPeek(undefined), []);

  return (
    <PageFrame
      title={<span className="flex items-center gap-2">{imported ? 'To switch' : tag ? `#${tag}` : 'All entries'}<span className="text-[12px] font-normal tabular-nums text-faint">{rows.length}</span></span>}
      actions={<>
        <Input ref={search} value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Filter…" className="w-56" aria-label="Filter entries" />
        <Button variant="primary" onClick={() => setForm({ open: true, entry: null })}><Plus /> New entry</Button>
      </>}
      side={peek && <Detail id={peek} onGone={close} onEdit={(entry) => setForm({ open: true, entry })} />}
    >
      {loaded && (
        <DataTable
          label="Entries"
          rows={rows}
          columns={columns}
          peek={peek}
          onPeek={setPeek}
          searchRef={search}
          emptyIcon={KeyRound}
          emptyTitle={imported ? 'Nothing left to switch' : query || tag ? 'Nothing matches' : 'No entries yet'}
          emptyText={imported ? 'Every imported login now uses its Talus password.' : query || tag ? 'Try fewer words or another tag.' : <>Press New entry. Give it a site and a login, and Talus builds the password. Or <button type="button" className="text-blue hover:underline" onClick={onImport}>import from Google Passwords</button>.</>}
        />
      )}
      <EntryForm open={form.open} onOpenChange={(open) => setForm({ ...form, open })} entry={form.entry} onSaved={(e) => { refresh(); setPeek(e.id); }} />
    </PageFrame>
  );
}
