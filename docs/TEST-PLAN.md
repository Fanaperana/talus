# Talus: user test plan

Every screen, button, switch, field, key and edge case, tested in the real window from the user's side through the
Tauri MCP server (`hypothesi/mcp-server-tauri`, tools `mcp__tauri__*`) on `pnpm dev:app` (bridge on 127.0.0.1:9224).
Results go in `docs/test-runs/<area>.md` as `ID | result | note`:

- **pass**: works as the expected column says.
- **fixed**: failed, was fixed in this pass, and passed when tested again.
- **fail**: still fails (with the reason).
- **n/t**: cannot be driven by the automation (native file/folder dialogs, a real browser opening, approving an agent's
  own request). The command behind it is called instead where possible, and the note says so.

Test vault: `TALUS_DIR=tmp/uitest`. Test data: fake people only (Mara Quill, example.org).

## A. Create a vault

| ID | Action | Expected |
| --- | --- | --- |
| A1 | First launch, empty folder | "Roll your phrase", 6 words in a 3×2 numbered grid, strength pill, Copy words, Restore a backup… |
| A2 | Roll again 3 times | New words each time, grid stays 3×2, no layout jump |
| A3 | Word count 7, 8, 9, 10 | Grid 4+3, 4×2, 3×3, 5×2; bits update (12.9 per word) |
| A4 | Copy words | Button shows Copied, note appears, clipboard holds the phrase; clears after 20 s |
| A5 | Real dice tab, empty | Placeholder box, "I wrote it down" disabled |
| A6 | Type 4 faces | No words yet, no error |
| A7 | Type a 7 or 0 | Clear error "dice show 1 to 6 only" |
| A8 | Type 5 groups of 5 | 5 words, "Use at least 6 words", button disabled |
| A9 | Type 6 groups | 6 words, button enabled; `11111` = abacus, `66666` = zoom |
| A10 | Confirm screen: type a wrong phrase | "Not yet", Create disabled |
| A11 | Confirm with different case and double spaces | "Matches", Create enabled |
| A12 | Back | Returns to the roll with the same words |
| A13 | Create vault | "Creating…", then the recovery kit (9 groups) |
| A14 | Kit: wrong last group / right last group (lower case) | Button disabled / enabled |
| A15 | Open my vault | Empty entries list |

## B. Unlock and lock

| ID | Action | Expected |
| --- | --- | --- |
| B1 | Lock with the sidebar Lock button | Unlock screen |
| B2 | Unlock with an empty phrase | Unlock disabled |
| B3 | Eye button | Phrase shown / hidden; nothing submitted |
| B4 | Wrong phrase | "wrong phrase or device key", still locked |
| B5 | Right phrase | Unlocks to the last list |
| B6 | Ctrl+L | Locks |
| B7 | Use recovery kit with a typo | Clear "not valid" error before any slow work |
| B8 | Use recovery kit, right kit | Unlocks |
| B9 | Auto-lock: set 1 min, wait idle | Locks, toast "Locked after idle time" |
| B10 | Enter key in the phrase field | Submits (same as Unlock) |

## C. Entries list

| ID | Action | Expected |
| --- | --- | --- |
| C1 | Empty state | Key icon, title, sentence with an import link |
| C2 | Filter: word inside a title ("bank" finds Nordbank), no match | Rows filtered / "Nothing matches" |
| C3 | Sort by each column header | Order changes, arrow shown |
| C4 | J/K, `/`, Esc | Move selection, focus filter, close preview |
| C5 | Click a row | Side preview; Login and Last used columns hide, nothing cut off |
| C6 | Tag in sidebar; To switch in sidebar | Only those rows, title shows #tag / To switch, counts right |
| C7 | Resize the preview by dragging | Width changes and is kept |

## D. Entry form (new and edit)

| ID | Action | Expected |
| --- | --- | --- |
| D1 | New entry, Add entry with no site | Add disabled |
| D2 | Type a site | Live password preview + strength |
| D3 | Toggle **every** switch (capitalize, digits, symbol; lower, upper, digits, symbols) | Only the switch flips; preview changes; dialog stays open, **nothing saved** |
| D4 | Words / Characters tabs | Recipe switches, dialog stays open, nothing saved |
| D5 | Word count, separator selects | Preview updates |
| D6 | Characters length 4 / 200 / text | Clamped to 8..128 |
| D7 | Add field, type, Secret switch, remove field | Field rows behave, Secret masks the value, nothing saved |
| D8 | Paste a URL first, leave site empty, blur | Site filled from the URL |
| D9 | Tags "Work, #dev, dev ops" | Saved as work, dev, dev-ops |
| D10 | Save | Toast, preview opens on the new entry |
| D11 | Edit: change notes only | No "changes the password" warning |
| D12 | Edit: change login | Warning shown; after save the old one is under Earlier passwords |
| D13 | Cancel / Esc / X | Closes, nothing saved |
| D14 | Enter in a text field | Submits only when the form is valid |

## E. Entry preview

| ID | Action | Expected |
| --- | --- | --- |
| E1 | Copy | Toast "clears in 20 s", clipboard = password, cleared after 20 s |
| E2 | Eye | Password shown, hides again (button) |
| E3 | Copy login / email | Copied (not cleared) |
| E4 | Secret field: eye, copy | Shown / copied with clear note |
| E5 | URL click | Opens in the browser (n/t: would open a real browser) |
| E6 | New password… → Cancel / confirm | Cancel: nothing; confirm: version +1, history row "replaced by a new one by you" |
| E7 | Earlier passwords: Copy, Restore… → Cancel / Restore | Copy works; restore brings it back and keeps the replaced one |
| E8 | Forget all | List gone |
| E9 | Delete… → Cancel / Delete | Cancel: nothing; Delete: gone, preview closed |
| E10 | Edit button | Form opens with the entry |

