# B. Unlock and lock

10 pass, 0 fixed, 0 fail, 0 n/t.

| ID | Result | Note |
| --- | --- | --- |
| B1 | pass | Sidebar Lock: unlock screen, phrase field focused |
| B2 | pass | Empty phrase: Unlock disabled |
| B3 | pass | Eye shows the phrase as text, again hides it (type password); no error, still locked |
| B4 | pass | Wrong last word: "wrong phrase or device key", still locked |
| B5 | pass | Right phrase + Unlock: All entries. After a lock on Generator it came back to Generator (last page kept) |
| B6 | pass | Ctrl+L on Generator locks |
| B7 | pass | Kit with the last character missing, and with one wrong character (H2YB): "invalid input: that device key is not valid; check each group of four" within about 150 ms, still locked |
| B8 | pass | Right kit in lower case: unlocks |
| B9 | pass | `auto_lock_min` 1 through `set_settings`, no input: locked about 62 s later with toast "Locked after idle time". Set back to 5 |
| B10 | pass | Enter in the phrase field unlocks. The MCP keyboard tool sends untrusted events, which do not submit a form, so a real Enter was sent with Windows SendKeys to the focused window |

Notes:
- The "invalid input:" prefix on the kit error (and on dice errors) comes from the Rust error text; readable, but redundant.
- Unlock is fast (under 200 ms in the dev build).
