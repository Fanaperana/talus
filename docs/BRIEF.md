# Talus: brief

**Goal line:** a local desktop vault where site passwords are rebuilt from dice-made secrets instead of
stored, opened by a diceware phrase plus a key that lives on the device, and usable by AI agents over MCP
without the agent ever seeing a password unless the user approves it in the app.

## User

One person who manages their own logins, uses AI agents (Claude Code and similar) and no longer trusts a
single master password guarding a vault file that can be copied.

## Problem, in their words

"Even a locked vault password is not that reliable these days." The known ways vaults fall:

1. The vault file is stolen and the master password is guessed offline (the LastPass case).
2. The master password is weak or reused.
3. Malware or an agent reads secrets off the machine or out of the clipboard.

## What we build

- **Two keys to open.** A diceware phrase (EFF list, 6+ words) and a 160-bit device key kept in the OS
  credential store. The vault file alone cannot be guessed, however weak the phrase.
- **Real dice.** The phrase and any password can come from physical dice: the user types the rolls, the
  app shows each roll turning into a word. Or the OS random source rolls for them.
- **Rebuilt passwords.** An entry stores a recipe (site, login, counter, rules), never the password.
  The password is computed from a 256-bit seed when it is needed. Changing it is a counter bump.
- **Details stored encrypted.** Site, username, email, notes, tags and any custom field.
- **MCP.** Agents get scoped tokens. They can search and read details and ask the app to copy a password.
  Seeing a password needs the user's approval in the app, once or for a few minutes.
- **Clipboard care.** Copied secrets are kept out of Windows clipboard history and cleared after 20 s.
- **Auto-lock** after idle minutes, and on demand.

## Not built (now)

Browser autofill, sync between devices, sharing, mobile, a decoy vault (planned later, idea 4), imports other than
Google Passwords / Chrome CSV.

## Added 2026-12-06: import

Google Passwords / Chrome CSV import. Imported passwords are kept encrypted in the body (`Entry.legacy`) until the
user switches the site to the rebuilt password (`Change::SwitchToRebuilt`, or a rotation), which erases them.

## Done when

A fresh clone runs with `pnpm dev:app`; a user creates a vault with real or virtual dice, adds 5 entries,
copies a password that clears itself, locks and unlocks with phrase + device key, and Claude Code connected
with a token can search entries, copy a password, and reveal one only after an approval click.

## Rival

Bitwarden / 1Password (stored passwords, one master secret) and LessPass (rebuilt passwords, no details,
one master secret). Talus beats both on "a copied vault file is worthless" and on agent access.

## One metric

Bits an offline attacker must guess with only the vault file: Bitwarden = the master password (often
< 40 bits); Talus = phrase bits + 160 device-key bits.

## Risk tier

**Critical** (keys and passwords): failure-path tests, property tests on the derivation, a fresh-context
security review.