## F. Generator

| ID | Action | Expected |
| --- | --- | --- |
| F1 | Open | 6 words, 3×2 grid, phrase line, stats |
| F2 | Counts 3..12 | Even grid, bits and guess time update |
| F3 | Separator, Capitalize switch | Phrase line changes, nothing else happens |
| F4 | Real dice: valid, invalid, partial | Words / error / waiting |
| F5 | Copy (header) and Copy (inline) | Toast, clipboard holds phrase |

## G. Import and switch

| ID | Action | Expected |
| --- | --- | --- |
| G1 | Open the import dialog from the menu, Ctrl+K and Settings | Same dialog |
| G2 | Choose a non-CSV / wrong CSV | Clear error, Import disabled |
| G3 | Choose a Google CSV (via the file input) | Preview list, counts, "Import N logins" |
| G4 | Import | added / already here / skipped; delete-CSV warning; lands on To switch |
| G5 | Import the same file again | All "already here" |
| G6 | Switch… on an entry: I changed it disabled until Copy new | Button state right |
| G7 | Copy current / Copy new / I changed it | Clipboard right; entry leaves To switch |

## H. Agents (MCP)

| ID | Action | Expected |
| --- | --- | --- |
| H1 | MCP off: New token disabled, empty state text | As described |
| H2 | Turn on | Running pill |
| H3 | New token: each switch, expiry select, tags; Create | Switches only flip; command shown once |
| H4 | Token list: scope text, expiry, revoke | Right text; revoked token refused over HTTP |
| H5 | Agent search/get over HTTP | Details only, no secrets |
| H6 | Agent copy_password | Clipboard gets it, toast in app |
| H7 | Agent reveal → Deny | Agent gets "did not approve" |
| H8 | Agent rotate → Deny | Password unchanged |
| H9 | Approve dialogs (Allow) | n/t: the automation must not approve its own request; covered by MCP unit tests |

## I. Activity

| ID | Action | Expected |
| --- | --- | --- |
| I1 | After the above | Every action listed with actor and entry, errors in red, no secrets |

## J. Settings

| ID | Action | Expected |
| --- | --- | --- |
| J1 | Lock after idle: 0, 999, text | Clamped to 1..240 |
| J2 | Clipboard seconds, MCP port bounds | Clamped |
| J3 | Default recipe switches | Saved, nothing else happens |
| J4 | Change phrase: wrong current / short new / right | Error / disabled / done; unlock with the new one |
| J5 | Recovery kit: wrong / right phrase | Error / kit shown |
| J6 | Back up now | Pill "Backed up just now", file in the folder |
| J7 | Choose backup folder | n/t (native dialog); set `backup_dir` through settings instead |
| J8 | Restore a backup | n/t dialog; `restore_backup` command: locks, restores, old vault kept |
| J9 | Recover from a compromise: disabled until all filled; run | New kit, everything To switch, tokens revoked |

## M. Global

| ID | Action | Expected |
| --- | --- | --- |
| M1 | Ctrl+K: every command | Each runs |
| M2 | Light / dark | Every screen readable |
| M3 | Window at 1024×768 | Nothing cut off or overlapping |
| M4 | Console after a full pass | No errors |

## N. Edge cases

| ID | Action | Expected |
| --- | --- | --- |
| N1 | Unicode (Thai, emoji) in title, site, tags, search | Stored and found |
| N2 | 300-character title | Refused with a clear message (limit 500) or truncated in the list with a tooltip |
| N3 | Fast double click on Add entry, Copy, New password confirm | One action only |
| N4 | Same site + login twice | Allowed for manual entries (same password), shown as two rows |
| N5 | Notes with 3 lines | Shown with line breaks |
| N6 | Control character in a field (via paste) | Clear error, nothing saved |

## P. Entry form v2: details list and password source

| ID | Action | Expected |
| --- | --- | --- |
| P1 | New entry | Name, Site; Details rows Username, Email, URL; Password with "Talus makes it" / "I have one"; Tags, Notes |
| P2 | Detail key combobox: open the list, pick PIN | Key set; value masked (secret on); Secret switch shown |
| P3 | Type a key not in the list ("Library card") | Accepted as typed |
| P4 | Add detail, Remove detail (incl. Username) | Rows added/removed; nothing saved; dialog stays open |
| P5 | URL row value, leave it, Site empty | Site filled from the URL |
| P6 | Talus makes it: preview uses the Username row | Preview changes when Username changes; "builds pw" note on the Username row |
| P7 | I have one: Add disabled until a password is typed; eye shows/hides; strength pill | As described; nothing saved by the toggles |
| P8 | Save with I have one | Entry is To switch; Copy gives exactly the typed password |
| P9 | Edit that entry | Opens on "I have one", empty field with "stored; type to replace"; saving without typing keeps the password |
| P10 | Edit, type a new password, save | Copy gives the new one; Earlier passwords has the old one (Restore works) |
| P11 | Edit a rebuilt entry, I have one, type, save | Warning shown before saving; Copy gives typed; the Talus one in Earlier passwords |
| P12 | Edit an own-password entry, switch to "Talus makes it" | Notice pointing to Switch…; saving does not change the password |
| P13 | A detail with a value but no name | Red hint; Save disabled |
| P14 | Edit an entry with login, email, URL and custom fields | Rows Username, Email, URL, then the custom fields; saving unchanged keeps everything |
| P15 | Two "Email" rows | First is the email, second saved as a custom field "Email" |
| P16 | An agent update_entry / add_entry with a "password" argument | Ignored: agents cannot set a password |
| P17 | Every switch, tab and button in the form | Only does its own job; never saves or closes the dialog |
