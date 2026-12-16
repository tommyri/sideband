# T-174 — Group library additions into Jellyfin announcements

Status: todo
Phase: 6
Priority: P1
Size: M
Depends on: T-167, T-173
Paths: `examples/`, `docs/apps/`

## Goal

Turn a bulk library import into a useful announcement. Keep the simple direct
template for single additions and put grouping in an optional external example.

## Implementation

1. Consume Jellyfin ItemAdded events in a small companion on the library host.
   Configure allowed libraries, episode mode, topic IDs and a fixed Sideband
   destination. Document operator setup and minimum credentials. Never forward
   playback activity or viewer identity.
2. Deduplicate by server and item ID, group a series and its episodes by season
   within a bounded window, and persist pending batches across restarts. Back off
   on 429. Treat uncertain sends separately from a confirmed rejection. Define a
   limit for large initial scans.
3. Render movie and series cards with a safe Open link and permitted poster.
   Use stable per-series topic keys for T-175. Document how to test with sample
   imports and opt out of episode alerts.

## Acceptance criteria

- [ ] A ten-episode season plus duplicate parent events produces one
      announcement with the right count. A separate movie and a later standalone
      episode appear independently. A second server with overlapping IDs stays
      separate.
- [ ] Simulate restart mid-batch, rate limit, unavailable image and missing
      metadata. No silent loss of pending batches. An ambiguous delivery is visible
      for review.
- [ ] A private library, user activity, API token and addresses intended only
      for the host stay out of the shared payload and logs. Verify with one actual
      library import when available.

Apply the [Apps delivery checks](../07-sideband-apps.md#delivery-checks).
