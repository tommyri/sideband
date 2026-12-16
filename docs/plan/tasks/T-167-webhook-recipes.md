# T-167 — Bring Komplett and Jellyfin to a test channel

Status: todo
Phase: 6
Priority: P0
Size: S
Depends on: T-031
Paths: `examples/`, `docs/apps/`, `crates/ss-server/tests/webhooks.rs`

## Goal

Prove both simple integrations using the shipped incoming webhook. These
recipes can proceed while T-166 writes the guide. Share the resulting examples
in T-168.

## Implementation

1. Add a small example that accepts a synthetic giveaway signal and sends a
   Sideband post with a stream link. Preserve an existing Slack output
   independently. Explain the change from a Slack text field to Sideband content
   and accept the destination through an environment variable. Keep the actual
   giveaway detector external.
2. Ship a Jellyfin generic webhook template for ItemAdded with an
   application/json body. Include movie, series and single-episode fixtures,
   escaped titles, episode numbers and instructions for selecting a shared
   library. Exclude play events, private libraries and user activity.
3. Run fixtures against a disposable Sideband server. Document certificate
   setup, per-channel revocation, the 2,000-character limit and the 30
   posts/minute budget. Direct posting is for individual additions. T-174 groups
   imports.

## Acceptance criteria

- [ ] A duplicate or expired synthetic giveaway is suppressed at the source. A
      broken Sideband destination leaves the Slack test output intact. No real Slack,
      Twitch or webhook credentials enter fixtures or logs.
- [ ] Each template fixture produces one readable message in the intended text
      channel. Inspect JSON quoting, missing metadata and Unicode. Revocation
      prevents another post. No bot account is created.
- [ ] Record a trial with the original author and a real Jellyfin plugin when
      available. Track those separately from local fixture results. No production
      posts are needed.

Apply the [Apps delivery checks](../07-sideband-apps.md#delivery-checks).
