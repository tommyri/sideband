# T-197 — Gaming presets and live quality changes

Status: todo
Phase: 5
Priority: P0
Size: M
Depends on: T-074, T-157, T-159
Paths: `crates/ss-video/`, `crates/ss-client-core/`, `crates/ss-server/src/media/`, `apps/desktop/`, `docs/`

## Goal

Give sharers a choice between smooth motion and readable detail. Let a
viewer on a slower link cap their own quality.

## Implementation

1. Review picker, live controls and health feedback in FigCraft. Offer
   720p30, 1080p30, 1080p60, 1440p30 and 1440p60 where supported. Recommend
   a preset based on source, encoder and measured uplink. Keep manual choice.
2. Reconfigure the encoder at a decodable boundary without losing viewers.
   Keep the last working setup on failure. Preserve voice and any app audio.
3. Reuse adaptive quality and viewer caps. Show actual quality and reasons
   for reductions. Offer only levels the publisher can provide. Expose caps
   to [T-200](T-200-multi-stream.md) for smaller players.

## Acceptance criteria

- [ ] Check unsupported hardware, downsizing, bandwidth changes and failed
      reconfiguration. Only successful choices persist per server.
- [ ] Two viewers remain subscribed through live changes. Capping one does
      not degrade the other when both renditions exist. Auto recovers.
- [ ] Record actual frame rate, drops, voice continuity, CPU/GPU and latency
      on a moving game and a static desktop. Check controls at both sizes.

## Notes from implementation
