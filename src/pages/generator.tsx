import { Copy, Dices, RefreshCw, ShieldCheck, Timer, Type } from 'lucide-react';
import { useEffect, useState } from 'react';
import { WordRow } from '@/components/dice';
import { PageFrame, Stat } from '@/components/shell';
import { Button, Field, Pill, Select, SectionLabel, Switch, Textarea, toneText } from '@/components/ui';
import { api, strength, type Rolled } from '@/lib/api';
import { useToast } from '@/lib/toast';
import { cn, message } from '@/lib/utils';

/** Expected time to guess half the space at 10^12 guesses per second, in words. */
export function crackTime(bits: number) {
  const s = 2 ** (bits - 1) / 1e12;
  const units: [number, string][] = [[3.156e7 * 1e9, 'billion years'], [3.156e7 * 1e6, 'million years'], [3.156e7, 'years'], [86400, 'days'], [3600, 'hours'], [60, 'minutes'], [1, 'seconds']];
  const years = s / 3.156e7;
  // Past a million billion years the digits no longer fit the tile: write a power of ten.
  if (years >= 1e15) {
    const exp = Math.floor(Math.log10(years));
    const sup = String(exp).replace(/\d/g, (d) => '⁰¹²³⁴⁵⁶⁷⁸⁹'[Number(d)]!);
    return `${(years / 10 ** exp).toFixed(1)} × 10${sup} years`;
  }
  for (const [u, name] of units) if (s >= u) return `${(s / u).toLocaleString(undefined, { maximumFractionDigits: s / u < 10 ? 1 : 0 })} ${name}`;
  return 'instantly';
}

const SEPS: [string, string][] = [[' ', 'Space'], ['-', 'Dash'], ['.', 'Dot'], ['_', 'Underscore'], ['', 'None']];

export function Generator() {
  const toast = useToast();
  const [mode, setMode] = useState<'app' | 'dice'>('app');
  const [count, setCount] = useState(6);
  const [sep, setSep] = useState(' ');
  const [caps, setCaps] = useState(false);
  const [rolls, setRolls] = useState('');
  const [rolled, setRolled] = useState<Rolled | null>(null);
  const [rolling, setRolling] = useState(false);
  const [err, setErr] = useState('');

  const roll = async (n = count) => {
    try {
      setRolled(await api.diceGenerate(n));
      setRolling(true);
      setTimeout(() => setRolling(false), 800);
    } catch (e) {
      setErr(message(e));
    }
  };
  useEffect(() => {
    if (mode === 'app') void roll();
    else setRolled(null);
    // roll() only depends on count, which has its own handler
  }, [mode]);
  useEffect(() => {
    if (mode !== 'dice') return;
    const digits = rolls.replace(/\D/g, '');
    if (digits.length < 5) {
      setErr('');
      return setRolled(null);
    }
    api.diceFromRolls(digits.slice(0, digits.length - (digits.length % 5))).then((r) => { setRolled(r); setErr(''); }, (e) => setErr(message(e)));
  }, [rolls, mode]);

  const words = rolled?.words ?? [];
  const phrase = words.map((w) => (caps ? w.word[0]!.toUpperCase() + w.word.slice(1) : w.word)).join(sep);
  const bits = rolled?.bits ?? 0;
  const st = strength(bits);
  const copy = () => api.copySecretText(phrase).then((s) => toast(`Phrase copied. Clears in ${s} s`), (e: unknown) => toast(message(e), 'error'));

  return (
    <PageFrame title="Generator" actions={<Button variant="primary" disabled={!phrase} onClick={() => void copy()}><Copy /> Copy phrase</Button>}>
      <div className="min-h-0 flex-1 overflow-y-auto">
        <div className="mx-auto max-w-[880px] space-y-4 px-6 py-5">
          <div className="flex items-center gap-2">
            <div className="flex w-80 items-center gap-1 rounded-md bg-muted p-0.5 text-[13px]" role="tablist">
              {(['app', 'dice'] as const).map((m) => (
                <button type="button" key={m} role="tab" aria-selected={mode === m} onClick={() => setMode(m)} className={cn('flex h-7 flex-1 items-center justify-center gap-1.5 rounded', mode === m ? 'bg-card font-medium shadow-xs' : 'text-muted-foreground hover:text-foreground')}>
                  {m === 'app' ? <><RefreshCw className="size-3.5" /> Roll for me</> : <><Dices className="size-3.5" /> Real dice</>}
                </button>
              ))}
            </div>
            {mode === 'app' && (
              <>
                <Select value={count} onChange={(e) => { const n = Number(e.target.value); setCount(n); void roll(n); }} className="w-32" aria-label="Words">
                  {[3, 4, 5, 6, 7, 8, 9, 10, 11, 12].map((n) => <option key={n} value={n}>{n} words</option>)}
                </Select>
                <Button onClick={() => void roll()}><RefreshCw /> Roll</Button>
              </>
            )}
          </div>
          {mode === 'dice' && (
            <Field label="Your rolls" hint="Five dice per word, read left to right. Typed rolls never leave this computer.">
              <Textarea value={rolls} onChange={(e) => setRolls(e.target.value)} placeholder="16655 25136 43214 61152 33421 52416" className="min-h-14 font-mono" aria-label="Your rolls" />
            </Field>
          )}
          {err && <div className="rounded-md bg-red-soft px-2.5 py-1.5 text-[12.5px] text-red">{err}</div>}

          <div className="min-h-[104px]">
            {words.length ? <WordRow words={words} rolling={rolling} /> : <div className="flex h-[104px] items-center justify-center rounded-lg border border-dashed border-border text-[12.5px] text-faint">Type at least five dice faces</div>}
          </div>

          <div className="flex h-10 items-center gap-2 rounded-lg border border-border bg-card px-3 shadow-xs">
            <span className="min-w-0 flex-1 truncate font-mono text-[14px]" data-testid="phrase" title={phrase || undefined}>{phrase || <span className="text-faint">…</span>}</span>
            {phrase && <Pill tone={st.tone}>{st.label}</Pill>}
            <Button size="sm" variant="ghost" disabled={!phrase} onClick={() => void copy()} aria-label="Copy phrase"><Copy /> Copy</Button>
          </div>

          <div className="flex items-center gap-4">
            <label className="flex items-center gap-2 text-[13px]">
              <span className="text-muted-foreground">Separator</span>
              <Select value={sep} onChange={(e) => setSep(e.target.value)} className="w-32" aria-label="Separator">{SEPS.map(([v, l]) => <option key={l} value={v}>{l}</option>)}</Select>
            </label>
            <label className="flex items-center gap-2 text-[13px]"><Switch checked={caps} onChange={setCaps} label="Capitalize" /> Capitalize</label>
          </div>

          <SectionLabel>How strong</SectionLabel>
          <div className="grid grid-cols-3 gap-2">
            <Stat icon={Type} label="Words" value={words.length} />
            <Stat icon={ShieldCheck} label="Entropy" value={`${bits.toFixed(1)} bits`} tone={toneText[st.tone]} />
            <Stat icon={Timer} label="Guess time at 10¹² / s" value={bits ? crackTime(bits) : '—'} />
          </div>
          <p className="text-[12px] text-faint">Each word is one of 7,776, so it adds log₂ 7776 ≈ 12.9 bits. Capitals and separators add almost nothing, because an attacker assumes them. The guess time is arithmetic for an offline attacker trying 10¹² phrases a second; inside Talus, a vault also needs the 160-bit device key.</p>
        </div>
      </div>
    </PageFrame>
  );
}
