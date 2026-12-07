# Decision: how Talus keys and rebuilds

## Choice

```
phrase ──normalize──▶ Argon2id(64 MiB, t=3, salt) ──┐
                                                    ├─ BLAKE3 derive_key("talus/kek/v1") ─▶ KEK
device key (20 random bytes, OS credential store) ──┘
KEK ──XChaCha20-Poly1305──▶ wraps DEK (32 random bytes)
DEK ──XChaCha20-Poly1305 (AAD = vault id)──▶ body (entries, seed, tokens, audit)
seed (32 random bytes, inside the body)
  └─ BLAKE3 derive_key("talus/site/v1") ─▶ keyed XOF over (site, login, counter, recipe) ─▶ uniform draws ─▶ password
```

- **Why two factors:** the stolen-file attack (1 in the brief) has to guess phrase bits plus 160 bits,
  which is out of reach. Malware on the unlocked device is not stopped by any vault; we limit what it
  gets (clipboard history off, clear after 20 s, approvals for agents).
- **Why the seed is stored and not derived from the phrase:** changing the phrase must not change every
  site password. The seed is only inside the encrypted body and never leaves Rust: not to the UI, not to MCP.
- **Why rebuilt passwords:** the body holds recipes, not passwords, so exports of details, logs and the
  audit can never leak one, and rotation is a counter.
- **Uniform draws:** rejection sampling over the XOF stream for words (7776) and characters, so every
  outcome is equally likely; tested with chi-square.
- **Phrase normalization:** trim, collapse whitespace, lowercase. Typing is forgiving; generated phrases are
  lowercase, so no entropy is lost for them.

## Alternatives

- One master password (Bitwarden): falls to case 1. Rejected.
- Pure LessPass (nothing stored): no place for details, and a phrase change breaks every site. Rejected.
- Hardware key (FIDO2 hmac-secret) as the second factor: stronger, but needs hardware. Possible later as
  another way to hold the device key.
- Word-grid unlock: about 31 bits for 6 picks from 36; too weak as a factor. Rejected.

## Failure cases

- Device key lost and no recovery kit: the vault cannot be opened. The kit is shown once at creation and
  can be shown again after typing the phrase.
- Credential store wiped (new Windows profile): type the kit on the unlock screen.
- A site changes its rules: edit the recipe; the password changes, so the user updates it on the site.

## Added after the first security review (2026-12-06)

- **Password history.** Each entry keeps its last 10 password inputs (or old imported password). Every change that
  alters the password (rotate, an edit of site/login/recipe, a restore) records the previous one first. Only the user
  restores. This removes the lock-out an agent (or a misclick) could cause.
- **Agent password changes need approval** (`ApprovalKind::ChangePassword`), with no time-based grant.
- **Backups** copy the encrypted file as is; restore never deletes the replaced vault.
- **Rekey** (recover from a compromise): new phrase, device key, data key and seed under a new vault id. The new device
  key is stored under the new id before the file is written, and the old key is deleted only after, so a crash at any
  point leaves a file whose key exists. Current passwords become old (legacy) passwords so no login breaks.
- **Token expiry**, 30 days by default.

## Unexplored

Decoy vault (honey encryption), FIDO2 device key, per-entry approvals for the UI as well as agents.
