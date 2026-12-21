# T-133 — Store and reopen profile keys on Linux

Status: done
Phase: 3
Size: M
Depends on: T-043, T-131
Paths: `apps/desktop/src-tauri/src/profile.rs`, `apps/desktop/src-tauri/src/profile/`, `apps/desktop/src/features/onboarding/`, `apps/desktop/src-tauri/Cargo.toml`, `Cargo.lock`, `scripts/install-linux-deps.sh`, `scripts/test-linux-profile.sh`, `.github/workflows/check-platforms.yml`, `docs/testing-app.md`, `docs/design/`

## Goal
A Linux installation can create, reopen and use a profile with the same key
protection and on-disk identity format as macOS and Windows.

## Scope
- Implement the existing `Vault` interface using a Linux credential provider
  (start with Secret Service). Replace the blanket platform rejection in
  `profile/vault.rs` with a capability check. Keep native calls off the
  async runtime and secret bytes out of the webview and logs.
- Distinguish an absent profile, missing key, locked provider and missing
  provider. Reading metadata must not prompt for key access. A failed or
  cancelled write must leave the previous profile usable.
- Preserve the native failure reason in onboarding. Offer profile setup
  only for an absent profile. Use the approved recovery states and follow
  the [FigCraft workflow](../../design/README.md#implementing-a-design)
  for missing states before changing the UI.
- Add the provider and an isolated test session to Linux platform CI. Exercise
  the production adapter, including the pairing test currently limited to
  macOS and Windows. Document runtime prerequisites.

## Out of scope
Migrating saved session tokens or changing profile cryptography. No plaintext
fallback. T-134 covers backup files. T-143 reorganizes the whole join flow.

## Acceptance criteria
- In a fresh test account, create a profile, close and reopen the store,
  authenticate to a local server, reconnect as the same member, then remove
  the test key. A second device can pair and enroll.
- Tests distinguish all four profile and provider states, cancellation and
  retry after unlocking. A missing provider gives an actionable explanation.
  No failure silently creates a replacement identity. Inspect test storage,
  bridge payloads and logs for the seeded secrets.
- Existing macOS and Windows profile and pairing tests still pass. Record
  the real Linux provider and version used. A memory vault alone is insufficient.

## Notes from implementation

On 13 December 2026 the Linux adapter passed the [isolated provider
tests](../../testing-app.md#test-linux-profiles) on Debian 12 arm64 in
Docker with GNOME Keyring 42.1. The script creates a private session bus
and a throwaway home. It verifies an absent provider, creates a profile,
locks the keyring, opens the same identity on a second login, removes the
item and verifies the missing-key error. Two installations paired against
a loopback server, used distinct sessions and reconnected as the same member
after reopening the store. Linux desktop Clippy passed.

The adapter checks metadata without requesting an unlock. It uses encrypted
Secret Service sessions and refuses the temporary session collection. Tests
check the descriptor and creation response for raw and encoded seeds.
Provider errors are redacted. The test output contained no credentials.
Injected prompt cancellation left the previous descriptor and key usable.

The maintainer approved **Join a server → Profile access · #133** in the
[FigCraft workspace](../../design/Sideband%20workspace.figcraft). Compared
the running compact view with all four approved frames.
No Secret Service, Locked keyring, Missing key and Cancelled request all
keep the server and certificate visible and allow an explicit retry.
All 55 compact browser checks passed. The macOS desktop suite passed.
Live macOS and Windows pairing remain in platform CI and were not run here.
Installed deb and AppImage coverage and backup dialogs belong to
[T-134](T-134-linux-profile-recovery.md). Linux packages remain opt-in.
