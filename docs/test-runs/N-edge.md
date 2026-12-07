# N. Edge cases

Summary: 6 tests, 2 pass, 2 fixed and 2 fail. Fixed: fast double clicks ran twice (two entries, two new passwords, two copies), and long titles had no tooltip. Still failing, in Rust: an emoji-only search returns everything, and notes and field values accept control characters.

| ID | Result | Note |
| --- | --- | --- |
| N1 | fixed | Retest after the fix in `entries::words` (split on spaces and ASCII punctuation only): `☕` finds only "Café ☕ ร้านกาแฟ" (0 before it existed, not all entries), `กาแฟ` finds it. Core test `search_keeps_emoji_and_thai_marks_inside_words`. |
| N2 | fixed | A 300-character title is saved and cut off with "…" in the list, the preview heading and the breadcrumb, but had no tooltip. Fixed: `title` tooltips on the list name, list site, preview title and preview site (`src/pages/entries.tsx`). A 600-character title is refused with the toast "invalid input: the title is longer than 500 characters", and the form stays open. The breadcrumb at the top of the preview still has no tooltip. |
| N3 | fixed | **Add entry:** a double click created 2 entries (`list_entries` 16 → 18). Fixed with a ref guard in `src/pages/entry-form.tsx` `save()`: `busy` is state and is not set yet during the second click. Checked with a real double click and with three synthetic clicks: 1 entry. **Copy:** a double click logged `entry.copy` twice and showed two toasts. Fixed: 1 audit event. **New password confirm:** a double click rotated twice (counter 0 → 2, two history rows). Fixed: counter 2 → 3, one history row. The same guard now covers Restore and Delete (a double click on Delete gave one "Entry deleted" and no error). All in `Detail` in `src/pages/entries.tsx` (`once` helper). |
| N4 | pass | The same site and login twice (`doubleclick.example` / mara) gives two rows with the same password (`reveal_password`). |
| N5 | pass | Notes `line one / line two ✓ / line three สาม` show on three lines in the preview. |
| N6 | fixed | Retest after the fix in `change.rs` (`check_text` on notes and field values; newline, CR and tab allowed): notes with BEL are refused ("notes: control characters are not allowed"), the dialog stays open, nothing saved; two-line notes save. Core test `notes_and_field_values_refuse_control_characters_but_keep_line_breaks`. |

All entries added in N were deleted. The imported entries from G were kept.
