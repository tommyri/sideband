# T-165 — Text timeouts and channel slow mode

Status: awaiting-acceptance
Phase: 3
Size: M
Depends on: T-026, T-056G, T-090, T-123, T-149
Paths: `crates/ss-core/`, `crates/ss-server/`, `crates/ss-proto/`, `crates/ss-client-core/`, `apps/desktop/`, `docs/`

## Goal

Resolve [#83](https://github.com/tommyri/sideband/issues/83). Moderators
can temporarily restrict a member's posting. Channel managers can limit
how often each member sends a message. Both rules are enforced on the server.

## Tasks and dependencies

| Step | Depends on | Deliverable |
|---|---|---|
| 1. Review | T-056G, T-149 | Confirm permission and scope. Review member actions, role editor and channel settings. Draft dialogs, affected member states and countdown in FigCraft. Obtain approval before UI work. |
| 2. Permission and data | T-090, scope decision | Add Time out members separately from voice mute. Persist the member deadline and reason and channel interval. Check hierarchy, management scope and existing data on upgrade. |
| 3. Enforcement | 2, T-026, T-123 | Apply restrictions on all relevant server entry points including bots. Check concurrent sends and expiry. Audit changes. Test permission denials, direct requests and restart. |
| 4. Live state | 2, 3 | Update protocol, client core and desktop bridge together. Refresh affected sessions on set, lift, policy change and reconnect. Limit reason visibility to the affected member and authorized moderators. |
| 5. Desktop | Approved frames, 4 | Add moderation and channel controls. Show the reason and local end time or slow-mode wait. Keep drafting independent of Send and restore actions on expiry. |
| 6. Verify | 3–5 | Test two sessions, keyboard access, announcements and compact layout. Update authorization coverage, protocol, data model, security and user guides. Run workspace, desktop and browser checks. |

## Acceptance criteria

- Only a moderator with Time out members can apply a duration and optional reason or lift the timeout early, subject to hierarchy. Protect the owner and peers. Voice mute alone grants no text powers.
- Until expiry, reject channel messages and edits, new reactions, new DM conversations and additional group DM participants. Members may remove their own reactions. Existing DM conversations, reading and voice remain available. A timed-out bot faces the same checks. A restart preserves the deadline and expiry needs no reconnect.
- Manage channels or delegated room management controls slow mode for text channels and voice-room chat. Enforce an interval per member and channel. Exempt Manage messages. Concurrent requests cannot both spend the same interval.
- Explain refusals, show the remaining wait and preserve drafts including [inline emoji](T-164-inline-composer-emoji.md). Never send automatically. Test lifting a timeout while slow mode is still active.
- Audit the actor, target and relevant duration, interval and reason on changes. Check permissions over the wire and in the app. Test with matching client and server builds.

## Progress

- 16 December 2026. Brought forward alongside T-164 at the maintainer's request. The maintainer chose a separate permission, existing DM access, slow mode in both channel types and continued drafting. The current voice mute lives in the voice session and cannot provide a persistent text deadline.
- Drafted and rendered the controls and the affected member’s reply in the [shared workspace](../../design/Sideband%20workspace.figcraft). The [replay](../../design/replay/composer-moderation.py) covers applying and lifting a timeout both with and without a reason. The maintainer approved the frames and interaction plan. Promoted them to the three themed pages below.
- Reserved bit 23 for `TIMEOUT_MEMBERS` in core and protocol. Existing roles keep their grants. All 61 tests passed in `cargo test -p ss-core -p ss-proto --locked`, including role serialization, seeded masks and unknown-bit rejection.
- Added persistent timeouts, per-channel slow mode and audit events. The server checks posting while holding the same database writer used to insert the message. The desktop reads private details on demand and disables the affected commands independently of the editor.
- Browser checks at 760 × 600 and 1440 × 900 cover opening and cancelling the dialog, applying and lifting a timeout, saving slow mode and keeping an emoji reply across both restrictions.

## Verification

- On 16 December 2026, `just check` passed with 1,232 Rust tests and ten ignored. `just check-deps` passed. The new authority tests, workspace formatting and Clippy also passed after the final changes.
- `just check-desktop` passed with 676 web UI tests and 267 Rust tests. Two tests that use the OS credential store stayed ignored. All 91 browser tests passed in `pnpm run test:compact`, including both widths of the combined draft and countdown flow. The UI kept the reply and caret, updated the screen reader status and waited for an explicit send.
- Two desktop client cores connected to a temporary local server. Applying and lifting a timeout delivered both events to the affected client. Its private lookup returned the reason only during the timeout.
- Server tests cover simultaneous sessions, repeat sends with the same nonce, deleted messages, delegated room management, protected peers and admins, bot requests, existing DMs, private events and audit redaction. The database test reopens the file and checks both sides of the expiry boundary.
- Desktop tests cover independent permission bits, late status replies, clock differences, switching accounts and rooms, and the group DM controls during a timeout. No per-second server requests are needed for the countdown.
- [Installed checks](ACCEPTANCE.md) remain open. On two machines, apply a timeout while the second member drafts a reply. Reconnect that member and restart the test server. Check reason visibility, voice and existing DM access, then lift early. Exercise slow mode in both room types. Verify keyboard focus, the start and end announcements and that the draft waits for an explicit send.

## FigCraft review

| Section | Frames |
|---|---|
| Chat and voice · Text timeouts · #83 | **Time out ·** Members, Member actions, Duration, Choose duration, With reason, Active, Active without reason, Lift early, Lift without reason and Back in chat. Start at Alex Morgan in Members. |
| Server administration · Time out members · #83 | **Time out members ·** Off and Checked. |
| Chat and voice · Slow mode · #83 | **Slow mode ·** Room controls, Off, Choose interval, Text channel, Voice room, Saved and Light. Select the sliders beside general and choose 30 seconds. |
| Chat and voice · While waiting · #83 | **Draft ·** Timed out, Slow mode and Ready, each at desktop and compact sizes. Select the notice to simulate expiry. |
| Interaction plan · Text moderation · #83 | Time out a member and Slow down a conversation. |
