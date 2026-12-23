# Build for Sideband

Make something for your group: a game, a vote, a small tool, or a message from
your oven.

> **This is a preview.** Apps work in a test version of Sideband that you build
> yourself. You can't install them on a normal Sideband server yet, and names may
> still change. [Messages](messages.md) and [bots](bots.md) work today.

## Which one do you need?

| You want to | Build | You need |
|---|---|---|
| Play, vote, draw or keep track of something together | [An app](guides/campfire/README.md) | One TypeScript file. No server |
| Say something in a channel from a script or a device | [A message](guides/oven-speaks/README.md) | One address |
| Reach something outside Sideband, and answer | [A bot](guides/coin-bot/README.md) | A program that you keep running |

## Learn by building

Do them in order, or pick what you'd like to have.

| Guide | You end up with | You learn |
|---|---|---|
| [Light a campfire](guides/campfire/README.md) · 30 min | A place to sit down and see who's around | Drawing, shared data, buttons, the sidebar |
| [Vote on Friday's dinner](guides/friday-dinner/README.md) · 45 min | A vote that stays secret until it's time | Forms, secrets, time, posts, commands, rounds |
| [Play four in a row](guides/four-in-a-row/README.md) · 45 min | A board game for two | Pressing things in a scene, turns, winning |
| [Deal cards for Lone wolf](guides/lone-wolf/README.md) · 45 min | A card game with secret hands | Shuffling, dealing, revealing together |
| [Let your oven speak](guides/oven-speaks/README.md) · 10 min | A script that posts in a channel | Messages from outside |
| [Build a bot that listens](guides/coin-bot/README.md) · 20 min | A bot that answers `!coin` | Accounts, events, answers |

## Look something up

**Understand it**
[How it works](how-it-works.md) · [Safety and trust](safety.md) · [Limits](limits.md)

**What Sideband keeps**
[Data](data.md) · [Rules](rules.md) · [Rounds and time](rounds-and-time.md)

**What people see**
[Views](views.md) · [Controls](controls.md) · [Forms](forms.md) · [Scenes](scenes.md)

**In the chat**
[Commands and posts](commands-and-posts.md) · [Messages from outside](messages.md) · [Bots](bots.md)

**Making and sharing**
[Testing](testing.md) · [Sharing and updating](sharing.md) · [Working with an AI agent](ai-agents.md) · [When something goes wrong](problems.md)

**Short answers**
[Recipes](recipes.md)

## Get ready

You need Node 25 or newer, Rust and pnpm, and a copy of this repository. From its
top folder, start the test version of Sideband:

```bash
node experiments/sideband-apps/run.mjs
```

The first time takes a while. Two windows open, on a server that runs on your own
computer. Your real Sideband isn't touched. Leave them open, and make an app in a
second terminal:

```bash
node experiments/sideband-apps/sideband.mjs new my-app
```

Show it in Sideband while you change it. This one keeps running:

```bash
node experiments/sideband-apps/sideband.mjs dev my-app
```

When apps are released, that becomes `npx sideband new my-app`, with your normal
Sideband.
