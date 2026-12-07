import { useEffect, useState } from 'react';
import type { RolledWord } from '@/lib/api';
import { cn } from '@/lib/utils';

/** Pip positions on a 3×3 grid (0-8) for faces 1-6. */
const PIPS: Record<number, number[]> = { 1: [4], 2: [0, 8], 3: [0, 4, 8], 4: [0, 2, 6, 8], 5: [0, 2, 4, 6, 8], 6: [0, 2, 3, 5, 6, 8] };

/** One die face, drawn with pips. */
export function Die({ face, size = 18, className }: { face: number; size?: number; className?: string }) {
  const s = size;
  const r = s * 0.09;
  const at = (i: number) => [s * (0.25 + 0.25 * (i % 3)), s * (0.25 + 0.25 * Math.floor(i / 3))] as const;
  return (
    <svg width={s} height={s} viewBox={`0 0 ${s} ${s}`} className={cn('shrink-0', className)} aria-label={`die showing ${face}`} role="img">
      <rect x={0.5} y={0.5} width={s - 1} height={s - 1} rx={s * 0.22} className="fill-card stroke-border" />
      {(PIPS[face] ?? []).map((i) => {
        const [x, y] = at(i);
        return <circle key={i} cx={x} cy={y} r={r} className="fill-foreground" />;
      })}
    </svg>
  );
}

const reduced = () => matchMedia('(prefers-reduced-motion: reduce)').matches;

/** A word card: five dice above the word. While `rolling`, the faces tumble. */
export function WordCard({ word, index, rolling, compact }: { word: RolledWord; index: number; rolling?: boolean; compact?: boolean }) {
  const [faces, setFaces] = useState(word.dice);
  useEffect(() => {
    if (!rolling || reduced()) {
      setFaces(word.dice);
      return;
    }
    const t = setInterval(() => setFaces(word.dice.map(() => 1 + Math.floor(Math.random() * 6))), 55);
    const stop = setTimeout(() => {
      clearInterval(t);
      setFaces(word.dice);
    }, 260 + index * 70);
    return () => {
      clearInterval(t);
      clearTimeout(stop);
    };
  }, [rolling, word, index]);
  const settled = faces === word.dice;
  return (
    <div className={cn('flex w-full flex-col items-center gap-1.5 rounded-lg border border-border bg-card shadow-xs', compact ? 'px-2 pb-1.5 pt-4' : 'px-3 pb-3 pt-5')}>
      <div className="flex gap-0.5">
        {faces.map((f, i) => (
          <Die key={i} face={f} size={compact ? 13 : 20} />
        ))}
      </div>
      <div className={cn('font-heading font-bold tabular-nums transition-opacity', compact ? 'text-[12.5px]' : 'text-[15px]', settled ? 'opacity-100' : 'opacity-30')}>{word.word}</div>
      {!compact && <div className="text-[10.5px] tabular-nums text-faint">{word.dice.join('')}</div>}
    </div>
  );
}

/** Columns that give even rows: 6 → 3×2, 8 → 4×2, 9 → 3×3, 10 → 5×2, 7 → 4+3. */
function columns(n: number) {
  if (n <= 4) return n;
  if (n % 5 === 0) return 5;
  if (n % 3 === 0) return 3;
  return 4;
}

/** Words in a numbered grid: same-width cards, even rows. */
export function WordRow({ words, rolling, compact }: { words: RolledWord[]; rolling?: boolean; compact?: boolean }) {
  return (
    <ol className="grid gap-2" style={{ gridTemplateColumns: `repeat(${columns(words.length)}, minmax(0, 1fr))` }} aria-label="Words">
      {words.map((w, i) => (
        <li key={`${i}-${w.word}`} className="relative">
          <span className="absolute left-1.5 top-1 font-heading text-[10.5px] tabular-nums text-faint">{i + 1}</span>
          <WordCard word={w} index={i} rolling={rolling} compact={compact} />
        </li>
      ))}
    </ol>
  );
}

/** The Talus mark: a die face (five) in the signal square. */
export function Mark({ size = 28 }: { size?: number }) {
  return (
    <div className="flex shrink-0 items-center justify-center rounded-md bg-signal" style={{ width: size, height: size }}>
      <svg width={size * 0.6} height={size * 0.6} viewBox="0 0 10 10" aria-hidden>
        {[[2.5, 2.5], [7.5, 2.5], [5, 5], [2.5, 7.5], [7.5, 7.5]].map(([x, y]) => (
          <circle key={`${x}${y}`} cx={x} cy={y} r={1.05} fill="white" />
        ))}
      </svg>
    </div>
  );
}
