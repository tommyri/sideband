# T-173 — Render bounded native cards in conversation history

Status: todo
Phase: 6
Priority: P1
Size: M
Depends on: T-168, T-146, T-161, T-162
Paths: `crates/ss-proto/`, `crates/ss-server/`, `crates/ss-client-core/`, `apps/desktop/`

## Goal

Deliver the display portion of #89 for webhook and app posts before introducing
actions. Reuse one bounded card renderer across history, live messages and
previews.

## Implementation

1. Define one data-only shape for title, text, fields, validated link, optional
   poster, attribution, accessible text and an optional publisher-scoped
   topic ID for T-174 and T-175. Set byte, item and image limits. Keep
   plain posts available. Never render remote markup or execute supplied code.
2. Use the existing validated media path for posters, with explicit
   authorization and no private Jellyfin address or token in shared image data.
   Specify a text fallback for missing, expired, over-budget or refused artwork.
   Test a supported private-source workflow with sanitized artwork or omit the
   poster.
3. Persist and page card data with its message. Preserve moderation, edits,
   deletion, search text, notification summary and attachment retention. Update
   preview, fixtures and contract with the same renderer.

## Acceptance criteria

- [ ] A movie card from a fixture survives reconnect, edit and history paging.
      Clients render the same content in preview and chat, including
      keyboard-accessible links and long names at compact width.
- [ ] Reject oversized data and unsafe links. Blocked artwork leaves a readable
      post. A hidden channel never exposes card content or artwork via a cache or
      alert.
- [ ] A webhook can publish a card only in its destination. It cannot register
      commands or attach worker-only actions.

Apply the [Apps delivery checks](../07-sideband-apps.md#delivery-checks) and
follow the [FigCraft workflow](../../design/README.md#implementing-a-design)
for the proposed states before changing the UI.
