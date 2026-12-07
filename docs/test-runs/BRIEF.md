# Tester brief (Talus user-POV pass)

You test Talus, a Tauri desktop password vault, **as a user**, through the real window. The plan is
`E:\CODE\talus\docs\TEST-PLAN.md`; you run only the areas you are given.

## The running app

- Already running: `pnpm dev:app` with `TALUS_DIR=E:/CODE/talus/tmp/uitest`. Bridge on **127.0.0.1:9224**.
- Connect: `mcp__tauri__driver_session` with `action: "start", port: 9224` (stop first if it says already connected
  but tools fail). Load tool schemas with ToolSearch (`select:mcp__tauri__driver_session,mcp__tauri__webview_screenshot,
  mcp__tauri__webview_interact,mcp__tauri__webview_keyboard,mcp__tauri__webview_execute_js,mcp__tauri__webview_find_element,
  mcp__tauri__manage_window,mcp__tauri__read_logs`).
- Before **every** screenshot call `mcp__tauri__manage_window` `action: "focus"`, or you get stale frames. Use
  `maxWidth: 900`. Wait about 400 ms after opening dialogs (animations).
- The vault phrase and kit, once created, are in `E:\CODE\talus\tmp\uitest-secrets.txt` (test vault only).
- `window.__TAURI__.core.invoke('<command>', {...})` works in `webview_execute_js` for setup and for checking state
  (e.g. `reveal_password`, `list_entries`). Use the UI for the thing under test; use invoke only to set up or verify.
- Clipboard: read it with the PowerShell tool `Get-Clipboard`.
- MCP server for agent tests: `http://127.0.0.1:47851/mcp`, JSON-RPC with `Authorization: Bearer tls_...` (curl).
- Native file and folder dialogs cannot be driven: mark n/t and call the command instead. For a file input, set
  `input.files` with a `DataTransfer` in `webview_execute_js` and dispatch `change`.
- **Never click Allow on an agent approval dialog** (an agent approving its own request). Deny is fine. Mark Allow n/t.
- Do not click a URL that opens a real browser. Mark n/t.
- Fake data only (Mara Quill, example.org).

## What to look for

Beyond the expected column: anything that **saves, closes or navigates when it should not** (a switch or tab that submits
a form), layout jumps, cut-off or overlapping text, wrong counts, stale views after a change, console errors
(`mcp__tauri__read_logs` source console level error), unclear messages.

## Fixing

- Fix **frontend** bugs (`E:\CODE\talus\src\**`) as you find them, in the style of the code around them. Vite reloads
  the window by itself (state may reset: unlock again with the phrase). Then run `pnpm typecheck` in `E:\CODE\talus`.
- Do **not** edit Rust (`crates/`, `src-tauri/`): a Rust change restarts the app. Record Rust bugs as **fail** with the
  file and a one-line cause.
- Do not commit or push.

## Output

Write `E:\CODE\talus\docs\test-runs\<letter>-<name>.md` per area: a one-line summary, then a table
`| ID | Result | Note |` (pass / fixed / fail / n/t). Then reply with: counts per area, each bug (fixed or not) in one line
with the file, the state you left the app in (locked or unlocked, which page, what data exists), and anything you
could not test.
