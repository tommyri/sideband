# T-148 — Keep server settings current across administrators

Status: done
Phase: 3
Size: L
Depends on: T-056F, T-127, T-138
Paths: `crates/ss-proto/`, `crates/ss-server/`, `crates/ss-client-core/`, `apps/desktop/`, `docs/design/`, `docs/bots.md`, `docs/user-guide.md`, `docs/plan/02-protocol.md`, `docs/protocol/messages.md`

## Goal
Resolve [#156](https://github.com/tommyri/sideband/issues/156). Two admins
can edit settings concurrently without silently losing a change.

## Scope
- Publish changes to the server identity, settings and reaction limits.
  Keep private values scoped to authorized readers. Document bot behavior.
- Protect writes against missing and stale revisions.
- Design the conflict state in FigCraft and obtain approval before UI work.
  Refresh unchanged forms in place. Let editors compare their own changes
  with the original and the latest server values, one field at a time.

## Out of scope
Changing the data model or editors for unrelated administration pages.

## Acceptance criteria
- Verify with two sessions that new names and icons appear without a
  reconnect and unauthorized users receive no restricted values.
- Cover concurrent saves, clear refusal of stale writes, reconnect,
  actor and time, focus and scroll, and refusal of unversioned writes.
- Test clean and edited forms separately for both resources. Compare
  the running app with the approved frames and update the design guide.
- Preselect independent changes. Require an explicit choice when the
  same field changed differently. Cancel keeps the draft. Applying choices
  updates only that draft and requires a separate save against the current
  revision. Recheck if another save arrives during review.
- For each changed server value, show the last editor's name, selectable
  @username and local time. Test sequential edits by different admins and
  missing attribution. Expose editor details only to human managers.

## Notes from implementation

Started 15 December 2026. The maintainer chose one revision per form,
with reaction limits saved independently, and an attributed notice that
keeps the draft. During design review the maintainer requested per-field
merging so a refresh cannot silently discard independent edits.

The server now checks both revisions. In local multi-client tests two
concurrent edits produced a single winner and a conflict. The second client
received identity changes and a demoted manager stopped receiving attribution.
Bot stream tests verify redaction. Desktop bridge and store tests cover
both scoped and full refresh.

The maintainer approved the per-field comparison with names, selectable
usernames and local time. Manager reads resolve the latest edit to each
field from its audit record. Public events omit field history. A missing
audit record, deleted editor or unmatched operator value leaves the editor
unknown.

The maintainer chose matching client and server builds until the first
major release. Both settings events are part of the normal session.
Every reaction save must use the revision the editor saw. Profile saves
include explicit public logo and profile sync choices. See the
[protocol policy](../02-protocol.md#7-versioning).

**Administration audit.** Invites, roles and channels already listen for
changes. Channel overrides flag stale edits and emoji limits track catalog
revisions. Separate follow-ups are needed for remote edits in webhooks,
member and ban lists, and audit history. Check invite usage and expiry
when revisiting invite refresh.

## Verification

- Local server tests exercised QUIC and HTTPS with two managers and a
  member. Separate changes by two editors retained distinct attribution.
  A later unrelated save kept the original author. Both a stale profile
  save and a concurrent reaction edit were refused without writing. A
  missing limits revision also produced a conflict and left the saved
  value unchanged.
- Desktop tests verified clean updates, drafts, conflicting writes, resync,
  changes arriving during review, staged icons, aliases, replacement and
  removal of a public icon, and saving without a redundant read.
- At 760 × 600 and 1440 × 900 the Playwright bridge fixture preserved
  focus and scroll during clean updates. On competing edits it showed
  Owen and Mina beside the correct limits. Escape retained the draft.
  Applying choices kept the other form intact and required a separate save.
  Both sizes also handled another edit during review and a 2,048-character
  description. Compared both forms with [the approved frames](../../design/README.md).
