import { Eye, EyeOff, KeyRound, Plus, Sparkles, TriangleAlert, X } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { DEFAULT_WORDS, RecipeEditor } from '@/components/recipe';
import { Button, Dialog, Field, Input, Pill, Switch, Textarea } from '@/components/ui';
import { api, bitsText, strength, type Entry, type Field as F, type Recipe } from '@/lib/api';
import { cn, message } from '@/lib/utils';
import { useToast } from '@/lib/toast';

/** One row of the details list: any key, any value. */
interface Row { key: string; value: string; secret: boolean }

type Mode = 'talus' | 'own';

interface Draft { title: string; site: string; rows: Row[]; notes: string; tags: string; recipe: Recipe; mode: Mode; password: string }

/** Keys offered in the combobox. Any other key can be typed. */
const KEYS = ['Username', 'Email', 'URL', 'Phone', 'PIN', 'Recovery code', 'Backup codes', 'Security question', 'Security answer', 'Account number', 'Customer ID', 'License key', '2FA device', 'Backup email'];
/** Keys whose values are hidden by default. */
const SECRET_KEYS = ['pin', 'recovery code', 'backup codes', 'security answer', 'license key', 'cvv', 'secret'];
const LOGIN_KEYS = ['username', 'login', 'user', 'user name', 'account'];
const EMAIL_KEYS = ['email', 'e-mail', 'mail'];
const URL_KEYS = ['url', 'website', 'link', 'address'];

const norm = (k: string) => k.trim().toLowerCase();
/** What a key maps to in the entry: the login (which builds the password), the email, the URL, or a custom field. */
function role(rows: Row[], i: number): 'login' | 'email' | 'url' | 'field' {
  const k = norm(rows[i]!.key);
  for (const [r, keys] of [['login', LOGIN_KEYS], ['email', EMAIL_KEYS], ['url', URL_KEYS]] as const) {
    // Only the first row with such a key is the login / email / URL; later ones are plain fields.
    if (keys.includes(k) && rows.findIndex((x) => keys.includes(norm(x.key))) === i) return r;
  }
  return 'field';
}

const blank = (recipe: Recipe): Draft => ({
  title: '', site: '', notes: '', tags: '', recipe, mode: 'talus', password: '',
  rows: [{ key: 'Username', value: '', secret: false }, { key: 'Email', value: '', secret: false }, { key: 'URL', value: '', secret: false }],
});

function fromEntry(e: Entry): Draft {
  const rows: Row[] = [];
  if (e.login || !e.email) rows.push({ key: 'Username', value: e.login, secret: false });
  if (e.email) rows.push({ key: 'Email', value: e.email, secret: false });
  if (e.url) rows.push({ key: 'URL', value: e.url, secret: false });
  for (const f of e.fields) rows.push({ key: f.name, value: f.value, secret: f.secret });
  return { title: e.title, site: e.site, rows, notes: e.notes, tags: e.tags.join(', '), recipe: e.recipe, mode: e.imported ? 'own' : 'talus', password: '' };
}

/** The entry fields a draft saves to. */
function split(rows: Row[]) {
  const out = { login: '', email: '', url: '', fields: [] as F[] };
  rows.forEach((r, i) => {
    const kind = role(rows, i);
    if (kind === 'field') {
      if (r.key.trim() || r.value) out.fields.push({ name: r.key.trim(), value: r.value, secret: r.secret });
    } else out[kind] = r.value.trim();
  });
  return out;
}

/** "https://www.github.com/login" → "github.com". */
export function siteOf(url: string) {
  try {
    return new URL(url.includes('://') ? url : `https://${url}`).hostname.replace(/^www\./, '');
  } catch {
    return '';
  }
}

/** Rough strength of a typed password: length × log2 of the character kinds used. */
function typedBits(pw: string) {
  const n = (/[a-z]/.test(pw) ? 26 : 0) + (/[A-Z]/.test(pw) ? 26 : 0) + (/[0-9]/.test(pw) ? 10 : 0) + (/[^a-zA-Z0-9]/.test(pw) ? 33 : 0);
  return n ? pw.length * Math.log2(n) : 0;
}

