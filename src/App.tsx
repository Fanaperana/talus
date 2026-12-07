import { Activity as ActivityIcon, ArrowRightLeft, Bot, FileUp, Dices, Hash, KeyRound, Lock, Plus, Settings as SettingsIcon } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import { Approvals } from './components/approval';
import { ErrorBoundary } from './components/error-boundary';
import { CommandPalette, NavItem, NavSection, Sidebar, WorkspaceHeader, type PaletteCommand } from './components/shell';
import { api, on, type Status } from './lib/api';
import { routeKey, useApp } from './lib/store';
import { useToast } from './lib/toast';
import { Activity } from './pages/activity';
import { Agents } from './pages/agents';
import { Entries } from './pages/entries';
import { Generator } from './pages/generator';
import { ImportDialog } from './pages/import';
import { Create, Unlock } from './pages/lock';
import { Settings } from './pages/settings';

export function App() {
  const [status, setStatus] = useState<Status | null>(null);
  const toast = useToast();
  const load = useCallback(() => void api.status().then(setStatus), []);
  useEffect(load, [load]);
  useEffect(
    () =>
      on<string>('locked', (reason) => {
        load();
        if (reason === 'idle') toast('Locked after idle time');
        if (reason === 'restore') toast('Backup restored. Unlock it with the phrase it was made with.');
      }),
    [load, toast],
  );
  if (!status) return null;
  if (!status.unlocked) return status.exists ? <Unlock onDone={load} /> : <Create onDone={load} />;
  return <Main />;
}

