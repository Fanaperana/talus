<div align="center">

<img src="assets/icon.svg" width="88" alt="Talus icon: a die showing five" />

# Talus

**A password vault where nothing worth stealing is stored.**
Passwords are rebuilt from dice-made secrets when you need them. The vault opens only with a diceware phrase *and* a
key that lives on your device. AI agents can use it over MCP without ever seeing a password unless you click Allow.

[![CI](https://github.com/Fanaperana/talus/actions/workflows/ci.yml/badge.svg)](https://github.com/Fanaperana/talus/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-orange.svg)](LICENSE)
![Tauri 2](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)
![Rust](https://img.shields.io/badge/core-Rust-B7410E?logo=rust&logoColor=white)
![React 19](https://img.shields.io/badge/UI-React%2019-61DAFB?logo=react&logoColor=black)
![MCP](https://img.shields.io/badge/MCP-ready-7C3AED)
![Platform](https://img.shields.io/badge/tested%20on-Windows%2011-0078D4?logo=windows&logoColor=white)
![Passwords](https://img.shields.io/badge/passwords-rebuilt%2C%20not%20stored-success)
![Tests](https://img.shields.io/badge/tests-59%20passing-success)
![User tested](https://img.shields.io/badge/user%20tested-114%20checks-success)
![Import](https://img.shields.io/badge/import-Google%20Passwords-4285F4?logo=google&logoColor=white)

<img src="docs/screenshots/entries-light.png" alt="Talus: entries list with the Nordbank entry open in the side preview" width="900" />

</div>

## Why

Password vaults usually fall in one of three ways:

1. **The vault file is copied, then the master password is guessed offline.** That is how breached vault backups get
   cracked: the master password is the only thing between the attacker and everything.
2. **The master password is weak or reused.**
3. **Something on the machine reads secrets:** malware, the clipboard history, or now an AI agent with too much access.

Talus is built against all three:

| Threat | What Talus does |
| --- | --- |
| Copied vault file | Opening needs your phrase **plus** a 160-bit device key kept in the OS credential store. The file alone is useless, however weak your phrase. |
| Weak master password | The phrase is rolled with dice from the EFF list of 7,776 words: 6 words = 77.5 bits. You can roll **real dice** and type the faces. |
| Stored passwords leaking | Talus makes passwords, it does not keep them. Each entry holds a *recipe* (site, login, counter, rules); the password is computed from a 256-bit seed when you copy it. (Imported passwords are the one exception, until you switch them.) |
| Clipboard | Copied secrets are excluded from Windows clipboard history and cloud sync, and cleared after 20 s if still on the clipboard. |
| Passwords you already have | Type one in (**I have one**) or import Google Passwords. It is kept encrypted until you switch the site to a rebuilt one. |
| Moving in | Import your **Google Passwords / Chrome** export. Old passwords keep working, and a *To switch* list walks you through replacing each with a rebuilt one, after which the old one is erased. |
| AI agents | Scoped MCP tokens that expire (30 days by default). Agents can read details and *copy* a password to your clipboard without seeing it. Seeing a password, or changing one, needs your click in the app. |
| Mistakes and lock-outs | Every entry keeps its last 10 passwords: any rotation or edit (yours or an agent's) can be undone in one click. |
| Losing the vault | Encrypted backups once a day (the newest 10), to a folder you choose: a USB drive or a synced folder. |
| A suspected compromise | **Recover from a compromise** replaces the phrase, device key, data key and seed, revokes every token, and walks you through changing each site without breaking a login. |

## Screenshots

| Roll your phrase | Generator with real dice |
| --- | --- |
| <img src="docs/screenshots/create.png" alt="Creating a vault: six words in a 3 by 2 grid, each with its five dice" /> | <img src="docs/screenshots/generator.png" alt="Generator: eight words from typed dice rolls, 103.4 bits" /> |
| **An agent asks for a secret** | **Edit an entry** |
| <img src="docs/screenshots/approval.png" alt="Approval dialog: Claude Code asks for the Card PIN of Nordbank" /> | <img src="docs/screenshots/entry-form.png" alt="Entry form with the live rebuilt password and recipe" /> |
| **Import from Google Passwords** | **Switch an imported login** |
| <img src="docs/screenshots/import.png" alt="Import dialog: six logins found in a Google Passwords CSV" /> | <img src="docs/screenshots/switch.png" alt="Switch dialog: copy current, copy new, confirm" /> |
| **Agents and tokens** | **Dark mode** |
| <img src="docs/screenshots/agents.png" alt="Agents page with MCP server running and two tokens" /> | <img src="docs/screenshots/entries-dark.png" alt="Entries in dark mode" /> |

The **[user manual](docs/MANUAL.md)** walks through every screen.

## Requirements

- Windows 10 or 11 (tested on Windows 11). macOS and Linux builds compile the same code but are not tested yet.
- [Rust](https://rustup.rs) 1.87 or newer, [Node.js](https://nodejs.org) 22, [pnpm](https://pnpm.io) 10.
- The [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/) (WebView2 and the MSVC build tools on Windows).

## Install and run

```bash
git clone https://github.com/Fanaperana/talus.git
cd talus
pnpm install
pnpm tauri dev          # run the app
pnpm tauri build        # Windows installer in target/release/bundle/nsis/
```

The vault is stored in `%APPDATA%\io.sparsecore.talus\vault.talus`. Set `TALUS_DIR` to use another folder (handy
for trying it out without touching a real vault).

## Import from Google Passwords

1. On [passwords.google.com](https://passwords.google.com) (or in Chrome's Google Password Manager), open
   **Settings → Export passwords** and save the CSV.
2. In Talus, choose **Import from Google Passwords…** (workspace menu, `Ctrl+K`, or Settings) and pick the file.
3. Talus shows what it found, skips logins it already has, and imports the rest with their current passwords.
4. **Delete the CSV** and empty the Recycle Bin: it holds every password in plain text.
5. Work through **To switch** at your own pace: for each site, copy the current password, set the new Talus password
   on the site, and press **I changed it on the site**. Talus then erases the imported password.

Until an entry is switched, its imported password is stored encrypted inside the vault body (never in the file in
plain text, never sent to the UI or to agents as such).

## Connect Claude Code (or any MCP client)

1. In Talus, open **Agents**, turn on the MCP server, and press **New token**.
2. Pick what the token may do (copy, reveal with approval, edit, limit to tags).
3. Run the command it shows once:

```bash
claude mcp add --transport http talus http://127.0.0.1:47851/mcp --header "Authorization: Bearer tls_..."
```

Tools: `search_entries`, `get_entry`, `list_tags`, `generate_passphrase`, and with the right scope `copy_password`,
`reveal_password`, `reveal_field`, `add_entry`, `update_entry`, `rotate_password`. The server listens on 127.0.0.1
only, refuses browser origins other than localhost, and answers a locked vault exactly like a bad token.

## How it works

```
phrase ─▶ Argon2id (64 MiB, 3 passes) ─┐
                                       ├─▶ BLAKE3 derive_key ─▶ key-encryption key ─▶ unwraps the data key
device key (OS credential store) ──────┘
data key ─▶ XChaCha20-Poly1305 ─▶ vault body: entries, seed, tokens, audit log
seed + (site, login, counter, recipe) ─▶ keyed BLAKE3 stream ─▶ uniform draws ─▶ your password
```

- **Diceware.** Words are drawn with rejection sampling, so all 7,776 are equally likely (a chi-square test over
  777,600 draws checks it). Typed dice are mapped exactly like the EFF list: `11111` = abacus … `66666` = zoom; a
  test checks every one of the 7,776 lines.
- **Rebuilt passwords.** The same inputs always give the same password; change the site, the login, the recipe or
  the counter and you get an unrelated one. A known-answer test pins the derivation so an update can never silently
  change your passwords.
- **Changing the phrase** re-wraps the data key. Your passwords stay the same, because they come from the seed.
- **One write path.** Every change goes through `change::apply`, which validates it, saves atomically (temp file and
  rename), rolls back on failure and writes an audit line that never contains a secret.

The full reasoning, alternatives and failure cases are in [docs/decisions/key-design.md](docs/decisions/key-design.md).

### Measured

| What | Number | How |
| --- | --- | --- |
| Unlock key derivation (Argon2id 64 MiB, t=3) | 159 ms median of 5 | `cargo run --release -p talus-core --example kdf_time` on the dev desktop |
| Entropy, 6 diceware words | 77.5 bits | 6 × log₂ 7776 |
| Entropy, default site password (5 words, capitals, 2 digits) | 71.3 bits | `Recipe::bits` |
| Device key | 160 bits | 20 bytes from the OS random source |
| Windows installer | 2.78 MiB | `pnpm tauri build` (NSIS, release with LTO) |

## Project layout

```
crates/core/     all logic: crypto, diceware, rebuild, vault file, change log, tokens, import (no UI)
crates/mcp/      MCP server over Streamable HTTP on 127.0.0.1
src-tauri/       thin desktop shell: commands, clipboard, auto-lock, approvals
src/             React 19 + Tailwind 4 UI
docs/            brief, key design decision, user manual, screenshots
```

## Tests

```bash
cargo test --workspace                                   # 59 tests: core 51, MCP 8
cargo clippy --workspace --all-targets -- -D warnings
pnpm typecheck
```

The tests cover both unlock factors (wrong phrase, missing device key, wrong device key, recovery kit on a new
device, typo in the kit), tampered and future-format vault files, rollback of failed writes, no secrets in the file or
the audit log, uniform word and character draws, property tests on recipes, and every MCP rule (bad token, foreign
origin, locked vault, tag scopes, copy without exposure, reveal denied and approved), and the Google CSV import
(quotes, multi-line notes, BOM, Android app logins, duplicates, bad rows), undo (agent rotation undone, edits
remembered, imported passwords surviving a rotation, the 10-entry cap), agent password changes needing approval,
backups (keep 10, restore keeps the replaced vault, once-a-day auto), recovery (old phrase, old kit and old tokens stop
working, logins keep working) and token expiry. CI runs them on Windows.

**Tested as a user, too.** [docs/TEST-PLAN.md](docs/TEST-PLAN.md) lists 114 checks over every screen, button, switch,
field and edge case. They were run in the real window through the Tauri MCP server
([hypothesi/mcp-server-tauri](https://github.com/hypothesi/mcp-server-tauri)) with `pnpm dev:app`; results per check
are in [docs/test-runs/](docs/test-runs/): 82 pass, 28 fixed during the pass, 0 fail, 4 not drivable (native file
dialogs, opening a real browser, and approving an agent's own request, which the automation must not do).

## Security model

| Attacker | What they get |
| --- | --- |
| Has a copy of `vault.talus` or a backup | Nothing usable: they need the 160-bit device key **and** your phrase (Argon2id, 64 MiB). |
| On the network or a website | Nothing: the MCP server listens on 127.0.0.1 only and refuses browser origins other than localhost. |
| Steals the laptop while off | Needs your Windows login for the device key, then your phrase. |
| An AI agent, or a prompt injection in it | Only what its token allows, until it expires. No password is shown or changed without your click; changes can be undone. |
| Malware running as you | What any password manager loses. Recover afterwards with new keys. |

Talus is version 0.1 and has not had an independent security review.

## Known limits

- Tested on Windows 11 only. macOS (Keychain) and Linux (Secret Service) are wired up but untested.
- No browser autofill and no sync between devices.
- Import reads Google Passwords / Chrome CSV exports only (Bitwarden, 1Password and others are not supported yet).
  Imported passwords are stored, encrypted, until you switch each site; only then is the entry fully rebuilt.
- If you lose both the device key and the recovery kit, the vault cannot be opened. That is the point, so write the
  kit down.
- Malware running as you can read the device key from the Windows credential store and log your phrase, like it can
  with any password manager. Talus narrows the window (auto-lock, clipboard clearing, approvals) and gives you
  **Recover from a compromise** afterwards, but cannot stop it.
- Backups made before a recovery still open with the old phrase and kit: delete them after recovering.
- Agent tokens live in plain text in the agent's config file; expiry and narrow scopes limit what a copied one can do.
- Not audited by a third party yet.

## License

[MIT](LICENSE). The EFF large wordlist is © Electronic Frontier Foundation, CC BY 3.0 US
(see [NOTICE](crates/core/assets/wordlists/NOTICE.md)).
