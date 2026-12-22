# Bot platform: proposal

The [Sideband Apps plan](../07-sideband-apps.md) replaces the delivery
sequence below. The [16 December architecture review](bot-platform-architecture.md)
records what shipped at `bd78460`. The November decisions and estimates
below are preserved for context. One conclusion has changed: this proposal rejected
running app code in the client. The [app direction](app-platform-direction.md)
now does so in isolation. Plugins with access to the client are still rejected.

Date: 2026-11-29. Proposal only. No task files, index rows or code were
changed. Evidence and sources are in
[the research note](bot-platform-research.md).

Updated 2026-11-29 after maintainer review: the direction is accepted,
reactions are tracked in
[#79](https://github.com/tommyri/sideband/issues/79), auto-moderation
becomes a built-in server feature (planned here, picked up after the core
app is properly tested), and voice for bots moves earlier.

## Recommendation

Grow the bot API that exists into a full bot platform, and do not build a
plugin runtime.

- **One extension model:** a bot is a separate process that connects out to
  the server with a scoped token. Everything new (commands, buttons, replay,
  voice) arrives over the connection the bot already holds.
- **No in-server plugin runtime and no client-side plugins.** Both are
  [decisions for you](#decisions-for-the-maintainer); the research argues
  against each.
- **Auto-moderation is part of the server**, not a plugin: see
  [auto-moderation](#auto-moderation-built-into-the-server).
- **Later, if wanted:** "managed bots", which the server starts and
  supervises as child processes. That gives the install-a-plugin experience
  without a sandbox to maintain.

## What exists today

T-080 shipped the base ([`docs/bots.md`](../../bots.md)):

- Bot accounts with a BOT tag, roles like any member, and one non-expiring
  token whose scopes cap the role permissions.
- REST actions (send, edit, delete, open a DM, list members and channels) and
  a server-sent event stream with a `prefix=` filter.
- Native QUIC for Rust bots through `ss-client-core`.
- Discord-compatible incoming webhooks (T-031).
- Per-bot rate limits, revocation at once, audit rows, and an operator CLI.

What it lacks:

| Gap | Effect |
|---|---|
| No replay | The stream ends every 9 minutes and events between two streams are lost |
| No history or attachment routes for bots | A bot cannot catch up or post a file |
| No commands | Bots parse `!text`; users cannot discover what a bot does |
| No interactive or rich messages | No buttons, forms or cards; the message schema has only text, attachments and link previews |
| All-or-nothing reading | A bot with `VIEW_CHANNEL` receives every message in the channel |
| No voice | `JoinVoice` refuses bots, so no music, recording or soundboard bot |
| No management UI | Bots are created by CLI or a raw command; the desktop app only shows the BOT tag |
| No rate-limit headers | Only `Retry-After` on a `429` |

Related work tracked elsewhere:

- **Reactions:** [#79](https://github.com/tommyri/sideband/issues/79). It
  already includes bot routes and stream events for reactions, and a new
  `ADD_REACTIONS` permission that works as a token scope. Role pickers and
  votes by reaction need nothing more from this proposal.
- **Custom emoji:** [#78](https://github.com/tommyri/sideband/issues/78).
  Buttons and cards should accept the same emoji.
- **Backlog lines this proposal would replace:** "Outgoing webhooks and
  interaction components for bots" and "Slowmode and timeouts (moderation)"
  in `tasks/BACKLOG.md`.

## What other apps do

The research covered ten platforms. The findings that shape this proposal:

| Finding | Seen in | Consequence here |
|---|---|---|
| Every hosted platform has an outbound-only transport that carries everything | Discord Gateway, Slack Socket Mode, Telegram long polling | Never require a public URL; Sideband servers and bots usually sit behind NAT |
| HTTP callbacks force the bot to be reachable and need SSRF guards | Mattermost commands and buttons, Matrix appservices | No callback URLs for interactions |
| Replay is weak or absent almost everywhere | Discord resumes for minutes; Slack and Stoat have no cursor; Telegram and Matrix have a real one | An honest cursor plus durable history is a place to be better |
| Commands left to convention never settle | Matrix has two open proposals and prefixed text | Declare commands as data and invoke them as structured events |
| Un-namespaced commands collide | Slack: the latest install wins | Namespace per bot |
| Reading all messages by default gets retrofitted painfully | Discord's message content intent; Telegram shipped privacy mode on by default | Make restricted reading the default now |
| In-server sandboxes churn | Rocket.Chat: vm2, then Deno (2024), then Node (2026); Mattermost deprecated its Apps Framework | Do not build one |
| Client plugins are either unsandboxed or expensive | Mattermost bundles get the whole client store and broke in three majors; Obsidian and VS Code say they cannot restrict plugins; Figma replaced its first sandbox | Do not ship them |
| Voice bots need to be real clients | TeamSpeak's query API has no voice, so music bots drive a headless client; Mumble bots are ordinary clients with a bot flag | Let bots join voice through `ss-client-core` |
| A WASM runtime is a large dependency | Our count: wasmi 15 crates, wasmtime 96 to 144, Extism 251 | Conflicts with the dependency policy that rejected WebSocket |

## Where Sideband can be better

"Equal" means commands, buttons, forms and voice bots. These are the places
the research shows room to do better than the incumbents:

1. **No public URL, ever.** Interactions, commands and replay all travel
   over the bot's own outbound stream. Discord's official tutorial needs a
   tunnel; a Sideband bot runs on a laptop.
2. **Reconnects that lose nothing silently.** A bot that reconnects gets
   what it missed, or a clear "too old, resync" answer plus a history route
   to catch up from the database. Discord drops the gap once its short
   session expires, and Slack and Stoat document no cursor at all.
3. **Bots that cannot read the room.** A command or button reaches the bot
   as its own event, so a dice bot needs no access to message content.
   Members can see on the bot's profile what it is able to read.
4. **Voice as a first-class grant.** Speaking and listening are separate
   permissions, a listening bot is visibly marked, and the operator can
   forbid listening server-wide. TeamSpeak needs headless-client hacks;
   Discord bots must now implement an end-to-end encryption protocol.
5. **Two steps to a working bot.** Create the bot, run the script. No
   developer portal, review or verification, because the server is yours.
6. **One API that stays one.** Slack carries five generations of bot types.
   The protobuf schema is already versioned and additive.

## Design

### Replay cursor

The goal is fixed; the mechanism is an open design question that needs a
short spike before the slice is sized.

- **Goal.** Each event carries an SSE `id:`. A bot that reconnects with
  `Last-Event-ID` gets what followed, or an explicit `cursorExpired` and a
  fresh `welcome`. It never gets a silent gap, which is what the forced
  9-minute reconnect causes today.
- **Durable catch-up** comes from history, not from the cursor: messages are
  in SQLite and the history route already pages by message id. The cursor
  only has to bridge a reconnect.
- **The difficulty.** The stream's visibility filter is state held by each
  open stream (its channel view). Replaying filtered events means something
  must keep filtering while the bot is away. Two candidate mechanisms:
  1. *Linger.* The stream's view and a bounded buffer stay alive for a
     short time after the connection drops (about a minute), and a
     reconnect re-attaches to them. Simple, but it is a small server-held
     queue, which the research advises keeping short-lived, and it holds one
     of the bot's two stream slots while it lingers.
  2. *Re-filter.* The server keeps one bounded log of recent bus events and,
     on reconnect, filters it against the bot's permissions as they are
     now. No per-bot state, but an event from a channel the bot could see
     then and cannot see now is dropped, and the other direction needs
     care.
- **Rules either way.** Losing a role, a scope or a channel discards
  buffered events the bot may no longer see. Each stream has its own
  numbering, and a cursor is valid only for the stream that issued it. A
  server restart expires every cursor.

### Reads, files and limits

- Bot routes for message history, one message, attachment upload and
  download (under `ATTACH_FILES`), and typing.
- History is a way to read every message, so it is allowed only to a token
  with the "all messages" subscription described under
  [what a bot can read](#what-a-bot-can-read). Until that exists, every
  token has it, which matches what the stream already delivers.
- Rate-limit headers on every reply: limit, remaining, reset and a bucket
  name, so no client hard-codes a number.

### Commands

- A bot declares its commands in one call: name, description, and typed
  options (text, integer, boolean, member, channel, a fixed list of choices).
  The list is stored and sent to clients in the snapshot, within the
  existing welcome size budgets (T-091, T-112), so the number of commands
  per bot and their text lengths are capped.
- Each command names the permission a member needs to use it. The server
  enforces it; the client only hides what would be refused.
- Names are namespaced per bot. `/roll` works while it is unique, and
  `/dice:roll` always works.
- Invocation is a `commandInvoked` event sent only to that bot, with the
  parsed options and a reply token. It is not a message, so nothing is
  posted unless the bot replies.
- Replies use one pattern: answer within a few seconds or defer, then the
  token allows edits and follow-ups for 15 minutes. A reply can be public
  or shown only to the invoker.
- The desktop command picker needs a FigCraft design before implementation.

### Interactive messages

- Messages gain optional components: buttons, one select, and a card (title,
  text, fields, image) for structured output. A modal form can be opened in
  reply to a command or a click.
- A click reaches the bot as a `componentUsed` event with the same reply
  token pattern. Each component carries a small opaque value the server
  holds, so a client cannot forge it.
- Components are declarative. No bot code or markup runs in the desktop
  app, and the webview's no-network rule is untouched.
- Needs proto additions (new fields only) and a FigCraft design.

### What a bot can read

- Add an event-subscription set to each token: commands and interactions,
  mentions and replies to the bot, all messages, member changes, voice
  state. The server filters by it, and the bot's profile shows it.
- The mechanism ships first with "all messages" as the default, because
  until commands exist a bot has no other way to be useful. The default for
  new tokens changes to commands plus mentions in the commands slice.
  Existing tokens keep what they have, so no running bot breaks.
- The restricted set also closes the history route and hides message
  content in other events (edits, link-preview updates).
- Migration when the default changes: the two example bots answer `!echo`
  and `!roll` by reading messages. They move to commands, and
  `tests/bots.rs` and `docs/bots.md` change with them; one example stays on
  full reading to keep that path tested.
- This replaces the bot-chosen `prefix=` filter as the privacy control;
  `prefix=` stays as a convenience.

### Management in the desktop app

- A Bots page next to Webhooks: create with a preset (send-only, commands,
  full), pick scopes and subscriptions, show the token once, reset, revoke,
  assign roles, and see the owner, last connection and declared commands.
- A manifest file (name, scopes, subscriptions, commands) can be imported.
  The same data is the consent screen a manager confirms.
- Record an owner per bot. Decide what happens to a bot when its owner
  leaves or is banned.
- Needs a FigCraft design first.

### Voice bots

- Allow `CONNECT` and `SPEAK` for a bot when both its roles and its token
  scopes grant them. Today both are always denied, and that is a tested
  security property (`a_bot_cannot_join_voice`, `docs/security.md`), so
  this reverses a T-080 decision and updates both.
- Add a separate listen grant. Without it the server forwards no audio to
  the bot. With it, the bot subscribes to the speakers it wants, the
  default being none, and clients show a listening mark on the bot.
- A server setting forbids listening bots entirely. Proposed default: off.
- Transport is native QUIC through `ss-client-core`. Checked in the code:
  `VoiceSession` takes its audio from a device, a test tone or silence
  (`AudioSource`), and has no way to be fed frames or to hand out received
  audio. `ss-cli load` proves the wire path works without a device, but it
  does so with its own session code that writes datagrams directly. So
  speaking needs a new frame-fed source in `ss-client-core`, and listening
  needs a new per-speaker output next to the mixer. Both are new public
  API, not configuration.
- For other languages, a small pipe command that reads audio from standard
  input and speaks it lets any program that can run `ffmpeg` play audio.
- Bots count as key-holding participants in any future end-to-end
  encryption work.
- Open point: caps on listeners per channel and on channels per bot.

### Auto-moderation, built into the server

Discord moved keyword and spam filtering into the product because so many
servers installed a bot only for that. Sideband should start there. The
server sees message text before delivery (there is no end-to-end
encryption), so it can stop a message instead of deleting it afterwards,
with no bot, hook or sandbox involved.

What exists today: kick, timed ban, voice server-mute, move, deleting
others' messages, invite revocation on ban, the audit log, a look-alike
check on usernames, and fixed rate limits (five messages, then one per five
seconds per account). There are no content rules, no slow mode, no text
timeout, no member reports and no join controls.

Proposed tools:

- **Text timeout.** A moderator stops a member from posting for a set
  time, without a ban. This is the action most rules need, so it comes
  first.
- **Slow mode.** A per-channel minimum gap between a member's messages.
- **Rules.** Each rule has a trigger, an action and exemptions:
  - *Triggers:* blocked words and patterns, links (allow or deny by
    domain), invite links, mass mentions, repeated or flooding messages,
    attachment types, and "member joined less than N hours ago".
  - *Actions:* block the message and tell only the sender why, hold it for
    a moderator, time the member out, alert a moderators' channel. Every
    action writes an audit row naming the rule.
  - *Exemptions:* by role and by channel. Rules apply to bots and webhooks
    too unless exempted.
- **Member reports.** "Report message" sends the message and its context
  to a moderators' queue, with the actions one click away.
- **Join controls.** Pause all invites at once, and optionally hold new
  members for approval, for the day a link leaks.

Where this can be better than Discord's:

- **Dry run.** A new rule can run in "would have matched" mode, and be
  tested against recent history before it is switched on.
- **Explained.** The sender sees which rule stopped a message; moderators
  see every match in the audit log.
- **Portable.** Rules export and import as a file, so groups can share a
  setup.
- **Local.** No external service and no model: matching is deterministic
  and runs in the server.

Limits to state plainly: the server forwards voice without decoding it, so
there is no moderation of what is said, only of who may speak. Images are
not inspected. Patterns must be matched in linear time so a rule cannot
stall the server; the `regex` crate, already in the lockfile, guarantees
that, but whether it becomes a direct server dependency is a decision for
the task.

For custom logic beyond the built-in triggers, a later **moderator hook**
could let a bot with a special grant approve or refuse a message before
delivery, with a short deadline and "allow on timeout". It adds latency to
every message in hooked channels, so it is listed as optional and last.

### Managed bots (later, optional)

- The operator lists bot programs in the server configuration. The server
  starts each one, passes it a scoped token in the environment, restarts it
  on failure and stops it with the server.
- Operator-only: nothing is uploaded or installed from the app. The process
  has the server account's operating-system rights, so it is as trusted as
  the server binary, and the docs must say so.
- It speaks the ordinary bot API, so there is no second framework.

### Not proposed

- **In-server plugin runtime (WASM or scripting).** High dependency and
  maintenance cost, and the runtime is the small part: a versioned host
  interface, distribution and review come with it.
- **Client-side plugins.** No model in the research is both safe and
  affordable for one maintainer, and it conflicts with the locked webview.
- **Outgoing webhooks.** They need the receiver to be reachable and an SSRF
  policy. The stream covers the same use. Slack now lists its own as
  legacy.
- **Embedded web apps** (Discord Activities, Telegram Mini Apps). The
  webview has no network access by design. If this is wanted later,
  Telegram's signed launch payload is the model to study.
- **Bundled integrations.** Discord-compatible incoming webhooks already
  cover most senders.

## Proposed slices

Each is sized to be one task. The slices were filed as GitHub issues on
2026-11-29; the issue is the current text where it and this note differ.

| Slice | What | Size | Depends on | Design first |
|---|---|---|---|---|
| A, [#80](https://github.com/tommyri/sideband/issues/80) | Replay cursor on the event stream, `cursorExpired` | M, after a spike picks the mechanism | — | no |
| B, [#81](https://github.com/tommyri/sideband/issues/81) | Bot history, single-message, attachment and typing routes; rate-limit headers | M | — | no |
| C, [#86](https://github.com/tommyri/sideband/issues/86) | Event subscriptions per token (default unchanged), gating history, shown on the bot profile | M | B | profile card |
| D, [#87](https://github.com/tommyri/sideband/issues/87) | Bot management page, presets, owner, manifest import | M | C | yes |
| E, [#88](https://github.com/tommyri/sideband/issues/88) | Commands: declaration, picker, invocation, reply tokens, ephemeral replies; new-token default becomes commands plus mentions; examples migrate | L | A, C | yes |
| F, [#89](https://github.com/tommyri/sideband/issues/89) | Components: buttons, select, card, modal | L | E | yes |
| G, [#82](https://github.com/tommyri/sideband/issues/82) | Voice for bots: speak (server permission change, frame-fed source in `ss-client-core`) | M to L | — | no |
| H, [#90](https://github.com/tommyri/sideband/issues/90) | Voice for bots: listen grant, subscription, per-speaker output, indicator, server switch | L | G | indicator |
| I, [#91](https://github.com/tommyri/sideband/issues/91) | Audio pipe command and a music bot example | S | G | no |
| J | Bot developer guide, reference and examples: folded into each issue's acceptance criteria, no issue of its own | S | with each | no |
| K, [#92](https://github.com/tommyri/sideband/issues/92) | Managed bots | M | D | no |

Auto-moderation, picked up after the core app is properly tested:

| Slice | What | Size | Depends on | Design first |
|---|---|---|---|---|
| L, [#83](https://github.com/tommyri/sideband/issues/83) | Text timeout and per-channel slow mode | M | — | yes |
| M, [#93](https://github.com/tommyri/sideband/issues/93) | Rules engine: triggers, actions, exemptions, audit rows, dry run | L | L | yes |
| N, [#94](https://github.com/tommyri/sideband/issues/94) | Rules page: editor, test against history, import and export | M | M | yes |
| O, [#84](https://github.com/tommyri/sideband/issues/84) | Member reports and the moderators' queue | M | — | yes |
| P, [#85](https://github.com/tommyri/sideband/issues/85) | Join controls: pause invites, approval for new members | M | — | yes |
| Q, [#95](https://github.com/tommyri/sideband/issues/95) | Moderator hook for bots (optional) | M | A, M | no |

Suggested order:

1. **A, B and G together.** A and B fix real loss for the bots that exist.
   G starts voice early, because music is the headline bot use in a
   voice-first app and it shares no code with the others.
2. **C and D,** so reading limits are in place before bots become more
   capable, with **I** (the audio pipe and music example) once G lands.
3. **E, then F.** Both change the message schema and the chat view, so
   they run in sequence. F should land after #79 and #78 so buttons and
   cards share the emoji work.
4. **H** (listening) when the decision on it is made.
5. **L to P** after the core app's acceptance checks, in that order; L is
   useful on its own.

Every slice needs the scope cap, an audit row for management actions, and
rows in the authorization audit test, as T-080 did.

## Decisions for the maintainer

1. **What "plugins" means.** Recommended: out-of-process bots only, with
   managed bots later and auto-moderation built into the server. The
   alternatives are an in-server runtime or client plugins; both are
   argued against above. The review on 2026-11-29 accepted the proposal's
   direction and asked for server auto-moderation; in-server and client
   plugins were not asked for, so this is read as settled unless said
   otherwise.
2. **Default reading for new bots.** Recommended: commands and mentions
   only, with full reading as an explicit choice.
3. **Bots in voice.** Letting a bot join voice at all reverses a tested
   T-080 rule. Recommended: allow speaking under the scope cap; build the
   listen grant and ship it switched off. The alternatives are speak-only
   bots with no recording, or keeping bots out of voice.
4. **Rich content.** Recommended: one card type plus components. The
   alternative is components only, keeping messages plain text.
5. **Bot ownership.** Whether a bot is disabled when its owner leaves.
6. **Tracking.** Decided 2026-11-29: GitHub issues, as #78 and #79 are.
   Each issue lists its own open decisions.

## Limits of this proposal

- The research notes mark what could not be confirmed from a primary
  source, including TeamSpeak 6's plugin plans and the recording-consent
  rules of Discord.
- Sizes are estimates from reading the code, not from a spike. The replay
  mechanism is undecided, and the voice slices depend on new
  `ss-client-core` API whose shape is not designed here.
- The reply-token lifetime and the voice caps are starting values to test,
  not measured choices.
