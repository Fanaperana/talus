import { Plus, TriangleAlert, X } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { DEFAULT_WORDS, RecipeEditor } from '@/components/recipe';
import { Button, Dialog, Field, Input, Pill, Switch, Textarea } from '@/components/ui';
import { api, bitsText, strength, type Entry, type Field as F, type Recipe } from '@/lib/api';
import { message } from '@/lib/utils';
import { useToast } from '@/lib/toast';

interface Draft { title: string; site: string; login: string; email: string; url: string; notes: string; tags: string; fields: F[]; recipe: Recipe }

const blank = (recipe: Recipe): Draft => ({ title: '', site: '', login: '', email: '', url: '', notes: '', tags: '', fields: [], recipe });

const fromEntry = (e: Entry): Draft => ({ title: e.title, site: e.site, login: e.login, email: e.email, url: e.url, notes: e.notes, tags: e.tags.join(', '), fields: e.fields, recipe: e.recipe });

/** "https://www.github.com/login" → "github.com". */
export function siteOf(url: string) {
  try {
    return new URL(url.includes('://') ? url : `https://${url}`).hostname.replace(/^www\./, '');
  } catch {
    return '';
  }
}

export function EntryForm({ open, onOpenChange, entry, onSaved }: { open: boolean; onOpenChange(v: boolean): void; entry: Entry | null; onSaved(e: Entry): void }) {
  const toast = useToast();
  const [d, setD] = useState<Draft>(blank(DEFAULT_WORDS));
  const [preview, setPreview] = useState<{ password: string; bits: number } | null>(null);
  const [previewErr, setPreviewErr] = useState('');
  const [busy, setBusy] = useState(false);
  // State updates land after the next render, so a fast double click would pass a `busy` check twice.
  const saving = useRef(false);

  useEffect(() => {
    if (!open) return;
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

  useEffect(() => {
    if (!open || !d.site.trim()) {
      setPreview(null);
      setPreviewErr('');
      return;
    }
    // Ignore answers to older inputs: only the latest request may set the preview.
    let live = true;
    const t = setTimeout(() => {
      api.previewPassword(d.site, d.login, entry?.counter ?? 0, d.recipe).then(
        (p) => { if (live) { setPreview(p); setPreviewErr(''); } },
        (e) => { if (live) { setPreview(null); setPreviewErr(message(e)); } },
      );
    }, 150);
    return () => { live = false; clearTimeout(t); };
  }, [open, d.site, d.login, d.recipe, entry?.counter]);

  const set = (k: keyof Draft) => (e: React.ChangeEvent<HTMLInputElement | HTMLTextAreaElement>) => setD({ ...d, [k]: e.target.value });
  const changesPassword = entry && (d.site.trim().toLowerCase() !== entry.site.toLowerCase() || d.login.trim().toLowerCase() !== entry.login.toLowerCase() || JSON.stringify(d.recipe) !== JSON.stringify(entry.recipe));

  const save = async () => {
    if (saving.current) return;
    saving.current = true;
    setBusy(true);
    try {
      const saved = await api.saveEntry(entry?.id ?? null, {
        title: d.title, site: d.site, login: d.login, email: d.email, url: d.url, notes: d.notes,
        tags: d.tags.split(',').map((t) => t.trim()).filter(Boolean), fields: d.fields, recipe: d.recipe,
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
  return (
    <Dialog open={open} onOpenChange={onOpenChange} title={entry ? `Edit ${entry.title}` : 'New entry'} description="The password is rebuilt from site, login and recipe. Nothing else changes it." width={640}>
      <form className="space-y-3" onSubmit={(e) => { e.preventDefault(); void save(); }}>
        <div className="grid grid-cols-2 gap-3">
          <Field label="Site (builds the password)">
            <Input autoFocus value={d.site} onChange={set('site')} onBlur={() => !d.site && d.url && setD({ ...d, site: siteOf(d.url) })} placeholder="github.com" aria-label="Site" />
          </Field>
          <Field label="Title">
            <Input value={d.title} onChange={set('title')} placeholder={d.site || 'GitHub'} aria-label="Title" />
          </Field>
          <Field label="Login (builds the password)">
            <Input value={d.login} onChange={set('login')} placeholder="username" aria-label="Login" />
          </Field>
          <Field label="Email">
            <Input value={d.email} onChange={set('email')} placeholder="name@example.org" aria-label="Email" />
          </Field>
          <Field label="URL">
            <Input value={d.url} onChange={set('url')} onBlur={() => !d.site && d.url && setD({ ...d, site: siteOf(d.url) })} placeholder="https://github.com/login" aria-label="URL" />
          </Field>
          <Field label="Tags" hint="Comma separated">
            <Input value={d.tags} onChange={set('tags')} placeholder="work, dev" aria-label="Tags" />
          </Field>
        </div>

        <div className="space-y-2 rounded-lg border border-border p-3">
          <div className="text-[12px] font-medium text-muted-foreground">Password recipe</div>
          <RecipeEditor value={d.recipe} onChange={(recipe) => setD({ ...d, recipe })} />
          <div className="flex h-8 items-center gap-2 rounded-md bg-muted px-2.5">
            <span className="min-w-0 flex-1 truncate font-mono text-[13px]" data-testid="preview">{preview?.password ?? <span className={previewErr ? 'text-red' : 'text-faint'}>{previewErr || 'Type a site to see the password'}</span>}</span>
            {preview && <Pill tone={st.tone}>{st.label}</Pill>}
            {preview && <span className="shrink-0 text-[11.5px] tabular-nums text-faint">{bitsText(preview.bits)}</span>}
          </div>
          {changesPassword && (
            <div className="flex items-center gap-1.5 text-[12px] text-amber"><TriangleAlert className="size-3.5" /> This changes the password. Update it on the site after saving (the current one stays under Earlier passwords).</div>
          )}
        </div>

        <div className="space-y-1.5">
          <div className="flex items-center text-[12px] font-medium text-muted-foreground">
            <span className="flex-1">Custom fields</span>
            <Button size="sm" variant="ghost" onClick={() => setD({ ...d, fields: [...d.fields, { name: '', value: '', secret: false }] })}><Plus /> Add field</Button>
          </div>
          {d.fields.map((f, i) => (
            <div key={i} className="flex items-center gap-2">
              <Input value={f.name} onChange={(e) => setD({ ...d, fields: d.fields.map((x, j) => (j === i ? { ...x, name: e.target.value } : x)) })} placeholder="Name" className="w-40" aria-label="Field name" />
              <Input type={f.secret ? 'password' : 'text'} value={f.value} onChange={(e) => setD({ ...d, fields: d.fields.map((x, j) => (j === i ? { ...x, value: e.target.value } : x)) })} placeholder="Value" className="flex-1" aria-label="Field value" />
              <label className="flex items-center gap-1.5 text-[12px] text-muted-foreground">
                <Switch checked={f.secret} onChange={(secret) => setD({ ...d, fields: d.fields.map((x, j) => (j === i ? { ...x, secret } : x)) })} label="Secret" /> Secret
              </label>
              <Button variant="ghost" size="icon" aria-label="Remove field" onClick={() => setD({ ...d, fields: d.fields.filter((_, j) => j !== i) })}><X /></Button>
            </div>
          ))}
        </div>

        <Field label="Notes">
          <Textarea value={d.notes} onChange={set('notes')} placeholder="Recovery codes location, 2FA device, security questions…" aria-label="Notes" />
        </Field>

        <div className="flex justify-end gap-2">
          <Button onClick={() => onOpenChange(false)}>Cancel</Button>
          <Button type="submit" variant="primary" size="md" disabled={busy || !d.site.trim() || !!previewErr}>{entry ? 'Save' : 'Add entry'}</Button>
        </div>
      </form>
    </Dialog>
  );
}
