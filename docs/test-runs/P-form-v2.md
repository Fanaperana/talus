# P. Entry form v2: details list and password source

Pass on 2026-12-08 (vault `tmp/uitest`, 1280x800 and 1024x768): 15 pass, 2 fixed, 0 fail (the P2 datalist popup itself is n/t). I fixed 4 small frontend issues. Rust is untouched.

| ID | Result | Note |
| --- | --- | --- |
| P1 | pass | New entry: Name, Site, Details rows Username/Email/URL ("builds pw" on Username), Password segment "Talus makes it" / "I have one", recipe, Tags, Notes. |
| P2 | pass (dropdown n/t) | The native datalist popup does not show in screenshots (n/t). Typing `PIN` turns the Secret switch on and the value input becomes `type=password` (4821 masked). Note: a key typed after its value is filled does not turn Secret on (by design: it keeps an existing value's choice). |
| P3 | pass | "Library card" accepted as typed, Secret off. |
| P4 | pass | Add detail adds an empty row. Removing Library card and Username removes the rows, the preview falls back to the no-login password, the dialog stays open and the count stays 14. |
| P5 | pass | URL `https://www.library.example.org/login`, blur → Site `library.example.org`, preview appears. |
| P6 | pass | Typing Username `mara-quill` changes the preview (Stoppable-… → Dramatize-…). "builds pw" appears on the Username row only. |
| P7 | fixed | Add is disabled until a password is typed. The eye shows and hides it, a strength pill appears, nothing is saved. Fixed: the help text ended "with Switch…." (double stop). Fixed: the dialog content jumped about 7 px sideways when its scrollbar came and went (the form is shorter in "I have one"). Shared `Dialog` now uses `scrollbar-gutter: stable`. |
| P8 | pass | Saved: entry shows To switch (sidebar 12 → 13). Copy → clipboard `Quill-Lib#2026` exactly. |
| P9 | pass | Edit opens on "I have one" with an empty field "•••••••• stored; type to replace". Save without typing keeps `Quill-Lib#2026`. |
| P10 | fixed | New password typed and saved: Copy gives `Quill-Lib#2027!`. Earlier passwords shows the old one, and Restore makes `Quill-Lib#2026` current again. Fixed: the history row said "Old password · replace by you" because reason `replace` was missing from `REASON` in `src/pages/entries.tsx`. It now says "replaced by a typed one by you". |
| P11 | pass | Edit Linear (rebuilt), "I have one", typed password: amber "This replaces the Talus password with yours…" shows before saving. Copy → `Linear-Typed-2026`. Earlier passwords: "Version 2 · replaced by a typed one". |
| P12 | pass | Own-password entry → "Talus makes it": notice pointing to Switch…, Save keeps `Quill-Lib#2026`, no history added. Fixed: "builds pw" and the Site hint "Builds the password, with the username" showed in this state, though the username builds nothing here. They now show only for rebuilt entries. |
| P13 | pass | A value with no name shows the red "Give every detail with a value a name." Save is disabled. |
| P14 | pass | Rows open as Username, Email, URL, then PIN, Email, Library card. Saving unchanged keeps login, email, URL, all 3 fields (PIN still secret) and the password, with no history added. Also on a rebuilt entry (Café): no warning, password and fields unchanged. |
| P15 | pass | Two Email rows: `email = mara@example.org`; the second is saved as custom field `Email = alt@example.org`, and the second row shows a Secret switch. |
| P16 | pass | Token P16 (write, no reveal). `add_entry` with `password` → new entry not imported, password rebuilt (`Schnapps-…83`). `update_entry` on Café and City Library with `password` → passwords unchanged (`Swan-…11`, `Quill-Lib#2026`). No approval dialog appeared. |
| P17 | pass | Clicked every non-closing button in the form: Add detail, both segments, Words/Characters, every recipe switch, Secret. The dialog stayed open each time and Cancel saved nothing (Café `updated_at` and password unchanged). With every character kind off, the preview shows a red error and Save is disabled. |

Other checks
- 1024x768: the form fits, scrolls inside the dialog, and no element overflows in either mode. 1280x800 is the same.
- Console errors: none from the app (the only one came from a wrong invoke I made).
- Not fixed (Rust, minor): an entry whose password the user typed is reported over MCP as `imported_from_another_manager: true`, and the preview banner says "yours, imported, or from before a key recovery". The MCP wording is misleading (`crates/mcp`, field name).
- Not fixed (Rust, minor): an agent `update_entry` that only carries the ignored `password` still bumps `updated_at` (`crates/core/src/change.rs` UpdateEntry always sets `updated_at`).
