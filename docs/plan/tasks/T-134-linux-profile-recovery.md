# T-134 — Support profile backups and qualify Linux desktop builds

Status: todo
Phase: 3
Size: M
Depends on: T-133
Paths: `apps/desktop/src-tauri/src/profile/backup.rs`, `apps/desktop/src-tauri/src/profile/backup/`, `apps/desktop/src-tauri/Cargo.toml`, `Cargo.toml`, `Cargo.lock`, `docs/testing-app.md`, `docs/desktop-releases.md`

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
