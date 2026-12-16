# T-187 — Play audio from a visible send-only bot

Status: todo
Phase: 6
Priority: P3
Size: M
Depends on: T-170, T-145
Paths: `crates/ss-server/`, `crates/ss-client-core/`, `crates/ss-proto/`, `examples/bot-rust/`, `docs/security.md`

## Goal

Replace the unconditional bot voice refusal with explicit send-only
authorization for #82. Keep receiving, recording and screen sharing outside
this change.

## Implementation

1. Record the voice decision and update the security guide with the
   implementation. Require explicit new approval plus current CONNECT and SPEAK
   permissions and scope. Existing credentials gain no media rights. Deny incoming
   audio at forwarding and disallow video.
2. Implement a headless paced frame source and Rust example with synthetic
   audio. Keep the real-time path independent of worker calls. Use the same seat
   limits, ownership, mute, move, kick and rate checks as members.
3. Verify visible bot attribution, member controls and moderator states in the
   approved design. Handle token rotation, privilege loss and disconnect
   mid-playback.

## Acceptance criteria

- [ ] An authorized device-free source is heard by a peer. An underrun is
      silent. The sender receives zero member audio even if other members speak or it
      requests a track. Denied grants and existing tokens cannot join.
- [ ] Exercise channel overrides, a full room, mute, move, kick, wrong track
      owner and revocation during playback. No forwarded media survives loss of
      permission.
- [ ] Automate the Rust example and record a listening check separately.
      Measure pacing under concurrent app traffic against the existing voice
      baseline.

Apply the [Apps delivery checks](../07-sideband-apps.md#delivery-checks) and
follow the [FigCraft workflow](../../design/README.md#implementing-a-design)
for the proposed states before changing the UI.
