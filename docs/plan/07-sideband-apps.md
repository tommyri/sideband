# Sideband Apps plan

22 December 2026, updated 29 December · Phase 6

**The goal.** Anyone can build an app for their Sideband server or their own
client, and enjoy doing it. That includes things we haven't thought of, so we
build general tools, not features for the apps we have in mind. Krillion is the
first public example, built only with the public SDK.

This page holds the design and the order. GitHub issues hold the scope and
status of each piece of work. The reasoning is in
[the direction](notes/app-platform-direction.md).
[Twelve small apps](notes/app-platform-sketches.md) show the tools in use, and
[sixty ideas from elsewhere](notes/app-platform-ideas.md) test them.
[Two tests](notes/app-platform-tests.md) on 23 December led to changes. So did a review on
29 December, which kept the isolation and the server's data rules, and brought web pages,
internet access and a store into the plan.

## Decided

| Decision                                                                                                                                            | Why                                                                                                                                                  |
| --------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------- |
| Announcements first, then commands, then shared activities                                                                                          | Each step is useful alone, and the next one builds on it                                                                                             |
| The tools are general. Special things, such as playing cards, are packages anyone can write                                                         | People should be able to build what we didn't think of                                                                                               |
| Sideband always draws an app's line, card and forms                                                                                                 | Everything that meets the rest of Sideband should feel at home in it                                                                                 |
| **The author chooses how the app's own room is drawn:** with Sideband's parts, or as [a web page](#web-pages)                                       | Parts look right without any work. A page can be anything, and coding agents already know how to make one                                            |
| An app can use the internet if it [says so and whoever installs it approves](#internet-access)                                                      | Many good apps need it. Sideband can't control what leaves, so people must know before they say yes                                                  |
| The parts include a drawing surface, but it won't grow into a game engine                                                                           | It is enough for Krillion. Frames, dragging and 3D belong in web pages. Reddit had parts without a drawing surface, then replaced them with web apps |
| Whatever the SDK offers works the same on Windows, macOS and Linux, or it isn't offered                                                             | An app must work for everyone in the group. We ship one implementation rather than use what one system happens to have                               |
| People build with coding agents, so docs and commands are part of the product                                                                       | Four agents built working apps from the docs alone                                                                                                   |
| Most apps need no server. Their code runs isolated on each member's device                                                                          | An author shouldn't have to host anything                                                                                                            |
| The server keeps shared data and enforces who sees it                                                                                               | A mistake in an app can't reveal a secret                                                                                                            |
| Anything people could gain from faking is decided by the server, through rules the author declares                                                  | All four test apps could be cheated by a changed Sideband, and the rules gave their authors no way to stop it                                        |
| Sealed data opens for everyone when its round closes. If the round is [cancelled](#rounds-that-end-and-rounds-that-are-cancelled), it stays sealed  | Late or missing players can still see the day                                                                                                        |
| Moderators, administrators and the owner can't open sealed data early                                                                               | Friends must be able to trust the seal                                                                                                               |
| Anything a member adds in an app can be reported and removed, whatever the app says                                                                 | Moderation can't depend on each author remembering it                                                                                                |
| Apps spread as one file: installed from a file first, then [from a link](#adding-from-a-link), then from chat, and at last from [lists](#the-store) | Installing is useful with one app. A store needs several                                                                                             |
| **Manage apps** is a permission of its own                                                                                                          | Someone can look after the apps without getting the rest of **Manage server**                                                                        |
| Installing never starts a program on the server                                                                                                     | A bot isn't isolated, so one bad click could expose the whole machine                                                                                |
| Our own apps use the public SDK only                                                                                                                | It shows us what is missing                                                                                                                          |

Whoever runs the server machine can still read its database. Say so wherever
seals are explained.

## Three ways to build

| You want to                                    | Use                                       | You need                     |
| ---------------------------------------------- | ----------------------------------------- | ---------------------------- |
| Announce something from a script or a service  | A **post** to a channel's webhook         | One address and one template |
| Build a game, a tool or a ritual for the group | An **app**                                | One file of JavaScript       |
| Connect something that Sideband can't reach    | A **bot** that connects out to the server | A program you run            |

A bot and an app can [work together](#a-bot-and-an-app-together). Minecraft would use a
bot to fetch the server's status and an app to show it.

## Order

**Now,** decided on 29 December 2026:

1. **The data rules Krillion needs,** on the server ([#243](https://github.com/tommyri/sideband/issues/243)).
   Built on 29 December.
2. **A simple [Apps page](#managing-apps):** try an app, install it from a file, configure,
   update and remove it ([#87](https://github.com/tommyri/sideband/issues/87)), with **Manage apps**.
   Designed and built on 29 December.
3. **A small Krillion** that the group uses for a week
   ([#246](https://github.com/tommyri/sideband/issues/246)): type in the dive, keep it sealed, and see
   **Depth** and **Catch**, also for earlier days.
   [Built](../../examples/apps/krillion/app.js) on 30 December. The week of trying it comes next.
4. **Web pages and internet access** ([#279](https://github.com/tommyri/sideband/issues/279)). Draw
   Krillion's room once more as a page on the same data, and let the group compare. If the page
   clearly wins, it becomes the usual way to draw a room.
5. **[Adding from a link](#adding-from-a-link)** ([#398](https://github.com/tommyri/sideband/issues/398)),
   with updates from there. Decided on 30 December, for after 0.1.4-alpha.10.
6. **Sharing in chat** ([#241](https://github.com/tommyri/sideband/issues/241)), then the
   [store](#the-store).

Krillion reads screenshots too, and its sealed chat and its post in a channel are built. The week,
trophies and look-alikes come after its first week. Their designs stay approved. Voice rooms
wait too.

The three stages below say what belongs together and when each is done. Where they differ, the
list above decides what comes first.

### 1. Announcements

**Done when** a new season in Jellyfin becomes one tidy card, and two members
can follow different series in the same channel. Setup is pasting one template.

| Work                                                                                                        | Issue                                                  |
| ----------------------------------------------------------------------------------------------------------- | ------------------------------------------------------ |
| A guide that a person or a coding agent can follow from one link, with working Jellyfin and script examples | [#237](https://github.com/tommyri/sideband/issues/237) |
| Cards: text, pictures and link buttons, with a private preview                                              | [#89](https://github.com/tommyri/sideband/issues/89)   |
| Group a burst of posts into one, ignore repeats and let members follow a topic                              | [#238](https://github.com/tommyri/sideband/issues/238) |

Cards use the first elements of the app kit, sent as data. The first release has
no posters from private addresses, because Sideband won't fetch from those.

Groups and **Follow** are built too. [Groups and topics](notes/groups-and-topics.md)
says how a sender uses them.

The [card screens](../design/README.md#desktop-prototypes) are approved in FigCraft.
The app draws cards, and webhook settings have a private preview. Four decisions shaped them:

- Bots and webhooks have a square icon and an **APP** tag, so a post can't pass for one
  from a member. The tag replaces **Integration**.
- A link button shows the site it opens. Sideband fills that in from the address.
- Chat shows the card and not the plain text. Notifications, search, replies and
  screen readers use the text.
- Long cards fold after six lines, with **Show more**.

The [card format](notes/card-format.md) says what a bot or webhook sends. It is approved too. Long
text is shortened instead of refused, empty parts are left out, and a button only opens `https://`
addresses for now. The format shown in the preview screens is older.

Groups and topics have approved [screens](../design/README.md#desktop-prototypes) too. A group is
posted after ten quiet minutes, or between 1 and 30 if the sender chooses, and never waits more than
an hour. The server keeps what each member follows, and a followed post counts as a mention for them.
[Groups and topics](notes/groups-and-topics.md) says what a sender adds to a post. It is approved
too, and the server part is built.

### 2. Commands

**Done when** a friend writes a one-file app and posts it in a channel, someone
tries it and installs it from there, and another member runs its command from the
message box.

| Work                                                                                                           | Issue                                                  |
| -------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------ |
| Limit what each app and bot can read                                                                           | [#86](https://github.com/tommyri/sideband/issues/86)   |
| Run app code safely on each device                                                                             | [#239](https://github.com/tommyri/sideband/issues/239) |
| Install apps for a server or only for yourself, choose their settings, and see in plain words what they can do | [#87](https://github.com/tommyri/sideband/issues/87)   |
| Add an app from a link, and get its updates there                                                              | [#398](https://github.com/tommyri/sideband/issues/398) |
| Post an app in chat, try it and install it from there                                                          | [#241](https://github.com/tommyri/sideband/issues/241) |
| Connect a bot with one link and one approval                                                                   | [#242](https://github.com/tommyri/sideband/issues/242) |
| Commands and buttons that share one action, also on a chosen message                                           | [#88](https://github.com/tommyri/sideband/issues/88)   |
| Bots that welcome new members and give out roles                                                               | [#278](https://github.com/tommyri/sideband/issues/278) |
| Try an app alone as a whole group of friends, by hand or from a script                                         | [#240](https://github.com/tommyri/sideband/issues/240) |

The isolation work can start alongside announcements. It has the most unknowns.

### 3. Shared activities

**Done when** three people outside the project have each built something we
didn't think of, and the group has played Krillion for a week without going back
to screenshots.

| Work                                                                                     | Issue                                                  |
| ---------------------------------------------------------------------------------------- | ------------------------------------------------------ |
| Shared data: lists and values, who can see and change them, rounds, reminders and chance | [#243](https://github.com/tommyri/sideband/issues/243) |
| Let the server draw, deal, compare, swap, pick and count                                 | [#277](https://github.com/tommyri/sideband/issues/277) |
| Report and remove things in apps, and what a timeout means there                         | [#282](https://github.com/tommyri/sideband/issues/282) |
| Tell one person that something is waiting for them                                       | [#283](https://github.com/tommyri/sideband/issues/283) |
| Let a bot fill an app and answer it                                                      | [#284](https://github.com/tommyri/sideband/issues/284) |
| Scenes: draw anything, with people in it, in a room or a card                            | [#244](https://github.com/tommyri/sideband/issues/244) |
| Web pages as a way to draw a room, and internet access                                   | [#279](https://github.com/tommyri/sideband/issues/279) |
| Seeing each other move: quick data that isn't saved, for parts and pages alike           | [#245](https://github.com/tommyri/sideband/issues/245) |
| Krillion                                                                                 | [#246](https://github.com/tommyri/sideband/issues/246) |
| Read news from outside without a program                                                 | [#247](https://github.com/tommyri/sideband/issues/247) |
| Remix an app, and take it to another server                                              | [#248](https://github.com/tommyri/sideband/issues/248) |
| Let other people build with it, and fix what stops them                                  | [#249](https://github.com/tommyri/sideband/issues/249) |

The trial includes a card game built as a package, with no card features in
Sideband.

## How it works

### One format for everything drawn

A card sent by a webhook, a view returned by an app and a scene in a room are all
the same kind of data. Only a [web page](#web-pages) is something else. That format is the promise to authors, not React and not
our components.

- An unknown element shows the author's fallback. Without one, the app stops and says why.
- Members' typing stays in Sideband until they submit it.
- Controls look like Sideband. Inside a scene the author is free, including
  colours. Sideband keeps text readable, handles focus and reduces motion.
- A scene never covers Sideband's own controls.
- Everything a member can press has a name, so it works by keyboard and can be
  read aloud.
- Add general parts, not special ones. If it can be built from what exists, it is
  a package.

### Scenes and voice rooms

[The design](../design/README.md#desktop-prototypes) was approved on 28 December 2026. Build it in two steps: drawing, people and the places outside voice first,
then voice rooms.

- **One app, up to five places.** A line in the channel list, a card in chat, the
  panel beside chat, its own room and a voice room. The author picks what must
  always show when the space is small.
- **The panel follows you between channels.** It shares its place with Members
  and search.
- **A scene keeps its colours in light mode.** The controls around it follow the theme.
- **A card changes for everyone, without marking anything unread.**
- **The server takes one press at a time.** Trying again never counts twice.
- **In a voice room, the author draws seats and Sideband puts people in them.** The
  app learns how many are taken. If it must know who sits where, it asks when it's
  installed.
- **Nobody is moved into an app.** Others in the room get a still picture and **Sit
  down**. When the seats are full, people stand behind.
- **A scene can have a screen.** When someone shares theirs, it shows there. The app
  never gets the picture.
  It covers everything behind it, so seats must be clear of it.
- **Voice comes first.** If an app stops, nobody drops out.

Draw scenes as SVG, with at most 1,000 shapes. That
[held 60 pictures a second](../../experiments/app-scenes/README.md) on one Mac, also under a
shared screen. Windows and Linux aren't tested yet.

**Drawing, people and the places outside voice are built.** [What an app shows](notes/app-views.md)
and the [scene format](notes/scene-format.md) are the reference for authors. Voice rooms come next.
An [installed app](#managing-apps) shows in all of them, and as a card in chat in
[its posts](notes/app-data.md#a-post-when-its-done). With the
real drawing code, the largest scene allowed, changing all the time, held 57 to 60 pictures
a second on the same Mac. Sideband took a new one from the app 3 to 5 times a second.

### Running app code

An [isolation test](notes/app-platform-direction.md#prove-these-first) passed in a
packaged build on one Mac on 22 December. It passed [during voice](../../experiments/app-isolation/README.md#results-during-voice--25-december-2026)
and [on Windows, Linux, macOS 15 and macOS 26](../../experiments/app-isolation/README.md#results-on-other-systems--25-december-2026)
on 25 December, with the changes in 5, 7 and 8. These parts are required, not optional:

1. A worker for each app, with a policy that lets it load nothing at all. A page
   gives it the app's code. The test let the worker load one script instead, but
   then development and releases would have needed different policies. **Built.**
2. A starter script that removes everything but plain JavaScript first. It runs no
   app if the policy is missing. **Built.**
3. Size limits inside the worker, and a check of every view on the page. **Built.**
4. A hidden page of its own for all apps, so that they share no process with
   Sideband. While they still ran in its window, several apps that filled memory at
   once made the whole window crash on Windows. The hidden page may only answer
   Sideband. It can't use any of Sideband's commands. **Built.**
5. A time limit and a memory limit, kept and measured in native code. The system
   has no memory limit of its own, and can let stuck code run for seconds more.
   So Sideband ends the hidden page's process, which works at once.
   [**Built.**](#limits-for-apps)
6. The same protection in development mode. **Built.**
7. Higher priority for Sideband's own network threads than for app code. Without
   it, a stuck app on every core delays voice packets by up to 170 ms on macOS and
   by seconds on Windows. [Built](../design/voice.md#playback-queue) for macOS and
   Windows. Linux needs nothing.
8. A limit on how many apps may work at once, from the number of cores that
   native code reports. Leave cores free: on Windows, voice gets gaps when every
   core has a stuck app, even with the higher priority. On a Windows 11 computer
   with 24 logical processors, 14 stuck apps did no harm and 24 did.
   [**Built.**](#limits-for-apps)

**Web pages need more than this.** See [below](#web-pages).

It also held on an ordinary Windows 11 computer, and
[with an open microphone](../../experiments/app-isolation/README.md#with-the-microphone-open--27-december-2026)
on a Mac. The finished version [passed every attack](../../experiments/app-isolation/README.md#every-attack-on-the-finished-version--27-december-2026)
on macOS 15, 26 and 27, Windows and Linux. Before anyone outside the project installs an app, test
voice on a real Mac with few cores, and an open microphone on Windows and Linux. If one fails,
move app code from the hidden page to a separate helper program. Keep the contract simple enough to allow that: data in, view out, named actions back.

The native part is in `apps/desktop/src-tauri/src/apps`, with the hidden page and the
worker in `apps/desktop/public`. The window asks through
`apps/desktop/src/features/apps`. `live.ts` there follows the apps that are installed on each server. An
app calls `app()` once. Its `view` gets data and returns parts in the
[card format](notes/card-format.md), nested as it likes. A button names an action
and can carry a value, and the action returns the changes the app wants:

```js
app({
  view: ({ votes }) => [
    { text: `${votes} votes`, as: "title" },
    { button: "Vote", does: "vote", with: 1 },
  ],
  actions: { vote: ({ votes }, more) => [{ set: "votes", to: votes + more }] },
});
```

The SDK will write this for authors. What a change looks like is decided with
[shared data](https://github.com/tommyri/sideband/issues/243). Pictures are refused
until apps can bring their own.

#### Limits for apps

Decided on 26 December 2026, and [measured](../../experiments/app-isolation/README.md#limits-on-the-hidden-page--26-december-2026)
on a Mac, Windows and Linux, also during voice. They don't cover the memory that
views take in Sideband's own window. A view has a largest size, and an app that sends many
is slowed down: at most 10 pictures a second in each place, and never more than a tenth of
the time spent drawing them, though a slow computer still gets one a second. It isn't
stopped for that. The newest always comes through.

Checking that words can be read has a limit of its own. Without it, a scene inside every other
limit froze the window for more than 20 seconds. The worst one tried now takes 0.4 seconds.

| Limit                                 | Value                          | Why                                                                                                           |
| ------------------------------------- | ------------------------------ | ------------------------------------------------------------------------------------------------------------- |
| Time for one answer                   | 1 second                       | Beside 28 busy programs on a Mac, starting an ordinary app took 13 ms at most, and drawing a large view 12 ms |
| Memory that all apps together may add | 512 MB                         | 20 apps that are ready need 30 to 80 MB                                                                       |
| Apps that work at once                | Half of the cores, from 1 to 4 | An app works for about a millisecond at a time, so more only helps those that are stuck                       |
| Apps that stay ready                  | 20                             | One that isn't ready starts again in a few milliseconds                                                       |

- **Over a limit, the whole hidden page ends.** That is the only way to stop code at
  once on every system. A new page is ready about 0.1 s later. Apps that did
  nothing wrong start again there and are asked again, unseen.
- **Only the app that did it is stopped.** For time, that is clear. For memory, the apps
  that were busy run once more, one at a time and each on an empty page. The one that
  takes too much again is stopped. It doesn't start again by itself.
- **An app remembers nothing.** Sideband may start it afresh at any time, so what matters
  belongs in the data. The guide must say so.
- **App code runs only while it answers.** An answer waits until the app's promises have
  settled. `import` and code made from text are refused, because they could wake the app
  up later, outside every limit.
- **If Sideband can't measure the page, no app runs.**

#### Where apps run

Only where every attack has been tried, or on something newer:

| System  | Oldest that may run apps                                  |
| ------- | --------------------------------------------------------- |
| macOS   | 15, the oldest that Sideband opens on, with Apple silicon |
| Windows | 11 version 24H2, with WebView2 158                        |
| Linux   | WebKitGTK 2.52                                            |

- **Everywhere else, no app starts,** and the reason is given. Chat and voice still work.
- **Newer versions may run apps before anyone has tested them.** WebView2 gets a new version
  every few weeks, and each would turn apps off. The checks above still hold there: no
  policy, a worker that can't be emptied or a page that can't be measured means no apps.
- **Intel Macs are left out** until the tests have passed on one. GitHub has them for CI.

The numbers are in `apps/desktop/src-tauri/src/apps/system.rs`.

#### When an app is stopped

Approved on 27 December 2026 and drawn in the [workspace](../design/README.md), under
**App stopped · #239**. Built.

- **The last picture stays.** It fades and can't be pressed. Sideband's own bar above it
  says why the app stopped and has **Start again**. A card in chat gets one row instead.
- **Only a person starts it again.** Start again starts the app everywhere on that
  computer.
- **The second stop within ten minutes names who added the app.** **Message** opens a
  direct message to them and sends nothing.
- **Without protection, no app runs.** The message says so, and chat and voice still work.

### Who checks what

| The server                                                                                                                        | Every member's device                        |
| --------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------- |
| Who may act, whose turn it is, who owns a card, when a seal opens, and [everything in the next section](#what-the-server-decides) | Whether a move follows the rules of the game |

App code doesn't run on the server. Actions take data and return changes, nothing
else, so that small trusted rules could move there later. A changed Sideband could
make a move that breaks a game's rules, and the others' devices can flag it. That
suits friends. It doesn't suit prizes or strangers, and the guide must say so.

Everyone uses the same version of an app. An update reaches all of them at once,
and [can't change](notes/app-data.md#when-the-rules-change) what they trusted when they added something.

How an author describes the data, the rules, rounds, seals and forms is in
[What an app remembers](notes/app-data.md). It was approved on 29 December 2026.

### What the server decides

An app's code runs on members' devices, so whatever it sends could be made up. An
author therefore declares these, and the server does them:

| The server can                                                                          | So that                                                       | For example                   |
| --------------------------------------------------------------------------------------- | ------------------------------------------------------------- | ----------------------------- |
| **Draw** a number into a field that nobody can fill in                                  | Nobody chooses their own luck                                 | Dice, a creature in a pack    |
| **Stamp** the day or time                                                               | One a day means one a day                                     | Packs, answers, chores        |
| **Deal** from a pile that whoever starts it can't see, and never give someone their own | The organiser knows as little as everyone else                | Secret Santa, a hand of cards |
| **Compare** a guess with something hidden, and mark it right or wrong                   | Nobody has to be sent the answer, or be trusted to confirm it | Draw and guess, a quiz        |
| **Swap** two things at once, when both owners have said yes                             | Nobody ends up with both                                      | Trades                        |
| **Pick** one from a list at a set time or when a round starts                           | Nobody knows it beforehand                                    | A daily question              |
| **Count** how many rounds someone took part in, and how many in a row                   | A streak can't be faked                                       | Streaks, attendance           |

Names are for the design of the SDK. Each part must be useful to very different apps.

**The defaults are strict**, because an author won't think of everything:

- Editing, giving away, shuffling and dealing are separate rights. Being allowed to
  hold a card doesn't mean being allowed to rewrite it.
- What someone adds always belongs to them, so limits for each member always count.
- While nobody has the turn, nobody may act. An app says so if anyone may take it.
- An app says who may start a new round. If it doesn't, only a manager can.
- A rule follows data everywhere: when it's added, edited, moved, given away or looked at
  from another round.

**What this doesn't cover.** A Secret Santa where couples can't draw each other, a
guess that is almost right, and whether a move follows the rules of a game. If three real
apps need something this list can't do, test
[small trusted code on the server](notes/app-platform-ideas.md#trusted-rules) before adding
more to the list.

### Rounds that end, and rounds that are cancelled

|                                       | A round that **ends**                                      | A round that is **cancelled**      |
| ------------------------------------- | ---------------------------------------------------------- | ---------------------------------- |
| Timed posts and changes that are left | Still happen                                               | Stop                               |
| Sealed data                           | Opens as the app said, at the latest when the round closes | Stays sealed                       |
| What members see                      | The result                                                 | That it was cancelled, and by whom |

Cancelling never opens a seal, so nobody can cancel to look. It needs the same right
as starting a round.

### Seals

Apply the seal after permissions, as a separate check, because administrators
hold every permission. One filter feeds views, live updates, history, search,
notifications, exports, bots and error messages. While something is sealed,
nothing about it changes on the wire: no counts, no ordering, no identifiers
that carry a time. An app must ask openly to show who has submitted.

Reveals never reverse, and an update can't loosen a seal that is already in
place.

Approved on 29 December 2026 and drawn in the [workspace](../design/README.md), under
**Sealed data in apps · #243**. Not built yet.

- **Sideband draws the form and says who can see what is typed,** now and later. It writes
  that from the rules, so an app can't promise something else.
- **What someone has shared can be fixed until the round closes, if the app allows it.** Once
  others can see it, the server marks the change with a time. An app can't leave that out.
- **"Everyone's in" means those who took part in any of the last seven rounds,** so members
  who don't use the app never hold it up.
- **Earlier rounds stay until the app is removed.**
- **The seal holds in Sideband, not on the server's disk.** Whoever runs the computer can read
  its files. The docs must say so.

### Looking back

An app can use earlier rounds: a total for the week, records, or everything that ever got full
points. The author says what the app looks for, such as "this week" or "answers worth 100
points". The server finds it and sends only that, so years of data never go to a device.

- **Only what each member may see.** A round that is still sealed for someone isn't there for
  them, and nothing tells the app that something is missing.
- **It is worked out from the rounds, never saved again.** A corrected or removed entry
  changes the totals too.
- **There is a limit** to how much an app can ask for at once. It is set when this is built.

Krillion uses it for its week, trophies and look-alikes. They come after the daily dive.

### What five Discord apps would need

On 29 December 2026 we checked the plan against Whiteboard, FlaviBot, Watch Together, Krillion's
official app and GuildYapper. We read their pages in Discord's directory and tried the data for a
whiteboard, a shared video and signups in a simulator. No real app was built. The foundation holds,
but none of them can be made in full yet. These are the gaps, and none is needed for the small Krillion:

| Gap                                                                                                                                                                              | Who needs it                   | When                                                                                              |
| -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------ | ------------------------------------------------------------------------------------------------- |
| **Proof of who someone is,** signed by the server for one app, so that the app's own server or website can trust it. It says as little as possible, and an app has to ask for it | Krillion's makers, GuildYapper | With [internet access](#internet-access)                                                          |
| **Data for each channel or voice room,** seen by those who can see the channel. Today an app has one set for the whole server                                                    | Whiteboard, Watch Together     | With web pages                                                                                    |
| **Much more data, and pictures.** A view gets the newest 500 entries, and of 1,200 pen strokes the rest were gone                                                                | Whiteboard                     | After web pages, with quick data ([#245](https://github.com/tommyri/sideband/issues/245))         |
| **Things that close at their own time,** with reminders before. A list could only close with a round, so people could sign up three days after an event                          | GuildYapper                    | After the small Krillion, with the rest of [#243](https://github.com/tommyri/sideband/issues/243) |
| **A limit for everyone together,** such as seats. Three got into an event with two                                                                                               | GuildYapper                    | The same                                                                                          |
| **The server's time in a view, and a field for a time of day**                                                                                                                   | Watch Together, GuildYapper    | The same                                                                                          |

- **A music bot has to speak in voice.** That is [#82](https://github.com/tommyri/sideband/issues/82) and
  [#91](https://github.com/tommyri/sideband/issues/91), and stays for later. Someone has to run it.
- **YouTube often refuses to play in apps built like ours,** because the page has no ordinary web
  address. Others have solved it. Try it in the first test of web pages, on every system.
- **Krillion has an official app in Discord.** It compares scores, and ours compares answers. Before ours
  goes in a public [store](#the-store), ask the makers or give it another name and picture.

### Moderation in apps

It belongs to Sideband, so it works the same in every app and an author builds nothing.

- **Report** puts a thing from an app in the same queue as messages.
- **Remove** takes away the words, picture or drawing and leaves "Removed by a moderator".
  The thing itself stays, so a game or a count doesn't break.
- **A timeout means you can look, not take part.** Your seat and your cards stay.
- **A seal holds for moderators too.** A report about something still sealed says which app
  and when it opens, not what it says. A moderator can remove it unseen, or wait.

This must work before people outside the project share apps.

### Nudges

An app can tell one person that something is waiting, such as "It's your turn". The server
sends it, so nobody needs to have the app open.

- Only people who have joined in can get one, and only a few a day.
- The words come from the author, never from another member.
- Members can turn them off for each app. Mutes and Do not disturb win.
- It disappears when it no longer applies, and never gives away a secret.

### Settings

An author can let whoever installs the app choose things, such as which day movie night is.
Every setting has a value from the start, so installing stays one press. A change takes
effect in the next round, so it can't open a seal or move a deadline. Every member can see
the settings.

#### When a round starts

Decided on 29 December 2026: **the author sets the time and the time zone**, and Krillion uses
the game's own. Nobody can change it there, because a dive that closes at another time leaves
hours when nobody can add theirs. An author who wants each server to choose can make it a
setting like any other.

- The server keeps the time zone, not a fixed number of hours, so midnight stays midnight
  when the clocks change.
- Everyone sees the closing time in their own time zone.

Krillion changes dive at midnight in New York, at once for everyone: its own code counts the
days in that time zone (read on [krillion.io](https://krillion.io) on 29 December 2026). In
Norway it is 06:00, or 05:00 in the weeks when only one of the two countries has changed its
clocks.

### Access

- An app starts with nothing. The person installing it sees what it asks for in
  plain words and approves it.
- Reading live messages, reading history, getting files and answering a command
  are separate rights.
- An app gets no access to chats, voice, files or the network by default.
- **Manage apps** lets someone install, configure, update and remove apps. It is a new
  permission, separate from **Manage server**. Nobody can give an app access they don't have.
- **Whoever installs an app chooses who can use it:** everyone, or certain roles. For the others
  it isn't there. In an app's rules, `anyone` means those who can use it.
- Updates must come from the same author. Asking for more asks the installer
  again, and the old version keeps working until they answer.
- Existing bots and webhooks keep the access they have today.

### Internet access

An app says what it needs: nothing, certain addresses such as `youtube.com`, or the whole
internet. Whoever installs it approves that, and everyone who can use the app can see it.

An app with access can send out whatever a member can see in it. It can also break a seal: when
Mina has added her dive, her copy can send the others' answers to a site where someone who hasn't
dived can read them. Every site it contacts sees the members' IP addresses. Sideband can't prevent
this, so it must say so:

- **The approval says it in plain words,** before anything is installed.
- **The line about who can see something also says that the app can send it out.** Sideband
  writes it, and the author can't change it.
- **An update that asks for more waits** for a new approval.
- **The home network stays closed** unless the app names an address there. Otherwise a game
  could try to reach someone's router. How to hold this for an app with the whole internet, also
  when a name points home, must be tested on every system first.
- **An app that asks for nothing gets nothing.** Until that is proven for web pages on every
  system, Sideband says of every web page that it may use the internet.

A room drawn with Sideband's parts can't use the network from its own code. It reads an address
through the server ([#247](https://github.com/tommyri/sideband/issues/247)).

### Managing apps

An **Apps** page in the server settings, for those with **Manage apps**. The
[design](../design/README.md#desktop-prototypes) was approved and built on
29 December 2026. [An app's file](notes/app-file.md) says what an author puts in it.

**Where it posts** shows for an app that has [a post](notes/app-data.md#a-post-when-its-done). It starts with the
first text channel, and **Nowhere** turns the posts off. Whoever chooses must be able to write in the channel.

- **Look before installing.** Choosing a file shows the app's picture, what it can and can't do,
  who can use it and where it posts. Sideband writes the list from the app's own rules, so an
  author can't word it kindly.
- **Try it first.** The app runs with pretend friends and pretend data. Nothing is saved, and
  nobody else sees it. Nothing in the file runs until someone presses this.
- **See what is happening.** Each installed app shows its picture and the same line as below the
  channels. The page never shows who did what, or anything sealed.
- **Tell the others.** After installing, Sideband can write a message for a channel. The person
  who installed the app decides whether to send it.
- **Configure** who can use the app and where it posts. Anyone with **Manage apps** can change
  every app, also one they can't open themselves.
- **Update from a file.** The app keeps its data and these choices. If it asks for more, that is
  marked as new and needs a yes, and the old version works meanwhile.
- **Remove, and change your mind.** The app is gone for everyone at once, but it can be brought
  back with its data for 7 days. Then it is deleted for good. **Delete now** does that at once,
  after asking. Its posts in channels stay. Rounds that would have closed while it was removed
  close when it comes back.
- **A file that can't be used changes nothing.** Sideband says why: it isn't an app, it was
  changed after signing, it needs a newer Sideband, or an update is signed by someone else.
- Every step is in the audit log.

**Later:** pausing, going back to an earlier version, settings that the author adds, internet
access, and a **Browse** tab for the store.

### Adding from a link

Decided on 30 December 2026, for after 0.1.4-alpha.10 ([#398](https://github.com/tommyri/sideband/issues/398)).
Not built yet. **Apps can come from anywhere,** so nobody depends on one place for them.

- **Paste a link** to an app's file, on GitHub or any other website. The same page opens as for
  a file from disk, before anything is installed.
- **It shows which site the app came from,** and says that the author's name is unchecked. The
  signature proves that updates come from the same author, not that the app is safe.
- **The server checks the link once a day.** A new version shows as **Update available**, and
  nothing changes until someone with **Manage apps** approves it.
- **An update needs the same author's key,** so someone who takes over the website can't replace
  the app. An older version is refused, also from a file. The server accepts one today.
- **The server gets that one file and nothing else:** at most 4 MB, over HTTPS, from public addresses
  and never from the home network. The website sees the server's address, not the members'.

### The store

The last step, when there are a few good apps to put in it. It is the **Browse** tab: look, read
and install with one press. No accounts, payments, ratings or reviews.

- **The list is public, on GitHub.** An author adds an app with a pull request.
- Each app shows pictures, its author and what it asks for, internet access included.
- Sideband installs only the exact file on the list, and goes through the same approval.
- **Anyone can host a list, and a server can add several.** Sideband's own is only one of them. A
  list can also hold apps that only one server's members should have.

Being on the list doesn't mean that an app is safe, and Sideband says so. Someone has to look at
every new app and update, so decide who before it opens.

### Sharing and installing apps

An app is **one file**: its code, source, picture, what it asks for and its author's
signature. The same file works in chat, from a link and from disk.

1. **Share.** Post the file or a link to it. It becomes a card with **Try** and
   **Install**, and later **Remix**.
2. **Try.** The app opens with pretend friends and pretend data. Nothing from a
   posted app runs until someone presses this.
3. **Install.** **For this server** needs **Manage apps**. **Only for me** needs no
   rights, and nobody else sees it.
4. **Keep.** The server stores its own copy, so the app outlives the message, the
   link and its author.

**Updates** arrive when someone posts a newer file, or from [the link](#adding-from-a-link) that
the app was installed from. They must be signed with the same author's key. Sideband asks before updating. The
installer can turn on automatic updates for one app, and go back to the previous
version. An update that asks for more always waits for an answer.

A signature shows who made an app, not that it is safe. The isolation limits the
damage.

### Connecting a bot

A bot is a program, so someone has to run it. Connecting it should still be easy:

1. In Sideband, choose **Add bot** and copy a link. It works once and expires after ten
   minutes.
2. Give the link to the bot. The bot says who it is and what it asks for.
3. Approve that in Sideband. The bot receives its token directly.

The link carries the server's address and identity, as invitations do. Nobody copies
a token or a fingerprint. An app that needs a bot says that it is waiting for it
until the bot is connected.

The server never downloads or starts a bot from the app. An operator can choose to
run bots beside the server
([#92](https://github.com/tommyri/sideband/issues/92)).

### A bot and an app together

The app declares which of its lists a bot may fill, and which it may hear about. A manager
chooses the bot, and it gets access to that app only.

| Step                                | What happens                                      |
| ----------------------------------- | ------------------------------------------------- |
| The bot checks the game server      | It updates the status in the app                  |
| Someone presses **Start the world** | The app adds a request. Its rules decide who may  |
| The bot sees the request            | It starts the world and marks the request as done |

Asking a bot for something is ordinary data, so an app needs no special code for it. A
bot never counts as a member of the app, and sealed data stays sealed for it. A script that
only needs to fill a list can use a webhook instead
([#247](https://github.com/tommyri/sideband/issues/247)).

### Bots that welcome people

Welcoming new members and giving out roles are among the most common jobs for a bot. Most
of it exists: a connected bot is told when someone joins, and a bot with the right
role and scope can already change roles over QUIC. What's missing:

- The same over HTTPS, which most bots use, one role at a time.
- Finding out who joined while the bot was away.
- A limit to the roles its manager chose. It can never give out one that
  manages the server, its members or other roles.

An app that lets members choose roles by themselves can come later, with the same limit.

### Web pages

An app's **room** can be a web page, made with any tools. It is one more way to draw, not another
kind of app: the line in the channel list, the card, the forms, the data and the rules stay
Sideband's. An author can start with parts and change to a page later, and the data stays.

- **A page gets what the member may see, and nothing else,** through the same data and actions as
  other apps. A seal holds as long as the app has no [internet access](#internet-access).
- **It comes from the app's file,** never from an address.
- **It opens in a window of its own at first.** That avoids showing several views in one window,
  which Tauri still marks as unfinished, and Sideband's menus being covered.
- **Members see that its author drew it.** Keyboard and screen reader are up to the author, and the
  guide must help with both.

It was safe on the one Mac we [tested](notes/app-platform-tests.md#can-sideband-show-a-web-page-that-anyone-wrote).
Before anyone uses it:

1. The page never shares a process with Sideband, because one stuck page freezes all of it.
2. Sideband notices a stuck or greedy page and ends its process. This exists for
   [other app code](#running-app-code) and has to be tried on a page.
3. It can't use Sideband's own commands, files, camera or microphone.
4. It reaches only what was approved. The same hostile page is tried on Windows, macOS and Linux,
   with name lookups, WebRTC and the home network. Total silence isn't required to start, because
   Sideband can say that a page [may use the internet](#internet-access).

## Still open

| Question                                                                          | Suggested answer                                                                                                               |
| --------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------ |
| Should small trusted code run on the server?                                      | Not at first. [Declared rules](#what-the-server-decides) cover what the test apps needed. Test it if three real apps need more |
| Who can cancel a round?                                                           | Whoever may start one                                                                                                          |
| Should a list have a limit for each member, so nobody can fill it for the others? | Yes, by default                                                                                                                |
| What happens when a player leaves mid-game?                                       | Keep their seat and hidden cards, and skip their turns                                                                         |
| Can the server see the source of the apps it installs?                            | Yes. Remixing depends on it                                                                                                    |
| What may a personal app show in a shared room?                                    | Nothing, at first                                                                                                              |
| What if an author loses their key?                                                | Keep it in the profile backup. Without it, they publish a new app and each server chooses to switch                            |
| What if something sealed is harmful?                                              | A moderator removes it unseen, or waits. Nobody gets to read it early                                                          |
| How many nudges may an app send someone?                                          | Five a day                                                                                                                     |
| When does the store open, and who looks at new apps?                              | When there are a few good apps by others. The maintainer at first                                                              |

The [Krillion screens](../design/README.md#desktop-prototypes) are approved in FigCraft. They
show Krillion under **Apps**, below the channels. A day closes [when Krillion changes dive](#when-a-round-starts),
and a dive can't be added after that. Whoever installs Krillion chooses where the recap goes.

## GitHub issue map

| Issue                                                                                                                                                                                                                                                                        | Place in the plan                                                                                      |
| ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------ |
| [#89](https://github.com/tommyri/sideband/issues/89)                                                                                                                                                                                                                         | Announcements. Cards only. Buttons that do something move to #88, forms to shared data                 |
| [#86](https://github.com/tommyri/sideband/issues/86)                                                                                                                                                                                                                         | Commands. Comes before #81, which it used to wait for                                                  |
| [#87](https://github.com/tommyri/sideband/issues/87)                                                                                                                                                                                                                         | A simple Apps page comes first, before the rest of Commands. Covers apps as well as bots               |
| [#398](https://github.com/tommyri/sideband/issues/398)                                                                                                                                                                                                                       | Right before sharing in chat (#241), which can get files from links the same way. After 0.1.4-alpha.10 |
| [#88](https://github.com/tommyri/sideband/issues/88)                                                                                                                                                                                                                         | Commands. One action behind commands and buttons                                                       |
| [#80](https://github.com/tommyri/sideband/issues/80)                                                                                                                                                                                                                         | Useful for bots. Apps don't need it, so it no longer blocks #88                                        |
| [#81](https://github.com/tommyri/sideband/issues/81)                                                                                                                                                                                                                         | Later. History and files for bots, once #86 can limit them                                             |
| [#82](https://github.com/tommyri/sideband/issues/82), [#91](https://github.com/tommyri/sideband/issues/91)                                                                                                                                                                   | Later. Bots that speak, and an audio pipe                                                              |
| [#90](https://github.com/tommyri/sideband/issues/90), [#92](https://github.com/tommyri/sideband/issues/92), [#95](https://github.com/tommyri/sideband/issues/95)                                                                                                             | Deferred. Each needs its own decision                                                                  |
| [#278](https://github.com/tommyri/sideband/issues/278)                                                                                                                                                                                                                       | Commands. Can start now, as bots exist today. #86 limits it further                                    |
| [#277](https://github.com/tommyri/sideband/issues/277)                                                                                                                                                                                                                       | Shared activities. After #243, and before others build with it in #249                                 |
| [#279](https://github.com/tommyri/sideband/issues/279)                                                                                                                                                                                                                       | Right after the small Krillion. Web pages as a way to draw a room, and internet access                 |
| [#245](https://github.com/tommyri/sideband/issues/245)                                                                                                                                                                                                                       | After #279. Only quick data that isn't saved. Frames, dragging and sound belong in web pages           |
| [#282](https://github.com/tommyri/sideband/issues/282)                                                                                                                                                                                                                       | Shared activities. After #243 and #84, and before others build with it in #249                         |
| [#283](https://github.com/tommyri/sideband/issues/283)                                                                                                                                                                                                                       | Shared activities. After #243, together with following a topic in #238                                 |
| [#284](https://github.com/tommyri/sideband/issues/284)                                                                                                                                                                                                                       | Shared activities. After #243 and #242                                                                 |
| [#83](https://github.com/tommyri/sideband/issues/83), [#84](https://github.com/tommyri/sideband/issues/84), [#85](https://github.com/tommyri/sideband/issues/85), [#93](https://github.com/tommyri/sideband/issues/93), [#94](https://github.com/tommyri/sideband/issues/94) | Moderation, on its own track                                                                           |

Minecraft, controls for your own device and other later ideas are in the
[backlog](tasks/BACKLOG.md#sideband-apps).

### The earlier task files

T-166 to T-191 describe the plan from 16 December, where most apps were
programs run by their author. None has started. Don't pick work from them. They
stay as background for now.

| Earlier tasks       | Now                                                                                                               |
| ------------------- | ----------------------------------------------------------------------------------------------------------------- |
| T-166, T-167        | [#237](https://github.com/tommyri/sideband/issues/237)                                                            |
| T-168, T-173        | #89                                                                                                               |
| T-174, T-175        | [#238](https://github.com/tommyri/sideband/issues/238)                                                            |
| T-169, T-170, T-171 | #86 and #87                                                                                                       |
| T-172               | #80                                                                                                               |
| T-176, T-177, T-179 | #88                                                                                                               |
| T-178               | [#240](https://github.com/tommyri/sideband/issues/240)                                                            |
| T-180, T-183        | [#243](https://github.com/tommyri/sideband/issues/243) and [#244](https://github.com/tommyri/sideband/issues/244) |
| T-181, T-182        | [#246](https://github.com/tommyri/sideband/issues/246)                                                            |
| T-186, T-187, T-188 | #81, #82 and #91                                                                                                  |
| T-189               | [#249](https://github.com/tommyri/sideband/issues/249)                                                            |
| T-191               | [#241](https://github.com/tommyri/sideband/issues/241) and [#248](https://github.com/tommyri/sideband/issues/248) |
| T-184, T-185, T-190 | Backlog                                                                                                           |

## Delivery checks

- **Interfaces need an approved design.** Draft and review in
  [FigCraft](../design/README.md#implementing-a-design) before code. Compare
  the running app at 760 × 600 and 1440 × 900, in light and dark, by keyboard
  and with a screen reader. Run `just check-desktop`.
- **Check every system.** An SDK feature is done when the same example gives the
  same result on Windows, macOS and Linux. Record any that hasn't been run.
- **Test what must not happen.** Every new right needs a test that refuses it,
  on every way in. Try it as a changed Sideband that sends whatever it likes. Every seal needs a test that the bytes don't change.
- **Change it all together.** Server, client, SDK, guide and examples move in
  the same change. Keep saved data through migrations. Old and new versions
  don't need to work together during the alpha.
- **The docs are checked like code.** Every example is built and run, and every claim
  about behaviour has a test. Now and then, give a new coding agent only the docs and see
  where it gets stuck.
- **No secrets in examples.** The guide, fixtures, copied instructions and
  screenshots use invented people and test addresses.
- **Follow [the engineering conventions](04-conventions.md)** and run
  `just check`. A simulated run is not a live trial, so say which one it was.
