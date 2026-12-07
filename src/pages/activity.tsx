import { Activity as ActivityIcon, Bot, User } from 'lucide-react';
import { useEffect, useState } from 'react';
import { PageFrame } from '@/components/shell';
import { Empty, Pill } from '@/components/ui';
import { api, type AuditEvent } from '@/lib/api';
import { useApp } from '@/lib/store';
import { relative } from '@/lib/utils';

const LABELS: Record<string, string> = {
  'vault.create': 'Created the vault', 'vault.unlock': 'Unlocked', 'vault.unlock_with_kit': 'Unlocked with the recovery kit', 'vault.change_phrase': 'Changed the phrase', 'vault.show_kit': 'Showed the recovery kit',
  'entry.add': 'Added an entry', 'entry.update': 'Edited an entry', 'entry.delete': 'Deleted an entry', 'entry.rotate': 'Made a new password', 'entry.copy': 'Copied a password', 'entry.reveal': 'Showed a password', 'field.copy': 'Copied a secret field',
  'entry.restore': 'Restored an earlier password', 'entry.forget_history': 'Erased earlier passwords', 'entry.copy_previous': 'Copied an earlier password', 'entry.copy_new': 'Copied a new password to switch', 'entry.switch': 'Switched to the Talus password', 'entry.import': 'Imported logins',
  'vault.backup': 'Backed up the vault', 'vault.rekey': 'Replaced all keys after a compromise',
  'settings.set': 'Changed settings', 'token.create': 'Created an agent token', 'token.revoke': 'Revoked an agent token',
  'mcp.search_entries': 'Searched entries', 'mcp.get_entry': 'Read an entry', 'mcp.list_tags': 'Listed tags', 'mcp.generate_passphrase': 'Generated a passphrase',
  'mcp.copy_password': 'Copied a password', 'mcp.rotate_password': 'Asked to rotate a password', 'mcp.update_entry': 'Asked to edit an entry', 'mcp.add_entry': 'Asked to add an entry', 'mcp.reveal_password': 'Asked to see a password', 'mcp.reveal_field': 'Asked to see a secret field',
};

export function Activity() {
  const { version } = useApp();
  const [rows, setRows] = useState<AuditEvent[] | null>(null);
  const [titles, setTitles] = useState<Record<string, string>>({});
  useEffect(() => {
    void api.auditLog(500).then(setRows);
    void api.listEntries('').then((all) => setTitles(Object.fromEntries(all.map((e) => [e.id, e.title]))));
  }, [version]);
  return (
    <PageFrame title={<span className="flex items-center gap-2">Activity<span className="text-[12px] font-normal tabular-nums text-faint">{rows?.length ?? 0}</span></span>}>
      <div className="min-h-0 flex-1 overflow-y-auto">
        {rows && rows.length === 0 && <Empty icon={ActivityIcon} title="No activity yet">Every change, copy, reveal and agent call is listed here.</Empty>}
        {rows?.map((r, i) => {
          const agent = r.actor.startsWith('agent:');
          return (
            <div key={i} className="flex h-8 items-center gap-3 border-b border-border px-6 text-[13px] hover:bg-hover">
              {agent ? <Bot className="size-3.5 shrink-0 text-purple" /> : <User className="size-3.5 shrink-0 text-faint" />}
              <span className="w-36 shrink-0 truncate text-muted-foreground">{agent ? r.actor.slice(6) : 'You'}</span>
              <span className="w-64 shrink-0 truncate">{LABELS[r.action] ?? r.action}</span>
              {/* The entry keeps its width; the error takes what is left (at 1024 px the title shrank to "F…"). */}
              <span className="w-40 shrink-0 truncate text-muted-foreground">{r.target ? titles[r.target] ?? '' : ''}</span>
              <span className="flex min-w-0 flex-1 justify-end">{r.error && <Pill tone="red" title={r.error} className="max-w-80 shrink">{r.error}</Pill>}</span>
              <span className="w-24 shrink-0 text-right text-[12px] tabular-nums text-faint" title={r.at}>{relative(r.at)}</span>
            </div>
          );
        })}
      </div>
    </PageFrame>
  );
}
