# Sideband Apps: try it for real

A proof of concept on a throwaway branch, never merged. It is the real Sideband
server and desktop app with apps added, running on this computer only. It keeps
its own server, profiles and keys in `.local/`, so your real Sideband is not
touched.

## Start

From the top folder of the repository:

```bash
node experiments/sideband-apps/run.mjs
```

Two windows open on a server called App workshop: **Alex** (you, the owner) and
**Noah** (an ordinary member). `Ctrl+C`, or closing both windows, stops
everything. `--solo` opens only your window; `--fresh` starts over with an empty
server; `--no-build` skips building.

## Make an app

In a second terminal, also from the top folder of the repository (this needs Node 25 or newer):

```bash
node experiments/sideband-apps/sideband.mjs new my-app
```

```bash
node experiments/sideband-apps/sideband.mjs dev my-app
```

`dev` keeps running. The app appears in Alex's sidebar under **Making**. Change
`experiments/sideband-apps/my-apps/my-app/app.tsx`, save, and it updates there.
To have an AI agent write it, point the agent at the `AGENTS.md` in that folder.

- **Test room**: be any of four pretend people, see all four side by side, move
  the clock, and see exactly what each person's app is sent.
- **Post in a channel**: others can try it on their own, without installing.
- **Install**: every member gets it. Install again to update; the menu in the
  top right goes back a version or removes it.

`new my-app --from doodle` (or `krillion`, `roll`) starts from a finished
example. `check <name>` looks for mistakes, `play <name>` uses the app as four
people without a window, and `pack <name>` writes the `.sideband` file.

## What is where

| | |
|---|---|
| `docs/` | Guides that build something together, and the documentation. Start with [its README](docs/README.md) |
| `sdk/` | What an author uses: the types, the runner and the starter app |
| `examples/` | Dice (a command), Doodle (drawing together), Krillion (sealed answers) |
| `my-apps/` | Your apps. Not in git |
| `../../crates/ss-apps` | The rules: who may change and see what. Runs on the server and in the test room |

Checking the docs, from the top folder of the repository:

```bash
cargo build -p ss-apps --bins && node experiments/sideband-apps/docs/check/play.mjs && node experiments/sideband-apps/docs/check/docs.mjs
```

The first plays every guide as four people, and tries to cheat. The second builds
and draws every example, and checks quotes, links and messages.

## Not here yet

Apps connected from outside (bots), apps for only yourself, live cursors, sound,
members' photos inside scenes, talking about sealed answers, and a memory limit
for apps. Tested on macOS only. Nothing uses a macOS feature, but Windows and
Linux have not been tried. The screens have no approved design yet.
