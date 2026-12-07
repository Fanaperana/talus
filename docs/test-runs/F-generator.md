# F. Generator

Summary: 5 tests, 3 pass and 2 fixed. Fixed: the word count select was cut off, very long guess times ran past their tile, and an old dice error stayed on screen. Two smaller UI fixes were also made.

| ID | Result | Note |
| --- | --- | --- |
| F1 | pass | 6 words in a 3×2 grid, phrase line, Strong pill, stats 6 / 77.5 bits / 3,502 years. |
| F2 | fixed | Grids for 3 to 12 words: 3, 4, 5, 3+3, 4+3, 4+4, 3+3+3, 5+5, 4+4+3, 3×4. 11 words is prime, so its last row has 3. Bits go up by 12.9 per word. **Bug 1:** the select showed "12 word" because the text was cut off. Fixed by widening it from `w-28` to `w-32` in `src/pages/generator.tsx` (same fix in `src/components/recipe.tsx`). **Bug 2:** from 9 words on, the guess time ("774,297,813,382,276,500 billion years") ran past its tile. Fixed in `crackTime`: from 10¹⁵ years on it now reads "7.7 × 10²⁶ years". |
| F3 | pass | Capitalize and every separator (Dash, Dot, Underscore, None, Space) change only the phrase line. The words, the page and the dialogs stay as they were. |
| F4 | fixed | Typing 3 faces shows "Type at least five dice faces". `47 11111` shows "invalid input: dice show 1 to 6 only". `11111 66666 …` gives abacus, zoom and 4 more words. **Bug:** after the error, cutting the input back to fewer than 5 faces left the old error showing. Fixed: the dice effect now clears the error. |
| F5 | pass | The header "Copy phrase" and the inline Copy both show the toast "Phrase copied. Clears in 20 s". The clipboard held the exact phrase each time (`Manhood Prissy …`, then the Dash version). |

Other fixes made on this page:
- The cut-off phrase line now has a `title` tooltip.
- The strength pill is hidden when there is no phrase. Before, an empty dice box showed a red "Weak" pill.

Not fixed: `roll()` has no guard against an older answer arriving after a newer one. Changing the select fast from a script once showed stale words. A person clicking cannot change it that fast.
