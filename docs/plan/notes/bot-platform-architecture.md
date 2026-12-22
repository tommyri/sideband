# Sideband bots · Architecture review

16 December 2026 · Baseline `bd78460` · Proposal for discussion

**Planning update.** Follow the [Sideband Apps plan](../07-sideband-apps.md)
and its [issue map](../07-sideband-apps.md#github-issue-map) for delivery.
This review preserves the implementation findings and earlier recommendations.
It covers bots that run as separate programs. Most apps no longer need one.

The [November proposal](bot-platform-proposal.md) established the direction.
Bots run as separate programs. The server owns permissions, delivery and
moderation. The desktop renders the interactions the server allows. The
[bot guide](../../bots.md) describes what works now. The GitHub issues
linked below record the original requests and dependencies.

For a different starting point, [Sideband Apps](sideband-apps.md) explores
shared activities, personal tools and optional bot identities from scratch.

**Recommendation.** Keep the shared server handlers and both transports.
Define which data a bot may receive before adding history. Prototype
reconnect in parallel. Prove both with a restricted command bot that a
manager can configure from the desktop. Develop speak-only audio
independently once the server can enforce the receive restriction.

Jump to [today's experience](#what-exists-at-this-revision),
[the filed issues](#where-the-issues-fit), [the architecture](#recommended-architecture),
[delivery order](#recommended-delivery-order) or [open decisions](#decisions-before-implementation).

## The experience to design for

Use a dice bot as the smallest complete example. An admin reviews what the
bot wants and enables it in a game room. A member types `/roll 2d6` and
gets one result. The bot sees the command, its arguments and who invoked
it. It has no reason to receive the previous hundred messages, anyone's
DMs or a list of everyone online. Disconnect the bot halfway through.
The result should still appear once, or the member should learn that the
request expired. An admin can see what went wrong and turn the bot off.

Then try the same design with a release announcer that only posts, an
archive integration that needs explicit history access and a music bot
that can play audio without hearing anyone. These expose different needs
that a single “give this bot access to the room” switch would obscure.

## What exists at this revision

| Person | Working path | Missing step |
|---|---|---|
| Operator | Create, list, reset or revoke with [ss-server bot](../../../crates/ss-server/src/main.rs). Run the program separately. | No common health view. An operator change reaches open sessions on their periodic check. |
| Server manager | The native protocol and client core support bot management. The desktop Roles page assigns roles. | No desktop bot creation, consent, token lifecycle, ownership or status page. |
| Member | The [member row](../../../apps/desktop/src/features/channels/MemberRow.tsx) marks bots. A member can type a prefix the bot recognizes. | The member needs to know the syntax and cannot see what the bot reads or whether it is ready to respond. |
| Author | [Python](../../../examples/bot-python/bot.py) demonstrates HTTPS and server-sent events (SSE). [Rust](../../../examples/bot-rust/src/lib.rs) uses native QUIC. Both answer `!echo` and `!roll`. | Each author handles gaps, retries, idempotency and discovery. Neither example provides a complete recovery strategy. |

### Request and delivery paths

- **Identity.** [T-080](../tasks/T-080-bot-api.md) created a bot user with
  roles and a [single live credential](../../../crates/ss-server/migrations/0008_bot_tokens.sql).
  The token is long-lived. Only its hash is stored. The issuer is recorded on
  each token. [Bot.active](../../../crates/ss-proto/proto/socialspeak/v1/bots.proto)
  means a live token exists. It says nothing about a running program.
  [Management](../../../crates/ss-server/src/handlers/bots.rs) checks Manage
  server, the issuer's grants and hierarchy, audits changes and excludes bot
  callers. A member-issued revoke signals live connections. Out-of-process
  operator changes are rechecked within the nominal 30-second interval.
- **Actions.** [HTTPS writes](../../../crates/ss-server/src/http/bots.rs)
  construct protobuf commands. [The adapter](../../../crates/ss-server/src/connection/bots.rs)
  runs the [same dispatch and publication path as QUIC](../../../crates/ss-server/src/connection.rs).
  Preserve this. The HTTP route set is narrower than native commands. Bots
  can post, edit, delete, open DMs, list channels and members, use reactions
  and work with custom emoji. Timeouts and slow mode now apply across both
  transports. [Limits](../../../crates/ss-server/src/limits.rs) include a
  shared per-bot burst of 50 requests, refilling at five per second, plus
  operation limits. HTTP refusals can include `Retry-After`.
- **Visibility.** [Permission resolution](../../../crates/ss-server/src/perms.rs)
  caps resolved roles and channel overrides by live token scopes, including
  the administrator rule. Bot voice permissions are always removed.
  [Snapshot and delivery checks](../../../crates/ss-server/src/snapshot.rs)
  control which channels are visible. Today the caller's optional SSE
  `prefix` only filters `MessageCreated`. It does not constrain the initial
  roster, edits or other events. A bot that reads only commands in its own
  code can still be sent ordinary conversation data.
- **Recovery.** [SSE](../../../crates/ss-server/src/connection/bots.rs)
  starts with a fresh Welcome. Each token has two stream slots. The stream
  has a 32-frame outbound queue and ends after nine minutes, on lag or on
  revocation. The [event bus](../../../crates/ss-server/src/events.rs)
  tolerates 1,024 events of lag. Neither queue provides replay. The Python
  example reconnects after a clean end, does synchronous sends in the read
  loop and lacks recovery for transport exceptions. The Rust example skips
  lagged events. [Native reconnect](../../../crates/ss-client-core/src/connection.rs)
  skips the member history fetch for bot credentials.
- **Scale.** [Paged sign-in](../tasks/T-141-paged-welcome-client.md#verification)
  is for members. Native bots still use a single Welcome and SSE requests
  an unpaged snapshot. The HTTP member list loads all users and grants
  before slicing each page. The channels route exposes the first DM page.
  Measure bot sign-in independently before adding command lists or grant
  details to snapshots.
- **Voice.** [Join](../../../crates/ss-server/src/voice/session.rs) explicitly
  refuses bot users. Voice-room chat posting is separately restricted.
  The [audio source](../../../crates/ss-client-core/src/voice/mod.rs) supports
  device, test tone and silence. Synthetic load senders do not establish
  that real bot credentials can join. The [media forwarder](../../../crates/ss-server/src/media/permitted.rs)
  selects room recipients and skips deaf seats. Speaking bots need a
  server-enforced receive policy before the join restriction changes.

### Evidence

On 16 December the [18 server bot tests](../../../crates/ss-server/tests/bots.rs)
passed against temporary local servers, including the running Python and Rust
examples, scoped actions, visibility loss, revocation, stream caps, voice
denial and cross-transport moderation. The Rust example's unit test also
passed. Reproduce with `cargo test --locked -p ss-server --test bots` and
`cargo test --locked -p sideband-bot-example`. These checks cover the
shipped behavior. The guarantees proposed below need new tests.

## Where the issues fit

The [task index](../tasks/INDEX.md#phase-6--sideband-apps) tracks the shipped base as
T-080. GitHub **#80** is a separate issue about delivery. The [existing
sequence](bot-platform-proposal.md#proposed-slices) starts replay, history
and speaking in parallel. The table preserves the filed dependencies.

| Work | Filed dependency | What still needs design |
|---|---|---|
| [#80 Replay](https://github.com/tommyri/sideband/issues/80) | None | Cursor lifetime, memory, access changes and the native reconnect contract |
| [#81 History, files, typing and rate headers](https://github.com/tommyri/sideband/issues/81) | None | Distinguish reading stored data from receiving future events |
| [#86 Reading subscriptions](https://github.com/tommyri/sideband/issues/86) | #81 | Enforce the same choices on snapshots, events, replay and individual reads |
| [#87 Desktop management](https://github.com/tommyri/sideband/issues/87) | #86 | Presets, manifest consent, ownership, connection status and credential lifecycle |
| [#88 Commands](https://github.com/tommyri/sideband/issues/88) | #80, #86 | Discovery, typed input, invocation ownership, deferral, private replies and deadlines |
| [#89 Interactive messages](https://github.com/tommyri/sideband/issues/89) | #88 | Buttons, selects, forms and one bounded card format |
| [#82 Speaking](https://github.com/tommyri/sideband/issues/82) | None | Grant migration, headless input, pacing, mute and enforced absence of received audio |
| [#91 Audio pipe](https://github.com/tommyri/sideband/issues/91) and [#90 Listening](https://github.com/tommyri/sideband/issues/90) | Each needs #82 | Non-Rust music example. Listening is a separate product and privacy decision |
| [#92 Supervision](https://github.com/tommyri/sideband/issues/92) | #87, optional | Operator-managed processes, restart limits, status and log redaction |
| [#93 Built-in rules](https://github.com/tommyri/sideband/issues/93) → [#94 Editor](https://github.com/tommyri/sideband/issues/94) | #93 needs [#83](../tasks/T-165-text-moderation.md), now implemented and awaiting acceptance | Decisions on holds, exemptions, dry runs and audit retention |
| [#84 Reports](https://github.com/tommyri/sideband/issues/84) and [#85 Join controls](https://github.com/tommyri/sideband/issues/85) | Independent of the bot platform | First-party moderation. Reports can reuse #83 for timeouts |
| [#95 External verdicts](https://github.com/tommyri/sideband/issues/95) | #80, #93, optional | Explicit content grant, outage policy and maximum posting delay |

## Recommended architecture

Keep the two existing transports and one server. Place new behavior where
the current implementations already meet. A separate broker, plugin
runtime or SDK framework would add operational work before we have a use
case that needs one.

```mermaid
flowchart TD
    Admin["Desktop or operator CLI"] --> Install["Bot account, owner, approved grants and credential"]
    HTTPS["External bot via HTTPS and SSE"] --> Actor["Authenticated bot and live credential ID"]
    QUIC["Native bot via QUIC"] --> Actor
    Install --> Access["Effective permissions and data access"]
    Actor --> Access
    Access --> Write["Existing command handlers"]
    Access --> Read["History, files, roster and initial state"]
    Write --> Events["Committed events"]
    Events --> View["Allowed events and fields for this bot"]
    Access --> View
    View --> Live["Live delivery and bounded replay"]
    Member["Member invokes a command"] --> Actions["Invocation, reply and deadline"]
    Access --> Actions
    Actions --> Live
    Actions --> Write
    Actions --> Private["Invoker-only result"]
```

### 1. Separate the account, approved access, credential and connection

| Record | Lifetime and responsibilities |
|---|---|
| Bot account | Server-local user ID, name, roles and authorship. Retain the identity when a credential is rotated or revoked. |
| Installation | One per server-local bot. Store responsible manager or operator, enabled state and revision. Reference its approved grants through the credential. A manifest is a request that a manager reviews. |
| Credential | Keep one live token and its existing hash and issuer audit trail. Preserve a hard ceiling on its authority. A routine rotation keeps the approved settings and changes the credential ID. |
| Live connection | Track transport, last contact and which connection can receive commands. Heartbeats and stream slots belong in memory. Persist last-seen coarsely if needed. |

A token issuer can change on rotation. That is why `token_created_by` is a
poor owner field. During migration, preserve each bot's actual grants and
mark ambiguous ownership for review. Avoid inferring the original owner
from the last reset. A suggested default is server ownership with a named
maintainer. If that maintainer is banned or leaves, suspend their externally
held credential pending reassignment and rotation. Operator-managed bots
have a separate operator owner.

For the first version, keep action scopes on the token as today and store
subscriptions alongside them as #86 proposes. Treat approved access as a
single logical policy. Avoid copying the same editable scope mask into
two tables. Use the last revoked row for a read-only record of prior
settings. The live credential ID remains mandatory for every operation.
Reductions apply immediately. Increases require a manager's explicit
review and a replacement credential.
Carry a revision on saves so concurrent admins cannot silently overwrite
a reduction. Never sync bot secrets through a personal profile.

### 2. Make reading an explicit decision

Keep the existing role, override, DM membership and token checks. Build on
them with one small policy module that answers three questions for an
authenticated actor and resource.

1. **May it act?** Check current role and channel permissions, the token
   ceiling, bot-specific restrictions and the existing domain rules.
2. **What may it receive?** Apply the approved subscription to the event
   and select the allowed fields. Then apply optional delivery filters
   such as `prefix`. Include the initial snapshot and later refreshes.
3. **What may it fetch?** Check the requested object against the same
   policy. A known message ID, file ID or an earlier event is insufficient
   proof of current access.

The role and token scope are upper limits. The policy can narrow them.
The desktop should display effective access in a selected channel, including
why a role, override or subscription prevents a requested operation. For a
manager approving an installation, keep channel choices within the set they
can authorize. Document the effect of future channels and role changes.

| Proposed preset | Receives | Can fetch | Can do |
|---|---|---|---|
| Announcer | Own identity, permitted destinations and action receipts | No conversations or files | Post in approved channels. Prefer the existing incoming webhook for a simple feed to one channel |
| Command bot | Invocations and interactions directed to it | No general history or files | Reply to authorized invocations. Mentions and unsolicited posting are separate choices |
| Conversation bot | Explicitly selected message events, or just direct mentions and replies | Only allowed individual messages for the limited mode. Full history needs separate approval | Post and react where scoped |
| Music bot | Commands and its necessary room state | No chat history or speaker audio by default | Join and speak with explicit grants |

This tightens the November proposal in two places. It separates reading
history from receiving new messages, and makes mentions optional on a
new command bot. A history read reaches content older than installation.
Existing tokens never had that route. Preserve their existing live event
access on migration and require an explicit decision before expanding it.
Keep prefix examples on full live access until command invocation ships.
Change the desktop, protocol and server together under the repository's
same-revision policy. Test upgrading a database with live and revoked bots,
including the case where an old scope includes a previously denied action.
This protects persisted permissions without adding mixed-version protocol
paths.

Define a table-driven test for each preset across REST, QUIC, SSE and
replay. Cover bootstrap, channel metadata, the member directory and role
grants, DMs, presence, voice state, typing, edits, quoted text, previews,
reactions and attachment references. A mention-only bot must never learn
the unrelated parent of a reply through an embedded preview. Test both
adding and removing a mention in an edit. A limited bot should receive a
removal for a message it previously saw if access ends. Check the actual
serialized output including IDs and counts. Classify new event variants
explicitly before allowing delivery.

### 3. Separate reconnect, history and invocation recovery

| Problem | Contract |
|---|---|
| Briefly disconnected event reader | Resume the same logical stream with an opaque cursor. Deliver eligible events in order or explicitly signal expiry. |
| Restart or gap outside the replay window | Rebuild current state. A bot approved for history can page forward per visible conversation and reconcile by message ID and revision. |
| Command received but the reply was lost | Use the invocation ID and the server's stored result to recognize retries. History cannot reconstruct a private command. |
| Original post accepted but its acknowledgment was lost | Reuse one stable nonce per logical send within the existing [message handler's retry window](../../../crates/ss-server/src/handlers/messages.rs). |

For [#80](https://github.com/tommyri/sideband/issues/80), first measure
**keeping a filtered stream alive briefly** against a shared recent-event
log. The existing stream already tracks visible channels, voice seats and
the chosen filter. Reusing that state is the simpler starting point. A
shared log saves duplicate storage at scale, but applying only today's
permissions would expose earlier events from newly visible rooms.

- Bind the cursor to bot, live credential ID, stream, filter and server
  lifetime. Give each stream its own sequence. Reattaching takes over the
  old slot atomically. A dead reader cannot hold both slots indefinitely.
- Bound detached lifetime, event count **and bytes** per stream and across
  the server. Test the issue's 1,024-event starting point under real payload
  sizes. Record retained bytes, reconnect time and CPU with idle and busy
  bots. Never stall live publication for a slow bot.
- Deliver only data allowed when queued and still allowed when sent. On
  visibility or policy changes, discard ineligible records. If continuity
  is uncertain, invalidate the cursor and rebuild. A revoked token ends the
  stream and cannot receive a new snapshot. A valid but expired cursor gets
  `cursorExpired` followed by one fresh Welcome.
- Keep the existing snapshot read point aligned with event subscription.
  Never send a new snapshot followed by stale changes from before it.
  Verify both directions of a permission change while detached, deletion,
  reset, expiry, overlap and reconnect at the nine-minute cutoff.
- Require an observable gap on native reconnect and local subscriber lag.
  Specify which native events are recoverable. A successful reconnect
  alone cannot certify that callbacks ran. Commit a consumer cursor after
  processing. Retries can repeat the last effect if the process crashes
  between acting and saving its cursor.

For [#81](https://github.com/tommyri/sideband/issues/81), reuse the member
[history](../../../crates/ss-server/src/http/messages.rs) and
[file](../../../crates/ss-server/src/http/attachments.rs) operations with
a typed caller. Authenticate the credential kind explicitly per route.
Keep the existing page budget, upload limits, transfer caps, retention
and cleanup behavior. Resolve file ownership through a permitted message.
For restricted access, avoid emitting reusable signed links that outlive
the grant. Document what recovery cannot reconstruct, including missed
deletions and transient events. Return actual rate-limit state from the
limiter that spent the budget. Explain which bucket constrained a request.

### 4. Make a command a request with an outcome

For #88, start with one command and one typed argument. Store a bounded,
revisioned declaration per bot. Send a compact discovery summary scoped
to the member and channel, and fetch details on demand. Test the largest
supported roster and command set before choosing inline summaries or
paging. Keep `/roll` for a unique name and `/dice:roll` for collisions.

1. The client shows the choices the member may invoke. The server
   revalidates membership, role, channel, bot grants, declaration revision,
   arguments, rate limits and any posting restriction. A public reply
   cannot become a way around a text timeout or slow mode.
2. Assign an invocation ID and route the request to one ready connection.
   A bot can have two SSE streams and native connections. Broadcasting a
   reply token to every connection would invite duplicate work. For the
   first version, designate one command receiver per bot across transports.
   Other connections can still observe their permitted data.
3. Bind the reply token to that invocation, bot, credential revision,
   invoker, destination, permitted audience and deadline. Keep it out of
   general fan-out, ordinary message history, diagnostics and logs.
4. Accept the first response or deferral atomically. Deduplicate retries
   by invocation and operation ID. A retry of a successful dice roll gets
   the same recorded result. Return a conflict for a different result
   under the same operation ID. Recheck authority for edits and follow-ups.
5. Route public replies through message handling. Deliver a private result
   only to the invoker, excluding history, search, unread counters, general
   events, previews and other bots. A private reply cannot silently change
   audience on a retry.
6. On disconnect, resume pending work only while its deadline and grants
   remain valid. Show an unavailable or expired result on failure. Start
   with bounded in-memory pending requests and explicit interruption on
   restart. Persistent public effects need durable deduplication. A bot
   doing external work must also use the invocation ID at that destination.

Reuse this lifecycle for #89. Tie each button or form to the originating
bot, message ID and revision. Reopening a stale menu or clicking after
deletion, suspension or permission loss must be harmless. Keep rendering
declarative. The existing emoji and file paths remain responsible for media.

### 5. Design the whole installation loop

**Where the bot runs matters.** A manifest describes its requested access.
It cannot prove who operates the program or install a running process.
For a self-hosted bot, an operator starts the program and supplies a token
directly to it. A third party running the program can retain whatever data
it receives. Name that operator before approving external access. If the
same program serves several communities, give each server its own grant,
credential, cursor and revocation lifecycle. Start with a file that can be
reviewed locally. A public directory, verified publishers and automatic
enrollment are separate projects.

| Step | Proposed experience | Proof |
|---|---|---|
| Review | Import a small manifest or pick a preset. Label operator and hosting details as declared by the author. Show allowed channels, readable content and actions in ordinary language. | Cancelling creates no account, role, token or process. An import cannot run code. |
| Enable | Choose destinations, review effective access and issue a token once. Show separate HTTPS and QUIC connection instructions with host, port and trust details. | A manager can complete the setup without shell access to the Sideband server. The author still needs a place to run the bot. |
| Verify | Distinguish **credential issued**, **connected** and **ready for commands**. For a post-only integration show last successful request instead of an offline warning. | A test command round-trips. Failures explain missing role, scope, wrong destination, unavailable handler or rate limit. |
| Use | Show the BOT marker, what the bot can read here, its available actions and who maintains it. | A member can discover a command and understand its audience before invoking it. |
| Change | Present a manifest update as a diff. Highlight newly requested data, channels and actions. Restrict immediately, review increases. | A second admin sees changes. A stale save cannot resurrect a revoked grant. |
| Remove | Distinguish disconnect, suspend, rotate, revoke and retire. Retiring removes discovery and disables live controls while preserving message attribution. | Open streams stop, pending replies expire, replay is invalidated and old controls cannot act. |

The desktop designs for #86–#89 and voice indicators still need FigCraft
review. This is a description of behavior for discussion.

For authors, keep the no-dependency Python starter and the native Rust
example. Provide a short “first successful command” guide, then separate
recipes for a post-only integration, an opt-in history reader and music.
Use the same example names and test fixtures across languages. Teach
backoff with jitter, handling rate limits, separating reading from slow
work, ignoring self-generated events and saving progress. Publish a
machine-readable command schema from the existing protocol where possible.
Add SDK conveniences only once the examples show repeated work.

For operators, expose aggregate active connections, expired cursors, replay
bytes, command completion time and refusal counts. Never include message
bodies, tokens, command arguments or unrestricted process output. Keep
hosting optional. An existing service manager or container can run the same
program today. If #92 is needed, reserve executable configuration for the
operator. A desktop manager must never turn a manifest into a host command.

### 6. Protect voice and moderation as separate decisions

**Voice.** Prototype a bounded PCM input in client core. Let the session
clock and encode frames, report backpressure, produce silence on underrun
and leave cleanly on end of input. Measure latency and CPU before adding
an encoded input interface. Require explicit new approval to activate
voice even for an old token whose previously ineffective bits included
Connect, Speak or Administrator. Keep screen sharing denied.

Resolve receive rights at the server when a seat is created or changed.
A speak-only bot receives zero member audio, including after a move,
reconnection or a request to undeafen. Verify this with real datagrams in
a two-speaker room. Check ordinary mute, kick, channel capacity and rate
limits. Build the #91 pipe using this same session. Defer #90 until a
separate review addresses permission, member visibility, consent and
revocation. If enabled later, require an operator switch, explicit grant,
empty initial speaker selection and server-driven indication.

**Moderation.** Keep #93 and #94 usable with all bots disconnected. Build
on the [timeout and slow-mode work](../tasks/T-165-text-moderation.md).
Treat #95 as a separate, optional pre-delivery decision. It grants access
to unpublished content and adds latency to every affected message. Apply
local checks first. Never await a remote verdict while holding a database
writer or a publication lock. Revalidate permissions and message revision
before committing. If adopted, specify a measured deadline, the proposed
allow-on-timeout policy, telemetry and behavior on edits. An expired
verdict must never replay as a live request.

## Recommended delivery order

The first milestone should prove **an admin can enable a bot, a member
can use it, and the admin can stop it**. Build the shared pieces with
that example. Do not make every file route or voice feature a prerequisite.

| Priority | Deliverable and dependencies | Acceptance test |
|---|---|---|
| P0 · Access | Agree on the policy table for #86 and #81. Implement the common policy against existing outputs first. | A bot with only command access can identify itself and its permitted destinations. No unrelated message content, full roster or voice state arrives on either transport. Existing installations gain no new privileges. |
| P0 · Recovery | In parallel, compare both #80 designs using the same policy fixtures. Integrate once access rules are in place. | Disconnect at the forced cutoff, drop permissions while offline and race replay with a live send. Observe ordered permitted results or explicit expiry. Verify bounded memory and two slots. |
| P1 · First working bot | Thin slices of #87 and #88 after both P0 tracks. Create a restricted bot, connect it, discover and run `/roll`, rotate and revoke. | A second member gets a single public or private result. Disconnect after accepting the result but before acknowledging it. A retry produces no second post. An offline bot yields a clear outcome. |
| P1 · Developer tools | Complete #81 and #86 after the policy is in place. Complete #87 and #88 with approved presets, manifest review, command options and examples. | A full reader catches up after restart. A restricted bot cannot use that route. Expired uploads, changed membership and spent budgets behave consistently. Python and Rust examples run in CI. |
| P1 · Voice | #82 can proceed independently once the grant migration and receive policy are agreed. #91 uses its frame source. | A headless bot plays audio without receiving speech. A non-Rust example can start, pause and stop it. |
| P2 · Interactions | #89 after the command lifecycle works. Integrate one real use case such as a poll. | A stale button, duplicate click or deleted message cannot produce an unintended action. |
| Separate decisions | #90, #92 and #95 need explicit product decisions. Keep #84, #85, #93 and #94 on the moderation track. | Each optional capability can remain disabled without affecting the other bot workflows. |

This would split the #86 policy work out of its current dependency on the
whole of #81. The final route checks still depend on those routes. The
change is proposed here only. No GitHub issue has been reordered.

## Decisions before implementation

1. **First use case.** Start with an externally run command bot. If the
   priority is music, pull the #82 receive-policy test and frame-source
   prototype alongside P0. If it is integrations, put the #81 history
   reader ahead of desktop command discovery.
2. **Reading defaults.** Choose whether mentions come with commands and
   whether history requires a separate grant. I recommend explicit opt-in
   for both. Real-time access and retrospective access have different effects.
3. **Ownership.** Agree on the responsible person, reassignment and what
   happens if they leave. Keep account identity independent of whoever last
   rotated the token.
4. **Trust and hosting.** Decide whether the first installation experience
   assumes an already running external program or must include operator
   deployment. Start with external programs. Keep general executable
   installation out of the desktop.
