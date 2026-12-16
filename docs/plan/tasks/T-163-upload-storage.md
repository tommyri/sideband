# T-163 — Upload storage and manual cleanup

Status: awaiting-acceptance
Phase: 3
Size: L
Depends on: T-027, T-032, T-056B, T-090, T-161
Paths: `crates/ss-core/`, `crates/ss-server/`, `crates/ss-proto/`, `crates/ss-client-core/`, `apps/desktop/`, `docs/design/`, `docs/self-hosting.md`, `docs/user-guide.md`

## Goal

Resolve [#98](https://github.com/tommyri/sideband/issues/98). Help administrators understand upload usage, review a proposed cleanup and remove files without deleting conversations. Keep the same capability available to the server operator.

## Tasks and dependencies

| Step | Depends on | Deliverable |
|---|---|---|
| 1. Scope | T-090, T-161 | Review management permissions, private uploads and irreversible actions. Draft the inventory, selection, rules, confirmation, completion and removed-file states. Obtain FigCraft approval before UI changes. |
| 2. Inventory | T-027, T-090 | Identify eligible message uploads and protected references. Compute total usage, channel and member breakdowns and stable, paginated age and size lists without revealing private metadata. |
| 3. Cleanup | 1, 2, T-056B | Share the removal operation with [T-162 step 3](T-162-upload-retention.md#tasks-and-dependencies). Preview exact selections and rules, recheck authorization and impact on confirmation, then record an audit entry. |
| 4. Operator | 3, T-032 | Reuse the same rules, preview, confirmation and audit behavior from the server CLI. Document examples and scope for self-hosters. |
| 5. Desktop | Approved frames, 2, 3 | Add Storage administration and show **Removed by an admin** in conversations. Discard obsolete previews and file actions on updates. |
| 6. Verify | 3–5 | Compare desktop and compact screens to FigCraft. Test denied requests, hidden channels, DMs, shared files, concurrent changes, CLI parity and old download links. Update the guides. |

## Acceptance criteria

- Show upload usage, channel and member totals and files sortable by age or size. Explain why deleting duplicate uploads may reclaim fewer bytes than their combined sizes.
- Enforce permissions on reads, previews and writes. Hidden uploads must not leak names, file IDs, individual sizes or uploader identities through lists, filters or audit entries.
- Support selected files and rules by date, size, channel or uploader. Show the affected count and space and explicitly state that deletion cannot be undone. A changed selection, changed permission or cancelled review cannot delete additional files.
- Preserve messages and filenames. Reject old links and future downloads for removed IDs. Protect non-message assets and other references to shared bytes. Repeated or competing operations cannot double-count a removal.
- Audit who performed cleanup, the selection or rule used and the count. Verify the CLI against disposable data and document its use alongside the desktop.

## Progress

- Started 15 December 2026 alongside T-162. Confirmed that #98 needs an operator command as well as the desktop. Requested decisions on the Storage page and private upload scope.
- Traced attachment rows and shared storage paths. Inventory must distinguish the number and size of uploads from disk space actually recoverable. Existing orphan collection remains a separate responsibility.
- The maintainer chose **Manage server** and **Overview**, **Files** and **Retention** tabs. Combine private messages and hidden channels into anonymous totals. Permit explicit server-wide age or size rules, including private uploads. File selection, channel and member rules stay limited to visible channels. Started the inventory queries and shared message projections.
- Four inventory tests passed on temporary databases, covering protected files, private scope, both kinds of DM, duplicate bytes, sorting and rule thresholds. Drafted and rendered the review flows with separate upload size and estimated disk space. The [replay](../../design/replay/upload-storage.py) is repeatable from `42052a7`.
- Opened the shared draft for review. Added manager-only inventory, review and confirmation endpoints. The member endpoint returns the effective period alone. All seven authorization audit checks passed.
- Pinned history and live message updates preserve filenames and distinguish the two removal reasons. Tests denied earlier signed URLs and bearer downloads even with a matching ETag and a still-active copy of the same bytes.
- The shared review checks actor, rule, ordered upload IDs and aggregate sizes again inside the writer transaction. Replacing a file with another of the same size invalidated confirmation. Live HTTPS tests verified that DMs appear only as totals, direct selection is rejected and an explicit server-wide size rule can remove them.
- [Operator commands](../../self-hosting.md#cleanup-from-the-command-line) use UTC dates. List and preview work online. CLI confirmation takes an exclusive lock while the server is stopped so connected clients cannot miss an update. The admin API supports live cleanup. Two CLI and four operations tests passed, including online backup.
- Added native commands for the inventory, both breakdowns, sorted files, review and confirmation.
- On 15 December the maintainer approved both designs and all four interaction boards. Promoted 52 screens and 17 walkthroughs to their permanent pages and linked both flows from the Settings directory. Implemented the desktop views and shared confirmation dialog.
- Added Storage under Server administration. Lists load in pages and selections survive sorting. Scope starts at visible channels and resets on rule changes. The review focuses Cancel. Verified the stale confirmation, retry and result screens.
- Revoking channel visibility during review closed the dialog, removed the restricted filename from the list and reset selection without losing the retention draft. Compared dark and light views and corrected the compact breakdown and range counter.

## Verification

- A test with 501 uploads sharing one file crossed the 500-row batch boundary. Cleanup removed all references, scheduled one disk deletion and identified one message to update. Rolling back the transaction restored all 501 uploads.
- [Three live client tests](../../../crates/ss-server/tests/client_core/upload_storage.rs) passed. A member could continue transferring files during cleanup. A previously reviewed selection that had since expired returned a conflict. The current and reloaded histories agreed.
- The [shared workspace and desktop checks](T-162-upload-retention.md#verification) passed on 15 December. Eleven inventory tests cover paging, changes to a rule, shared space, private-only data and a stale selection. The [installed checks](ACCEPTANCE.md) cover native date controls and permission loss with two clients.
- All 87 browser checks passed. The [Storage walkthrough](../../../apps/desktop/e2e/upload-storage.mjs) uses a simulated bridge. It verified selection across sorts, Escape, focus return, explicit private scope, stale confirmation and loss of channel access. At 760 × 600 the Files list shows four rows. At 125% interface size it shows three, with the actions still visible.

## FigCraft review

Open [Sideband workspace](../../design/Sideband%20workspace.figcraft) on **Server administration**. The conversation states are on **Chat and voice** and the behavior boards are on **Interaction plan**.

| Section | Frames |
|---|---|
| Server administration · Upload storage · #98 | **Server administration · Storage** opens **Storage · Overview**. Try **Storage · Members**, **Storage · File removed**, **Storage · Empty** and **Storage · Overview · light**. Under **Files ·** try **Largest**, **Oldest**, **Selected**, **Oldest selected** and **Keyboard focus**. |
| Server administration · Clean up files · #98 | **Clean up ·** has **Larger than**, **Older than**, **Channel** and **Member**. The first two also have **· entire server**. **Review removal ·** has **size**, **date**, **channel**, **member**, **server size** and **server date**. |
| Server administration · Cleanup results · #98 | **Removed ·** has **size**, **date**, **channel**, **member**, **server size**, **server date** and **oldest**. **Review removal ·** has **selection** and **oldest**. **Clean up ·** has **files changed** and **no matches**. |
| Chat and voice · Removed file · #98 | **Removed by an admin · compact** and **Removed by an admin · desktop**. |
| Interaction plan · Upload storage · #98 | **Review upload storage** and **Remove uploaded files**. |
