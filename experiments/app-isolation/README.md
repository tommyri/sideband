# App isolation test

Throwaway test for [the app direction](../../docs/plan/notes/app-platform-direction.md#prove-these-first).
Can Sideband run app code written by anyone, inside the real packaged desktop
app, without that code getting out, hanging the app or eating its memory?

This is not product code. It is a patch that is applied, measured and removed.

## Results · 22 December 2026

macOS 27.0.1, 14 cores, 48 GB, Tauri 2.12.7. One Mac, one day.

| Question | Result |
|---|---|
| Can app code reach the network, Sideband's commands or its files? | **No.** Every attempt was blocked and a listener saw no request |
| Would we notice if it could? | **Yes.** The same attempts without protection reached the listener eight ways |
| Can app code get removed features back? | **No.** Only plain JavaScript was left |
| Do harmful layouts get through? | **No.** 16 of 16 refused in 5 ms or less, and the good one was accepted |
| Does a stuck app stop? | **Yes.** 76 of 76, slowest 1.3 s, usually 0.2 s |
| Does a stuck app disturb the others? | **No.** Another app still answered in about 1 ms |
| Are 20 live cards smooth? | **Yes.** About 60 frames a second, updates about 1 ms, 174 MB extra |
| Can an app animate? | **Yes, up to 400 shapes** at 60 pictures a second, sending a new picture every frame. 1,000 shapes hit this test's own size limit, so more wasn't measured |
| Does memory come back? | **Yes,** within 1.5 s of stopping, six times in a row |
| Is there a built-in memory limit? | **No.** An app took 6 GB unchallenged. Sideband must set one |

The stuck apps were endless loops, caught errors, a slow text pattern, sorting,
huge numbers, large text output, endless promises and runaway recursion.

### What made it safe

Both layers are needed. The policy alone still allowed local storage and
messages to other windows.

1. **A policy on the worker's own file.** It allows that app's one script and
   nothing else: `default-src 'none'; script-src <that file>; worker-src 'none'`.
   Tauri doesn't add this. `on_web_resource_request` can, and it can also serve
   app code from memory, so apps don't need to be part of the build.
2. **A small starter script** that removes everything except the language, then
   loads the app. It also copies and limits what the app returns.

The page then checks each layout against a list of known elements.

### What to watch

- **Development mode has no policy.** Files come from Vite, so Tauri's hook never
  runs. Vite must send the same header, or authors get a different sandbox from
  their users.
- **Allow one file, not `'self'`.** With `'self'`, an app could load other
  scripts that ship inside Sideband.
- **Measure memory two ways.** The number that `ps` reports stayed high after an
  app stopped, while macOS's charged figure fell at once. The charged figure
  also missed some repeated hogs, so a limit can't rely on either alone.
- **A covered or locked window slows apps down.** macOS pauses page timers, so
  deadlines must be measured in Sideband's native code.

### Not tested

- **Voice.** Tested on 25 December. [See below](#results-during-voice--25-december-2026).
- macOS 13 to 26, Intel Macs, Windows and Linux. WebKit changes with macOS, and
  [an open WebKit report](https://bugs.webkit.org/show_bug.cgi?id=328618)
  describes stuck JavaScript that doesn't stop in Safari 27.0.1. We didn't
  see that here.
- A deliberate attack on the browser engine itself. A worker shares a process
  with Sideband's page, so an engine flaw could cross over.
- A signed release build. This one used faster compile settings.
- WebTransport and remote fonts. They failed even without protection, so that
  result proves nothing. The starter script removes both.
- Speed and stuck apps under the final one-file policy. Those runs used the
  slightly wider `'self'` policy.

## Results during voice · 25 December 2026

Same Mac, in a real voice room with six people talking. Sideband played them
through the speakers and sent a tone out at the same time.

| While running | Playback stutters | Latest that Sideband's network threads ran |
|---|---|---|
| Nothing | 0 | 9 to 12 ms |
| 20 live cards | 0 | 5 to 13 ms |
| 1, 2 or 4 stuck apps | 0 | 25 ms |
| 8 stuck apps | 0 | 22 ms |
| **14 stuck apps, one for every core** | 0 | **144 to 169 ms** |
| 14 stuck apps, with the fix below | 0 | 3 ms |
| 10 apps flooding the page with the largest views | 0 | 6 ms |
| An app taking 6 GB | 0 | 9 ms |
| 10 stuck apps starting and stopping, over and over | 0 | 14 to 45 ms |
| Control: Sideband paused 5 times for 150 ms | **5** | 161 to 167 ms |

The slowest moment in each of two runs as Sideband ships, and in one run with
the fix. Voice buffers 40 ms here, so a longer wait can be heard.

- **Playing and mixing sound never suffered.** That thread has real-time
  priority, and the system runs it before app code.
- **The threads that carry voice packets can starve.** They have normal
  priority, the same as app code. One stuck app is harmless. One on every core
  is not.
- **The fix is small.** On macOS, give Sideband's own network threads the
  `USER_INTERACTIVE` class when they start. Windows and Linux need their own
  way to do this, and it isn't tested there.
- **Also limit how many apps may work at once.** It protects older computers
  with fewer cores. `navigator.hardwareConcurrency` can't set that limit: it
  said 8 on this Mac with 14 cores. Read the number in native code.

What this doesn't show:

- **The microphone.** It stayed closed, so recording wasn't tested.
- **Lost packets with 8 or more stuck apps.** The test users ran on the same Mac
  and fell behind too, so the "lost" columns prove nothing there. A second
  computer would settle it.
- A signed release build, and any other system.

## Run it again

It uses its own identity and data folder, so a real Sideband profile is
untouched. Keep the screen unlocked, or the drawing numbers mean nothing.
Start from the repository root, with a clean `apps/desktop`.

```bash
git apply experiments/app-isolation/test.patch
```

```bash
cd apps/desktop && pnpm install && pnpm tauri build --bundles app --config ../../experiments/app-isolation/tauri.isolation.json
```

```bash
python3 experiments/app-isolation/drive.py results.jsonl probes,trees,load 120
```

The voice test also needs a server and test users. It takes about two minutes for
each round. Add `boost` to try the fix.

```bash
cargo build --release -p ss-server -p ss-cli
```

```bash
python3 experiments/app-isolation/voice.py /tmp/app-voice 1
```

Other phases are `frames`, `hang`, `bigint`, `guarded`, `unguarded` and `repeat`. `hang`
takes about three minutes. The `bigint` case replaces one that didn't work in
the first `hang` run.

Undo it with:

```bash
git apply -R experiments/app-isolation/test.patch
```
