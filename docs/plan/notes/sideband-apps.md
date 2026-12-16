# Sideband Apps · What can we do together?

16 December 2026 · Product exploration

For implementation, follow the [Sideband Apps plan](../07-sideband-apps.md)
and [Phase 6 tasks](../tasks/INDEX.md#phase-6--sideband-apps). The scenarios
below explain the direction. Exact UI states still require FigCraft review.

**Starting a shared activity should be as easy as sharing a screen.**
Someone brings a tool to a conversation. Everyone can use it immediately.
The server can keep it working after its creator goes offline. A group
that likes it can save the setup for next time.

An **app** describes what people can do. An **activity** is one running
instance with participants, state and an end. A **bot** is an optional
identity an app uses to participate independently, for example to announce
a build or play music. A four-person signup needs no fifth member.

See the [implementation review](bot-platform-architecture.md) for existing
behavior. The examples below describe proposals.

The group's [four real integrations](#four-real-integrations) give us a way
to test the idea, starting with the webhook support that ships today.

## Friday night, from the first idea to the rematch

1. **Mina is free later.** On this server she opts into “Tell me if
   someone needs a fourth for co-op before 22:00.” Her desktop can match
   this privately against activities she can already see. Nobody gets a
   list of people waiting to play. In the first version, her desktop must
   be connected to notify her.
2. **Owen starts One More in Green Room.** He chooses four people and a
   start window. Server policy lets members start this built-in activity.
   One live card in room chat shows three names and one space. Anyone who
   can see it can understand the invitation without knowing a command.
3. **Mina gets one quiet prompt.** She can reserve the place while
   finishing a message elsewhere. If two people take the last place at
   once, the server gives it to one and offers the other the waitlist.
   Joining the roster, joining voice and launching the game are three
   independent choices. Server mutes and notification preferences apply.
4. **The room is ready.** An optional game server integration reports
   whether the world is online. Owen can request a start on a server he
   is allowed to operate. While it warms up, a paired Stream Deck key
   shows progress. Mina sees the same status in chat. A late arrival
   sees the current state immediately.
5. **The host leaves.** The group can finish without Owen. An eligible
   member can take over hosting. Owen's personal devices and accounts
   leave with him. If the game integration goes offline the group can
   still organize, with the last check clearly dated.
6. **Run it back.** Save the game, capacity and preferred time as
   “Friday co-op.” Next week it starts empty. The previous players,
   availability, account links, credentials and device permissions stay
   behind. Sharing the template with another server works the same way.

The useful invention here is the private match between **what the room
needs** and **what a person is willing to do right now**. A band's missing
bass player, a second reviewer for a pull request and a spare seat in a
game can all use it. Test whether it replaces a group ping before building
a recommendation engine.

## What to borrow

| Precedent | What it does | Sideband opportunity |
|---|---|---|
| [Discord apps](https://docs.discord.com/developers/quick-start/overview-of-apps) and [commands](https://docs.discord.com/developers/interactions/application-commands) | Personal and server installs, message and member actions, embedded web activities. | Let members bring a tool for one evening with no executable install. Offer the same action in context and by keyboard. |
| [Figma widgets](https://developers.figma.com/docs/widgets/) and [Slack surfaces](https://docs.slack.dev/surfaces/) | A group manipulates one object in a file. Slack combines structured messages with private app views. | One live activity with a shared result, personal choices and a compact control while browsing. Avoid a message for every state change. |
| [Teams meeting apps](https://learn.microsoft.com/en-us/microsoftteams/platform/apps-in-teams-meetings/teams-apps-in-meetings) and [Apple SharePlay](https://developer.apple.com/videos/play/wwdc2021/10183/) | Teams models the time before, during and after a meeting. SharePlay coordinates playback without relaying the media. | Start in text, carry the activity through voice and finish in text. Where each person has the media, synchronize controls. |
| [Mumble Link](https://www.mumble.info/documentation/developer/positional-audio/link-plugin/), [OBS](https://obsproject.com/kb/remote-control-guide) and [Stream Deck](https://docs.elgato.com/streamdeck/sdk/introduction/getting-started/) | Games supply position, OBS exposes scene controls and physical keys can run configurable actions. | Let a game or device contribute a small piece of state or accept a specific local action. |
| [Home Assistant blueprints](https://www.home-assistant.io/docs/blueprint/) | People reuse an automation with their own devices and settings. | Make a community's best rituals portable. Import a setup, inspect it and bind local resources. |
| [GitHub Apps](https://docs.github.com/en/apps/using-github-apps/installing-your-own-github-app) and [permission changes](https://docs.github.com/en/apps/maintaining-github-apps/modifying-a-github-app-registration) | Owners select repositories and approve expanded access. | Scope access to a room, activity or one request. Updates asking for more go back to the person who can grant it. |
| [Slack Socket Mode](https://docs.slack.dev/apis/events-api/using-socket-mode/) and [Mattermost plugins](https://docs.mattermost.com/developers/integrate/plugins) | Slack permits outbound connections. Mattermost can launch server plugins and expose server operations over RPC. | Support a program on a home server with one outbound connection. Keep executable deployment under operator control. |

The bet is that a small self-hosted group values the combination of these
ideas. Each part has precedent. The advantage has to show up in how little
effort it takes to use them together.

## What people could build

| App | What people experience | What it actually needs |
|---|---|---|
| **One More** | A seat opens, someone who opted in fills it and the group starts. | A roster with a capacity and deadline. Server status is optional. |
| **Clip That** | During a share, a viewer marks a moment. The streamer can preview and choose to publish a clip from their own existing replay buffer. | A marker tied to the share clock and a private request. No automatic recording or upload. With no buffer it is just a timestamp. |
| **Listening Room** | Vote on the next song and catch up after joining late. People with compatible players listen locally at their own volume. | A queue, track reference, position and clock. Start with a common test track. Each provider needs separate feasibility checks. A live radio bot would use a different, send-only audio path. |
| **Tabletop Night** | Everyone sees whose turn it is. Each player sees only their own hand. The group can pause a campaign until next week. | Persistent state with different views for each player. A good test that private fields never reach another client. |
| **Fix it together** | Send a selected error from an editor into a help queue. Someone claims it. A build integration updates the result in place. | An explicit preview of the excerpt and a build reference. The integration needs neither a project directory nor channel history. |
| **Stage Manager** | The director cues the next scene. A physical key lights up for the streamer, who presses it to switch scenes. | A named cue, a private mapping to one OBS scene and a local confirmation. No server control of the desktop. |
| **Release announcer** | A verified build posts in a chosen room. Members can ask for details privately. | For a post alone, use a webhook. Add an app when the replies need live actions. Each private lookup checks the reader's access to the build. |

## Three ways to extend Sideband

**A template anyone can share.** A small, readable file configures a
built-in behavior. Start with a roster. Add a vote, timer or queue when a
second real app needs it. The desktop renders native controls, respects
display and accessibility settings, and localizes the standard actions.
Templates contain data only. They cannot fetch URLs, run code or load
remote controls. A server can limit who starts them, where and how often.

**An independent program.** A developer runs a worker in any language on
a game host, a home server or a hosted service. It connects out to Sideband.
An admin reviews the operator, destinations, data sent, actions allowed,
expiry and any ongoing cost. An installation can power many activities.
An app that only responds to an action gets the chosen inputs and a limited
way to answer it. Posting on its own, reading history and listening to
voice are distinct decisions.

**A personal tool.** A user pairs a local program with the desktop and
selects exactly what it can observe or request on that device. A physical
key can invoke the same “I'm ready” action as the desktop, using the
person's current rights. The user can map an event to a local prompt.
Keep device credentials local. No arbitrary shell commands, file paths or
network destinations supplied by a room. Pairing limits what Sideband
exposes, and users still have to trust software they install on their OS.

A group should get value from any one of these paths alone. A server can
disable third-party access and still run a game night. The first release
can ship the roster as a built-in feature. Export a format once a second
group has actually tried to adapt the setup.

### What the person granting access should understand

> Green Room wants to use World Status, operated by Owen.
> It can update the server status on this activity until 22:00.
> It receives a world identifier. It cannot read chat or see who's playing.

That is a useful contract for a status check. Powering on a machine would
require its own operator-approved action. An admin can pause an installation,
see recent actions and errors, change its owner, disconnect a worker or
remove the installation. A member can leave an activity and separately
withdraw a personal link. Revocation stops future delivery. Data already
sent to a third party may remain there. Disclose that before the first use.

## Architecture I would build

Keep coordination inside the existing Rust server and SQLite database.
Give the desktop a small set of native views. Let external developers own
their specialized logic and infrastructure.

```mermaid
flowchart LR
    Device["Personal tool"] <-->|"paired local actions"| Desktop["Sideband desktop"]
    Desktop <-->|"actions and permitted views"| Server["Sideband server"]
    Server --- DB[("SQLite")]
    Worker["External worker"] -->|"HTTPS actions"| Server
    Server -->|"events over worker-opened stream"| Worker
    Worker <-->|"its own credentials"| Game["Game server"]
```

Keep four concepts separate.

| Concept | Responsibility | Lifetime |
|---|---|---|
| App definition | Declares actions, input types, supported views and requested access. | A reviewed release. |
| Installation | Names a responsible owner, allowed destinations, grants, worker binding and limits. | Until disabled, expired or removed. Built-ins use server policy. |
| Activity | Owns room, participants, state, revision, deadline and optional result. | One session by default. Persistence must be deliberate. |
| Connection | Authenticates one worker or paired device. | Replaceable and revocable. A disconnect never transfers ownership. |

A command can finish with one reply and no activity. A webhook can post
without an app runtime. A bot identity becomes useful when a member needs
to recognize, mute or moderate an independent participant.

### One small interface, several ways to act

1. **Discover** the actions permitted here on a message, room, share or
   activity. The app declares inputs, allowed targets and result types.
   Sideband owns confirmation, accessible controls and shortcuts.
2. **Invoke** a named action with a target, typed input, request ID and a
   revision when the choice depends on an earlier view. The server derives
   the actor. Check current room rights, moderation, installation grant,
   personal consent and activity rules. Each must allow its part.
3. **Observe** the latest permitted view and subsequent changes. Chat,
   a compact control and a device key refer to the same activity ID.
   Construct the view on the server for each audience. A public card never
   carries hidden hands, private answers or credentials.

For a built-in roster, the server owns each seat. In one SQLite
transaction it checks capacity and membership, records the request result,
advances the revision and queues required notifications. A repeated request
returns the same outcome subject to current access. A stale “take a seat”
can be evaluated against current capacity. A stale “replace this roster”
needs a fresh review. Keep the card up to date without adding unread chat
messages for routine changes.

For a worker, commit a pending request and a delivery record together.
Send it after commit. Never hold a database transaction open waiting for
an app. The game server owns the true world status. Sideband stores the
last accepted report, its age and which action is pending. Recheck access
before delivery and before applying a result. Expire old requests and
ignore late replies. After a gap, send a fresh permitted snapshot. Never
reconstruct a missed command by reading the conversation.

Use bounded, resumable server-sent events and HTTPS writes for workers.
Deduplicate retries by request ID. For an external effect like starting a
paid server, use a provider-supported request ID or check the real state
after a lost response. If the outcome is uncertain, show that and require
review. Limit outstanding work, stored bytes and update rate per
installation. Keep worker execution out of the voice and video paths.

A bot that plays audio takes a visible, revocable speaking position.
Sending audio grants no incoming tracks. Leave listening, transcription
and recording for a separate design with explicit participant choices.
Merely opening a room, joining a roster or starting a tool never enters voice.

At expiry, close actions, discard temporary participant data and remove
local bindings for that activity. Keep only a deliberately shared result
under normal message retention. Clear inaccessible views when room access
changes. A deleted card must stop accepting actions.

### Can a developer invent something Sideband has never seen?

They should be able to write the rules of a card game without waiting for
a Sideband release. An external worker owns the deck, turn order and legal
moves. It publishes a public view made of standard text, lists, counters
and actions, plus separate private views for individual participants.
The server supplies activity-local player IDs. The worker gets the players
who opt in and their moves. It does not need anyone else's identity.

When Mina plays a card, the server binds the action to Mina, her view and
its revision. The worker validates the move against its current game and
returns the next views together. Sideband checks sizes, audiences and
declared actions before replacing them. An offline worker freezes play.
Keeping the game recoverable across a restart is the author's job.

Private here means the other clients never receive Mina's hand. The
operator of the game can see it. For a game with an untrusted operator,
the group should assume the dealer can cheat. Where the rules are simple
enough to ship as a built-in behavior, the group can remove that dependency.

## A third-party author’s first evening

Build a server status integration using a [Paper game event](https://docs.papermc.io/paper/dev/event-listeners/)
or a small polling program. An author should be able to run it against a
local Sideband test room without a domain, developer portal, public callback
or production token. Here is the entire exchange for one status request,
in illustrative notation.

```text
Sideband → worker   world.status_requested { request: 84, world: "friday", expires_in: 10 }
worker → Sideband   world.status_reported  { request: 84, state: "online", slots_free: 2 }
Sideband → desktop  activity.updated       { activity: 17, revision: 9, world: "online", slots_free: 2 }
desktop → key       indicator.changed      { ready: true }
```

Sideband remembers which activity requested the check. The worker cannot
choose a different destination in its response. Only the paired desktop
knows what a green key means. The game and hardware integrations can be
written by different people who have never coordinated.

Provide a small machine-readable contract, one Python example, and a test
runner with fake members, a controllable clock and recorded **synthetic**
events. Let an author inspect exactly what each party received, retry a
request, revoke access mid-flight and disconnect for a minute. Generate
more language bindings only when there is demand.

Distribute templates as inspectable files. For external apps, separate
“connect to this operator” from “run it yourself.” Allow import from a
project release. A curated directory can follow later. Show who runs the
code independently from who wrote it. Pin the reviewed definition and
show changes to data access on upgrade. A hosted operator can still
change their program independently.

## Four real integrations

The first author to design for is the friend who already built a Slack
integration with AI assistance. They know how to spot a giveaway. They
should need to learn only how to send the result to Sideband.

### Komplett giveaways · Bring an existing script

Keep the current detector. Add a separate Sideband destination so the
author can compare it with Slack before switching. If the script uses a
[plain Slack webhook](https://docs.slack.dev/messaging/sending-messages-using-incoming-webhooks/),
change the JSON field from `text` to [Sideband's `content`](../../../crates/ss-server/src/handlers/webhooks.rs).
Use a separate URL for each destination. If the detector relies on Twitch
chat, [EventSub](https://dev.twitch.tv/docs/chat/send-receive-messages/)
can deliver messages. We haven't established which signal the script uses.

Let people copy a small set of instructions for their coding assistant.
Generate it for the action they chose, using synthetic data. For example,

> Keep the giveaway detection unchanged. Add a second output. Read
> SIDEBAND_WEBHOOK_URL from the environment. POST application/json with
> {"content":"Komplett giveaway is live — https://www.twitch.tv/komplettno"}.
> Never print the URL or include it in errors. Add a dry run and a test
> using a fake endpoint. Keep delivery failures separate for each output.

Show a private test receipt and a useful fix for a malformed payload.
Keep secrets out of the copied instructions. Repeated announcements of one
giveaway should produce one timely alert. Initially let the detector
recognize repeats. A future optional event ID can handle delivery retries.
Avoid replaying expired alerts after an outage.

### Jellyfin · Configure a service without writing a program

Try the [Jellyfin Webhook plugin](https://github.com/jellyfin/jellyfin-plugin-webhook)
with [ItemAdded](https://github.com/jellyfin/jellyfin-plugin-webhook/blob/master/Jellyfin.Plugin.Webhook/Destinations/NotificationType.cs)
and a custom JSON template. Test a movie, a new series and a single
episode, including titles with quotes. Keep the first experiment to
a shared library and a channel whose audience may see those titles.
Leave viewing history and private libraries out.

The interesting case is adding an entire show. Group related events by
library, series and season over a short interval. Publish “Season 2 ·
8 episodes added” once, with an option to follow future episodes. Group
before posting to avoid the [webhook rate limit](../tasks/T-031-incoming-webhooks.md).
Basic template delivery and this stateful grouping are separate experiments.
Later, let someone turn that same post into a watch night.

### Krillion · A daily ritual

In a dedicated channel, let someone paste a result into an explicit
submission action. Preview the dive number, score and any available
emoji graph. Keep raw answers out of chat. Start with a manual score
option and check actual browser shares before specifying a parser.
[Krillion documents](https://krillion.io/privacy) optional standings and
recaps for its Discord Activity, which has separate progress from the
browser game. We haven't verified a public score interface for the site.

Use one live board per channel and dive number. A correction replaces the
member's own submission. Label scores as self-reported. Show participation
before submission and standings afterwards, with an optional recap after
the dive closes. Use the dive number across time zones. Test whether a
weekly group streak makes people come back. Let people opt out and remove
their entry. A board should work without reading unrelated messages.

### Minecraft · Control a real resource

Start with a live status card, player count and time of the last update.
If the group runs a suitable Java server, the
[management protocol introduced in Java 1.21.9](https://www.minecraft.net/en-us/article/minecraft-java-edition-1-21-9)
supports player events, saves and stops. Check edition, version and
hosting before choosing a connector. Starting a stopped process needs
an independent host or control panel integration.

Expose named actions through the same permission checks whether someone
clicks a button or types a command. Let members check status and request
a start. Restrict save and stop to designated operators. Show how many
players would be interrupted, confirm and recheck before acting. Keep
the administrative connection on the host. Never forward arbitrary console
input from chat. If the connector disconnects, show the last report as stale.

## How to decide whether this is worth building

| Order | Experiment | Evidence to continue |
|---|---|---|
| 1 | Pilot Komplett and Jellyfin in parallel using existing webhooks. | The original author can send a test without sharing a secret. A Jellyfin admin can announce a movie through configuration alone. |
| 2 | Use Krillion as the first shared activity. | A full week of dives works with corrections, late arrivals and no spoilers. The group chooses to keep playing. |
| 3 | Add a Minecraft status worker and one controlled action. | A second author connects it from a home network. An unauthorized request never reaches the host. Losing the worker leaves the last report visibly stale. |
| 4 | Try One More with and without Minecraft. | The group fills the last seat without a broad ping. A text-only friend participates. The group chooses to use it again unaided. |
| 5 | Pair a physical key or small local utility. | It can show readiness and invoke one allowed action. After unpairing it receives no more updates and can do nothing. |
| 6 | Try a help queue from the same primitives. Share the setup with another server. | The second community can adapt the behavior without a code change or receiving any names, bindings or rights. This is the point to generalize templates. |
| 7 | Test a real voice use case independently. | A group can hear, mute and stop a music source. The source receives no participant audio. |

Also test two simultaneous claims for the final seat, host departure,
reconnection after losing channel access, repeated clicks, an expired
worker response, an inaccessible room while browsing elsewhere and a
disabled installation with queued work.

The first design deliberately limits layout and executable logic. A complex
game or editor may still need its own window. Link to that tool and keep
the useful shared status in Sideband. Revisit embedded web apps when a real
integration demonstrates what people cannot accomplish with native controls.
Defer a visual automation language, hosted code execution and a marketplace
until repeated uses justify the maintenance cost.
