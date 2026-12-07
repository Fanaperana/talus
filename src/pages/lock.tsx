import { open as openDialog } from '@tauri-apps/plugin-dialog';
import { ArchiveRestore, ArrowLeft, Check, Copy, Dices, Eye, EyeOff, KeyRound, LockOpen, RefreshCw, ShieldCheck } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { Mark, WordRow } from '@/components/dice';
import { Button, Field, Input, Pill, Select, Textarea } from '@/components/ui';
import { api, bitsText, strength, type Rolled } from '@/lib/api';
import { cn, message } from '@/lib/utils';

function Frame({ children, wide }: { children: React.ReactNode; wide?: boolean }) {
  return (
    <div className="flex h-full items-center justify-center overflow-y-auto bg-sidebar p-6">
      <div className={cn('w-full rounded-xl border border-border bg-background p-6 shadow-lg animate-in fade-in zoom-in-95', wide ? 'max-w-[680px]' : 'max-w-[440px]')}>
        <div className="mb-5 flex items-center gap-2.5">
          <Mark />
          <div>
            <div className="font-heading text-[16px] font-bold leading-tight">Talus</div>
            <div className="text-[12px] text-muted-foreground">Passwords rebuilt from dice, not stored</div>
          </div>
        </div>
        {children}
      </div>
    </div>
  );
}

function ErrorText({ text }: { text: string }) {
  return text ? <div className="rounded-md bg-red-soft px-2.5 py-1.5 text-[12.5px] text-red">{text}</div> : null;
}

const norm = (s: string) => s.trim().split(/\s+/).join(' ').toLowerCase();

export function Unlock({ onDone }: { onDone(): void }) {
  const [phrase, setPhrase] = useState('');
  const [kit, setKit] = useState('');
  const [needKit, setNeedKit] = useState(false);
  const [show, setShow] = useState(false);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState('');
  const go = async () => {
    setBusy(true);
    setErr('');
    try {
      await api.unlock(phrase, needKit ? kit : undefined);
      onDone();
    } catch (e) {
      const m = message(e);
      if (m.includes('no key for the vault')) setNeedKit(true);
      setErr(m);
    } finally {
      setBusy(false);
    }
  };
  return (
    <Frame>
      <form className="space-y-3" onSubmit={(e) => { e.preventDefault(); void go(); }}>
        <Field label="Phrase">
          <div className="relative">
            <Input autoFocus type={show ? 'text' : 'password'} value={phrase} onChange={(e) => setPhrase(e.target.value)} placeholder="your diceware words" className="pr-8 font-mono" aria-label="Phrase" />
            <button type="button" onClick={() => setShow(!show)} className="absolute right-1.5 top-1.5 rounded p-0.5 text-faint hover:text-foreground" aria-label={show ? 'Hide phrase' : 'Show phrase'}>
              {show ? <EyeOff className="size-3.5" /> : <Eye className="size-3.5" />}
            </button>
          </div>
        </Field>
        {needKit && (
          <Field label="Device key" hint="From your recovery kit. Needed once on a new device; it is then kept in the system credential store.">
            <Input value={kit} onChange={(e) => setKit(e.target.value)} placeholder="XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX" className="font-mono uppercase" aria-label="Device key" />
          </Field>
        )}
        <ErrorText text={err} />
        <div className="flex items-center gap-2 pt-1">
          {!needKit && (
            <Button variant="ghost" onClick={() => setNeedKit(true)}>
              <KeyRound /> Use recovery kit
            </Button>
          )}
          <Button type="submit" variant="primary" size="md" className="ml-auto" disabled={busy || !phrase.trim()}>
            <LockOpen /> {busy ? 'Unlocking…' : 'Unlock'}
          </Button>
        </div>
        <p className="text-[11.5px] text-faint">Two keys open this vault: your phrase and the device key stored on this computer. A copy of the vault file alone is not enough.</p>
      </form>
    </Frame>
  );
}

type Step = 'roll' | 'confirm' | 'kit';

