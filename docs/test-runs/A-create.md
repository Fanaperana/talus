# A. Create a vault

13 pass, 2 fixed, 0 fail, 0 n/t. Vault created in `tmp/uitest` from dice rolls; phrase and kit in `tmp/uitest-secrets.txt`.

| ID | Result | Note |
| --- | --- | --- |
| A1 | pass | "Roll your phrase", 6 words 3×2, Strong pill, 77.5 bits, Copy words, Restore a backup… |
| A2 | pass | 3 rolls, new words each time; grid 3 columns, card height 525 px every time (no jump) |
| A3 | fixed | Grids 4+3, 4+4, 3+3+3, 5+5; bits 90.5 / 103.4 / 116.3 / 129.2. Two layout bugs at 10 words: the word select read "10 word" (cut off, `w-28`) and the index numbers sat on top of the first die. Fixed: select `w-32` (`src/pages/lock.tsx`), card top padding leaves room for the number (`src/components/dice.tsx`, also in compact cards and the Generator) |
| A4 | pass | "Copied" + note; `Get-Clipboard` held the phrase; empty after 21 s; button back to "Copy words" |
| A5 | pass | Dashed placeholder "Words appear here as you type rolls"; "I wrote it down" disabled |
| A6 | pass | `1234`: no words, no error, 0 words / Weak |
| A7 | fixed | Bad faces were only flagged after 5 digits (a lone `7` showed nothing), and the message read "invalid input: dice show 1 to 6 only". Now any 0/7/8/9 shows "Dice show 1 to 6 only." at once (`src/pages/lock.tsx`). `12347` and `10234` were refused before and after |
| A8 | pass | 5 words, Fair 64.6 bits, "Use at least 6 words", button disabled |
| A9 | pass | `11111 … 66666` = abacus … zoom, button enabled, no warning |
| A10 | pass | One wrong letter: "Not yet", Create disabled; Enter did not submit |
| A11 | pass | Upper case, leading/double spaces: "Matches", Create enabled |
| A12 | pass | Back: same 6 words, dice tab and rolls kept |
| A13 | pass | Kit shown with 9 groups. Creation finished in under 100 ms, so "Creating…" was not caught on screen |
| A14 | pass | `h2yb` disabled, `h2ya` (lower case) enabled |
| A15 | pass | All entries, 0, empty state; no console errors |

Note: Enter in the "last group" field does nothing (the kit step is not a form); not in the plan, left as is.
