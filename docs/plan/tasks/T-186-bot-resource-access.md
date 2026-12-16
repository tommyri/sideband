# T-186 — Allow scoped history, files and typing

Status: todo
Phase: 6
Priority: P3
Size: M
Depends on: T-171, T-172, T-162
Paths: `crates/ss-server/`, `apps/desktop/`, `docs/bots.md`, `examples/bot-python/`

## Goal

Complete #81 after #86 enforcement. Keep stored history independent from live
events and leave restricted apps useful without it.

## Implementation

1. Reuse member handlers for forward and backward history, one message, upload,
   download and typing with bot authentication, token caps, channel and DM
   membership and separate approved grants. Check current rights on each page and
   object. Apply retention, deletion, attachment size and transfer budgets.
2. Expose remaining capacity, bucket name, limit and reset on bot replies from
   actual accounting. Preserve Retry-After. Document how a permitted reader
   catches up after cursor expiry. An action-only worker refreshes its state
   instead.
3. Add an opt-in Python example against the test server. Update the access
   guide, fixtures and data disclosure in app management alongside each operation.

## Acceptance criteria

- [ ] Exercise both directions of history in visible channels and existing DMs.
      A guessed ID, changed override, revoked scope or deleted attachment never
      returns content. A reader of live events alone cannot fetch history.
- [ ] Upload, post and retrieve one permitted file. Test missing ATTACH_FILES,
      expired references, concurrent transfers, typing limits and session versus bot
      authentication.
- [ ] Spend the request budget and compare each header with observed server
      behavior. Neither the example nor a reconnect requires unapproved history.

Apply the [Apps delivery checks](../07-sideband-apps.md#delivery-checks) and
follow the [FigCraft workflow](../../design/README.md#implementing-a-design)
for the proposed states before changing the UI.
