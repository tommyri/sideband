# T-200 — Prioritize the focused share in a group

Status: todo
Phase: 5
Priority: P1
Size: M
Depends on: T-197, T-198, T-159
Paths: `apps/desktop/`, `crates/ss-client-core/src/media/`, `docs/`

## Goal

Watch several friends while keeping the important picture sharp and the
sound understandable.

## Implementation

1. Review focus switching, double-click, keyboard alternatives, optional
   live thumbnail strip, per-stream mix and grid return in FigCraft.
2. Use actual tile dimensions, focus and visibility to set viewer caps.
   Preserve manual limits, pause hidden deliveries and keep pop-outs
   independent. Avoid resubscription churn when resizing.
3. Default to one audible focused stream. Allow deliberate mixing. Keep
   individual mute and gain choices through transitions. Respect deafen.

## Acceptance criteria

- [ ] With three shares, switch focus and compare received bytes and
      decoded frames for the main player, thumbnails and hidden players.
- [ ] Switching, remote stop, pause, fullscreen, mini player, pop-out and
      return preserve the intended subscriptions and sound without overlap.
- [ ] Verify keyboard and compact layouts, single-rendition fallback and
      voice under load. Other viewers keep their own choices.

## Notes from implementation
