# Sixty ideas that didn't come from us

22 December 2026 · A test of [the app direction](app-platform-direction.md).

Krillion, Jellyfin and a card table are our own ideas, so a kit that fits them
proves little. A separate agent collected 60 things people build elsewhere,
without knowing how our kit works. 40 are real and linked. The 20 marked * are
invented, and meant to be strange.

## The result

| Can someone build it? | Ideas | Meaning |
|---|---|---|
| **Yes** | 17 | With the parts in [the sketched kit](app-sketches/sideband.d.ts) |
| **Partly** | 9 | Yes, with the limit named in the list |
| **Later** | 19 | Needs one more general part, named in the list |
| **With a bot** | 4 | Needs a program that someone runs |
| **No** | 11 | We would say no, or it can't be done well |

**What this doesn't prove.** The grades are our own judgement on paper. We built
[twelve small apps](app-platform-sketches.md), and only a few of them match an idea
here. We didn't open the links again after they were collected.

## What to add next

The 19 "later" ideas need eight parts. Each one helps many kinds of app.

| Part | Ideas it opens | Note |
|---|---|---|
| **Trusted rules** | 2, 23, 26, 39 | Also trading in 38. See below |
| **Camera and microphone clips** | 4, 41, 44, 57 | You record, look and then share. An app never listens |
| **A pixel surface** | 1, 20 | One element for thousands of dots |
| **Sound in step for everyone** | 6, 46 | |
| **A fast world run from one member's device** | 12, 43 | For friends. Not measured |
| **Rights to manage rooms and members** | 16, 34 | Approved one by one |
| **Sign-in to another service, and activity figures** | 9, 49 | Each needs its own privacy decision |
| **3D** | 53 | Last. Large, and few need it |

### Trusted rules

This is the most useful finding. The server follows rules that an author *declares*:
who may add, who may see, when it opens. Some ideas need the server to *decide*
something that no member may know or fake:

- Is this guess right?
- Who gives a present to whom, when couples can't draw each other?
- Has this match started?
- Did both people accept the trade?

We could add a declaration for each, but the list would never end. The general
answer is a small piece of the app's own code that runs on the server, without network
access and with strict limits. That is a real cost and a new risk.

**Suggestion:** keep app code off the server at first. Write every action so that it could
move there later: data in, changes out, nothing else.

