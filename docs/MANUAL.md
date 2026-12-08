# Talus user manual

Talus keeps your logins in a local, encrypted vault. It does not store your passwords: it rebuilds each one from a
secret seed whenever you copy it. This manual walks through every screen.

- [1. Create your vault](#1-create-your-vault)
- [2. Unlock](#2-unlock)
- [3. Entries](#3-entries)
- [4. Add or edit an entry](#4-add-or-edit-an-entry)
- [5. Generator](#5-generator)
- [6. Agents (MCP)](#6-agents-mcp)
- [7. Approving an agent](#7-approving-an-agent)
- [8. Activity](#8-activity)
- [9. Settings](#9-settings)
- [10. Move to a new computer](#10-move-to-a-new-computer)
- [11. Import from Google Passwords](#11-import-from-google-passwords)
- [12. Undo a password change](#12-undo-a-password-change)
- [13. Backups](#13-backups)
- [14. Recover from a compromise](#14-recover-from-a-compromise)
- [Keyboard shortcuts](#keyboard-shortcuts)
- [Questions](#questions)

## 1. Create your vault

The first time you open Talus, it asks you to roll your phrase.

![Roll your phrase: six words in a grid, each with the five dice that pick it](screenshots/create.png)

1. **Roll for me** draws the words from your computer's secure random source. Press **Roll again** until you like
   them, or choose 7 to 10 words for more strength.
2. **I have real dice** lets you roll physical dice instead. Roll five dice per word, read them left to right and type
   the faces, for example `16655 25136 …`. The words appear in the grid as you type. Nothing you type leaves the
   computer.
3. Each card shows its number, its five dice, the word and the roll. The pill under the grid shows the strength: 6 words
   give 77.5 bits.
4. Write the words down on paper, then press **I wrote it down**.
5. Type the phrase once to prove you have it. Case and extra spaces do not matter.
6. Press **Create vault**. Talus derives the keys (about a second) and shows your **recovery kit**.

### The recovery kit

The kit is your **device key**: 9 groups of four characters, like `Y8BS-BECJ-…-79KQ`. Talus saves it in the Windows
Credential Manager, so you never type it on this computer. Write it down next to your phrase and keep both offline.
You need the kit:

- on a new computer, or
- if the Windows credential store is wiped (new Windows profile, reinstall).

Type the last group to confirm and press **Open my vault**. You can show the kit again later in **Settings**.

## 2. Unlock

![Unlock screen with the phrase field](screenshots/unlock.png)

Type your phrase and press **Unlock**. Two keys open the vault: the phrase you type and the device key stored on this
computer. A wrong phrase shows "wrong phrase or device key". If this computer has no device key for the vault, Talus
asks for your recovery kit.

Talus locks itself after 5 idle minutes (change it in Settings), and when you press **Lock** or `Ctrl+L`.

## 3. Entries

![Entries list with the Nordbank entry open in the side preview](screenshots/entries-light.png)

The list shows every entry with its password strength, tags and when you last used it. Type in **Filter…** to search:
each word may match inside a title, site, login, email or tag ("bank" finds Nordbank). Click a tag in the sidebar to
see only those entries.

Click an entry to open the side preview:

- **Copy** puts the password on the clipboard. It is kept out of clipboard history and cleared after 20 s if it is
  still there.
- The **eye** shows the password for 30 s.
- **Strength** shows the bits, **Version** counts password changes, **Changed** says when.
- The copy icons next to **Login** and **Email** copy those values (these are not cleared: they are not secret).
- **Custom fields** marked secret are hidden behind dots; the eye shows them and copying clears them like passwords.
- In the toolbar: **Edit**, **New password…** (rotate) and **Delete…**.

### Rotating a password

**New password…** bumps the entry's version, which gives a completely new password from the same recipe. Copy it and
change the password on the site straight away. The old one stays under **Earlier passwords** (see section 12).

## 4. Add or edit an entry

**New entry** opens one form in four parts.

1. **Name and Site.** The site (for example `github.com`) says where the login is used. If you leave it empty and type
   a URL below, Talus fills it from the URL.
2. **Details.** A free list of *name: value* rows. The name box suggests Username, Email, URL, PIN, Recovery code,
   Security question and more, but you can type any name ("Library card", "Customer number"). Values are kept exactly
   as typed. Names like PIN or Recovery code turn **Secret** on, so the value is hidden in lists and from agents; you
   can switch it per row. **Add detail** adds a row; the **×** removes one.
   The first Username row is the login, the first Email and URL rows are the entry's email and URL; any further rows
   are extra details.
3. **Password.** Choose where it comes from:
   - **Talus makes it** (recommended). Talus builds a strong password from the **site**, the **username** and the
     **recipe** (diceware words or characters), and rebuilds it every time you copy it. It is never stored. The grey
     line shows it as you type. Change the recipe if a site has rules (length, symbols).
   - **I have one.** Type the password you already use. Talus keeps it encrypted, exactly like an imported one, and
     the entry appears under **To switch**. Keep it as long as you like, or move the site to a Talus password later
     with **Switch…** (section 11). On an entry that already has your own password, the field stays empty: type only
     to replace it; the old one goes to **Earlier passwords**.
4. **Tags and Notes.**

### How a Talus password is made, replaced and rebuilt

- **Made:** site + username + recipe + version, mixed with your vault's secret seed. The same inputs always give the
  same password, so nothing needs to be stored.
- **Replaced:** **New password…** raises the version, which gives an unrelated new password. Changing the site, the
  username or the recipe also changes it; the form warns you before you save.
- **Rebuilt:** every **Copy** computes it again. Every earlier password is kept under **Earlier passwords** (the last
  10), so **Restore…** brings one back exactly.

## 5. Generator

![Generator with eight words from real dice and the guess-time estimate](screenshots/generator.png)

Make a diceware phrase for anything (a Wi-Fi password, a disk encryption phrase) without saving it.

- **Roll for me** or **Real dice**, as when you created the vault. The grid keeps even rows: 6 words in 3 × 2,
  8 in 4 × 2, 9 in 3 × 3, 10 in 5 × 2.
- Choose a **separator** and **Capitalize** for sites that need them. They add almost no strength, because an attacker
  assumes them.
- **How strong** shows the words, the entropy and how long an offline attacker trying 10¹² guesses a second would
  need on average.
- **Copy phrase** copies it out of clipboard history and clears it later.

## 6. Agents (MCP)

![Agents page: MCP server running, two tokens with their scopes](screenshots/agents.png)

Talus can serve AI agents such as Claude Code through the Model Context Protocol, on your computer only.

1. Turn on **MCP server**. It listens on `http://127.0.0.1:47851/mcp` (change the port in Settings).
2. Press **New token**, give it a name and choose what it may do:
   - **Always:** search entries, read site, login, email, URL, notes, tags and non-secret fields, generate passphrases.
   - **Copy passwords:** put a password on *your* clipboard. The agent only learns "copied".
   - **Reveal with approval:** ask to see a password or secret field. You approve each time.
   - **Edit entries:** add and edit entries. Never settings or tokens. Changing a password (rotate, or a new site,
     login or recipe) asks you first, and can be undone.
   - **Expires:** 7, 30 (default), 90 or 365 days, or never. The token sits in the agent's config file in plain text,
     so a short life limits what a copied token can do.
   - **Limit to tags:** entries without these tags do not exist for the agent.
3. The token is shown once, inside a ready command:

   ```bash
   claude mcp add --transport http talus http://127.0.0.1:47851/mcp --header "Authorization: Bearer tls_..."
   ```

4. **Revoke** a token at any time. A locked vault answers every agent like a bad token.

## 7. Approving an agent

There are two kinds of request. **Reveal** asks to see a password or secret field. **Change** asks to rotate a
password, or to edit an entry's site, login or recipe (which changes its password).

![An agent asks to rotate the GitHub password](screenshots/approval-change.png)

For a change, only **Allow once** and **Deny** are offered: there is no 10-minute grant for password changes. If you
allow one by mistake, undo it under **Earlier passwords**.


![Approval dialog: Claude Code asks for the Card PIN of Nordbank](screenshots/approval.png)

When an agent with reveal access asks for a secret, Talus comes to the front and shows who asks for what.

- **Deny** (the default, also when you close the dialog or wait 60 s): the agent gets "the user did not approve".
- **Allow once:** the agent gets this one value as text.
- **Allow 10 min:** the same token's reveals are approved for 10 minutes, until you lock.

A revealed value goes into the agent's context and may end up in its logs. Prefer **copy** when you can.

## 8. Activity

![Activity log: unlocks, edits, copies and agent calls](screenshots/activity.png)

Every unlock, change, copy, reveal and agent call is listed with who did it and when. Agent lines have a purple robot
icon. Failed or denied requests show the reason in red. The log never holds a password, a phrase or a secret value.

## 9. Settings

![Settings: auto-lock, clipboard, MCP port, default recipe, keys](screenshots/settings.png)

- **Lock after idle:** 1 to 240 minutes. Agent calls do not keep the vault open.
- **Clear copied secrets after:** 5 to 300 seconds.
- **MCP port:** change it if another app uses 47851.
- **New entries:** the recipe new entries start with.
- **Change phrase:** type the current phrase and a new one (6 words or more). Your passwords do not change.
- **Recovery kit:** type your phrase to see the device key again.
- **Lock now.**

## 10. Move to a new computer

1. Copy `vault.talus` from `%APPDATA%\io.sparsecore.talus\` on the old computer to the same folder on the new one.
2. Install and open Talus. Type your phrase and press **Unlock**.
3. Talus says this device has no key. Type the **recovery kit** in the **Device key** field and unlock again.
4. The key is now saved on the new computer; next time the phrase is enough.

## 11. Import from Google Passwords

Bring your logins over from Google Password Manager (or Chrome, which uses the same list).

### Export from Google

1. Open **passwords.google.com**, or in Chrome go to **Settings → Passwords and autofill → Google Password Manager**.
2. Open **Settings → Export passwords**, confirm with your Google password, and save `Google Passwords.csv`.

### Import into Talus

![Import dialog: six logins found, one without a password left out](screenshots/import.png)

1. Choose **Import from Google Passwords…** from the workspace menu (top left), the command palette (`Ctrl+K`) or
   **Settings**.
2. Choose or drop the CSV file. Talus reads it on this computer and lists what it found. Logins without a password are
   left out; logins already in Talus with the same site and username are skipped.
3. Press **Import**. Talus shows how many were added, already there or skipped.
4. **Delete the CSV file and empty the Recycle Bin.** It holds every password in plain text. Talus does not keep it.

Each imported login gets the tag **#imported**. Site addresses become the site (`https://www.dropbox.com/login` →
`dropbox.com`); Android app logins use the app's package name. A username that is an email also fills **Email**.

### Switch each site to a Talus password

![To switch list with the Netflix entry open and its Switch button](screenshots/to-switch.png)

Imported entries show an amber **Imported** pill and appear under **Status → To switch**. Until you switch one,
**Copy** gives its *current* password, so nothing breaks on day one.

![Switch dialog: copy current, copy new, then confirm](screenshots/switch.png)

When you next use a site:

1. Open the entry and press **Switch…**. **Open site** opens its address in your browser.
2. On the site's change-password page, paste the current password (**Copy current**) and the new one (**Copy new**),
   then save on the site.
3. Back in Talus, press **I changed it on the site**. Talus erases the imported password; from now on the entry's
   password is rebuilt.

Only confirm once the site has accepted the new password. **New password…** (rotate) on an imported entry also erases
the imported password, so use it only when you are changing the password on the site.

## 12. Undo a password change

![GitHub entry with one earlier password and Restore](screenshots/earlier-passwords.png)

Every entry keeps its last 10 passwords under **Earlier passwords**, with what replaced each one (a new password, an
edit, a restore) and who did it (you or an agent).

- **Copy** an earlier password, for example to sign in to a site that still has it.
- **Restore…** makes it current again. The password it replaces moves to the list, so a restore can be undone too.
- **Forget all** erases the list for that entry.

An imported password that gets rotated is kept here too, so nothing you imported can be lost by a rotation.

## 13. Backups

![Settings: backups status, folder, back up now, restore, and the danger zone](screenshots/backups.png)

Talus copies the encrypted vault file once a day while it is open, and keeps the newest 10 copies. A backup is as
safe as the vault: it needs your phrase and device key to open.

- **Backup folder:** by default a `backups` folder next to the vault. Choose a USB drive or a synced folder
  (OneDrive, Dropbox) so a dead disk does not take both.
- **Back up now** writes one immediately. The pill turns amber after 7 days without a backup, red if there is none.
- **Restore…** puts a backup in place of the vault. Talus locks; the current vault is kept next to it as
  `vault.talus.before-restore-<time>`, never deleted. Unlock with the phrase the backup was made with.
- On a new computer, **Restore a backup…** on the first screen does the same, then asks for the recovery kit once.

If an automatic backup fails (for example the USB drive is unplugged), Talus tells you.

## 14. Recover from a compromise

![Recover from a compromise: current phrase, new phrase, confirmation](screenshots/recover.png)

Use **Settings → Danger zone → Recover…** if malware may have run on this computer, or someone may have seen your
phrase or recovery kit.

1. Type your current phrase, and a new one (**Roll 7 words** makes one). Write the new phrase down and tick the box.
2. Press **Replace all keys**. Talus makes a new device key, data key and seed, revokes every agent token, and shows
   your **new recovery kit**. Write it down; the old phrase and old kit stop working.
3. Every entry moves to **To switch**. Logins keep working with their current passwords. Switch each site when you
   can (section 11 explains the switch): the new passwords come from the new seed, which the attacker never saw.
4. Delete old backups (they still open with the old phrase and kit), and make a new one.

## Keyboard shortcuts

| Keys | Does |
| --- | --- |
| `Ctrl+K` | Command palette: jump to any page, tag or action |
| `Ctrl+L` | Lock now |
| `J` / `K` | Next / previous entry |
| `/` | Filter |
| `Esc` | Close the preview or a dialog |

## Questions

**Can I import from Bitwarden or 1Password?** Not yet: only Google Passwords / Chrome CSV exports. Talus passwords are
computed, so an imported password is kept (encrypted) only until you switch the site to its Talus password.

**What if someone copies my vault file?** They also need your device key (160 random bits) and your phrase. Without
both, the file is noise.

**What if I forget the phrase?** Nobody can open the vault, including us. There is no back door.

**Are the dice in "Roll for me" real dice?** They come from the operating system's secure random source, the same one
that makes the encryption keys. The dice faces shown are the base-6 digits of each word's position in the EFF list,
so you can check any word against the printed list.
