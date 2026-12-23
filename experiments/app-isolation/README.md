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

- **Voice.** A native 10 ms timer never ran more than 17 ms late, which is
  encouraging. No real voice session ran at the same time.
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

Other phases are `frames`, `hang`, `bigint`, `guarded`, `unguarded` and `repeat`. `hang`
takes about three minutes. The `bigint` case replaces one that didn't work in
the first `hang` run.

Undo it with:

```bash
git apply -R experiments/app-isolation/test.patch
```
