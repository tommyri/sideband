# T-199 — Pause privately and switch sources in place

Status: todo
Phase: 5
Priority: P1
Size: M
Depends on: T-196, T-157, T-159
Paths: `apps/desktop/`, `crates/ss-client-core/`, `crates/ss-video/`, `crates/ss-server/src/media/`, `docs/`

## Goal

Let someone protect their desktop or change games without asking everyone
to watch again.

## Implementation

1. Review Pause, Resume, a configurable shortcut, source picker and paused,
   minimized, closed and permission-loss states in FigCraft.
2. Suspend capture and sound, clear stale frames and show a privacy slate.
   Keep authorized subscriptions. Revalidate permissions and source identity
   before sending a fresh keyframe. A different source needs fresh sound consent.
3. Make stop, cancel, leave, moderation and disconnect win over pending
   switches. Keep unrelated voice and other shares running. Preserve a
   sound-off choice. Explain any newly audible apps before committing a
   change from window to display and recheck Sideband exclusion.

## Acceptance criteria

- [ ] Two viewers see the slate instead of the last frame. No captured
      picture or app audio leaves the sender while paused.
- [ ] Change window → display → window without a new Watch. Cancellation,
      failure and source disappearance never reveal a different source.
- [ ] Exercise shortcut conflicts, keyboard controls, concurrent stop and
      access removal on installed clients. Track platform limits explicitly.

## Notes from implementation
