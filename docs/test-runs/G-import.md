# G. Import and switch

Summary: 7 tests, 5 pass and 2 fixed. Main fix: the New entry form opened by itself on top of "Import done". This happened on any return to the entries page after New entry had been used once.

The test CSV was built in memory in the webview. Nothing was written to disk. It had 6 rows: a password with quoted commas, a note on two quoted lines, an `android://…@com.example.app/` URL, and one row with an empty password.

| ID | Result | Note |
| --- | --- | --- |
| G1 | pass | The workspace menu ("Import from Google Passwords…", opened with the keyboard), Ctrl+K "import", and Settings → Import… all open the same dialog. |
| G2 | fixed | A non-CSV `notes.txt` and `a,b,c\n1,2,3` both show "invalid input: this does not look like a Google Passwords export: it needs url, username and password columns", and Import stays disabled. **Bug:** after a good file, choosing a bad file still showed the good file's name on the drop zone, and the CSV text stayed in state. Fixed in `src/pages/import.tsx` `read()`: the error path now shows the bad file's name and clears the CSV. |
| G3 | pass | "5 logins found, 1 without a password left out". The list shows the right site for each row (`com.example.app` for the Android row). The button reads "Import 5 logins". |
| G4 | fixed | Result 5 added / 0 already here / 0 skipped, the red delete-CSV warning, and the app lands on To switch (6). Data checked with `get_entry` / `reveal_password`: the password `comma,inside,pw9` is intact, the two-line note is kept, and the Android URL is kept with site `com.example.app`. **Bug 1:** the New entry form opened on top of "Import done". Cause: `Entries` opened the form on mount whenever `addSignal` was not 0, so after any earlier New entry, every return to the entries page reopened it. Fixed: Entries clears the signal after use (`onAddHandled` in `src/App.tsx` and `src/pages/entries.tsx`). Checked both ways: Settings → All entries does not open the form, and New entry from Generator still does. **Bug 2:** the result never mentioned the row left out for having no password, though the preview did. Fixed: the result now shows "1 login without a password left out." |
| G5 | pass | Second import: 0 added / 5 already here / 0 skipped. The app stays on the current page. |
| G6 | pass | Switch… on Bramble Books: "I changed it on the site" is disabled at first, stays disabled after Copy current, and turns on after Copy new. |
| G7 | pass | Copy current put the imported `Gr33n-Leaf-42` on the clipboard (checked with Get-Clipboard). Copy new put `Illusive-Grunt-Subzero-Entail-Undoing75` there. After "I changed it", the toast reads "Bramble Books now uses its Talus password", `reveal_password` gives the same new password, `imported` is false, and To switch dropped from 6 to 5. |

"Open site" in the Switch dialog was not clicked (n/t: it would open a real browser).
