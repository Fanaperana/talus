# D. Entry form (new and edit)

Summary: 14 rows: 10 pass, 4 fixed, 0 fail. No switch, tab, select or small button in the form submits or closes it
(checked by `list_entries` and the open dialog after every action, by mouse and by real OS Space/Enter keys). Fixed:
the length field could not be typed, typing right after opening was wiped, tabs lost the edited recipe, and an invalid
recipe left Add enabled.

| ID | Result | Note |
| --- | --- | --- |
| D1 | pass | Add entry is `type=submit` and disabled with no site. Every other button in the dialog is `type=button`. |
| D2 | pass | Site typed: live preview `Scanner-Work-…36`, Strong pill, 71.3 bits. |
| D3 | pass | Capitalize, digits, symbol (words) and lower, upper, digits, symbols (characters) each toggled by clicking the switch, and Capitalize and Secret also by their label text. Only that switch flipped, the preview changed, the dialog stayed open, and `list_entries` was unchanged after each toggle. Real OS Space and Enter on a focused switch (PowerShell SendKeys) toggled it and did not submit, though the form was valid. Same checks in Edit mode: switch on gives the "changes the password" warning, switch back removes it, nothing saved. |
| D4 | fixed | Tabs switch the recipe, the dialog stays open and nothing is saved, in New and in Edit. Bug: Characters → Words reset the recipe to the defaults, so in Edit an entry's own recipe (e.g. 7 words) was lost and the warning stayed on. Fixed in `src/components/recipe.tsx`: each tab remembers its last recipe. Retested: 7 words → Characters → Words gives 7 words. |
| D5 | pass | Word count 7 and separators `.` `_` space none: preview updates each time (all words change too, because the recipe is part of the derivation input in `rebuild.rs`: by design). |
| D6 | fixed | Bug: the length clamped on every keystroke, so clearing the field snapped to 8 and typing "16" gave 128 ("8"+"16"). Fixed in `src/components/recipe.tsx` (`LengthInput`: keeps the typed text, applies values in 8..128 live, clamps on blur). Retested: "16" → 16 chars, 4 → 8, 200 → 128, text → 8. |
| D7 | pass | Add field adds a row; Secret switch masks the value (`type=password`) and unmasks; the label text toggles it too; removing the second of two rows removes the right one. Nothing saved, dialog open throughout. |
| D8 | pass | URL `https://www.quillworks.example.org/signin?x=1` with empty site, then focus moved away: site became `quillworks.example.org`. (The automation's click does not move focus; a real focus change triggers the blur.) |
| D9 | pass | Tags `Work, #dev, dev ops` saved as `work, dev, dev-ops`; sidebar gained `dev-ops`, counts right. |
| D10 | fixed | Add entry: toast "Entry added", preview opens on the new entry, list 8 → 9. Bug: text typed within about 100 ms of opening New entry was wiped when the settings request answered (it replaced the whole draft). Fixed in `src/pages/entry-form.tsx`: reset at once, then only fill in the default recipe. Retested: input typed 30 ms after opening is kept. |
| D11 | pass | Edit, notes only: no warning; saved with a real Enter in Title; `password_changed_at` unchanged. |
| D12 | pass | Login `mara-quill` → `mara.quill`: warning shown; after Save, "Version 1 · changed by an edit by you" is under Earlier passwords. |
| D13 | pass | Cancel, Esc and X each close with nothing saved; reopening New entry shows an empty form. |
| D14 | fixed | Real Enter (SendKeys) in Title with a valid form submits; with no site it does not (submit disabled). Bug: with all four character kinds off, the preview showed "invalid input: pick at least one kind of character" in faint grey and Add stayed enabled (it then failed with an error toast). Fixed in `src/pages/entry-form.tsx`: the message is red and Add is disabled while the recipe is invalid. |

## Other findings

- `src/pages/settings.tsx` (area J, not fixed here): the auto-lock minutes, clipboard seconds and MCP port inputs clamp on every keystroke, the same bug as D6 (e.g. the port cannot be typed: "4" becomes 1024).
- Error toasts stay until dismissed. The code does this on purpose, but an old error stays on screen while the user keeps working.
- The console errors at the times of my edits (`RecipeEditor` error boundary) come from hot reload changing hooks. A clean open and tab switch afterwards logged no errors.
