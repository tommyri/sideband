# T-142 — Move membership and profile selection rules into Rust client core

Status: todo
Phase: 3
Size: M
Depends on: T-134
Paths: `crates/ss-client-core/src/`, `apps/desktop/src-tauri/src/profile.rs`, `apps/desktop/src-tauri/src/profile/`, `apps/desktop/src-tauri/src/commands.rs`

## Goal
Test membership and profile choice rules without Tauri. The host should
supply platform operations while one headless Rust module decides how a
profile changes.

## Scope
- Capture existing fixtures for roster merge, preference conflicts, local
  server names, removal, grant generation and recovery before moving code.
  Include the existing T-119 name behavior.
- Move the deterministic rules from `profile/roster.rs` and
  `profile/selection.rs` into `ss-client-core`. Expose operations for
  resolving a choice, recording a successful selection and merging
  membership changes. Keep persistence, key access, native prompts,
  deep links and IPC in the host.
- Migrate the desktop call sites and remove duplicate decisions. Preserve
  the pairing protocol, backup versions, serialized field names and
  server-specific identities. Document module ownership.

## Out of scope
New sync semantics, key migration and changing the profile picker.

## Acceptance criteria
- Client-core tests run without Tauri. Test replay, reversed delivery,
  concurrent removal versus join, conflicting defaults, local name clears
  and stale grants. No merge resurrects a removed membership.
- A declined sign-in cannot overwrite a remembered choice. Choosing once
  leaves a conflict unresolved. A successful remembered choice supersedes
  observed conflicts. Sync never switches a live account.
- Existing relay, device revocation, pairing and backup interoperability
  fixtures pass with the real desktop adapters. Compare old and new results
  for the same fixture set, including T-134's synthetic Linux restore case.
  This does not require a release-default decision.

## Notes from implementation
