# Sideband Apps plan

22 December 2026 · Phase 6

**The goal.** Anyone can build an app for their Sideband server or their own
client, and enjoy doing it. That includes things we haven't thought of, so we
build general tools, not features for the apps we have in mind. Krillion is the
first public example, built only with the public SDK.

This page holds the design and the order. GitHub issues hold the scope and
status of each piece of work. The reasoning is in
[the direction](notes/app-platform-direction.md).
[Twelve small apps](notes/app-platform-sketches.md) show the tools in use, and
[sixty ideas from elsewhere](notes/app-platform-ideas.md) test them.

## Decided

| Decision | Why |
|---|---|
| Announcements first, then commands, then shared activities | Each step is useful alone, and the next one builds on it |
| The tools are general. Special things, such as playing cards, are packages anyone can write | People should be able to build what we didn't think of |
| Apps are made from elements that Sideband draws. No embedded web pages | Every app should feel at home in Sideband |
| The elements include a drawing surface | Reddit tried this without one, then replaced it with web apps |
| Whatever the SDK offers works the same on Windows, macOS and Linux, or it isn't offered | An app must work for everyone in the group. We ship one implementation rather than use what one system happens to have |
| Most apps need no server. Their code runs isolated on each member's device | An author shouldn't have to host anything |
| The server keeps shared data and enforces who sees it | A mistake in an app can't reveal a secret |
| Sealed data opens for everyone when its round closes | Late or missing players can still see the day |
| Moderators, administrators and the owner can't open sealed data early | Friends must be able to trust the seal |
| Apps spread through chat, as one file or a link. No store | Friends are already there, and an author needs no hosting |
| Installing never starts a program on the server | A bot isn't isolated, so one bad click could expose the whole machine |
| Our own apps use the public SDK only | It shows us what is missing |

Whoever runs the server machine can still read its database. Say so wherever
seals are explained.

## Three ways to build

| You want to | Use | You need |
|---|---|---|
| Announce something from a script or a service | A **post** to a channel's webhook | One address and one template |
| Build a game, a tool or a ritual for the group | An **app** | One TypeScript file |
| Connect something that Sideband can't reach | A **bot** that connects out to the server | A program you run |

A bot and an app can work together. Minecraft would use a bot to fetch the
server's status and an app to show it.

## Order

### 1. Announcements

**Done when** a new season in Jellyfin becomes one tidy card, and two members
can follow different series in the same channel. Setup is pasting one template.

