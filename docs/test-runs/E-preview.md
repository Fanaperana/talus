# E. Entry preview

Summary: 10 rows: 8 pass, 1 fixed, 1 n/t. Copy, reveal, rotate, restore, forget and delete work. Clipboard checked with
`Get-Clipboard`: secrets clear after 20 s, login and email do not. Tested on a fake entry, Quillworks, made in D and
deleted in E9.

| ID | Result | Note |
| --- | --- | --- |
| E1 | pass | Toast "Password copied. Clears in 20 s"; clipboard = the password from `reveal_password`; empty 21 s later. |
| E2 | pass | Eye shows the password, the label becomes "Hide password", a second click hides it. |
| E3 | pass | "Login copied" / "Email copied"; clipboard `mara.quill` / `mara@example.org`; the email was still on the clipboard 22 s later (not cleared, as expected). |
| E4 | fixed | Eye shows `4417-fake` and hides it again; Copy: toast "Recovery PIN copied. Clears in 20 s", clipboard holds it, empty 21 s later. Bug: the eye button's label stayed "Show Recovery PIN" while shown. Fixed in `src/pages/entries.tsx` (Show/Hide, like the password eye). |
| E5 | n/t | Would open a real browser. The link is a `type=button` with title "Open <url>". |
| E6 | pass | Cancel and X: nothing changed. Confirm: toast "New password ready", Version 2, history row "Version 1 · replaced by a new one by you". |
| E7 | pass | Copy on an earlier row: clipboard = the old password, toast "Clears in 20 s". Restore… → Cancel: no change. Restore: toast, counter back to 0, the password equals the old one, and the replaced one is kept as "Version 2 · replaced by a restore". |
| E8 | pass | Forget all: toast "Earlier passwords erased", `history` empty, the section is gone. |
| E9 | pass | Cancel: nothing. Delete: toast "Entry deleted", gone from the list (9 → 8), preview closed. |
| E10 | pass | Edit opens "Edit Quillworks" with every field filled in, including the custom field and notes. |

## Other findings (not fixed, for the owner)

- Forget all erases every earlier password with one click on faint text, with no confirmation, and it cannot be undone. Delete and New password both ask first. A confirmation is worth adding.
- History rows show only `Version N` (the counter). After a login edit, the current password and the history row both read "Version 1", and two rows can share a number. Adding the login or a short date would tell them apart.
- A revealed password hides itself after 30 s; a revealed secret field stays shown until the user hides it or changes entry.
