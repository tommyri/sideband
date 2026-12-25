# Apps anyone can build · Research and direction

22 December 2026 · Adopted in [the Apps plan](../07-sideband-apps.md).

**The goal.** Anyone can build an app for their Sideband server or their own
client, and enjoy doing it. Krillion is the public example. It uses the same
SDK as everyone else, with no Krillion code in Sideband.

**Decided.** No embedded web pages, because quality would vary. Developers
program interfaces from elements that Sideband draws.

**Update, 23 December.** Web pages may come later, as one more way to draw a room. See
[the plan](../07-sideband-apps.md#web-pages-later) and [what we tested](app-platform-tests.md).

The sources, measurements and unverified points behind this note are in
[the evidence file](app-platform-evidence.md). "Judgement" marks our own
reasoning. [Twelve small apps](app-platform-sketches.md) and
[sixty ideas from elsewhere](app-platform-ideas.md) test it.

**The kit is a general toolkit.** Krillion, Jellyfin and a card table are tests of
it, never its limits. People should be able to build things we haven't thought of.

## The short answer

The decision holds, on one condition: **the elements must include a drawing
surface from the first version.** Reddit tried a model like this with nine
elements and no drawing surface, then replaced it with web apps.

Every part we need has been proven somewhere. We found nobody who combines
them for a group of friends. That gives Sideband five things to be known for:

1. **Friends are building blocks.** Apps place people, and Sideband draws them.
2. **Secrets are built in.** An app can seal data until a condition is met.
3. **Friends in a box.** One person can test an app as the whole group.
4. **Describe it once.** The same app appears in the channel list, in chat and
   as a full room, and can be read aloud.
5. **Every app can be opened and remixed.**

## The warning from Reddit

Reddit's Blocks had our aim: let anyone build simple community apps with a
native look. Web views arrived in
[November 2024](https://github.com/reddit/devvit-docs/blob/main/versioned_docs/version-0.11/changelog.md)
and became the preferred way in
[August 2025](https://github.com/reddit/devvit-docs/blob/main/versioned_docs/version-0.12/changelog.md).
In May 2026 Reddit
[removed Blocks UI from its SDK](https://github.com/reddit/devvit-docs/blob/main/versioned_docs/version-0.13/changelog.md)
and announced its removal from every Reddit client on 30 June.

Its release notes point to specific gaps. Each needs an answer from us.

| What was missing or awkward | Our answer |
|---|---|
| Animation and gestures | A Scene with named kinds of movement and clickable items |
| Any way to draw | A Scene, from the first version |
| Familiar tools | TypeScript and TSX, with ordinary components |
| Good results from AI tools | Typed elements, a `check` command, screenshots and short docs inside every new project |
| App code was visible to players | Source is meant to be read. Secrets stay on the server |

What we still give up: video players, live maps, 3D and large games made
elsewhere. Shopify, Atlassian and Figma all keep a web option
for such cases.

**When to reconsider.** Judgement: if authors start faking fonts, movement or
layout with images, the elements are too thin. One Reddit developer
[built a text-to-pixel converter](https://github.com/reddit/devvit-docs/blob/main/blog/2025-07-15-pixelary/index.md)
to get a custom typeface. That is the sign to look for.

There is good news too. Raycast's extensions describe elements rather than
pages. When Raycast
[rebuilt its app and moved to Windows](https://www.raycast.com/blog/a-technical-deep-dive-into-the-new-raycast),
much of its catalogue came along.

## The five ideas

### 1. Friends are building blocks

Apps say *where people go*. Sideband supplies the avatar, name, speaking glow
and whether they're here.

- `Person` places a member at a value, such as 1,750 m deep.
- A seat is a place someone can take, later with a role such as dealer or red team. Apple's SharePlay
  works this way: the app
  [declares seats and roles, and the system places people](https://developer.apple.com/documentation/groupactivities/spatialtemplate).

An app never needs anyone's picture or profile to show them. In a voice room,
a card table can light up whoever is talking without the author writing any
code for it.

### 2. Secrets are built in

An author declares when data opens. The server enforces it, so a mistake in
the app can't reveal it early.

```ts
dives: list(dive, {
  add: 'anyone', perMember: 1, shows: 'count',
  see: { owner: true, everyone: any(submitted('dives'), roundEnds()) },
})
```

The rule itself isn't new. Discourse polls can
[show results on vote or at close](https://github.com/discourse/discourse/blob/main/plugins/poll/app/models/poll.rb).
We found no general app platform that offers it as a building block. Guessing
games, secret Santa, blind reviews, predictions and quiz nights all need it.

Keep it small. Data can open when you submit, when everyone has, at a set time or
when the round ends. Or it can be only for chosen people. Reveals never reverse,
and there is no bypass for administrators.

Three limits to be honest about:

- Someone can submit nonsense to peek.
- Counts and timing are information. "3 of 5 dived" is a deliberate choice for
  Krillion, so an app must ask for it openly.
- Whoever runs the server can read its database.

### 3. Friends in a box

`sideband dev` opens a pretend server with pretend friends:

- Mina, Owen and Noah side by side, each with their own view
- A clock you can move to closing time or tomorrow
- Exactly what each person received, to prove that nothing leaked
- Someone going offline, joining late or pressing a button twice
- A replay of the session after every change to the code

Games are ahead of chat here.
[Rune](https://developers.rune.ai/docs/playtesting/simulating-multiplayer)
shows all players side by side.
[Board Game Arena](https://en.doc.boardgamearena.com/Tools_and_tips_of_BGA_Studio)
lists what each player's screen received and can send it again.
[Stripe](https://docs.stripe.com/billing/testing.md) has a movable clock.
Reddit tells authors to
[test with several accounts](https://developers.reddit.com/docs/guides/launch/launch-guide).

We found no official tool with all of this together. Claim the combination,
not the parts. It is affordable only if apps are built for it from the start:
the same data, clock and viewer must always give the same picture.

### 4. Describe it once

An app has up to three forms. Only the smallest is required.

| Form | Where it appears | Krillion |
|---|---|---|
| **Line** | Channel list, later a notification or the menu bar | "3 of 5 dived" |
| **Card** | A message in chat | The evening recap |
| **Room** | The middle of a channel | The ocean and the Catch |

Apple does this with Live Activities, whose small forms
[also appear in a paired Mac's menu bar](https://developer.apple.com/design/human-interface-guidelines/live-activities).

Scenes add something extra. An author names what can be pressed and sums the
scene up in a sentence. Sideband can then read it aloud: "Jules, 4,450 metres."

### 5. Every app can be opened and remixed

Source travels with the app. **Remix** makes your own copy and opens it beside
your friends in a box. A friend changes the ocean to a mountain and has a
climbing game.

## How apps and bots spread

**The chat is the app store.** Your friends are already there. Someone posts an app,
others try it with pretend friends, and one press installs it. The
[plan](../07-sideband-apps.md#sharing-and-installing-apps) has the steps.

There is no store to run. Obsidian's hand review
[fell behind as coding agents sped up submissions](https://obsidian.md/blog/future-of-plugins/),
and it moved to automated checks. Raycast's staff and community
[review every update](https://developers.raycast.com/basics/review-pullrequest.md).
Neither fits a small project.

| We copy | From |
|---|---|
| An app's identity is its author's key, so only they can update it | [Sandstorm](https://docs.sandstorm.io/en/latest/developing/raw-packaging-guide/), also self-hosted |
| Adding by link from anywhere | [Home Assistant](https://www.home-assistant.io/integrations/marketplace/) |
| Asking again when an update wants more | [Chrome](https://developer.chrome.com/docs/extensions/develop/concepts/permission-warnings), but our old version keeps working |
| Nothing runs at install | A lesson from [npm](https://github.blog/changelog/2026-06-09-upcoming-breaking-changes-for-npm-v12/) |

A signature proves who made an app. It doesn't prove that the app is good.
The isolation below is what limits the damage.

**Bots are different.** A bot is a program with full access to the machine it runs on.
Installing one from a click would be the riskiest button in Sideband, so we don't
offer it. Connecting one is
[one link and one approval](../07-sideband-apps.md#connecting-a-bot).

**A public list comes later,** at around 20 good apps. It would be a list of links with
automatic checks, and would come with a way to stop a harmful app everywhere.

## The toolkit

**The rule: add general parts, not special ones.** If something can be built from the
parts we have, it belongs in a package that anyone can write and share. Playing cards,
turns, charts and tier lists are all packages. Sideband's own list stays short,
because every part is a promise to keep.

| Part | What an author gets |
|---|---|
| **Shared data** | Lists and values that the server keeps, with one set of rules for who can add, change and see |
| **Live data** | Quick, unsaved changes, such as pens and positions |
| **Private data** | Only on your own devices |
| **Controls** | Text, buttons, forms, tables, tabs and people, drawn by Sideband |
| **Scene** | Shapes, paths, pictures, labels and people. Free drawing, dragging, pointer and keys |
| **Life** | State, frames, time and sound |
| **Time** | Rounds, reminders and closing times, also while everyone is offline |
| **Chance** | Dice and shuffles by the server, which nobody can predict or fake |
| **The outside** | Webhooks in, and web addresses read on a schedule |
| **Places** | A line in the channel list, a card in chat, a room, a panel beside chat, and commands |
| **Your own code** | Ordinary TypeScript, components and packages |

**Who decides what.** Controls look like Sideband, so every app is easy to
use. Inside a scene the author is free, so apps can have their own character.

| | Controls | Scenes |
|---|---|---|
| **The author decides** | Content, arrangement and actions | Everything drawn, including colours |
| **Sideband decides** | Type, spacing, colours, focus | Readable text, focus, and what reduced motion does |
| **Both need** | | A title, a summary and a name for everything you can press |

This is wider than our first draft, where Sideband chose the colours everywhere.
A scene never covers Sideband's own controls, so an app can't imitate them.

Asking *why* something moves matters. Rive's documentation says it
[can't decide which movement to reduce](https://rive.app/docs/editor/accessibility/reduced-motion.md),
because it doesn't know what the movement means.

**Order.** Cards come with announcements. Shared data and scenes come together,
because most ideas need both. [What to add after that](app-platform-ideas.md#what-to-add-next)
comes from ideas that aren't ours.

**Rules learned from others**

- **Typing stays in Sideband.** The app receives a value when it's submitted.
  Stripe documents
  [lag and overwritten characters](https://docs.stripe.com/stripe-apps/how-ui-extensions-work)
  when apps control text fields.
- **Shared data merges per person.** Figma describes how
  [two clicks at the same moment become one](https://developers.figma.com/docs/widgets/widget-state-and-multiplayer/)
  in a simple shared value.
- **The format is the promise, not React.** Shopify had to move authors off its
  React version.
- **Decide what an old client shows for a new element** before the first
  release. Use the author's fallback, and never show an error to members.
- **Our own apps use the public kit.** That is how we find out what's missing.

## Krillion as the example

The [sketch](app-sketches/krillion.tsx) is 67 lines. This is the part that describes
the app:

```tsx
app({
  name: 'Krillion',
  round: every({ day: '00:00' }),
  data: { dives: list(dive, { add: 'anyone', perMember: 1, see: { owner: true, everyone: any(submitted('dives'), roundEnds()) }, shows: 'count' }) },
  line: ({ dives, members }) => `${dives.count} of ${members.length} dived`,
  room: ({ dives, keep }) => ...,
})
```

How the approved FigCraft design maps to it:

| In the design | Made with |
|---|---|
| Ocean, lines and divers | `Scene`, `Picture`, `Box`, `Person` |
| Catch | `Table`, with members as columns |
| Add your dive | `Form`, and `wordsIn`, which hands the app the text found in pasted pictures |
| Sealed answers | `see` |
| "3 of 5 dived" and the daily message | `line` and `on` |

A recap picture and earlier days aren't in the sketch yet.

Two parts need work beyond the kit. Reading text from a pasted picture must be
a Sideband feature, because the app shouldn't get your clipboard. It must also
work on every system, so Sideband ships its own reader instead of using the one
in macOS. In a prototype on 22 December, small PaddleOCR models read the dive,
score, answers and points correctly from two real screenshots, in both Chromium
and WebKit on one Mac. They add about 30 MB. Windows, Linux and a model that
knows letters such as æ, ø and å are still to be tested.

The sealed chat depends on the message system, search and notifications obeying
the same seal.

## How it would run

- **App code runs on each member's device,** in an isolated worker. It gets
  its own data and returns elements. It can't reach the network, files, chats
  or the microphone.
- **The server keeps shared data** and applies the seals. Authors host nothing.
- **Only some apps that talk to other services need their own program.** A
  service that can send webhooks may only need a template, as Jellyfin does for
  text cards. A program connects out to Sideband, as bots do today.

**A trap we found, and the way past it.** Tauri, which our desktop app is built
on, only attaches our security policy to HTML pages. A worker started in the
obvious way has full network access. We gave the worker its own strict policy
and removed everything but plain JavaScript. In
a packaged test build, hostile
apps then failed every escape we tried. Sideband starts no workers today, so
nothing is exposed now.

**What this can't do yet.** The server can check that a score is a whole number
from 0 to 700. It can't check that you earned it. In a card game it enforces
turns and hidden cards, while each player's device checks the rules of the game.
That suits friends. Games with real stakes need trusted rules, either in the
author's own program or in something we add later.

## The first evening

The target for a friend with a coding agent:

1. Turn on developer mode in the Sideband they already use. No new account.
2. Run one command to get a working app, pretend friends and short docs.
3. Ask the agent for a change. Watch it appear for everyone side by side.
4. Break it. The last working version stays on screen, with a clear error.
5. Skip to tomorrow and check that nothing leaked.
6. Send the link to their server. Friends see what it can do and accept.

The agent gets commands to check, reload, take a screenshot and read errors. It
also gets a short guide in the project. In
[one vendor's tests](https://vercel.com/blog/agents-md-outperforms-skills-in-our-agent-evals),
a compact index in `AGENTS.md` took success from 53% to 100%.

## Prove these first

Four small experiments, before promising anything to authors. Each can stop or
change the plan. **Isolation held on macOS, Windows and Linux in December
2026.** Two parts of the goal below were missed. Stopping an app can take up to
3.5 seconds, so the limit is now four. Voice needed higher priority for
Sideband's network threads, and still needs a limit on working apps.

| Experiment | It works if |
|---|---|
| **Isolation.** Run hostile app code in the packaged desktop app | No network request gets out, a stuck app stops within four seconds (first two), and voice never stutters |
| **Scene.** Draw the Krillion ocean and the drawing wall from descriptions alone | The ocean matches the FigCraft draft, both run smoothly, and both work by keyboard and VoiceOver |
| **Trusted rules** (now only if three real apps need it). Run one small rule on the server, such as a Secret Santa draw | It can't reach anything, always stops, and costs little enough to maintain |
| **Seal.** Compare what the server sends someone who hasn't submitted | The bytes are the same whatever the hidden scores are |

Isolation came first because everything else depends on it. The
[test and its results](../../../experiments/app-isolation/README.md) can be run again. What is left to test: macOS 13, an ordinary Windows 11 computer and an open microphone. If one of
those fails, the fallback is to run app code in a separate helper program, which
costs more to build and ship.

Sideband must also add two things the system doesn't provide: a memory limit for
apps, and the same protection in development mode.

**Order.** Announcements, commands and then shared activities still makes sense.
The experiments can run alongside announcements. The cards that announcements
need become the first step of the kit.

## What this changed in the plan

[The Apps plan](../07-sideband-apps.md) now follows this direction:

- Most apps are one file with no server. The earlier plan expected each author to
  run a program.
- Sideband runs app code, in isolation. [The proposal](bot-platform-proposal.md)
  had ruled that out. It is a real maintenance cost.
- The kit is general. Special things, such as playing cards, are packages.
- Krillion is built outside Sideband with the public SDK.
- The test room is a main feature, not a developer extra.

## Open questions

1. Should every app's source be visible to the server that installs it? Remixing
   depends on it.
2. May a personal app show anything in a shared room, or only to its owner?
3. Does an app keep its data when its author disappears? We suggest yes.
4. The sketches raise [three more](app-platform-sketches.md#decisions-this-raises),
   on corrections, leaving mid-game and Jellyfin posters.
5. Should small trusted rules ever run on the server?
   Not at first. The plan now lists
   [what the server decides](../07-sideband-apps.md#what-the-server-decides), and when to
   look at this again.
