# T-166 — One entry point for people and coding agents

Status: todo
Phase: 6
Priority: P0
Size: M
Depends on: T-031, T-080
Paths: `docs/apps/`, `docs/bots.md`, `docs/protocol/`, `scripts/`, `examples/`

## Goal

Give an author one revision-pinned Markdown link they can read or hand to an AI
agent. A first post must work without opening the Rust source or giving an
assistant a secret.

## Implementation

1. Create `docs/apps/README.md` as the stable entry, linked from the bot guide
   and protocol reference. Lead with “send one message”, then route readers to
   receiving events and responding to actions as those ship. Include a copyable
   prompt with a placeholder environment variable and a private test target.
2. Generate a small machine-readable contract alongside it from supported
   routes, message descriptors and tested fixtures. Include stable operation
   names, authentication style, required grants, request and response shapes,
   limits and error recovery. Keep webhook JSON distinct from bot protobuf JSON.
   Publish `docs/apps/contract.json` and link its schema and fixtures from
   the guide. Pin links to the matching revision when sharing. Use relative
   paths inside the bundle so a local copy works without repository access.
3. Ship synthetic success and failure pairs, a dry run and a local check that
   fails on drift. Wire the check into `just plan-check`. Cover certificate
   trust, 400, 401 versus an invalid webhook's
   404, 429 and Retry-After, expiry and uncertain delivery. Add new operations
   with their implementation only.

## Acceptance criteria

- [ ] Starting with that single link, a fresh session can produce a script that
      posts to a disposable channel, handles throttling and never requests chat
      access. Record time and any missing instructions against a 15-minute target.
- [ ] Change a required field or status in a fixture and the check fails.
      Resolve every operation to a real handler or route test. No proposed command
      appears as available.
- [ ] Generated examples and prompt contain no live URL, bearer, channel
      history or account data. The same material works without an AI service.

Apply the [Apps delivery checks](../07-sideband-apps.md#delivery-checks).
