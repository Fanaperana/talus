import { Bot, ShieldAlert } from 'lucide-react';
import { useEffect, useState } from 'react';
import { Button, Dialog } from '@/components/ui';
import { api, on, type ApprovalEvent } from '@/lib/api';

/** Agents asking to see a secret. One dialog at a time; the oldest first. */
export function Approvals() {
  const [queue, setQueue] = useState<(ApprovalEvent & { until: number })[]>([]);
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    const a = on<ApprovalEvent>('approval', (e) => setQueue((q) => [...q, { ...e, until: Date.now() + e.expires_in_s * 1000 }]));
    const b = on<string>('approval-closed', (id) => setQueue((q) => q.filter((x) => x.id !== id)));
    return () => { a(); b(); };
  }, []);
  useEffect(() => {
    if (!queue.length) return;
    const t = setInterval(() => setNow(Date.now()), 500);
    return () => clearInterval(t);
  }, [queue.length]);
  const cur = queue[0];
  // `what` is "password" or "field: <name>"; the dialog reads "the PIN of Fjord Mail", not "the field: PIN of …".
  const answer = (a: 'deny' | 'once' | 'ten_minutes') => {
    if (!cur) return;
    void api.answerApproval(cur.id, a);
    setQueue((q) => q.slice(1));
  };
  const left = cur ? Math.max(0, Math.ceil((cur.until - now) / 1000)) : 0;
  return (
    <Dialog open={!!cur} onOpenChange={(o) => !o && answer('deny')} title={cur?.kind === 'change' ? 'An agent wants to change a password' : 'An agent wants to see a secret'} width={460}>
      {cur && (
        <div className="space-y-3">
          <div className="flex items-start gap-2.5 rounded-lg border border-border bg-card p-3">
            <Bot className="mt-0.5 size-4 shrink-0 text-purple" />
            <div className="text-[13px]">
              {cur.kind === 'change' ? (
                <>
                  <b>{cur.token_name}</b> asks to <b>{cur.what}</b> for <b>{cur.entry_title}</b>.
                  <div className="mt-1 text-[12px] text-muted-foreground">Allow it only if you asked for this change and will update the password on the site. The current password stays under Earlier passwords, so it can be undone.</div>
                </>
              ) : (
                <>
                  <b>{cur.token_name}</b> asks for the <b>{cur.what.replace(/^field: /, '')}</b> of <b>{cur.entry_title}</b>.
                  <div className="mt-1 text-[12px] text-muted-foreground">If you allow it, the value goes to the agent as text and may end up in its logs or context.</div>
                </>
              )}
            </div>
          </div>
          <div className="flex items-center gap-2">
            <span className="flex items-center gap-1 text-[12px] tabular-nums text-faint"><ShieldAlert className="size-3.5" /> Denied in {left} s</span>
            {cur.kind === 'reveal' && <Button className="ml-auto" onClick={() => answer('ten_minutes')}>Allow 10 min</Button>}
            <Button className={cur.kind === 'change' ? 'ml-auto' : undefined} onClick={() => answer('once')}>Allow once</Button>
            <Button variant="primary" autoFocus onClick={() => answer('deny')}>Deny</Button>
          </div>
        </div>
      )}
    </Dialog>
  );
}
