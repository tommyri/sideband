# T-123 — React to messages: server and protocol

Status: awaiting-acceptance
Phase: 3
Size: L
Depends on: —
Paths: `crates/ss-proto/proto/socialspeak/v1/`, `crates/ss-core/src/reaction.rs`, `crates/ss-core/src/permissions.rs`, `crates/ss-server/src/reactions.rs`, `crates/ss-server/src/handlers/reactions.rs`, `crates/ss-server/src/db/reactions.rs`, `crates/ss-server/src/http/`, `crates/ss-server/migrations/`, `crates/ss-client-core/src/`, `docs/`

## Goal
Members react to messages they can see with one built-in emoji or one of
the server's custom emoji, see each emoji's count and whether they reacted
in history and search, and see who reacted on demand. Changes reach every
session that can see the message, in order, with the count after each.
Bots react and hear reactions under their token's scopes.

Source: issue #79, everything but its Desktop section. The desktop UI (the
reaction row, picker, who-reacted popover and the role editor row for the
new bit) comes in a later task.

## Scope
- Permission bit 22 `ADD_REACTIONS`, in the default `@everyone` and the DM
  permissions; migration 0018 adds it to every existing `@everyone`.
- Table `message_reactions` (one row per message, member and emoji) and the
  two adjustable limits in `server_settings`, clamped to `config.toml`
  ceilings (`limits.reaction_emoji_per_message`, `reaction_per_member`).
- `reactions.proto`: `AddReaction`, `RemoveReaction`, `ListReactions`,
  `GetReactionLimits`, `SetReactionLimits`; `ReactionAdded` and
  `ReactionRemoved` events; `Message.reactions` (`ReactionSummary`) in
  history and search; error codes `MESSAGE_REACTION_LIMIT` and
  `MEMBER_REACTION_LIMIT`; the `reactions` feature.
- Unicode validation against the shared catalog in
  `crates/ss-core/src/reaction.rs`.
- Bot routes `PUT`, `DELETE` and `GET /api/v1/messages/{id}/reactions/{emoji}`.
- A 1 MiB budget for history pages, with a partial-page header.
- `ss-client-core`: the commands, the events, reactions in the message
  cache, history and search.

## Out of scope
Desktop UI and its Tauri commands; notifications for reactions; removing
other members' reactions (decided: nobody can).

## Acceptance criteria
- `tests/reactions.rs`: add, count and remove with events; repeated add and
  missing removal are no-ops; permissions and overrides; nobody removes
  another member's reaction; both limits with their codes; limit changes,
  ceilings, an operator ceiling and the audit entry; invalid emoji; a
  removed custom emoji's reactions kept; members who left kept; event
  visibility for hidden rooms and DMs; message deletion; who-reacted paging;
  the rate limit; concurrent changes give consistent counts; bots; the
  history page budget.
- `db::reactions` tests: counts, order and `me`; the 0018 upgrade on an
  existing database.
- `ss-core::reaction` tests: the catalog's entries and a fixture with skins;
  U+FE0F handling.
- `tests/welcome_bound.rs`: reactions leave the `Welcome` unchanged.
- `authorization_audit.rs` lists the five commands and three routes.

## Decisions (#79, 2026-11-29 to 2026-12-06)
1. `ADD_REACTIONS` is bit 22, seeded into `@everyone` and migrated onto
   existing servers.
2. Members remove only their own reactions; `MANAGE_MESSAGES` does not
   remove others'.
3. Reactions of members who leave are kept.
4. A removed custom emoji's reactions are kept and shown as `:name:`.
5. Defaults of 50 different emoji per message and 23 per member per
   message, adjustable by `MANAGE_SERVER` up to `config.toml` ceilings of
   100 and 50.
6. (Desktop) errors as a toast, 10 names then a full list, "Add reaction"
   first in the message menu, own reactions removable without the bit,
   limits in Server settings: for the desktop task.

## Maintainer decisions (2026-12-11)
After the audit of #79 against `main`, the maintainer accepted these as built:
the reactions' own rate limit, 100 and 50 as hard maxima, counters ordered by
the oldest reaction still present, "Deleted member" for a deleted account, no
counters on search results for now, and an out-of-range limit refused, not
clamped. There is no event when the reaction limits change; live updates of
server settings, these limits included, are #156.

An Add reactions row in channel overrides and room access was decided on
2026-12-11 and set aside on 2026-12-12: reacting is allowed in every channel
for now, and the maintainer is not sure the row is worth building. The server
still honours a channel override for `ADD_REACTIONS`; the app has no screen
that sets one (T-127 left it out).

## Notes from implementation
- U+FE0F: the stored key is the sequence with every U+FE0F removed, and the
  server sends the catalog's spelling, so `❤` and `❤️` are one reaction.
  U+FE0E is not removed and makes the text invalid. Custom emoji are stored
  as `:name:`, lowercase, so a reaction outlives its emoji.
- Order and counts: each change is made under the database writer and its
  event published before the writer is released, with no origin, so every
  session, the actor's included, receives the events in commit order, and
  each carries the emoji's count after the change. The command reply is only
  the ack.
- No limits-changed event: clients read the limits with `GetReactionLimits`.
  `SetReactionLimits` is audited (`reactions.limits`); adds and removals are
  not.
- Its own rate limit (burst 20, then 5 a second, per account, for adds and
  removals together), on top of the command budget.
- The config ceilings are hard-capped at 100 and 50 so a message's summary
  stays bounded. History pages are cut at 1 MiB and marked with
  `x-sideband-partial-page: 1`. Search is not cut: reactions at the
  ceilings add about 380 KB to 50 hits, so the client now reads a search
  page up to 1 MiB instead of 512 KiB (security §12).
- Summaries are ordered by the oldest reaction each emoji still has, so an
  emoji can move when its first reactor takes theirs back.
- Removal does not check the catalog or that a custom emoji still exists,
  so a member can always take a reaction back.
- Refusals: a message the caller cannot see, deleted or unknown, and an
  unknown custom name are `NOT_FOUND`; malformed emoji `INVALID`; a missing
  bit `FORBIDDEN`. The member limit is checked before the message limit.
- The client maps reaction events to `ClientEvent::MessagesChanged`, so the
  Tauri layer needs no change. An older client takes a cut history page for
  the end of the channel; that happens only for pages over 1 MiB.
