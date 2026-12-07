# C. Entries list

3 pass, 4 fixed, 0 fail, 0 n/t. Data: 7 entries added with `save_entry` (GitHub with a URL, Nordbank, Linear, Fjord Mail, Cloudvault Storage, Pinecone Pharmacy, Atlas Insurance; tags work, dev, home, money) and 1 imported with `import_commit` (Old Forum, for To switch).

| ID | Result | Note |
| --- | --- | --- |
| C1 | pass | Fresh vault: key icon, "No entries yet", sentence with the "import from Google Passwords" link |
| C2 | pass | "bank" finds only Nordbank (count 1); "quill" finds 6 by login; "zebra": "Nothing matches", count 0 |
| C3 | fixed | Headers did not sort at all: `Entries` never passed `sort`/`onSort` to `DataTable`. Added sort state (`src/pages/entries.tsx`): first click ascending, second descending, arrow next to the label; Name, Login, Password (strength, To switch first), Tags, Last used (empty last both ways). Each column checked both ways |
| C4 | pass | Esc in the filter blurs it; J, J, K, ArrowDown move the selection; `/` focuses the filter; Esc blurs, second Esc closes the preview |
| C5 | fixed | Preview opens, Login / Tags / Last used hide. Long titles were cut ("Pinecone Phar…") while the site next to them kept its space; now the site shrinks first and the title stays whole (`src/pages/entries.tsx`) |
| C6 | fixed | #money: 3 rows, title "#money", count 3; To switch: 1 row, title "To switch 1"; sidebar counts right. Bug: the preview stayed open on Nordbank after choosing #dev, where Nordbank is not listed (stale view). Now the preview closes when the tag or view changes (`src/pages/entries.tsx`) |
| C7 | fixed | Drag changes the width and it is kept after closing and reopening. Bug: dragging wider stored 720 while 592 was shown (the drag used a different limit than the display), so a larger window would open wider than the user chose. Same limit now (`src/components/data-table.tsx`); stored = shown = 592 |

Notes:
- Changes made with `invoke` (save, import, copy) do not refresh the sidebar counts or Last used until a reload; the UI paths call `refresh()` themselves, so this only affects setup. If an agent's MCP copy also updates Last used, check in H whether the list refreshes.
- Sort order resets on reload (not kept); fine for now.
- No console errors. `pnpm typecheck` passes.
