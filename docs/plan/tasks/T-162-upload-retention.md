# T-162 — Retention for uploaded files

Status: awaiting-acceptance
Phase: 3
Size: L
Depends on: T-027, T-148, T-161
Paths: `crates/ss-core/`, `crates/ss-server/`, `crates/ss-proto/`, `crates/ss-client-core/`, `apps/desktop/`, `docs/design/`, `docs/self-hosting.md`, `docs/user-guide.md`

## Goal

Resolve [#97](https://github.com/tommyri/sideband/issues/97). Give admins control over upload lifetimes and leave messages readable after expiry. Preserve existing servers' uploads until an admin explicitly chooses a period.

## Tasks and dependencies

| Step | Depends on | Deliverable |
|---|---|---|
| 1. Review | T-148, T-161 | Settle the scope, member notice, link previews and admin flow. Draft the upgrade prompt, policy, impact review, conflict and expired file states in FigCraft. Obtain frame approval before UI changes. |
| 2. Policy | 1, T-027 | Distinguish new data directories from upgrades. Persist the interval and revision. Check management rights, audit saves and expose only the effective policy to members. |
| 3. Removal | 1, T-027 | Share file eligibility, retained message metadata, reference checks, byte accounting and download revocation with [T-163](T-163-upload-storage.md). Implement this once for both causes of removal. |
| 4. Expiry | 2, 3 | Preview the impact of shortening retention. Recheck the reviewed set and policy before applying. Process due uploads in bounded batches, recover after restart and verify backups. |
| 5. Desktop | Approved frames, 2–4 | Wire the admin and member views to live changes. Update previews and file actions in open conversations and in history after reconnect. |
| 6. Verify | 4, 5 | Exercise migrations, period boundaries, simultaneous admin edits, interrupted cleanup, deduplication and backup restore. Compare desktop and compact layouts with FigCraft. Update both guides. |

## Acceptance criteria

- A fresh server starts at seven days. An upgraded server, including one with no uploads, keeps files forever and prompts managers once. Reopening either database preserves the chosen period.
- Support a positive number of days, weeks, months or years and Forever. Saving requires authorization and records the actor and change. Shortening a period shows the affected file count and space before confirmation. Cancellation and stale confirmations leave data untouched.
- Expiry covers chat, voice-room messages, direct and group messages. Keep the message and filename, label the file **Expired**, clear any active preview and deny subsequent downloads through bearer access or an earlier signed link.
- Protect avatars, server icons, Welcome covers, custom emoji and unclaimed uploads. Reclaim a shared file only after the last reference is gone. A new backup must exclude retired bytes that have no remaining use.
- Verify that expiry resumes after downtime, tolerates retries and permits unrelated uploads and downloads to proceed. A manual cleanup racing expiry must produce one result for each attachment.

## Progress

- Started 15 December 2026 alongside T-163. Confirmed the agreed Forever upgrade policy in #97. Requested the remaining design decisions before implementation.
- Reviewed T-027 and T-161. Uploads can share one physical file. The existing orphan collector deletes metadata and the backup includes the attachments directory. Expiry needs a retained filename, safe file removal and a backup test.
- The maintainer chose one server-wide period for all message uploads, including DMs. Show it when attaching a file. Exclude link previews and profile assets. Draft Retention inside Storage with a review of files and bytes before shortening. Started work on policy persistence and separate records for expired and manually removed files.
- Drafted both flows. Two runs of the [replay](../../design/replay/upload-storage.py) produced identical bytes. The new page has 52 screens, 244 links and four interaction boards. The ten earlier pages retain their node counts.
- Opened the shared workspace for review and kept the draft separate until approval.
- Added migration 0020 and a policy revision independent of the other settings. On fresh data the server seeds seven days. A pre-existing database without a choice stays at Forever, including when it has no users or uploads. Calendar intervals use UTC.
- The startup worker processes up to 64 uploads at a time, checks again every minute and wakes after a save. A durable queue retries file deletion outside the database writer. Backups follow the live file list. Tests cover interrupted cleanup, shared bytes, private message delivery, calendar boundaries, upgrades and backup restore.
- Integrated the [authenticated API](../02-protocol.md#upload-storage), native commands, history and live attachment state. A two-client test verified that a member can read the period but cannot inspect storage, preview a change or use another person's confirmation. A stale revision was rejected.
- Protected files in an online backup from deletion between its database snapshot and archive write. Access still ends when the upload expires. The next cleanup pass removes the bytes after the backup finishes.
- Verified all 64,206 earlier workspace nodes were unchanged before promotion.
- On 15 December the maintainer approved both designs and all four interaction boards. Promoted 52 screens and 17 walkthroughs to their permanent pages and linked both flows from the Settings directory. Implemented the desktop views and shared confirmation dialog.
- Added the first-connection upgrade prompt, scoped to the server and signed-in account on this device. Dismissal leaves Forever in place. A saved policy sends an empty event. Active composers and the Storage dialog read the new period. A stale editor keeps the draft until Load changes.
- Verified the upgrade prompt, cancellation, conflict and save against the approved screens. Verified pending uploads and expired cards at 760 and 1440 px. The upload strip measured 724 × 60 and 1016 × 60. A retired card measured 552 × 76.

## Verification

- Seven retention database tests, four inventory tests and three expiry worker tests passed. These include opening an empty upgraded database, restoring a backup with pending cleanup and revoking access while a backup holds the file.
- The [live client tests](../../../crates/ss-server/tests/client_core/upload_storage.rs) ran an upload and download alongside a policy change and again during manual cleanup. Both transfers succeeded each time. A cleanup reviewed before expiry was refused afterwards. The live conversation and a new reader's history agreed on all three attachment states.
- On 15 December, `just check` passed with 1,225 Rust tests passing and 10 ignored. `just check-deps` passed. Desktop `pnpm check` passed type checking, lint, formatting and 655 tests. The production build passed.
- All 87 Playwright checks passed against the production web build with a simulated native bridge. Tested the upgrade prompt across reload, period changes with staged uploads, expiry during a download, dismissal of the affected viewer and continued use of adjacent files. The test conversation uses generated gallery art and the existing chat headers. The date and time-unit menus use native controls.
- Replayed the approved design from `42052a7` in memory. The result matched the workspace byte for byte. The only existing nodes changed were three destination pages and the Settings directory. The [installed checks](ACCEPTANCE.md) cover the upgrade prompt across restarts, the native unit picker and a live second member.

## FigCraft review

Open [Sideband workspace](../../design/Sideband%20workspace.figcraft) on **Server administration**. The conversation states are on **Chat and voice** and the behavior boards are on **Interaction plan**.

| Section | Frames |
|---|---|
| Server administration · File retention · #97 | Start **Retention · Upgraded server**. Choose Set a period for **Retention · Shorten to 7 days**. Days opens **Retention · Time units**. Review changes opens **Review retention · 7 days**. Save and expire leads to **Retention · Saved**. |
| Server administration · File retention · #97 | **Retention · New server**, **Retention · Keep forever**, **Retention · Forever**, **Retention · Changed by Mina** and **Retention · Invalid period**. |
| Chat and voice · File expiry · #97 | **Upload ready**, **Upload cleared** and **Expired**, each ending in **· compact** or **· desktop**. |
| Interaction plan · File retention · #97 | **Set file retention** and **Share a file that expires**. |