**Update, 23 December.** Four agents built apps from our docs, and
[their problems](app-platform-tests.md#what-would-have-closed-each-hole) fell into a few
groups. So we start with
[seven things the server can do](../07-sideband-apps.md#what-the-server-decides), and look at
trusted code again if three real apps need more. On paper, the list covers the guess and the
trade above. It doesn't cover couples in Secret Santa, or a deadline for each match.

## Where we say no

- **Listening to or recording voice** (7, 8, 48). Everyone speaking would have to agree,
  not only the person who installs the app.
- **Changing Sideband itself** (32, 33, 59) or drawing over other programs (60). An
  app that can redraw the client can also imitate it.
- **Pages, players and large games from elsewhere** (11, 13, 15). Not in the first version.
  [Web pages](../07-sideband-apps.md#web-pages-later) could open some of these later.
- **Live music between homes** (45). Distance alone adds too much delay.

## All sixty

| # | Idea | Can they? | What decides it |
|---|---|---|---|
| 1 | [r/place](https://en.wikipedia.org/wiki/R/place) | Later | A pixel surface. Waiting between turns works |
| 2 | [Pixelary](https://github.com/reddit/devvit-pixelary) | Later | A trusted rule that checks a guess against a secret |
| 3 | [Gartic Phone](https://discord.com/blog/server-activities-games-voice-watch-together) | Yes | Drawings that only the next person sees, and a deadline |
| 4 | [FigJam Photo Booth](https://www.figma.com/blog/bringing-the-power-of-our-open-platform-to-figjam/) | Later | Camera. Adding a picture works |
| 5 | [Relationship Map](https://foundryvtt.com/packages/relationship-map-pwd) | Yes | Dragging, lines and a shared list |
| 6 | [Snoosings, a shared drum machine](https://github.com/reddit/devvit-snoosings) | Later | Sound in step for everyone |
| 7 | [Soundboard with instant replay](https://github.com/dominikks/discord-soundboard-bot) | No | Keeps a recording of everyone’s voice |
| 8 | [Craig, voice recorder](https://craig.chat/) | No | Records everyone’s voice |
| 9 | [Spotify Player](https://www.raycast.com/mattisssa/spotify-player) | Later | Each person signing in to another service |
| 10 | [Fiddlesticks](https://github.com/reddit/devvit-fiddlesticks) | Partly | Works, but scores are taken on trust |
| 11 | [Twitch Plays Pokémon](https://en.wikipedia.org/wiki/Twitch_Plays_Pok%C3%A9mon) | No | A central emulator and video |
| 12 | [Myndrot, shared monster fights](https://phaser.io/news/2026/08/games-with-a-hook-hackathon-phaser-winners) | Later | A fast world run from one member’s device |
| 13 | [Watch Together](https://discord.com/blog/server-activities-games-voice-watch-together) | No | A video player from another site |
| 14 | [Ark Nova and Catan](https://en.boardgamearena.com/news?id=1025) | Yes | Hidden hands, turns and private reminders |
| 15 | [Open Doctrines, grand strategy](https://github.com/Pr1nted/Open-Doctrines) | No | A large compiled game with a trusted referee |
| 16 | [Wolfia, Werewolf](https://github.com/wolfiabot/Wolfia) | Later | Controlling who may speak. Secret roles work |
| 17 | [Delta-V Racing](https://phaser.io/news/2026/08/games-with-a-hook-hackathon-phaser-winners) | Partly | Works, but recorded races are taken on trust |
| 18 | [Gradient Descent, equation racing](https://phaser.io/news/2026/08/games-with-a-hook-hackathon-phaser-winners) | Yes | The app brings its own formula reader |
| 19 | [Cattack!, card packs](https://phaser.io/news/2026/08/games-with-a-hook-hackathon-phaser-winners) | Yes | Draws by the server, and lists that last |
| 20 | [PICO-8 carts](https://en.wikipedia.org/wiki/PICO-8) | Later | A pixel surface. Keys, sound and frames work |
| 21 | [575, daily haiku](https://thomaspark.co/2025/01/575-a-daily-haiku-game-for-reddit/) | Yes | Daily rounds and votes |
| 22 | [3pseatBot](https://github.com/gpauloski/3pseatBot) | With a bot | Speaking in voice, and commands made while it runs |
| 23 | [Secret Santa](https://github.com/AGnias47/secret-santa) | Later | A trusted rule for a draw with exceptions |
| 24 | [Housematee, bills and chores](https://github.com/tasszz2k/housematee-tgbot) | Yes | Lists that last, and reminders |
| 25 | [Movie vote](https://github.com/jdockerty/discord-movie-vote-bot) | Yes | One vote each, and a closing time |
| 26 | [Bet022, sports predictions](https://github.com/bejzik8/bet022) | Later | A trusted rule for a deadline per match |
| 27 | [Spaced repetition](https://github.com/st3v3nmw/obsidian-spaced-repetition) | Yes | Private data on your own devices |
| 28 | [Dice So Nice](https://foundryvtt.com/packages/dice-so-nice) | Partly | Fair dice work. No 3D, and not over the whole screen |
| 29 | [CSI Toolkit, case boards](https://foundryvtt.com/packages/csi-toolkit) | Yes | Facts shown to chosen people, and dragging |
| 30 | [Stevens, a butler](https://www.geoffreylitt.com/2025/04/12/how-i-made-a-useful-ai-assistant-with-one-sqlite-table-and-a-handful-of-cron-jobs) | With a bot | Email, calendar and an AI model |
| 31 | [E-ink frame](https://www.val.town/v/michaelwschultz/eink-frame) | With a bot | A physical screen |
| 32 | [Twitch Chat Translator](https://github.com/Alban1911/TwitchChatTranslator) | No | Rewrites every message as it arrives |
| 33 | [Vencord](https://github.com/Vendicated/Vencord) | No | Free access to the whole client |
| 34 | [Bird Bot, community tools](https://github.com/MrZoyo/Zoyo-s-Discord-Bot) | Later | Approved rights to manage rooms and members |
| 35 | [Domo, someone is in voice](https://github.com/OliverCardoza/domo) | Yes | Approved access to who is in voice |
| 36 | [Reactive Images](https://streamlabs.com/content-hub/post/pngtubers-how-to-use-discord-reactive-images) | Partly | Works inside the app’s own space |
| 37 | [Dragon Pet](https://discordbotlist.com/bots/dragon-pet) | Yes | Shared values, and age worked out from time |
| 38 | [Hearthvale, a shared farm](https://phaser.io/news/2026/08/games-with-a-hook-hackathon-phaser-winners) | Partly | The farm works. Trading needs a trusted rule |
| 39 | [Adopt Me!](https://en.wikipedia.org/wiki/Adopt_Me!) | Later | A trusted rule for trades both people accept |
| 40 | [Twin Lamps](https://github.com/davegabe/twin-lamps) | With a bot | A connection to lamps at home |
| 41 | Bad Portrait Club * | Later | Camera. Drawing works |
| 42 | Exquisite Corpse Comic * | Yes | The edge is shared, the rest stays sealed |
| 43 | Five-Person Marionette * | Later | A fast world run from one member’s device |
| 44 | Asynchronous Choir * | Later | Microphone |
| 45 | Bad Band * | No | Less delay than the distance between homes allows |
| 46 | Dead Air Radio * | Later | Sound in step for everyone |
| 47 | Silence Candle * | Yes | Approved access to who is talking |
| 48 | Comic Captions * | No | Listens to everyone’s voice |
| 49 | Friendship Weather * | Later | Approved activity figures |
| 50 | The Ghost * | Partly | Haunts one channel. Moving between channels needs a new right |
| 51 | Petty Court * | Yes | A message handed over by a member, and secret votes |
| 52 | 2036 Capsule * | Partly | Letters and pictures. No voices, and the server’s operator could look |
| 53 | Museum of Us * | Later | 3D. A flat museum works |
| 54 | Choose Our Disaster * | Yes | The app brings its own story format |
| 55 | Ten Thousand Nights * | Partly | Nights are worked out when someone opens it |
| 56 | Quantified Nonsense * | Yes | Lists, sharing with chosen people, and drawing |
| 57 | Grandma’s Dialect * | Later | Microphone |
| 58 | Jar Watch * | Partly | Readings by webhook. No pictures |
| 59 | My Client Is a Bedroom * | No | Replaces Sideband’s own navigation |
| 60 | Desktop Parade * | No | Draws over other programs |