function Main() {
  const { route, go, version, refresh } = useApp();
  const toast = useToast();
  const [palette, setPalette] = useState(false);
  const [tags, setTags] = useState<[string, number][]>([]);
  const [count, setCount] = useState(0);
  const [addSignal, setAddSignal] = useState(0);
  const [importing, setImporting] = useState(false);
  const [toSwitch, setToSwitch] = useState(0);

  useEffect(() => {
    void api.listTags().then(setTags);
    void api.listEntries('').then((r) => { setCount(r.length); setToSwitch(r.filter((x) => x.imported).length); });
  }, [version]);
  useEffect(() => {
    const a = on('vault-changed', refresh);
    const b = on<number>('agent-copied', (s) => toast(`An agent copied a password. Clears in ${s} s`));
    const c = on<string>('backup-failed', (e) => toast(`Automatic backup failed: ${e}. Check the backup folder in Settings.`, 'error'));
    const d = on('backup-done', refresh);
    return () => { a(); b(); c(); d(); };
  }, [refresh, toast]);
  // Activity keeps the vault open; tell the core at most every 15 s.
  useEffect(() => {
    let last = 0;
    const ping = () => {
      if (Date.now() - last > 15_000) {
        last = Date.now();
        void api.touch();
      }
    };
    const key = (e: KeyboardEvent) => {
      ping();
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'l') {
        e.preventDefault();
        void api.lock();
      }
    };
    window.addEventListener('pointerdown', ping);
    window.addEventListener('keydown', key);
    return () => { window.removeEventListener('pointerdown', ping); window.removeEventListener('keydown', key); };
  }, []);

  const newEntry = () => { go({ page: 'entries' }); setAddSignal((n) => n + 1); };
  const commands: PaletteCommand[] = [
    { id: 'new', keywords: 'add create entry password', label: 'New entry', icon: Plus, run: newEntry },
    { id: 'all', keywords: 'entries list passwords', label: 'All entries', icon: KeyRound, run: () => go({ page: 'entries' }) },
    { id: 'gen', keywords: 'dice roll diceware phrase generator', label: 'Generator', icon: Dices, run: () => go({ page: 'generator' }) },
    { id: 'agents', keywords: 'mcp tokens claude agents', label: 'Agents', icon: Bot, run: () => go({ page: 'agents' }) },
    { id: 'activity', keywords: 'audit log history', label: 'Activity', icon: ActivityIcon, run: () => go({ page: 'activity' }) },
    { id: 'settings', keywords: 'preferences settings', label: 'Settings', icon: SettingsIcon, run: () => go({ page: 'settings' }) },
    { id: 'import', keywords: 'import google chrome csv passwords', label: 'Import from Google Passwords…', icon: FileUp, run: () => setImporting(true) },
    { id: 'switch', keywords: 'imported switch rotate', label: 'To switch', icon: ArrowRightLeft, run: () => go({ page: 'entries', imported: true }) },
    { id: 'lock', keywords: 'lock close', label: 'Lock now', icon: Lock, run: () => void api.lock() },
    ...tags.map(([t]) => ({ id: `tag:${t}`, keywords: `tag ${t}`, label: `#${t}`, icon: Hash, run: () => go({ page: 'entries', tag: t }) })),
  ];
  const at = (p: string) => route.page === p;

  return (
    <div className="flex h-full">
      <Sidebar
        header={<WorkspaceHeader name="Talus" detail={`${count} ${count === 1 ? 'entry' : 'entries'} · two-key vault`} icon={Dices} menu={[{ label: 'Import from Google Passwords…', icon: FileUp, onSelect: () => setImporting(true) }, { label: 'Settings', icon: SettingsIcon, onSelect: () => go({ page: 'settings' }) }, { label: 'Lock now', icon: Lock, onSelect: () => void api.lock() }]} />}
        onSearch={() => setPalette(true)}
        nav={<>
          <NavItem icon={<KeyRound />} label="All entries" count={count} active={route.page === 'entries' && !route.tag && !route.imported} onClick={() => go({ page: 'entries' })} />
          <NavItem icon={<Dices />} label="Generator" active={at('generator')} onClick={() => go({ page: 'generator' })} />
          <NavItem icon={<Bot className="text-purple" />} label="Agents" active={at('agents')} onClick={() => go({ page: 'agents' })} />
          <NavItem icon={<ActivityIcon />} label="Activity" active={at('activity')} onClick={() => go({ page: 'activity' })} />
          <NavItem icon={<SettingsIcon />} label="Settings" active={at('settings')} onClick={() => go({ page: 'settings' })} />
        </>}
        sections={<>
          {toSwitch > 0 && (
            <NavSection title="Status">
              <NavItem icon={<ArrowRightLeft className="text-amber" />} label="To switch" count={toSwitch} active={route.page === 'entries' && !!route.imported} onClick={() => go({ page: 'entries', imported: true })} />
            </NavSection>
          )}
          {tags.length > 0 && (
          <NavSection title="Tags">
            {tags.map(([t, n]) => (
              <NavItem key={t} icon={<Hash />} label={t} count={n} active={route.page === 'entries' && route.tag === t} onClick={() => go({ page: 'entries', tag: t })} />
            ))}
          </NavSection>
          )}
        </>}
        footer={<>
          <button type="button" onClick={newEntry} className="flex h-7 flex-1 items-center gap-2 rounded-md px-2 text-[13px] text-muted-foreground hover:bg-hover hover:text-foreground"><Plus className="size-4" /> New entry</button>
          <button type="button" onClick={() => void api.lock()} className="flex h-7 items-center gap-1.5 rounded-md px-2 text-[13px] text-muted-foreground hover:bg-hover hover:text-foreground" title="Lock (Ctrl+L)"><Lock className="size-3.5" /> Lock</button>
        </>}
      />
      <main className="min-w-0 flex-1">
        <ErrorBoundary resetKey={routeKey(route)} onHome={() => go({ page: 'entries' })}>
          {route.page === 'entries' && <Entries tag={route.tag} imported={route.imported} addSignal={addSignal} onAddHandled={() => setAddSignal(0)} onImport={() => setImporting(true)} />}
          {route.page === 'generator' && <Generator />}
          {route.page === 'agents' && <Agents />}
          {route.page === 'activity' && <Activity />}
          {route.page === 'settings' && <Settings onImport={() => setImporting(true)} />}
        </ErrorBoundary>
      </main>
      <CommandPalette open={palette} setOpen={setPalette} commands={commands} />
      <Approvals />
      <ImportDialog open={importing} onOpenChange={setImporting} onDone={(r) => { refresh(); if (r.added) go({ page: 'entries', imported: true }); }} />
    </div>
  );
}
