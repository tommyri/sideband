# T-134 — Support profile backups and qualify Linux desktop builds

Status: awaiting-acceptance
Phase: 3
Size: M
Depends on: T-133
Paths: `apps/desktop/src-tauri/src/profile/backup.rs`, `apps/desktop/src-tauri/src/profile/backup/`, `apps/desktop/src-tauri/Cargo.toml`, `Cargo.lock`, `scripts/test-linux-profile.sh`, `scripts/install-linux-deps.sh`, `.github/workflows/`, `docs/testing-app.md`, `docs/desktop-releases.md`, `docs/user-guide.md`

## Goal
Verify the full Linux profile lifecycle on each installable format before
reconsidering the experimental label from [T-131](T-131-linux-desktop-release-defaults.md).

## Scope
- Support native open/save for encrypted profile backups on Linux. Preserve
  existing formats, consent, cancellation and restore safeguards. Use the
  existing interoperability fixtures.
- Add an installed-build checklist for a clean Ubuntu desktop with a real
  provider and a second installation. Run it for both deb and AppImage.
  Use temporary accounts and never attach a backup, key or invite.
- Record packaging or credential failures separately from server failures.
  Leave the default unchanged while qualification is incomplete.

## Out of scope
Changing the backup format, enrolling an additional device without approval,
or publishing packages.

## Acceptance criteria
- Automated tests cover cancelling either picker, corrupt data and a wrong
  recovery secret. No partial profile or overwritten working identity remains.
  Save a synthetic Linux restore fixture for T-142.
- Verify that a Linux export restores on an existing supported OS and vice
  versa with the installed builds.
- For each package, create a profile, join by invitation, send a message,
  quit, reconnect, export and restore on a clean device. Verify the same
  server user ID, permissions and history after restore. Repeat with the
  provider locked, then unlock and retry without identity loss.
- Record build, desktop, credential provider, package format and outcomes in
  the task notes and [matrix](ACCEPTANCE.md). Recommend keeping or lifting
  the restriction with reasons. Re-enable by default only after both pass
  and the maintainer agrees.

## Notes from implementation

On 13 December 2026 the Linux desktop began using GTK's native chooser
on Tauri's main thread. Open and save use the existing encrypted formats,
size cap, one-use selection and no-overwrite writer. Cancellation returns
before reading a file or opening the credential store. No webview path or
new recovery flow was added.

Tested the working tree based on `2b00915` on Debian 12 arm64 in Docker
with GTK 3, Xvfb and GNOME Keyring 42.1. Both native picker cancellations,
wrong words, damaged data, an existing profile, restore and re-export
passed. The isolated provider test read the macOS v1 fixture and the
[synthetic Linux v3 fixture](../../../apps/desktop/src-tauri/src/profile/backup/fixtures/linux-v3.sideband-backup).
The Linux encoder produced the v3 file with test-only entropy. The macOS
suite verified the same bytes, membership, local server name and recovery
grant with the memory vault. T-142 can reuse both fixtures. Native credential
tests for both files are enabled in platform CI.

Keep Linux packages opt-in. The container cannot verify an installed
Ubuntu 24.04 x64 desktop or a transfer between installed applications.
Follow the [installed checklist](../../testing-app.md#qualify-the-installed-linux-packages)
and record results in the [matrix](ACCEPTANCE.md).

| Ubuntu desktop package | Launch, sign-in, message, restart | Lock, unlock and restore | Transfer both ways with another OS |
|---|---|---|---|
| deb | open | open | open |
| AppImage | open | open | open |
