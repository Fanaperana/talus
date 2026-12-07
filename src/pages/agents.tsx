import { Bot, Check, Copy, KeyRound, Plug, Plus, ShieldAlert, ShieldOff } from 'lucide-react';
import { useEffect, useState } from 'react';
import { PageFrame } from '@/components/shell';
import { Button, Dialog, Empty, Field, Input, Pill, SectionLabel, Select, Switch, TagPill } from '@/components/ui';
import { api, type McpStatus, type Scope, type Settings, type TokenInfo } from '@/lib/api';
import { useApp } from '@/lib/store';
import { useToast } from '@/lib/toast';
import { message, relative } from '@/lib/utils';

function CodeLine({ text, label }: { text: string; label: string }) {
  const toast = useToast();
  return (
    <div className="flex items-start gap-2 rounded-md border border-border bg-code px-2.5 py-1.5">
      <code className="min-w-0 flex-1 break-all font-mono text-[12px] leading-relaxed">{text}</code>
      <Button variant="ghost" size="icon-sm" aria-label={label} onClick={() => api.copySecretText(text).then(() => toast('Copied. Clears soon'), (e: unknown) => toast(message(e), 'error'))}><Copy /></Button>
    </div>
  );
}

const connect = (port: number, secret: string) => `claude mcp add --transport http talus http://127.0.0.1:${port}/mcp --header "Authorization: Bearer ${secret}"`;

function NewToken({ open, onOpenChange, port, onDone }: { open: boolean; onOpenChange(v: boolean): void; port: number; onDone(): void }) {
  const toast = useToast();
  const [name, setName] = useState('Claude Code');
  const [scope, setScope] = useState<Scope>({ copy: true, reveal: false, write: false, tags_any: [] });
  const [tags, setTags] = useState('');
  const [days, setDays] = useState('30');
  const [secret, setSecret] = useState('');
  useEffect(() => {
    if (open) {
      // Every new token starts from the narrowest defaults.
      setSecret('');
      setName('Claude Code');
      setScope({ copy: true, reveal: false, write: false, tags_any: [] });
      setTags('');
      setDays('30');
    }
  }, [open]);
  const create = async () => {
    try {
      const t = await api.createToken(name, { ...scope, tags_any: tags.split(',').map((x) => x.trim()).filter(Boolean) }, days === 'never' ? null : Number(days));
      setSecret(t.secret);
      onDone();
    } catch (e) {
      toast(message(e), 'error');
    }
  };
  const row = (k: 'copy' | 'reveal' | 'write', title: string, text: string) => (
    <label className="flex items-start gap-2.5 py-1">
      <span className="pt-0.5"><Switch checked={scope[k]} onChange={(v) => setScope({ ...scope, [k]: v })} label={title} /></span>
      <span><span className="block text-[13px] font-medium">{title}</span><span className="block text-[12px] text-muted-foreground">{text}</span></span>
    </label>
  );
  return (
    <Dialog open={open} onOpenChange={onOpenChange} title={secret ? 'Token created' : 'New agent token'} description={secret ? 'Shown once. Run this in a terminal to connect Claude Code.' : 'An agent with this token can always search and read details. Secret fields stay hidden.'} width={560}>
      {secret ? (
        <div className="space-y-3">
          <CodeLine text={connect(port, secret)} label="Copy command" />
          <div className="text-[12px] text-faint">Other MCP clients: Streamable HTTP at <span className="font-mono">http://127.0.0.1:{port}/mcp</span> with the header <span className="font-mono">Authorization: Bearer {secret.slice(0, 8)}…</span></div>
          <div className="flex justify-end"><Button variant="primary" onClick={() => onOpenChange(false)}><Check /> Done</Button></div>
        </div>
      ) : (
        <form className="space-y-3" onSubmit={(e) => { e.preventDefault(); void create(); }}>
          <Field label="Name"><Input autoFocus value={name} onChange={(e) => setName(e.target.value)} aria-label="Token name" /></Field>
          <div>
            {row('copy', 'Copy passwords', 'Put a password on your clipboard. The agent never sees it.')}
            {row('reveal', 'Reveal with approval', 'Ask to see a password or secret field. You approve each time in Talus.')}
            {row('write', 'Edit entries', 'Add and edit entries. Changing a password (rotate, new site or login) asks you first.')}
          </div>
          <Field label="Expires" hint="The token sits in the agent's config file in plain text. A short life limits what a copied token can do.">
            <Select value={days} onChange={(e) => setDays(e.target.value)} className="w-40" aria-label="Expires">
              <option value="7">In 7 days</option>
              <option value="30">In 30 days</option>
              <option value="90">In 90 days</option>
              <option value="365">In a year</option>
              <option value="never">Never</option>
            </Select>
          </Field>
          <Field label="Limit to tags" hint="Comma separated. Entries without these tags do not exist for the agent. Empty: all entries.">
            <Input value={tags} onChange={(e) => setTags(e.target.value)} placeholder="work, dev" aria-label="Limit to tags" />
          </Field>
          <div className="flex justify-end gap-2">
            <Button onClick={() => onOpenChange(false)}>Cancel</Button>
            <Button type="submit" variant="primary" disabled={!name.trim()}>Create token</Button>
          </div>
        </form>
      )}
    </Dialog>
  );
}

