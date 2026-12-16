# T-170 — Enforce what each installation can see and do

Status: todo
Phase: 6
Priority: P0
Size: M
Depends on: T-169, T-165
Paths: `crates/ss-server/`, `crates/ss-core/`, `docs/security.md`

## Goal

Enforce #86 before exposing #81 history or new actions. Use one policy for
every server output and operation.

## Implementation

1. Intersect live installation grants, credential ceiling, roles, channel
   overrides, DM membership and current domain rules. Model directed actions,
   mentions or replies, live messages, stored history, member events, voice
   metadata and media separately. New installations receive only the approved
   minimum.
2. Apply it to Welcome, lists, point reads, edits, previews, replies,
   reactions, files, all event variants and both SSE and QUIC. Filter fields and
   referenced objects. Keep prefix filtering a convenience only. Reuse T-165
   moderation and existing posting destinations.
3. On reduction, removal, ban, expiry, reset or revoke, cancel outstanding
   delivery and clear affected views. Specify and test the separate-process
   operator command path and its maximum enforcement delay. Use these fixtures in
   replay and invocation work.

## Acceptance criteria

- [ ] A directed-action worker receives no ambient text, membership list, DM
      metadata, attachments or voice state. A mention-only fixture sees only
      permitted mentions and replies. Verify denied data is absent from serialized
      output on both transports.
- [ ] Revoke a channel while a queue is pending and rotate credentials with two
      live streams. Subsequent authorized operations use the new state. Expired
      grants fail even without a reconnect.
- [ ] Test both fresh and migrated installs, role escalation, override changes,
      hidden rooms, default denial for new event types and explicit grants. No
      client-side filter is relied on for confidentiality.

Apply the [Apps delivery checks](../07-sideband-apps.md#delivery-checks).
