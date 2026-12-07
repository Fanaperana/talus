import { CaseSensitive, Hash, Type } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { Input, Select, Switch } from '@/components/ui';
import type { Recipe } from '@/lib/api';
import { cn } from '@/lib/utils';

export const DEFAULT_WORDS: Recipe = { kind: 'words', count: 5, separator: '-', capitalize: true, digits: true, symbol: false };
export const DEFAULT_CHARS: Recipe = { kind: 'chars', length: 20, lower: true, upper: true, digits: true, symbols: true };

export function recipeText(r: Recipe) {
  if (r.kind === 'words') {
    const extras = [r.capitalize && 'Capitals', r.digits && '2 digits', r.symbol && 'symbol'].filter(Boolean).join(', ');
    return `${r.count} words${extras ? ` · ${extras}` : ''}`;
  }
  const sets = [r.lower && 'a-z', r.upper && 'A-Z', r.digits && '2-9', r.symbols && '!#$'].filter(Boolean).join(' ');
  return `${r.length} characters · ${sets}`;
}

const SEPARATORS: [string, string][] = [['-', 'Dash  -'], ['.', 'Dot  .'], ['_', 'Underscore  _'], [' ', 'Space'], ['', 'None']];

function Toggle({ label, checked, onChange }: { label: string; checked: boolean; onChange(v: boolean): void }) {
  return (
    <label className="flex h-7 items-center gap-2 text-[13px]">
      <Switch checked={checked} onChange={onChange} label={label} />
      {label}
    </label>
  );
}

/** Length 8..128. Keeps the typed text while editing (clamping each keystroke made "16" impossible to type) and clamps on blur. */
function LengthInput({ value, onChange }: { value: number; onChange(n: number): void }) {
  const [text, setText] = useState(String(value));
  useEffect(() => setText(String(value)), [value]);
  const clamp = (s: string) => Math.max(8, Math.min(128, Math.round(Number(s)) || 8));
  return (
    <Input
      type="number"
      min={8}
      max={128}
      value={text}
      onChange={(e) => {
        setText(e.target.value);
        const n = Number(e.target.value);
        if (Number.isInteger(n) && n >= 8 && n <= 128) onChange(n);
      }}
      onBlur={() => {
        const n = clamp(text);
        setText(String(n));
        if (n !== value) onChange(n);
      }}
      className="w-20 tabular-nums"
      aria-label="Length"
    />
  );
}

/** Edit a password recipe: diceware words or characters. */
export function RecipeEditor({ value, onChange }: { value: Recipe; onChange(r: Recipe): void }) {
  // Switching tabs and back restores the recipe the user had on that tab (an edited entry's own), not the defaults.
  const last = useRef<Record<Recipe['kind'], Recipe>>({ words: DEFAULT_WORDS, chars: DEFAULT_CHARS });
  last.current[value.kind] = value;
  return (
    <div className="space-y-2">
      <div className="flex items-center gap-1 rounded-md bg-muted p-0.5 text-[13px]" role="tablist" aria-label="Password kind">
        {(['words', 'chars'] as const).map((k) => (
          <button
            key={k}
            type="button"
            role="tab"
            aria-selected={value.kind === k}
            onClick={() => value.kind !== k && onChange(last.current[k])}
            className={cn('flex h-7 flex-1 items-center justify-center gap-1.5 rounded', value.kind === k ? 'bg-card font-medium shadow-xs' : 'text-muted-foreground hover:text-foreground')}
          >
            {k === 'words' ? <><Type className="size-3.5" /> Diceware words</> : <><CaseSensitive className="size-3.5" /> Characters</>}
          </button>
        ))}
      </div>
      {value.kind === 'words' ? (
        <div className="grid grid-cols-2 gap-x-4 gap-y-1">
          <div className="flex items-center gap-2">
            <Select value={value.count} onChange={(e) => onChange({ ...value, count: Number(e.target.value) })} className="w-32" aria-label="Word count">
              {[3, 4, 5, 6, 7, 8, 9, 10, 11, 12].map((n) => <option key={n} value={n}>{n} words</option>)}
            </Select>
            <Select value={value.separator} onChange={(e) => onChange({ ...value, separator: e.target.value })} className="w-32" aria-label="Separator">
              {SEPARATORS.map(([v, l]) => <option key={l} value={v}>{l}</option>)}
            </Select>
          </div>
          <Toggle label="Capitalize words" checked={value.capitalize} onChange={(capitalize) => onChange({ ...value, capitalize })} />
          <Toggle label="Add 2 digits" checked={value.digits} onChange={(digits) => onChange({ ...value, digits })} />
          <Toggle label="Add a symbol" checked={value.symbol} onChange={(symbol) => onChange({ ...value, symbol })} />
        </div>
      ) : (
        <div className="grid grid-cols-2 gap-x-4 gap-y-1">
          <div className="flex items-center gap-2">
            <Hash className="size-3.5 text-faint" />
            <LengthInput value={value.length} onChange={(length) => onChange({ ...value, length })} />
            <span className="text-[12.5px] text-muted-foreground">characters</span>
          </div>
          <Toggle label="Lower case" checked={value.lower} onChange={(lower) => onChange({ ...value, lower })} />
          <Toggle label="Upper case" checked={value.upper} onChange={(upper) => onChange({ ...value, upper })} />
          <Toggle label="Digits" checked={value.digits} onChange={(digits) => onChange({ ...value, digits })} />
          <Toggle label="Symbols" checked={value.symbols} onChange={(symbols) => onChange({ ...value, symbols })} />
        </div>
      )}
    </div>
  );
}

/** Same numbers as `Recipe::bits` in the core (alphabet sizes: 25 lower, 24 upper, 8 digits, 14 symbols). */
export function recipeBits(r: Recipe) {
  if (r.kind === 'words') return r.count * Math.log2(7776) + (r.digits ? Math.log2(100) : 0) + (r.symbol ? Math.log2(14) : 0);
  const n = (r.lower ? 25 : 0) + (r.upper ? 24 : 0) + (r.digits ? 8 : 0) + (r.symbols ? 14 : 0);
  return n ? r.length * Math.log2(n) : 0;
}
