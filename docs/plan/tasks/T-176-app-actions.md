# T-176 — Declare, authorize and invoke named actions

Status: todo
Phase: 6
Priority: P1
Size: M
Depends on: T-170, T-141, T-166
Paths: `crates/ss-core/`, `crates/ss-proto/`, `crates/ss-server/`, `docs/apps/`

## Goal

Give slash commands, buttons, forms and panel controls a common server
operation. Cover declaration and authorization from #88.

## Implementation

1. Declare, replace and remove namespaced actions with descriptions, target
   kinds, required actor permissions and typed arguments. Include text, integer,
   boolean, member, channel and fixed choices. Require review when access expands.
   Resolve collisions with qualified names.
2. Page permitted definitions on demand and refresh affected clients on change.
   Keep payloads out of unbounded Welcome data. Enforce size and count caps.
   Separate display labels from stable action IDs.
3. Bind each request to the authenticated actor, installation, target, allowed
   values, request ID and relevant revision. Recheck roles, visibility, access,
   current moderation and action policy. Deduplicate attempts and commit the
   request outcome or pending work atomically. Supply only declared arguments.

## Acceptance criteria

- [ ] A crafted click, forged actor, hidden target, denied role, stale
      destructive change or undeclared option fails without worker traffic. Verify
      both public-post restrictions and actions with no posting effect.
- [ ] Register two identical short names, replace one definition and clear the
      other. Discovery converges without reconnecting. At configured maximums the
      sign-in size fixture still passes.
- [ ] Repeating one accepted request returns the same authorized result once. A
      request ID reused with different input fails. Test concurrent sessions.

Apply the [Apps delivery checks](../07-sideband-apps.md#delivery-checks).