export function Agents() {
  const { version, refresh } = useApp();
  const toast = useToast();
  const [settings, setSettings] = useState<Settings | null>(null);
  const [status, setStatus] = useState<McpStatus | null>(null);
  const [tokens, setTokens] = useState<TokenInfo[]>([]);
  const [open, setOpen] = useState(false);
  useEffect(() => {
    void api.getSettings().then(setSettings);
    void api.listTokens().then(setTokens);
    const poll = () => void api.mcpStatus().then(setStatus);
    poll();
    const t = setInterval(poll, 2000);
    return () => clearInterval(t);
  }, [version]);

  const toggle = async (on: boolean) => {
    if (!settings) return;
    try {
      await api.setSettings({ ...settings, mcp_enabled: on });
      refresh();
      toast(on ? 'MCP server on' : 'MCP server off');
    } catch (e) {
      toast(message(e), 'error');
    }
  };
  const live = tokens.filter((t) => !t.revoked);
  const port = settings?.mcp_port ?? 47851;

  return (
    <PageFrame title="Agents" actions={<Button variant="primary" onClick={() => setOpen(true)} disabled={!settings?.mcp_enabled}><Plus /> New token</Button>}>
      <div className="min-h-0 flex-1 overflow-y-auto">
        <div className="mx-auto max-w-[880px] space-y-4 px-6 py-5">
          <div className="flex items-center gap-3 rounded-lg border border-border bg-card p-3 shadow-xs">
            <Plug className="size-4 shrink-0 text-purple" />
            <div className="min-w-0 flex-1">
              <div className="text-[13px] font-medium">MCP server</div>
              <div className="text-[12px] text-muted-foreground">Local only: <span className="font-mono">http://127.0.0.1:{port}/mcp</span>. Agents need a token, and get nothing while the vault is locked.</div>
            </div>
            {status?.error ? <Pill tone="red" title={status.error}>Error</Pill> : status?.running ? <Pill tone="green">Running</Pill> : <Pill>Off</Pill>}
            <Switch checked={!!settings?.mcp_enabled} onChange={(v) => void toggle(v)} label="MCP server" />
          </div>
          {status?.error && <div className="rounded-md bg-red-soft px-2.5 py-1.5 text-[12.5px] text-red">{status.error}. Pick another port in Settings.</div>}

          <SectionLabel right={<span className="tabular-nums">{live.length}</span>}>Tokens</SectionLabel>
          {tokens.length === 0 ? (
            <Empty icon={Bot} title="No agent tokens">{settings?.mcp_enabled ? 'Create a token, then run the command it shows to connect Claude Code.' : 'Turn on the MCP server first.'}</Empty>
          ) : (
            <div className="overflow-hidden rounded-lg border border-border">
              {tokens.map((t) => (
                <div key={t.id} className="flex h-10 items-center gap-3 border-b border-border px-3 text-[13px] last:border-b-0">
                  <KeyRound className={t.revoked ? 'size-3.5 text-faint' : 'size-3.5 text-signal'} />
                  <span className={t.revoked ? 'w-40 truncate text-faint line-through' : 'w-40 truncate font-medium'}>{t.name}</span>
                  <span className="min-w-0 flex-1 truncate text-[12px] text-muted-foreground" title={t.scope_text}>{t.scope_text}</span>
                  {t.scope.tags_any.map((x) => <TagPill key={x} tag={x} />)}
                  <span className="w-24 shrink-0 text-right text-[12px] tabular-nums text-faint">{t.last_used ? relative(t.last_used) : 'Never used'}</span>
                  {!t.revoked && (t.expired ? <Pill tone="red">Expired</Pill> : t.expires_at ? <span className="w-24 shrink-0 text-right text-[12px] tabular-nums text-muted-foreground" title={t.expires_at}>expires {relative(t.expires_at)}</span> : <Pill tone="amber" title="Never expires">No expiry</Pill>)}
                  {t.revoked ? <Pill>Revoked</Pill> : (
                    <Button variant="danger" size="sm" onClick={async () => { await api.revokeToken(t.id); refresh(); toast(`${t.name} revoked`); }}><ShieldOff /> Revoke</Button>
                  )}
                </div>
              ))}
            </div>
          )}

          <SectionLabel>What agents can do</SectionLabel>
          <div className="grid grid-cols-3 gap-2 text-[12.5px]">
            {[
              [Bot, 'Always', 'Search entries, read site, login, email, URL, notes, tags and plain fields. Generate passphrases.'],
              [Copy, 'With copy', 'Put a password on your clipboard, out of clipboard history, cleared after your set seconds.'],
              [ShieldAlert, 'With reveal', 'See a password or secret field only after you click Allow in this window.'],
            ].map(([Icon, title, text]) => {
              const I = Icon as typeof Bot;
              return (
                <div key={title as string} className="rounded-lg border border-border bg-card p-3">
                  <div className="mb-1 flex items-center gap-1.5 font-medium"><I className="size-3.5 text-purple" /> {title as string}</div>
                  <div className="text-muted-foreground">{text as string}</div>
                </div>
              );
            })}
          </div>
        </div>
      </div>
      <NewToken open={open} onOpenChange={setOpen} port={port} onDone={refresh} />
    </PageFrame>
  );
}