export function Create({ onDone }: { onDone(): void }) {
  const [step, setStep] = useState<Step>('roll');
  const [mode, setMode] = useState<'app' | 'dice'>('app');
  const [count, setCount] = useState(6);
  const [rolled, setRolled] = useState<Rolled | null>(null);
  const [rolling, setRolling] = useState(false);
  const [rolls, setRolls] = useState('');
  const [confirm, setConfirm] = useState('');
  const [kit, setKit] = useState('');
  const [kitCheck, setKitCheck] = useState('');
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState('');
  const confirmRef = useRef<HTMLInputElement>(null);

  const [copied, setCopied] = useState(false);
  const copyPhrase = async () => {
    try {
      await api.copySecretText(phrase);
      setCopied(true);
      setTimeout(() => setCopied(false), 20_000);
    } catch (e) {
      setErr(message(e));
    }
  };
  const restoreFromBackup = async () => {
    const f = await openDialog({ title: 'Choose a Talus backup or vault file', filters: [{ name: 'Talus vault or backup', extensions: ['talus'] }] });
    if (typeof f !== 'string') return;
    try {
      await api.restoreBackup(f);
      onDone();
    } catch (e) {
      setErr(message(e));
    }
  };
  const roll = async (n = count) => {
    setErr('');
    try {
      setRolled(await api.diceGenerate(n));
      setRolling(true);
      setTimeout(() => setRolling(false), 700);
    } catch (e) {
      setErr(message(e));
    }
  };
  useEffect(() => {
    if (mode === 'app') void roll();
    else setRolled(null);
  }, [mode]);
  useEffect(() => {
    if (mode !== 'dice') return;
    const digits = rolls.replace(/\D/g, '');
    if (/[0789]/.test(digits)) {
      setRolled(null);
      setErr('Dice show 1 to 6 only.');
      return;
    }
    if (digits.length < 5) {
      setRolled(null);
      setErr('');
      return;
    }
    const whole = digits.slice(0, digits.length - (digits.length % 5));
    api.diceFromRolls(whole).then((r) => { setRolled(r); setErr(''); }, (e) => setErr(message(e)));
  }, [rolls, mode]);

  const phrase = rolled?.words.map((w) => w.word).join(' ') ?? '';
  // A new roll is not on the clipboard yet.
  useEffect(() => setCopied(false), [phrase]);
  const enough = (rolled?.words.length ?? 0) >= 6;
  const st = strength(rolled?.bits ?? 0);
  const lastGroup = kit.split('-').at(-1) ?? '';

  const create = async () => {
    setBusy(true);
    setErr('');
    try {
      setKit(await api.createVault(phrase));
      setStep('kit');
    } catch (e) {
      setErr(message(e));
    } finally {
      setBusy(false);
    }
  };

  if (step === 'kit')
    return (
      <Frame wide>
        <div className="space-y-3">
          <div className="flex items-center gap-2 font-heading text-[15px] font-bold"><ShieldCheck className="size-4 text-green" /> Your recovery kit</div>
          <p className="text-[13px] text-muted-foreground">This is the device key. It is saved in this computer's credential store, so you will not type it here. Write it down with your phrase and keep it offline: you need both on a new computer, or if the credential store is wiped.</p>
          <div className="rounded-lg border border-border bg-muted px-4 py-3 text-center font-mono text-[15px] font-bold tracking-wide tabular-nums" data-testid="kit">{kit}</div>
          <Field label="Type the last group to confirm you wrote it down">
            <Input value={kitCheck} onChange={(e) => setKitCheck(e.target.value)} className="w-32 font-mono uppercase" maxLength={4} aria-label="Last group" />
          </Field>
          <div className="flex justify-end">
            <Button variant="primary" size="md" disabled={kitCheck.toUpperCase() !== lastGroup} onClick={onDone}>
              <Check /> Open my vault
            </Button>
          </div>
        </div>
      </Frame>
    );

  if (step === 'confirm')
    return (
      <Frame wide>
        <form className="space-y-3" onSubmit={(e) => { e.preventDefault(); if (norm(confirm) === norm(phrase)) void create(); }}>
          <div className="font-heading text-[15px] font-bold">Type your phrase once</div>
          <p className="text-[13px] text-muted-foreground">Typing it proves you have it. Case and extra spaces do not matter.</p>
          <WordRow words={rolled?.words ?? []} compact />
          <Input ref={confirmRef} autoFocus value={confirm} onChange={(e) => setConfirm(e.target.value)} placeholder={rolled?.words.map(() => '····').join(' ')} className="font-mono" aria-label="Confirm phrase" />
          <ErrorText text={err} />
          <div className="flex items-center gap-2">
            <Button variant="ghost" onClick={() => { setConfirm(''); setStep('roll'); }}><ArrowLeft /> Back</Button>
            <span className="text-[12px] text-faint">{norm(confirm) === norm(phrase) ? 'Matches' : confirm ? 'Not yet' : ''}</span>
            <Button type="submit" variant="primary" size="md" className="ml-auto" disabled={busy || norm(confirm) !== norm(phrase)}>
              {busy ? 'Creating… (deriving keys)' : 'Create vault'}
            </Button>
          </div>
        </form>
      </Frame>
    );

  return (
    <Frame wide>
      <div className="space-y-3">
        <div className="flex items-center">
          <div className="flex-1 font-heading text-[15px] font-bold">Roll your phrase</div>
          <Button variant="ghost" onClick={() => void restoreFromBackup()}><ArchiveRestore /> Restore a backup…</Button>
        </div>
        <p className="text-[13px] text-muted-foreground">Each word is one roll of five dice from the EFF list of 7,776 words. Six words give 77.5 bits; with the device key, a stolen vault file is out of reach.</p>
        <div className="flex items-center gap-1 rounded-md bg-muted p-0.5 text-[13px]" role="tablist">
          {(['app', 'dice'] as const).map((m) => (
            <button type="button" key={m} role="tab" aria-selected={mode === m} onClick={() => setMode(m)} className={cn('flex h-7 flex-1 items-center justify-center gap-1.5 rounded', mode === m ? 'bg-card font-medium shadow-xs' : 'text-muted-foreground hover:text-foreground')}>
              {m === 'app' ? <><RefreshCw className="size-3.5" /> Roll for me</> : <><Dices className="size-3.5" /> I have real dice</>}
            </button>
          ))}
        </div>
        {mode === 'app' ? (
          <div className="flex items-center gap-2">
            <Select value={count} onChange={(e) => { const n = Number(e.target.value); setCount(n); void roll(n); }} className="w-32" aria-label="Words">
              {[6, 7, 8, 9, 10].map((n) => <option key={n} value={n}>{n} words</option>)}
            </Select>
            <Button onClick={() => void roll()}><RefreshCw /> Roll again</Button>
          </div>
        ) : (
          <Field label="Your rolls" hint="Roll five dice per word, read them left to right, and type the faces. Spaces are optional.">
            <Textarea value={rolls} onChange={(e) => setRolls(e.target.value)} placeholder="16655 25136 43214 …" className="min-h-14 font-mono" aria-label="Your rolls" />
          </Field>
        )}
        <div className="min-h-[96px]">
          {rolled && rolled.words.length > 0 ? <WordRow words={rolled.words} rolling={rolling} /> : <div className="flex h-[96px] items-center justify-center rounded-lg border border-dashed border-border text-[12.5px] text-faint">Words appear here as you type rolls</div>}
        </div>
        <div className="flex items-center gap-2">
          <Pill tone={st.tone}>{st.label}</Pill>
          <span className="text-[12px] tabular-nums text-muted-foreground">{bitsText(rolled?.bits ?? 0)} · {rolled?.words.length ?? 0} words</span>
          {!enough && rolled && <span className="text-[12px] text-amber">Use at least 6 words</span>}
          <Button className="ml-auto" disabled={!phrase} onClick={() => void copyPhrase()}>{copied ? <><Check /> Copied</> : <><Copy /> Copy words</>}</Button>
        </div>
        {copied && <p className="text-[11.5px] text-faint">On the clipboard for 20 s, kept out of clipboard history. Paste it somewhere safe and offline, not in a file on this computer.</p>}
        <ErrorText text={err} />
        <div className="flex justify-end">
          <Button variant="primary" size="md" disabled={!enough} onClick={() => setStep('confirm')}>I wrote it down</Button>
        </div>
      </div>
    </Frame>
  );
}
