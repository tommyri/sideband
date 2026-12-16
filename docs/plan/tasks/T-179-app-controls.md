# T-179 — Use slash commands, buttons, selects and forms

Status: todo
Phase: 6
Priority: P1
Size: M
Depends on: T-171, T-173, T-177
Paths: `crates/ss-client-core/`, `apps/desktop/`, `crates/ss-server/`, `crates/ss-proto/`

## Goal

Complete #88 and #89 on desktop with discoverable actions that work without
reading chat.

## Implementation

1. Offer permitted slash commands with namespaced disambiguation and typed
   entry. Use stable identifiers for actions on app messages. Render rows of
   buttons, one select, standard or server emoji, and bounded forms. Keep opaque
   values server-side and update them on an edit.
2. Provide working, private, deferred, failed, timed out and disabled states.
   Preserve the draft on cancel and keep keyboard and screen reader feedback
   clear. Only offer actions in channels and existing DMs where each participant
   and installation has access.
3. Resolve every submission through T-176 and T-177. Disable old controls on
   deletion, expiry, permission loss and uninstall. Never interpret a pasted
   command as permission to run it.

## Acceptance criteria

- [ ] Use slash, button, select and modal paths against the same example.
      Validate required input on both ends. A stale form after a message edit cannot
      trigger a changed action.
- [ ] Only the invoker sees a private result. A public result appears once.
      Rate-limit repeated clicks. A disabled control remains inert in restored
      history and after a reconnect.
- [ ] Exercise keyboard-only entry, IME composition, long labels, compact
      layout and app switch while waiting. Verify the current draft, audio state and
      original focus survive cancellation.

Apply the [Apps delivery checks](../07-sideband-apps.md#delivery-checks) and
follow the [FigCraft workflow](../../design/README.md#implementing-a-design)
for the proposed states before changing the UI.
