# Sideband Apps implementation plan

16 December 2026 · Phase 6 · [Task status and dependencies](tasks/INDEX.md#phase-6--sideband-apps)

**Start with the person who built the Komplett alert for Slack.** They should
be able to give a coding agent one link, add a Sideband destination, inspect
a private preview and deliver a test alert. A Jellyfin administrator should
be able to do the same through configuration alone.

This is the active delivery order for integrations. It replaces the rollout
in the [November proposal](notes/bot-platform-proposal.md) and the
[bot architecture review](notes/bot-platform-architecture.md). Keep the
[product exploration](notes/sideband-apps.md) for use cases and research.
The [installed call checks](06-architecture-review.md) and release gates
continue independently. All new tasks start as `todo`.

## First three assignments

| Start together | Owns | First proof |
|---|---|---|
| [T-166](tasks/T-166-app-author-guide.md) | Author guide, machine-readable contract and check for drift | A person or agent can send a synthetic event from one revision-specific link, with secrets supplied locally. Target 15 minutes. |
| [T-167](tasks/T-167-webhook-recipes.md) | Two recipes against today's webhooks | A Slack script can add a second output. A Jellyfin template can announce an addition. Neither needs access to chat. |
| [T-169](tasks/T-169-app-installations.md) | Installation records, CLI and migration | Open an existing server with no new powers or lost attribution. A manifest alone cannot authorize a worker. |

T-166 owns the entry point and contract. T-167 owns examples and raw fixtures.
Agree on a simple webhook payload and a fake destination at the start.
Use separate test files. T-169 owns storage and grants. There is no need
to wait for a real stream, library import, FigCraft review or participant
to test the first implementations locally.

## Delivery sequence

Priorities are local to Apps. Pick the highest-priority ready task in an
area. The [index](tasks/INDEX.md#phase-6--sideband-apps) gives exact
prerequisites, including implemented work awaiting hands-on checks. These
milestones describe usable outcomes. A slower integration does not block
another independent one.

| Priority | Work in order | Demonstration |
|---|---|---|
| P0 · First post | T-166 and T-167 → [T-168](tasks/T-168-app-playground.md) | Preview a sample, copy instructions for AI, repair an invalid post and deliberately send one test. |
| P0 · Access | T-169 → [T-170](tasks/T-170-app-access.md) | The same restricted credential sees only authorized data over HTTPS, SSE and QUIC. Upgrade existing installations safely. |
| P1 · Administration | [T-171](tasks/T-171-manage-apps.md) after both P0 tracks | An admin imports a manifest, reviews effective rights and revokes a worker while a member checks what it reads. |
| P1 · Announcements | [T-173](tasks/T-173-app-cards.md) → [T-174](tasks/T-174-jellyfin-feed.md) → [T-175](tasks/T-175-app-subscriptions.md) | Extend the T-168 preview to rich cards. A season import becomes one Jellyfin post. Members follow different series. |
| P1 · Actions | [T-172](tasks/T-172-app-replay.md) and [T-176](tasks/T-176-app-actions.md) → [T-177](tasks/T-177-app-replies.md) | Recover a dropped stream and answer a typed action once. A worker can reply privately without channel history. |
| P1 · Developer tools | [T-178](tasks/T-178-app-test-room.md) | An author runs a disposable room, inspects permitted events, recreates a denial and shares a scrubbed failure case. |
| P1 · Shared views | [T-179](tasks/T-179-app-controls.md) and [T-180](tasks/T-180-app-activities.md) | Exercise the same action from a command and a form. Two members see different private state on one live object. |
| P2 · Daily game | [T-181](tasks/T-181-krillion-board.md) → [T-182](tasks/T-182-krillion-season.md) | Submit a Krillion score, correct it, play across a week and receive an optional spoiler-free recap. |
| P2 · Channel panels | [T-183](tasks/T-183-channel-panels.md) → [T-184](tasks/T-184-minecraft-status.md) → [T-185](tasks/T-185-minecraft-actions.md) | Attach a Minecraft panel to a channel, see it recover after a disconnect and operate a disposable world with role checks. |
| P3 · Additional access | [T-186](tasks/T-186-bot-resource-access.md) | An explicitly approved reader can recover history and handle files while a command worker still cannot. |
| P3 · Voice | [T-187](tasks/T-187-bot-speaking.md) → [T-188](tasks/T-188-bot-audio-pipe.md) | A moderated audio source can play from Rust or a pipe while receiving no participant audio. |
| P3 · Bring a tool | [T-189](tasks/T-189-one-more.md) → [T-190](tasks/T-190-personal-tools.md) and [T-191](tasks/T-191-activity-templates.md) | Fill a roster, pair a personal control and share the setup across servers without exporting data or grants. |

Run the Krillion worker and channel panel work in parallel after the shared
controls and activity state land. The panel team can use a synthetic view
until a second real app is ready. Coordinate changes to shared protocol
definitions and the FigCraft workspace. Keep the game and media integrations
in examples so the server remains usable without them.

## The contract a developer gets

The deliverable of T-166 is a stable `docs/apps/README.md` at the matching
revision, readable as plain text through a single link or offline. The
entry point describes the shortest path for each goal. A checked contract
file (`docs/apps/contract.json`) and executable examples carry the exact
field names. An agent can write and test the first program without access
to a private server.

| Author's goal | Use | What travels |
|---|---|---|
| Announce a giveaway or library addition | Existing channel webhook | A bounded post going in and a receipt coming back. No stream, bot account or member list. |
| Respond to a command | Approved worker using HTTPS and server-sent events or native QUIC | A named request with authorized inputs, expiry and a scoped response. |
| Build a game or live control | Activity views and named actions | A public view and separate participant views. A panel points at the same object. |
| Participate in a room | Optional bot identity | Approved independent posts or, later, an explicitly allowed speaking position. |
| Act on my own device | Locally paired tool | Only the approved indicator and local action for the selected profile. |

For every new capability, update the guide, manifest fields, positive
and rejected payloads, permissions, deadlines, retry instructions and a
working test together. The desktop generates a short set of instructions
for the authorized subset with placeholder variables. It never copies a
live posting URL, token, host, member list or message history. Keep test
credentials out of the AI conversation. A person can run every step
without using an AI product.

## How the pieces fit

- **Definition and installation.** A data-only definition declares actions
  and requested access. An installation records the approving server,
  responsible manager or operator, allowed destinations, grants, revision
  and optional expiry. A worker connects out to the server. The credential
  is replaceable. An installation may use a bot account when attribution
  or a voice seat calls for one. A built-in activity needs no bot.
- **Existing accounts.** Keep the T-080 identity and token rules for stored
  accounts. A persistent token remains valid until rotation or revocation
  under T-106. A time-limited installation or request can independently
  cease to authorize it. Preserve existing powers without silently adding
  stored history, new channels or audio. Keep bot and webhook posts within
  their existing destinations. Room chat visibility never joins audio.
- **Authority.** Calculate current rights in the server using installation
  grants, roles, overrides, credential scope, actor, target and applicable
  moderation. Filter before serialization. Reading future messages,
  querying stored history, accessing media and answering a single command
  are separate rights. Revalidate before delayed delivery and at execution.
- **State.** One activity has a stable ID, revision, audience and lifetime.
  Save a request and pending delivery together in SQLite. Avoid holding a
  transaction open while another program works. Deduplicate requests and
  reject stale destructive actions. After a gap refresh permitted state.
  For uncertain external effects reconcile before retrying. A card in
  history, a panel and a personal key are views of state, never competing
  copies of the roster or server status.
- **Ownership of data.** The app owns its game logic or host state. Sideband
  owns admission, delivery and who receives each view. A worker can see
  inputs intentionally sent to it. Withdrawal stops future disclosure.
  Explain the operator's retention before sharing. Independent processes
  and local credentials remain outside the webview and the media path.

### Four decisions to verify during implementation

1. **Komplett.** Keep the existing detection logic. Verify its actual output
   and timestamp rules with the author. A repeated notification for the
   same giveaway should go quiet. Two different giveaways should survive.
2. **Jellyfin.** Validate the [plugin template](https://github.com/jellyfin/jellyfin-plugin-webhook)
   on a shared library. Start with a single item. Test private artwork and
   grouped imports before recommending a rich feed. Following a series
   does not change the channel audience.
3. **Krillion.** Verify actual browser result samples and daily reset rules.
   [The Discord Activity has separate progress](https://krillion.io/privacy).
   Start with explicit self-reporting. Keep answers out of history, and
   standings off other members' devices until eligible. Collect a week's
   evidence before expanding the game formats.
4. **Minecraft.** Confirm hosting, edition and supported actions before
   binding a connector. [Java 1.21.9 introduced server management](https://www.minecraft.net/en-us/article/minecraft-java-edition-1-21-9).
   A stopped process needs an independent host controller for startup.
   A manager adding a panel to **#minecraft** changes that channel's
   layout. A member collapsing it changes their view only. Decide exact
   placement, rights, confirmation and compact states in FigCraft.

## GitHub issue map

The [filed dependency table](notes/bot-platform-architecture.md#where-the-issues-fit)
records the earlier sequence. The local tasks below govern implementation.
A row can split an issue across several deliveries. A related moderation
issue stays on its own track. No issue edit, closure or new task number on
GitHub is implied.

| GitHub | Local owner | Change from the filed plan |
|---|---|---|
| [#80](https://github.com/tommyri/sideband/issues/80) · Event replay | [T-172](tasks/T-172-app-replay.md) | Compare both mechanisms under the new read policy. Keep request deduplication separate from cursor replay. |
| [#81](https://github.com/tommyri/sideband/issues/81) · History and files | [T-186](tasks/T-186-bot-resource-access.md) | Move reads, typing, uploads and rate headers behind policy. The four examples do not require broad reading. |
| [#82](https://github.com/tommyri/sideband/issues/82) · Speaking | [T-187](tasks/T-187-bot-speaking.md) | Require explicit new approval. Demonstrate zero received audio before enabling speaking. |
| [#83](https://github.com/tommyri/sideband/issues/83) · Text moderation | [T-165](tasks/T-165-text-moderation.md) | Implemented, installed acceptance open. Reuse enforcement on app posts. |
| [#84](https://github.com/tommyri/sideband/issues/84) · Reports | First-party moderation backlog | Reports can use T-165. Do not send reports to third parties by default. |
| [#85](https://github.com/tommyri/sideband/issues/85) · Join controls | First-party moderation backlog | Keep invitation and approval authority with the server. |
| [#86](https://github.com/tommyri/sideband/issues/86) · Subscriptions | [T-169](tasks/T-169-app-installations.md), [T-170](tasks/T-170-app-access.md), [T-171](tasks/T-171-manage-apps.md), [T-186](tasks/T-186-bot-resource-access.md) | Split policy from routes. New apps start with the minimum approved access. Separate mentions, live events, history and personal notification follows. |
| [#87](https://github.com/tommyri/sideband/issues/87) · Management | [T-169](tasks/T-169-app-installations.md), [T-171](tasks/T-171-manage-apps.md) | Broaden bot settings to installations, ownership, operator disclosure, connection health and review. Keep webhook setup lightweight in T-168. |
| [#88](https://github.com/tommyri/sideband/issues/88) · Commands | [T-176](tasks/T-176-app-actions.md), [T-177](tasks/T-177-app-replies.md), [T-179](tasks/T-179-app-controls.md) | Reuse one invocation for commands, card actions and panel controls. Directed actions do not imply access to mentions. |
| [#89](https://github.com/tommyri/sideband/issues/89) · Interactive messages | [T-173](tasks/T-173-app-cards.md), [T-179](tasks/T-179-app-controls.md), [T-180](tasks/T-180-app-activities.md), [T-183](tasks/T-183-channel-panels.md) | Ship read-only cards first. Add actions, public and private activity views, then persistent placement. |
| [#90](https://github.com/tommyri/sideband/issues/90) · Listening | Deferred after [T-187](tasks/T-187-bot-speaking.md) | Separate consent decision, operator switch, revocation and visible participant indication before any incoming media is allowed. |
| [#91](https://github.com/tommyri/sideband/issues/91) · Audio pipe | [T-188](tasks/T-188-bot-audio-pipe.md) | Use the same headless source and typed actions from the worker examples. |
| [#92](https://github.com/tommyri/sideband/issues/92) · Managed processes | Deferred after [T-171](tasks/T-171-manage-apps.md) | Start with externally operated workers. Revisit with deployment evidence, process isolation, restart budgets and redacted logs. |
| [#93](https://github.com/tommyri/sideband/issues/93) · Built-in rules | First-party moderation after T-165 | Decide exemptions, holds, dry run and audit retention in the server. |
| [#94](https://github.com/tommyri/sideband/issues/94) · Rules editor | First-party moderation after #93 | Keep rule testing and import separate from installing apps. |
| [#95](https://github.com/tommyri/sideband/issues/95) · External verdicts | Deferred after #93, [T-170](tasks/T-170-app-access.md) and [T-172](tasks/T-172-app-replay.md) | Require evidence of unmet needs, separate message access, a measured deadline and explicit outage behavior. Keep it out of normal delivery. |

The [backlog](tasks/BACKLOG.md#sideband-apps) holds optional work. Revisit
it with examples that exceed the public contract, including evidence of
what a native card, activity or external worker cannot do.

## Delivery checks

- **Every task.** Record implementation notes and exact checks in its task
  file. Follow [engineering conventions](04-conventions.md). Regenerate
  the task graph when dependencies change. Use `just plan-check` for
  planning work and `just check` for implementations. Record remaining
  hands-on work in the [acceptance matrix](tasks/ACCEPTANCE.md) when
  moving to `awaiting-acceptance`. Mock runs do not count as live trials.
- **Interfaces.** Change clients, server, examples and author material
  together at one revision. Preserve persisted data through append-only
  migrations. Update protocol, data and security references with the
  code. Avoid mixed-version paths. Add integration tests against a
  temporary server and negative checks for each grant on every applicable
  transport. Test that invalid data stays out of events and diagnostics.
- **Desktop.** These are product requirements. Confirm design decisions,
  draft and review the relevant frames and interaction plans under the
  [FigCraft workflow](../design/README.md#implementing-a-design). Approval
  is still required before UI implementation. Compare the running app
  at 760 × 600 and 1440 × 900, light and dark, keyboard-only and enlarged
  display. Verify the approved states, clean up the flows and run
  `just check-desktop`.
- **Operations.** Keep work bounded by installation, destination and
  request. Exercise fresh install, upgrade, lost access, revoked token,
  worker outage, restart, duplicate action and invalid input as applicable.
  Use synthetic data, disposable worlds and test channels. Keep real
  credentials out of shared examples, fixtures, prompts and reports.
