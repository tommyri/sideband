# T-201 — Point and draw on a live share

Status: todo
Phase: 5
Priority: P2
Size: M
Depends on: T-159, T-199
Paths: `apps/desktop/`, `crates/ss-client-core/`, `crates/ss-proto/`, `crates/ss-server/`, `docs/`

## Goal

Help a friend find something on screen with temporary visual hints. The
sharer decides whether to allow them. No remote control or input injection.

## Implementation

1. Review permission, colored ping, temporary laser pointer, arrow, circle,
   clear and keyboard affordances in FigCraft. Include an accessible sender cue.
2. Bind ephemeral, rate-limited events to authorized current viewers and
   the current share generation. Bound size and lifetime. Do not persist
   strokes or include them in capture, chat history or diagnostic exports.
3. Map normalized content coordinates through scaling, cropping and
   letterboxing. Clear on disable, pause, source switch or end.

## Acceptance criteria

- [ ] The sharer and authorized viewers see the same target across sizes
      and player modes. Reject clicks outside the picture.
- [ ] Disabled, stale, malformed, excessive and unauthorized events cannot
      draw or control anything. Markers expire even after lost packets.
- [ ] Test two viewers, focus changes, independent streams, room changes,
      accessibility and immediate revocation without disrupting voice.

## Notes from implementation
