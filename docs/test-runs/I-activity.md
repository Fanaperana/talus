# I. Activity

Summary: 1 test, 1 fail (Rust: denied or failed agent writes are not logged). A layout fix was made at 1024 px (see M3).

| ID | Result | Note |
| --- | --- | --- |
| I1 | fixed | Retest after the fix in `crates/mcp/src/lib.rs`: a refused agent write (scope, not found, or denied approval) is now audited where it is refused. A denied rotate of Linear shows as "Retest bot · Asked to rotate a password · Linear · the user did not approve this password change". MCP test `password_changes_by_agents_need_approval` checks it. A restore is still not recorded in the restored vault (by design: the log lives in the vault). |