function Segment({ value, onChange }: { value: Mode; onChange(m: Mode): void }) {
  return (
    <div className="flex items-center gap-1 rounded-md bg-muted p-0.5 text-[13px]" role="tablist" aria-label="Password source">
      {([['talus', 'Talus makes it', Sparkles], ['own', 'I have one', KeyRound]] as const).map(([m, label, Icon]) => (
        <button key={m} type="button" role="tab" aria-selected={value === m} onClick={() => onChange(m)}
          className={cn('flex h-7 flex-1 items-center justify-center gap-1.5 rounded', value === m ? 'bg-card font-medium shadow-xs' : 'text-muted-foreground hover:text-foreground')}>
          <Icon className="size-3.5" /> {label}
        </button>
      ))}
    </div>
  );
}

export function EntryForm({ open, onOpenChange, entry, onSaved }: { open: boolean; onOpenChange(v: boolean): void; entry: Entry | null; onSaved(e: Entry): void }) {
  const toast = useToast();
  const [d, setD] = useState<Draft>(blank(DEFAULT_WORDS));
  const [preview, setPreview] = useState<{ password: string; bits: number } | null>(null);
  const [previewErr, setPreviewErr] = useState('');
  const [showPw, setShowPw] = useState(false);
  const [busy, setBusy] = useState(false);
  // State updates land after the next render, so a fast double click would pass a `busy` check twice.
  const saving = useRef(false);

  useEffect(() => {
    if (!open) return;
    setShowPw(false);
    if (entry) {
      setD(fromEntry(entry));
      return;
    }
    // Reset now, then only fill in the default recipe: replacing the whole draft when settings arrive wiped what
    // the user had already typed.
    setD(blank(DEFAULT_WORDS));
    let live = true;
    void api.getSettings().then((s) => { if (live) setD((p) => ({ ...p, recipe: s.default_recipe })); });
    return () => { live = false; };
  }, [open, entry]);

  const parts = split(d.rows);
  useEffect(() => {
    if (!open || !d.site.trim() || d.mode !== 'talus') {
      setPreview(null);
      setPreviewErr('');
      return;
    }
    // Ignore answers to older inputs: only the latest request may set the preview.
    let live = true;
    const t = setTimeout(() => {
      api.previewPassword(d.site, parts.login, entry?.counter ?? 0, d.recipe).then(
        (p) => { if (live) { setPreview(p); setPreviewErr(''); } },
        (e) => { if (live) { setPreview(null); setPreviewErr(message(e)); } },
      );
    }, 150);
    return () => { live = false; clearTimeout(t); };
  }, [open, d.site, parts.login, d.recipe, d.mode, entry?.counter]);

  const setRow = (i: number, r: Partial<Row>) => setD((p) => ({ ...p, rows: p.rows.map((x, j) => (j === i ? { ...x, ...r } : x)) }));
  const fillSite = () => setD((p) => (p.site.trim() || !split(p.rows).url ? p : { ...p, site: siteOf(split(p.rows).url) }));

  const usesOwn = !!entry?.imported;
  const changesRebuilt = entry && !usesOwn && d.mode === 'talus'
    && (d.site.trim().toLowerCase() !== entry.site.toLowerCase() || parts.login.toLowerCase() !== entry.login.toLowerCase() || JSON.stringify(d.recipe) !== JSON.stringify(entry.recipe));
  const missingOwn = d.mode === 'own' && !usesOwn && !d.password;
  const unnamed = d.rows.some((r, i) => role(d.rows, i) === 'field' && !r.key.trim() && r.value);

  const save = async () => {
    if (saving.current) return;
    saving.current = true;
    setBusy(true);
    try {
      const saved = await api.saveEntry(entry?.id ?? null, {
        title: d.title, site: d.site, login: parts.login, email: parts.email, url: parts.url, notes: d.notes,
        tags: d.tags.split(',').map((t) => t.trim()).filter(Boolean), fields: parts.fields, recipe: d.recipe,
        ...(d.mode === 'own' && d.password ? { password: d.password } : {}),
      });
      toast(entry ? 'Entry saved' : 'Entry added');
      onSaved(saved);
      onOpenChange(false);
    } catch (e) {
      toast(message(e), 'error');
    } finally {
      saving.current = false;
      setBusy(false);
    }
  };

  const st = strength(preview?.bits ?? 0);
  const ownBits = typedBits(d.password);
  const ownSt = strength(ownBits);
  return (
    <Dialog open={open} onOpenChange={onOpenChange} title={entry ? `Edit ${entry.title}` : 'New entry'} width={660}
      description="Name the login, add any details, then choose where the password comes from.">
      <form className="space-y-3" onSubmit={(e) => { e.preventDefault(); void save(); }}>
        <div className="grid grid-cols-2 gap-3">
          <Field label="Name">
            <Input autoFocus value={d.title} onChange={(e) => setD({ ...d, title: e.target.value })} placeholder={d.site || 'GitHub'} aria-label="Title" />
          </Field>
          <Field label="Site" hint={d.mode === 'talus' && !usesOwn ? 'Builds the password, with the username' : 'Where this login is used'}>
            <Input value={d.site} onChange={(e) => setD({ ...d, site: e.target.value })} placeholder="github.com" aria-label="Site" />
          </Field>
        </div>

        <div className="space-y-1.5">
          <div className="flex items-center text-[12px] font-medium text-muted-foreground">
            <span className="flex-1">Details</span>
            <Button size="sm" variant="ghost" onClick={() => setD({ ...d, rows: [...d.rows, { key: '', value: '', secret: false }] })}><Plus /> Add detail</Button>
          </div>
          <datalist id="talus-keys">{KEYS.map((k) => <option key={k} value={k} />)}</datalist>
          {d.rows.map((r, i) => {
            const kind = role(d.rows, i);
            return (
              <div key={i} className="flex items-center gap-2">
                <Input list="talus-keys" value={r.key} aria-label="Detail name" placeholder="Name: pick or type"
                  onChange={(e) => {
                    const key = e.target.value;
                    // A key that is usually secret hides its value, unless the user already chose otherwise.
                    setRow(i, { key, secret: r.value ? r.secret : SECRET_KEYS.includes(norm(key)) || r.secret });
                  }}
                  className="w-44 shrink-0" />
                <Input type={r.secret && kind === 'field' ? 'password' : 'text'} value={r.value} aria-label="Detail value"
                  placeholder={kind === 'login' ? 'mara-quill' : kind === 'email' ? 'name@example.org' : kind === 'url' ? 'https://github.com/login' : 'Value'}
                  onChange={(e) => setRow(i, { value: e.target.value })}
                  onBlur={kind === 'url' ? fillSite : undefined}
                  className="min-w-0 flex-1" />
                <div className="flex w-[92px] shrink-0 items-center gap-1.5 text-[12px] text-muted-foreground">
                  {kind === 'field' ? (
                    <label className="flex items-center gap-1.5"><Switch checked={r.secret} onChange={(secret) => setRow(i, { secret })} label={`Secret ${r.key || 'detail'}`} /> Secret</label>
                  ) : kind === 'login' && d.mode === 'talus' && !usesOwn ? (
                    <span title="The username builds the password, with the site">builds pw</span>
                  ) : null}
                </div>
                <Button variant="ghost" size="icon" aria-label={`Remove ${r.key || 'detail'}`} onClick={() => setD({ ...d, rows: d.rows.filter((_, j) => j !== i) })}><X /></Button>
              </div>
            );
          })}
          {unnamed && <div className="text-[12px] text-red">Give every detail with a value a name.</div>}
        </div>

        <div className="space-y-2 rounded-lg border border-border p-3">
          <div className="text-[12px] font-medium text-muted-foreground">Password</div>
          <Segment value={d.mode} onChange={(mode) => setD({ ...d, mode })} />
          {d.mode === 'talus' ? (
            usesOwn ? (
              <div className="flex gap-2 rounded-md bg-amber-soft px-2.5 py-2 text-[12.5px] text-amber">
                <TriangleAlert className="mt-0.5 size-3.5 shrink-0" />
                <span>This entry uses your own password. To move it to a Talus password, save, then use <b>Switch…</b> on the entry: it walks you through changing it on the site first.</span>
              </div>
            ) : (
              <>
                <p className="text-[12px] text-muted-foreground">Talus builds a strong password from the site, the username and this recipe, and rebuilds it whenever you copy it. It is never stored.</p>
                <RecipeEditor value={d.recipe} onChange={(recipe) => setD({ ...d, recipe })} />
                <div className="flex h-8 items-center gap-2 rounded-md bg-muted px-2.5">
                  <span className="min-w-0 flex-1 truncate font-mono text-[13px]" data-testid="preview">{preview?.password ?? <span className={previewErr ? 'text-red' : 'text-faint'}>{previewErr || 'Type a site to see the password'}</span>}</span>
                  {preview && <Pill tone={st.tone}>{st.label}</Pill>}
                  {preview && <span className="shrink-0 text-[11.5px] tabular-nums text-faint">{bitsText(preview.bits)}</span>}
                </div>
                {changesRebuilt && (
                  <div className="flex items-center gap-1.5 text-[12px] text-amber"><TriangleAlert className="size-3.5" /> This changes the password. Update it on the site after saving (the current one stays under Earlier passwords).</div>
                )}
              </>
            )
          ) : (
            <>
              <p className="text-[12px] text-muted-foreground">
                {usesOwn ? 'Your current password is stored, encrypted. Type a new one only to replace it (the old one stays under Earlier passwords).' : 'Type the password you already use. Talus keeps it encrypted; later you can move the site to a Talus password with Switch… on the entry.'}
              </p>
              <div className="flex items-center gap-2">
                <div className="relative min-w-0 flex-1">
                  <Input type={showPw ? 'text' : 'password'} value={d.password} onChange={(e) => setD({ ...d, password: e.target.value })} aria-label="Your password"
                    placeholder={usesOwn ? '•••••••• stored; type to replace' : 'Your current password'} className="pr-8 font-mono" autoComplete="off" />
                  <button type="button" onClick={() => setShowPw(!showPw)} className="absolute right-1.5 top-1.5 rounded p-0.5 text-faint hover:text-foreground" aria-label={showPw ? 'Hide password' : 'Show password'}>
                    {showPw ? <EyeOff className="size-3.5" /> : <Eye className="size-3.5" />}
                  </button>
                </div>
                {d.password && <Pill tone={ownSt.tone} title={`About ${Math.round(ownBits)} bits if random`}>{ownSt.label}</Pill>}
              </div>
              {entry && !usesOwn && d.password && (
                <div className="flex items-center gap-1.5 text-[12px] text-amber"><TriangleAlert className="size-3.5" /> This replaces the Talus password with yours (the Talus one stays under Earlier passwords).</div>
              )}
            </>
          )}
        </div>

        <div className="grid grid-cols-2 gap-3">
          <Field label="Tags" hint="Comma separated">
            <Input value={d.tags} onChange={(e) => setD({ ...d, tags: e.target.value })} placeholder="work, dev" aria-label="Tags" />
          </Field>
          <Field label="Notes">
            <Textarea value={d.notes} onChange={(e) => setD({ ...d, notes: e.target.value })} placeholder="2FA device, where the recovery codes are…" aria-label="Notes" className="min-h-8" />
          </Field>
        </div>

        <div className="flex justify-end gap-2">
          <Button onClick={() => onOpenChange(false)}>Cancel</Button>
          <Button type="submit" variant="primary" size="md" disabled={busy || !d.site.trim() || (d.mode === 'talus' && !usesOwn && !!previewErr) || missingOwn || unnamed}>{entry ? 'Save' : 'Add entry'}</Button>
        </div>
      </form>
    </Dialog>
  );
}
