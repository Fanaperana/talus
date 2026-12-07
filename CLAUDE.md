# Talus: rules for agents

Diceware vault: passwords are rebuilt from a seed, not stored; opening needs a phrase AND a device key.
Brief: `docs/BRIEF.md`. Key design: `docs/decisions/key-design.md`. Risk tier: critical (keys, passwords).

## Layout
- `crates/core`: all logic. Every change goes through `change::apply` (audit log). Reads are plain functions in `entries.rs`.
- `crates/mcp`: MCP server (axum, 127.0.0.1). Out-of-scope entries must look like they do not exist. Agents never get a
  password without `Host::approve`.
- `src-tauri`: thin shell. Commands, clipboard (out of history, auto-clear), auto-lock, approvals, MCP host.
- `src`: React 19 + Tailwind 4 in the SparseCore look (sparse `ui` skill: dense, Inter + Space Mono, Lucide).

## Rules
- pnpm only.
- Never log, audit or put in an error message a phrase, a device key, a password, the seed or a secret field value.
- The known-answer test in `rebuild.rs` pins the password derivation. Changing it changes every user's passwords:
  never do that without a versioned recipe and a migration.
- New change kinds: add to `Change`, give them an audit name, and add a test.
- Gate before commit: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `pnpm typecheck`.
- UI tests from the user's side: `TALUS_DIR=tmp/dev-vault pnpm dev:app` (debug-only MCP bridge), then the Tauri MCP
  server. Delete test device keys afterwards: they are real entries in the OS credential store (target `*.io.sparsecore.talus`).
- Every raw `<button>` has an explicit `type` (`"button"` unless it submits): an untyped button inside a form submits
  it (a switch once saved the entry form).
- Fixtures are fake people (Mara Quill, example.org). Screenshots show no private paths.
