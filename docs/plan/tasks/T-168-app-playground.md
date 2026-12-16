# T-168 — Preview a post and copy instructions for AI

Status: todo
Phase: 6
Priority: P0
Size: M
Depends on: T-056C, T-166, T-167
Paths: `apps/desktop/`, `crates/ss-client-core/`, `docs/apps/`

## Goal

Let a person configure a single destination, preview what Sideband accepts and
get help from a coding agent without sharing the live webhook.

## Implementation

1. Extend existing Webhooks management. Include choosing a channel, a generic
   post, Komplett and Jellyfin examples, an empty state, a private preview and a
   separate explicit test send. Generate “Copy instructions for AI” from T-166
   filtered to the chosen operation.
2. Use the same validation and rendering rules as delivery. Explain wrong JSON,
   accidental Slack text, oversize payload, throttle, revoked destination and
   connection failure. Keep the live URL reveal separate from the help flow.
   Handle posting in Rust during the one-time reveal. After dismissal, use
   local simulation or a new test destination. Never recover a stored secret.
3. Show a local, redacted test receipt with status, timestamp and next step.
   Copy only safe synthetic examples. Never include actual user payloads, headers,
   tokens, private addresses or destination IDs in the instructions.

## Acceptance criteria

- [ ] Preview and copy send nothing. One deliberate test creates exactly one
      labelled channel message. A revoked webhook cannot post. An unauthorized member
      cannot reveal credentials or send as the webhook.
- [ ] Seed unique fake secrets into headers, URLs and bodies. None appear in
      copied instructions, diagnostics, saved state or error text. Run the
      non-developer trial from the copied material and record confusing steps.
- [ ] Verify keyboard use, screen reader feedback and recovery after malformed
      input at both reference sizes.

Apply the [Apps delivery checks](../07-sideband-apps.md#delivery-checks) and
follow the [FigCraft workflow](../../design/README.md#implementing-a-design)
for the proposed states before changing the UI.
