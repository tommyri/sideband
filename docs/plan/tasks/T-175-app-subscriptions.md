# T-175 — Follow a series or topic and choose a digest

Status: todo
Phase: 6
Priority: P1
Size: M
Depends on: T-174, T-155
Paths: `crates/ss-proto/`, `crates/ss-server/`, `crates/ss-client-core/`, `apps/desktop/`, `examples/`, `docs/apps/`

## Goal

Let a member follow one show or giveaway topic independently of other posts in
the same channel. Keep these preferences separate from an app's access to
events.

## Implementation

1. Use the bounded T-173 topic key scoped to a publisher and channel.
   Include an optional event ID and relevance deadline for time-sensitive
   alerts. Deduplicate alerts using publisher, channel and event ID in a
   bounded window. Offer in-place
   follow, unsubscribe, immediate notification, digest or quiet. Start with
   device-local preferences, using the existing notification policy. Explain when
   the device must be connected.
2. Apply server and channel mutes, Do not disturb, desktop alert preferences
   and sound switches. Avoid duplicate alerts when ordinary notifications and a
   follow both match. Group summaries by local time, include a weekly option and
   skip expired giveaways.
3. Clear pending entries and stale references when visibility changes. Do not
   expose followers to the publisher. Provide test clocks and sample Jellyfin and
   Komplett payloads.

## Acceptance criteria

- [ ] Two people following different series get different alerts while reading
      the same channel. Muting, unfollowing or revoking access prevents pending
      notifications, including at digest time.
- [ ] A repeated delivery produces one alert. Test sleep, daylight-saving
      changes and restarts against the stated digest policy. A removed card
      contributes no private content.
- [ ] A feed can remain readable without any follow. Existing non-app
      notification behavior and independent alert and sound preferences still pass.

Apply the [Apps delivery checks](../07-sideband-apps.md#delivery-checks) and
follow the [FigCraft workflow](../../design/README.md#implementing-a-design)
for the proposed states before changing the UI.
