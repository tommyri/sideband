# T-142 — Move membership and profile selection rules into Rust client core

Status: done
Phase: 3
Size: M
Depends on: T-134
Paths: `crates/ss-client-core/`, `apps/desktop/src-tauri/src/profile.rs`, `apps/desktop/src-tauri/src/profile/`, `apps/desktop/src-tauri/src/commands.rs`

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

The [profile state](../../../crates/ss-client-core/src/profile/policy.rs)
tracks confirmed members, pending enrollment and grant generations.
[Roster](../../../crates/ss-client-core/src/profile/roster.rs) owns
causal membership history and the digest used to acknowledge it.
[Selection](../../../crates/ss-client-core/src/profile/selection.rs)
merges per-profile claims, resolves personal server names and guards
remembered choices. A pending choice carries its server, slot and observed
revision. The desktop commits it only after the server confirms the member
and the session is bound. A changed revision rejects the write.

The [desktop adapter](../../../apps/desktop/src-tauri/src/profile/selection.rs)
loads slots in primary-first order and persists the updated choices.
The host still owns keys, signing, backup and pairing formats, relay
transport and IPC. The profile descriptor stores core fields at their
existing top-level JSON keys. No data migration or new UI is required.

## Verification

On 14 December 2026, before extraction at `6665622`,
`cargo test -p socialspeak-desktop --lib profile::` passed 50 tests.
The two opt-in tests using the operating system's credential store were
ignored. Three roster cases moved to client core with their original names.

`cargo test -p ss-client-core --lib profile::` passed 12 tests without
Tauri. They cover both delivery orders of a removal and concurrent join,
replayed copies, stale grants, rejected identity changes, choosing once,
remembering after sign-in, stale revisions and T-119 name clears.

The desktop rerun passed 50 tests with the same two opt-in tests ignored.
Matching the original 52 names across the two suites found no missing
cases or changed results. The [backup fixtures](../../../apps/desktop/src-tauri/src/profile/backup/tests.rs)
still match the macOS v1 and synthetic Linux v3 files byte for byte.
The v2 restore, pairing, relay outage and device revocation cases passed.
Three new desktop tests cover the existing flat descriptor, a refused
reconnect leaving the default untouched and a live client retaining its
account when a paired device sets and clears the default.

`just check` passed with 1,138 Rust tests passing and 10 ignored by
default. `just check-deps` passed. Installed Linux package checks and
the release decision remain with T-134.
