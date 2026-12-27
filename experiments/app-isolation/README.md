# App isolation test

Throwaway test for [the app direction](../../docs/plan/notes/app-platform-direction.md#prove-these-first).
Can Sideband run app code written by anyone, inside the real packaged desktop
app, without that code getting out, hanging the app or eating its memory?

This is not product code. It is a patch that is applied, measured and removed.

**In short:** app code never got out on macOS, Windows or Linux. Voice needs
higher priority for Sideband's own network threads on macOS and Windows, and a
limit on how many apps work at once. Stopping an app can take 2 to 3.5 seconds.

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
- Intel Macs, so Sideband runs no apps there. macOS 13 and 14 are no longer supported.
  macOS 15 and 26, Windows and Linux were tested
  [on 25 December](#results-on-other-systems--25-december-2026). WebKit changes with macOS, and
  [an open WebKit report](https://bugs.webkit.org/show_bug.cgi?id=328618)
  describes stuck JavaScript that doesn't stop in Safari 27.0.1. We didn't
  see that here.
- A deliberate attack on the browser engine itself. A worker shares a process
  with Sideband's page, so an engine flaw could cross over.
- A signed release build. This one used faster compile settings.
- WebTransport, anywhere, and remote fonts except on Windows. They failed even
  without protection, so that result proves nothing. The starter script removes both.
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
  `USER_INTERACTIVE` class when they start. [Windows needs its own way](#protecting-voice-on-windows),
  and Linux needed nothing.
- **Also limit how many apps may work at once.** It protects older computers
  with fewer cores. `navigator.hardwareConcurrency` can't set that limit: it
  said 8 on this Mac with 14 cores. Read the number in native code.

What this doesn't show:

- **The microphone.** It stayed closed here. [It was open on 27 December](#with-the-microphone-open--27-december-2026).
- **Lost packets with 8 or more stuck apps.** The test users ran on the same Mac
  and fell behind too, so the "lost" columns prove nothing there. A second
  computer would settle it.
- A signed release build.

A run with silent audio showed no delay on this Mac, for reasons we don't know.
Two later runs with the speakers did, at 80 and 90 ms, and one with the fix
stayed at 4 ms.

## Results on other systems · 25 December 2026

GitHub's test computers, with silent audio because they have no speakers. macOS
has 3 cores there, Windows Server 2025 and Ubuntu 24.04 have 4.

| Question | macOS 15 and 26 | Windows | Linux |
|---|---|---|---|
| Can app code get out? | **No** | **No** | **No** |
| Without protection, how many ways out? | 8 | 8 | 8 |
| Do harmful layouts get through? | **No**, 16 of 16 refused | **No**, 16 of 16 refused | **No**, 16 of 16 refused |
| Does a stuck app stop? | **Yes**, 76 of 76 on each | **Yes**, 76 of 76 | **Yes**, 76 of 76 |
| How long does stopping take? | Usually 0.2 to 0.6 s, slowest 2.0 s | **2.2 to 3.0 s** | Usually 0.2 to 0.8 s, slowest 3.4 s |
| Longest freeze of the page with 20 live cards | 0.03 s on 15, 0.32 s on 26 | 0.02 s | 0.14 s |
| Does memory come back? | Not measured well, see below | **Yes** | **Yes** |
| Latest network thread, with a stuck app on every core or more | 51 to 90 ms | **Up to 6.6 s** | 8 ms |
| The same with the fix | 3 to 11 ms | 18 ms | Not needed |

- **Windows waits 2 seconds before it stops an app.** Its web view is Chromium,
  which [waits that long](https://source.chromium.org/chromium/chromium/src/+/main:third_party/blink/renderer/core/workers/worker_thread.cc)
  before it forces a worker to end. The goal was 2 seconds in all, so Windows
  misses it. Linux and macOS 15 miss it for runaway recursion only.
- **An app keeps taking memory while it is being stopped.** On Windows, an app
  stopped at 1 GB extra reached 2.8 GB. The limit must leave room for that.
- **Apps that restart in a loop pile up on Windows**, because each one runs for
  2 more seconds. Sideband must not start an app again before the old one is gone.
- **Two names are left over on Windows,** `TEMPORARY` and `PERSISTENT`. They are
  the numbers 0 and 1 and can't be removed. They give an app nothing.

### Protecting voice on Windows

Three runs of each, mixed together, with a longer wait between cases. These are
the latest that Sideband's network threads ran, in milliseconds.

| Sideband's network threads have | 4 stuck | 8 stuck | 14 stuck | 10 stuck, restarting |
|---|---|---|---|---|
| Normal priority, as today | 29 to 32 | 30 to 1,549 | 37 to 6,635 | 2,062 to 2,076 |
| `THREAD_PRIORITY_HIGHEST` | 29 to 30 | 29 to 61 | 27 to 5,481 | 35 to 392 |
| **`THREAD_PRIORITY_TIME_CRITICAL`** | 14 to 17 | 15 to 16 | 15 to 18 | 15 to 16 |
| The audio class, "Pro Audio" | 15 | 14 to 17 | 16 | 15 to 16 |

Use `THREAD_PRIORITY_TIME_CRITICAL`. It did as well as the audio class, and it
leaves that class to the threads that play and record sound.

**Some voice packets are still lost.** With 4 or more stuck apps on 4 cores,
Sideband missed 36 packets or more in each case, with or without the fix, even
when the separate listener missed none. We don't know why. With 1 or 2 stuck
apps it missed none, so the limit on working apps matters as much as the fix.

### The fix in Sideband

Sideband now starts its network threads this way, in `network_threads.rs`. Unlike
the test's version, it leaves the threads for slow work, such as saving files,
at normal priority. One run of each on the first Mac, with the speakers:

| Latest network thread | Without the fix | With it |
|---|---|---|
| 14 stuck apps | 146 ms | 2 ms |
| 10 stuck apps, restarting | 57 ms | 3 ms |
| 14 other busy programs, no apps | 9 ms | 3 ms |
| 14 other busy programs and 14 stuck apps | 122 ms | 3 ms |

Other busy programs alone did no harm here, so on a Mac the fix matters for app
code. Windows 11 was the same with up to 14 stuck apps, [see below](#results-on-windows-11--26-december-2026).

What this doesn't show:

- **Memory on macOS 15 and 26.** The test app was set too small there, so one of
  the two memory checks never reached its limit.
- Real speakers on these systems, and an open microphone there.

## Results on Windows 11 · 26 December 2026

One ordinary computer: Windows 11 Pro 26H2, Core i7-13700K with 24 logical
processors, 32 GB, WebView2 159. Real speakers at volume zero, microphone closed.

| Question | Result |
|---|---|
| Can app code get out? | **No.** Without protection it got out the same 8 ways |
| Do harmful layouts get through? | **No**, 16 of 16 refused, the slowest in 22 ms |
| Does a stuck app stop? | **Yes**, 76 of 76, usually in 2.3 s, slowest 2.5 s |
| Longest freeze of the page with 20 live cards | 0.02 s |
| Memory of an app stopped at 1 GB extra | Reached 2.9 GB extra, and all of it came back |

Voice, in four runs with the fix and four without. One of each four also ran 24
other busy programs.

| While running | Silent gaps in each run, with the fix | Without it | Latest network thread, with the fix | Without it |
|---|---|---|---|---|
| 1 to 14 stuck apps | 0 | 0 | 16 ms | 17 ms |
| **24 stuck apps, one for every logical processor** | **1 to 5** | **1 to 2** | 17 ms | 31 ms |
| 10 stuck apps, restarting | 0 to 1 | 0 to 2 | 17 ms | 17 to 81 ms |

- **The limit on working apps is what protects voice here.** With an app on every
  logical processor, the thread that mixes sound also ran 22 to 35 ms late, and
  the fix doesn't change that. With up to 14 there was no gap and no lost packet,
  even beside 24 other busy programs. Nothing between 14 and 24 was tried.
- **The fix still helps,** mostly when apps restart in a loop. Restarting apps
  pile up, because each one runs for 2 more seconds. The one gap with the fix
  came with the 24 other programs.
- **Lost packets with 24 stuck apps are real at least once.** In one run with the
  fix, Sideband missed 52 packets while the separate listener missed none. In the
  other runs the test users fell behind too, so those losses prove nothing.
- **About 15 ms is the resting value on this computer,** with nothing running.

One computer and one evening. Other programs were open, and nobody checked that
the 24 busy programs filled the processor.

## Limits in the real runner · 26 December 2026

**Replaced the same day** by [the hidden page](#limits-on-the-hidden-page--26-december-2026),
because of what happened on Windows below. Apps still ran in Sideband's own window
here. Measured in a packaged build on the first Mac, where four may work at once.

| Question | Result |
|---|---|
| When does a stuck app stop? | After 1.1 s, or 1.2 s with the window hidden. 8 kinds, each once per state |
| Is it really gone when its lock is? | **Yes.** The page used no processor time afterwards, except once: 0.4 of a core with the window hidden |
| How long does ending take? | Under 0.5 s. With the window hidden, up to 0.9 s, and 2.5 s for runaway recursion |
| Does an ordinary app get stopped? | **No.** Starting took 9 ms at most and a large view 4 ms, 1,805 times beside 28 busy programs |
| How much can a hog take before it stops? | 0.5 to 1 GB for lists, objects and texts, up to 3 GB for raw buffers |
| Four hogs at once? | 3.2 GB for raw buffers, 1.5 GB for lists |
| Memory taken bit by bit, 30 MB in each of 120 quick answers? | Never more than 1.3 GB, and nobody was stopped |

- **The first hog of raw buffers leaves 2 GB behind.** WebKit keeps it for reuse until
  the next hog ends, and then gives it all back. It happened in each of three starts
  of Sideband that were followed for longer. It doesn't grow.
- **Looking every 100 ms was too slow.** The fastest hog then took 4 GB.

**On the Windows 11 computer, Sideband's whole window crashed**, in both of its voice
runs, while apps that loop in promises were stopped and replaced. One of the two crash
reports said that V8 was out of memory. Everything on a page shares about 4 GB of it, and
Windows lets a stopped worker run for 2 more seconds. The other limits held there: 16
stuck apps stopped after 1.3 s, and no ordinary app was stopped by mistake. Four hogs of
raw buffers took 13 GB. Chromium on the Mac crashed the same way with four hogs, and one
alone took 3.9 GB.

## Limits on the hidden page · 26 December 2026

[The limits in Sideband itself](../../docs/plan/07-sideband-apps.md#limits-for-apps), with all
apps on a hidden page that has its own process. Sideband ends that process when an app
is over a limit. Packaged builds on the first Mac, and in CI on Windows Server 2025 and
Ubuntu 24.04. Then, on 27 December, on the Windows 11 computer where the first version
crashed (24 cores, 32 GB). Four apps may work at once on the Mac and that computer, and
two in CI.

| Question | Mac | Windows 11 | Windows, CI | Linux, CI |
|---|---|---|---|---|
| When does a stuck app stop? 8 kinds, with the window shown and hidden | 1.1 s, hidden up to 1.8 s | 1.3 s, and 1.8 s for promises | 1.2 to 1.3 s | 1.1 s |
| When is it really gone? | 1.1 to 1.2 s | 0.9 to 1.4 s | 1.2 to 1.3 s | 1.1 s |
| How soon does the next app answer, new page included? | 0.01 s, hidden up to 0.2 s | 0.05 s | 0.1 s | 0.1 s |
| Was an ordinary app ever stopped? | No, 3,161 runs | No, 289 runs | No, 195 runs | No, 317 runs |
| Most memory with one hog, six kinds | 1 GB | 0.9 GB | 0.7 GB | 0.6 GB |
| Most memory with four at once, five kinds | 1.4 GB | 1 GB | 1 GB | 0.6 GB |
| Memory taken bit by bit, 30 MB in each of 120 quick answers | 0.5 GB, nobody stopped | 0.5 GB, nobody stopped | 0.5 GB, nobody stopped | 0.5 GB, nobody stopped |
| Did a request get out? No app tried here, [see below](#every-attack-on-the-finished-version--27-december-2026) | No | No | No | No |

Memory was read every 5 ms. On Linux it is what came on top of an empty page, which
uses 175 MB there, shared parts included. An empty page uses 12 to 26 MB on the Mac and
20 MB on Windows.

- **Sideband's own window kept working in every run**, on all three systems. On the
  Windows 11 computer there was no crash report either.
- **An app that did nothing wrong only waits.** Beside three stuck apps on the Mac, one
  answer took 0.07 s at most. With two places in CI, both taken, it waited until those
  apps had been stopped. The worst case was four hostile apps that all started at once
  on Windows: everyone else waited up to 7 s, once.
- **After a rest, the page still works.** An app that nobody had used for 100 s, with the
  window hidden, answered in 0.2 s on the Mac and at once in CI.
- **Closing Sideband's window still quits**, if that is how it is set.

### During voice

Two rounds each, with the worst that the limits allow: apps that are stuck, loop in
promises, flood Sideband with large views, or take memory, always replaced by new ones.

| Where | Result |
|---|---|
| Mac | **No gaps, nothing lost.** The control, which pauses Sideband on purpose, gave 5 gaps each time |
| Windows 11 | **No gaps, nothing lost.** The control gave 6 and 5 gaps |
| Windows, CI | No loss in 8 of 10 cases, and the control lost sound each time. Both cases with memory full of objects lost some, but the listener fell behind there too, so they prove nothing |
| Linux, CI | **Nothing lost.** The control lost sound each time |

CI has no speakers, so there the test sees lost and late sound but no gaps.

### What each system taught us

- **Windows:** asking WebView2 which process runs the page needs a newer WebView2 than
  Sideband does. Where that is missing, no app runs.
- **Linux:** windows share one source of files unless they have their own data folder. The
  hidden page first got the worker without its policy, and refused to run any app.
- **Linux:** a window whose process was just ended can't load anything for a while, so
  Sideband opens a new one. Before it did, every new page took 4 seconds.
- **Memory of apps that have ended can stay for a while** when the computer is busy. In CI
  that once filled the limit, and the page was replaced. Nobody was stopped, and one
  start took 0.6 s.

**Large views use memory in Sideband's own window.** On the Windows 11 computer it grew to
about 0.6 GB while 10 apps flooded it with views of 2,400 rows, and fell back some seconds
later. These limits only cover the hidden page. A view can have 5,000 parts and 256 KB at
most, but nothing limits how often an app sends one. That is needed before apps are drawn.

### With the microphone open · 27 December 2026

Four rounds on the first Mac, with macOS 27.0.1 and its built-in microphone open. Six
people talked, and Sideband sent what the microphone heard to a server on the same Mac.
Only numbers were kept. Two rounds ran as Sideband ships. Two also removed echo and noise
and evened out the volume, which is the most work Sideband's own sound cleaning can do.

| While running, for 8 seconds or more in each round | Longest wait for the microphone | Sound missing from it | Gaps in playback |
|---|---|---|---|
| Nothing | 13 ms | None | 0 |
| Stuck apps, always more waiting | 11 ms | None | 0 |
| Apps that loop in promises | 11 ms | None | 0 |
| 10 apps flooding with large views | 11 ms | None | 0 |
| Apps that take memory, over and over | 11 ms | None | 0 |
| Apps that fill memory with objects | 11 ms | None | 0 |
| Control: Sideband paused 5 times for 150 ms | **171 ms** | **0.8 s** | **9 or 10** |

The microphone gives sound every 10 ms, so 11 ms is as good as it gets. The control shows
that the test notices missing sound.

- **Cleaning the sound kept up.** No step took more than 0.3 ms of the 10 ms it has.
- **A few packets came too late in three rounds.** At most 2 of the microphone's 424 to 700
  packets were lost in any case with apps. The first round, right after a build, lost up
  to 36 of other people's packets, and 27 of them with no app running. The separate listener
  lost packets in the same cases, so this doesn't show that apps caused it. The last
  round lost nothing.

Not measured: macOS 13, an open microphone on Windows and Linux, a Bluetooth headset, and
Apple's own voice processing.

### Every attack on the finished version · 27 December 2026

The runs above measured the limits, but no app in them tried to get out. These did, in the
packaged app, against each layer. Everything ran on the first Mac, and in CI on macOS 15.8,
macOS 26.7, Windows Server 2025 and Ubuntu 24.04. The CI Macs have 3 cores, so only one app
may work at once there. Windows and Linux have 4 cores, so two may.

| Question | macOS 27 | macOS 15 | macOS 26 | Windows, CI | Linux, CI |
|---|---|---|---|---|---|
| Without protection, how many ways out? | 8 | 8 | 8 | 8 | 8 |
| With the policy alone, on the hidden page? | None | None | None | None | None |
| From a real app, which tried 21 things? | None | None | None | None | None |
| Harmful views refused, and the good one accepted? | 9 of 9 | 9 of 9 | 9 of 9 | 9 of 9 | 9 of 9 |
| Stuck apps that stopped, 8 kinds | 24 of 24 | 40 of 40 | 40 of 40 | 40 of 40 | 40 of 40 |
| Slowest stop | 1.8 s | 1.2 s | 2.2 s | 1.3 s | 1.1 s |

With the policy alone, a worker could still open local storage, send messages to other pages and
compile WebAssembly. The starter script removes those, and a real app couldn't use them.

The limits, on the two that had only seen the first test:

| Question | macOS 15 | macOS 26 |
|---|---|---|
| Was an ordinary app ever stopped? | No, 267 runs | No, 341 runs |
| Most memory with one hog, six kinds | 0.6 GB | 0.6 GB |
| Most memory with four at once, five kinds | 0.7 GB | 0.8 GB |
| Memory taken bit by bit, 30 MB in each of 120 quick answers | 0.5 GB, nobody stopped | 0.6 GB, nobody stopped |
| How soon did an app answer after a rest of 100 s, hidden? | 0.01 s | 0.01 s |
| Longest wait behind three stuck apps | 3.9 s | 3.7 s |

**With 3 cores, others wait longer.** Only one app works at a time there, so an ordinary app waits
until each stuck one before it has had its second.

**Voice on the CI Macs is not settled.** With stuck apps, three of four cases lost nothing. In
the fourth, on macOS 26, Sideband lost 12 packets and the separate listener 17. The other cases
lost up to 16 packets on macOS 15 and 152 on macOS 26, mostly when the listener lost some too.
Twice on macOS 26, Sideband lost 12 while the listener lost 1. With nothing running, none were
lost. Sideband's own network and sound threads were never more than about 20 ms late. The server, six
people talking and the listener share those 3 cores with the apps, so this can't show who was
late. A real Mac with few cores would. Linux lost nothing. Windows lost packets only with memory
full of objects, as before.

## Run it again on a Mac

It uses its own identity and data folder, so a real Sideband profile is
untouched. Keep the screen unlocked, or the drawing numbers mean nothing.
Start from the repository root, with a clean `apps/desktop`, at commit `9d9a688e`.
Later versions have the [real runner](../../docs/plan/07-sideband-apps.md#running-app-code),
and both would open the main window, so this test doesn't work there.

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
each round. Sideband now ships with the fix, so add `boost=none` to see how it was
before. `busy=14` also runs 14 other programs that never rest. The microphone stays closed.

```bash
cargo build --release -p ss-server -p ss-cli
```

```bash
python3 experiments/app-isolation/voice.py /tmp/app-voice 1
```

Other phases are `frames`, `hang`, `bigint`, `guarded`, `unguarded` and `repeat`. `hang`
takes about three minutes. The `bigint` case replaces one that didn't work in
the first `hang` run.

### Measure the limits in Sideband itself

This works on the current version. It needs a clean checkout, and builds the test app
from it:

```bash
python3 experiments/app-isolation/limits.py
```

```bash
cd apps/desktop && pnpm install && pnpm tauri build --bundles app --config ../../target/limits.json
```

```bash
python3 experiments/app-isolation/drive.py results.jsonl limits 120
```

The other phases are `escape`, which tries every way out, `stuck`, `rest`, which takes over
two minutes, and `close`. `voice.py` now
runs the new cases, and needs the server and test users as above. Add `mic=plain` to open
the microphone, or `mic=cleaned` to remove echo and noise too. The test waits up to five
minutes for you to allow it. To undo it, restore the
changed files and remove `spike.rs`, `src/spike`, `public/app-worker` and
`public/spike-open` in `apps/desktop`.

### On Windows and Linux

Build with `--no-bundle` in place of `--bundles app`. Set `SPIKE_SILENT=1` if the
computer has no speakers. On Linux without a screen, put
`dbus-run-session -- xvfb-run -a` in front of `python3`.

`SPIKE_SHORT=1` runs only the voice cases that matter for the fix. On Windows,
`boost=high`, `boost=critical` and `boost=audio` are the three that were compared.
The CI setup is in
commit `3b17ceac`, in `.github/workflows/app-isolation.yml`.

### Undo it

```bash
git apply -R experiments/app-isolation/test.patch
```