| Work | Issue |
|---|---|
| A guide that a person or a coding agent can follow from one link, with working Jellyfin and script examples | [#237](https://github.com/tommyri/sideband/issues/237) |
| Cards: text, pictures and link buttons, with a private preview | [#89](https://github.com/tommyri/sideband/issues/89) |
| Group a burst of posts into one, ignore repeats and let members follow a topic | [#238](https://github.com/tommyri/sideband/issues/238) |

Cards use the first elements of the app kit, sent as data. The first release has
no posters from private addresses, because Sideband won't fetch from those.

### 2. Commands

**Done when** a friend writes a one-file app and posts it in a channel, someone
tries it and installs it from there, and another member runs its command from the
message box.

| Work | Issue |
|---|---|
| Limit what each app and bot can read | [#86](https://github.com/tommyri/sideband/issues/86) |
| Run app code safely on each device | [#239](https://github.com/tommyri/sideband/issues/239) |
| Install apps for a server or only for yourself, and see in plain words what they can do | [#87](https://github.com/tommyri/sideband/issues/87) |
| Post an app in chat, try it and install it from there | [#241](https://github.com/tommyri/sideband/issues/241) |
| Connect a bot with one link and one approval | [#242](https://github.com/tommyri/sideband/issues/242) |
| Commands and buttons that share one action, also on a chosen message | [#88](https://github.com/tommyri/sideband/issues/88) |
| Try an app alone as a whole group of friends | [#240](https://github.com/tommyri/sideband/issues/240) |

The isolation work can start alongside announcements. It has the most unknowns.

### 3. Shared activities

**Done when** three people outside the project have each built something we
didn't think of, and the group has played Krillion for a week without going back
to screenshots.

| Work | Issue |
|---|---|
| Shared data: lists and values, who can see and change them, rounds, reminders and chance | [#243](https://github.com/tommyri/sideband/issues/243) |
| Scenes: draw anything, with people in it, in a room or a card | [#244](https://github.com/tommyri/sideband/issues/244) |
| Live play: frames, keys, dragging, free drawing, sound, and seeing each other move | [#245](https://github.com/tommyri/sideband/issues/245) |
| Krillion | [#246](https://github.com/tommyri/sideband/issues/246) |
| Read news from outside without a program | [#247](https://github.com/tommyri/sideband/issues/247) |
| Remix an app, and take it to another server | [#248](https://github.com/tommyri/sideband/issues/248) |
| Let other people build with it, and fix what stops them | [#249](https://github.com/tommyri/sideband/issues/249) |

The trial includes a card game built as a package, with no card features in
Sideband.

## How it works

### One format for everything drawn

A card sent by a webhook, a view returned by an app and a scene in a room are all
the same kind of data. That format is the promise to authors, not React and not
our components.

- An unknown element shows the author's fallback, never an error.
- Members' typing stays in Sideband until they submit it.
- Controls look like Sideband. Inside a scene the author is free, including
  colours. Sideband keeps text readable, handles focus and reduces motion.
- A scene never covers Sideband's own controls.
- Everything a member can press has a name, so it works by keyboard and can be
  read aloud.
- Add general parts, not special ones. If it can be built from what exists, it is
  a package.

### Running app code

An [isolation test](notes/app-platform-direction.md#prove-these-first) passed in a
packaged build on one Mac on 22 December. The test code isn't on `main` yet. These parts are required, not optional:

1. A worker for each app, with a policy that allows only that app's own script.
2. A starter script that removes everything but plain JavaScript first.
3. Size limits inside the worker, and a check of every view on the page.
4. A time limit and a memory limit, measured in native code. The system has
   no memory limit of its own.
5. The same protection in development mode, which skips it today.

Test it during a real voice session, and on Windows, Linux and macOS 13, before
anyone outside the project installs an app. If any of these fails, move app code
to a separate helper program. Keep the contract simple enough to allow that:
data in, view out, named actions back.

### Who checks what

| The server | Every member's device |
|---|---|
| Who may act, whose turn it is, who owns a card, when a seal opens | Whether a move follows the rules of the game |

App code doesn't run on the server. Actions take data and return changes, nothing
else, so that small trusted rules could move there later. A modified client could
make a move that breaks a game's rules, and the others' devices can flag it. That
suits friends. It doesn't suit prizes or strangers, and the guide must say so.

Everyone in a round uses the same version of an app. An update waits for the
next round.

### Seals

Apply the seal after permissions, as a separate check, because administrators
hold every permission. One filter feeds views, live updates, history, search,
notifications, exports, bots and error messages. While something is sealed,
nothing about it changes on the wire: no counts, no ordering, no identifiers
that carry a time. An app must ask openly to show who has submitted.

Reveals never reverse, and an update can't loosen a seal that is already in
place.

### Access

- An app starts with nothing. The person installing it sees what it asks for in
  plain words and approves it.
- Reading live messages, reading history, getting files and answering a command
  are separate rights.
- An app gets no access to chats, voice, files or the network by default.
- Updates must come from the same author. Asking for more asks the installer
  again, and the old version keeps working until they answer.
- Existing bots and webhooks keep the access they have today.

### Sharing and installing apps

An app is **one file**: its code, source, picture, what it asks for and its author's
signature. The same file works in chat, from a link and from disk.

1. **Share.** Post the file or a link to it. It becomes a card with **Try** and
   **Install**, and later **Remix**.
2. **Try.** The app opens with pretend friends and pretend data. Nothing from a
   posted app runs until someone presses this.
3. **Install.** **For this server** needs **Manage server**. **Only for me** needs no
   rights, and nobody else sees it.
4. **Keep.** The server stores its own copy, so the app outlives the message, the
   link and its author.

**Updates** arrive when someone posts a newer file, or from one address that the app
names. They must be signed with the same author's key. Sideband asks before updating. The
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

## Still open

| Question | Suggested answer |
|---|---|
| When does a Krillion day close? | At Krillion's own reset. Confirm the time first |
| Can someone add a dive late? | No |
| Can a shared dive be corrected? | Words yes, points no, marked as edited |
| Where does the evening recap go? | `#krillion`, unless the group picks another channel |
| Should small trusted rules run on the server? | [Not at first](notes/app-platform-ideas.md#trusted-rules). Test it before shared data is built |
| What happens when a player leaves mid-game? | Keep their seat and hidden cards, and skip their turns |
| Can the server see the source of the apps it installs? | Yes. Remixing depends on it |
| What may a personal app show in a shared room? | Nothing, at first |
| What if an author loses their key? | Keep it in the profile backup. Without it, they publish a new app and each server chooses to switch |
| When do we need a public list of apps? | At around 20 good ones |

The Krillion screens are a draft in FigCraft that isn't on `main` yet. They need
approval before any interface work.

## GitHub issue map

| Issue | Place in the plan |
|---|---|
| [#89](https://github.com/tommyri/sideband/issues/89) | Announcements. Cards only. Buttons that do something move to #88, forms to shared data |
| [#86](https://github.com/tommyri/sideband/issues/86) | Commands. Comes before #81, which it used to wait for |
| [#87](https://github.com/tommyri/sideband/issues/87) | Commands. Covers apps as well as bots |
| [#88](https://github.com/tommyri/sideband/issues/88) | Commands. One action behind commands and buttons |
| [#80](https://github.com/tommyri/sideband/issues/80) | Useful for bots. Apps don't need it, so it no longer blocks #88 |
| [#81](https://github.com/tommyri/sideband/issues/81) | Later. History and files for bots, once #86 can limit them |
| [#82](https://github.com/tommyri/sideband/issues/82), [#91](https://github.com/tommyri/sideband/issues/91) | Later. Bots that speak, and an audio pipe |
| [#90](https://github.com/tommyri/sideband/issues/90), [#92](https://github.com/tommyri/sideband/issues/92), [#95](https://github.com/tommyri/sideband/issues/95) | Deferred. Each needs its own decision |
| [#83](https://github.com/tommyri/sideband/issues/83), [#84](https://github.com/tommyri/sideband/issues/84), [#85](https://github.com/tommyri/sideband/issues/85), [#93](https://github.com/tommyri/sideband/issues/93), [#94](https://github.com/tommyri/sideband/issues/94) | Moderation, on its own track |

Minecraft, controls for your own device and other later ideas are in the
[backlog](tasks/BACKLOG.md#sideband-apps).

### The earlier task files

T-166 to T-191 describe the plan from 16 December, where most apps were
programs run by their author. None has started. Don't pick work from them. They
stay as background for now.

| Earlier tasks | Now |
|---|---|
| T-166, T-167 | [#237](https://github.com/tommyri/sideband/issues/237) |
| T-168, T-173 | #89 |
| T-174, T-175 | [#238](https://github.com/tommyri/sideband/issues/238) |
| T-169, T-170, T-171 | #86 and #87 |
| T-172 | #80 |
| T-176, T-177, T-179 | #88 |
| T-178 | [#240](https://github.com/tommyri/sideband/issues/240) |
| T-180, T-183 | [#243](https://github.com/tommyri/sideband/issues/243) and [#244](https://github.com/tommyri/sideband/issues/244) |
| T-181, T-182 | [#246](https://github.com/tommyri/sideband/issues/246) |
| T-186, T-187, T-188 | #81, #82 and #91 |
| T-189 | [#249](https://github.com/tommyri/sideband/issues/249) |
| T-191 | [#241](https://github.com/tommyri/sideband/issues/241) and [#248](https://github.com/tommyri/sideband/issues/248) |
| T-184, T-185, T-190 | Backlog |

## Delivery checks

- **Interfaces need an approved design.** Draft and review in
  [FigCraft](../design/README.md#implementing-a-design) before code. Compare
  the running app at 760 × 600 and 1440 × 900, in light and dark, by keyboard
  and with a screen reader. Run `just check-desktop`.
- **Check every system.** An SDK feature is done when the same example gives the
  same result on Windows, macOS and Linux. Record any that hasn't been run.
- **Test what must not happen.** Every new right needs a test that refuses it,
  on every way in. Every seal needs a test that the bytes don't change.
- **Change it all together.** Server, client, SDK, guide and examples move in
  the same change. Keep saved data through migrations. Old and new versions
  don't need to work together during the alpha.
- **No secrets in examples.** The guide, fixtures, copied instructions and
  screenshots use invented people and test addresses.
- **Follow [the engineering conventions](04-conventions.md)** and run
  `just check`. A simulated run is not a live trial, so say which one it was.
