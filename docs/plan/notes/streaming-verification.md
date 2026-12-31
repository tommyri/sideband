# Screen sharing verification

Use the same revision on the desktop and relay. The [media protocol](../02-protocol.md)
defines the new demand and receiver fields. A publisher starts with both lanes
idle, so deploying only the desktop to a relay that lacks these fields cannot
exercise this path.

## Reproduce the header delay

```sh
cargo test --locked --workspace --test loopback measure_overtaking -- --ignored --nocapture
cargo test --locked --workspace --test video_streams
```

The timing test opens two unidirectional streams on a local QUIC connection.
The first stream waits 200 ms before sending its header or completing a
one-byte prefix, alternating on each iteration. The second can immediately
deliver a one-byte frame. The test times the second write through the marker
read, verifies both markers and repeats 30 times per reader. The serial arm
calls `GroupReader::accept` directly. The concurrent arm calls the production
`IncomingGroups` reader. No relay hooks are needed.

| Reader | Median for the second frame | p95 |
| --- | ---: | ---: |
| Serial | 202.343 ms | 205.933 ms |
| Concurrent | 0.306 ms | 2.354 ms |

Three runs on macOS yielded 90 observations per reader. The table uses the
median and nearest-rank p95 of the pooled measurements. Median delay for
the unblocked stream fell by a factor of 661, and p95 by a factor of 87.
These runs include normal host load from other tests. The fixture excludes
authentication, screen capture, encoding, relay transit, decoding and display. Run the paired test on an otherwise idle
machine before comparing tails. The regular suite checks ordering without
a timing threshold by withholding the first header until the second arrives.
It also exhausts all 16 reader slots and checks recovery after timeout.

## Media and presentation

```sh
cargo test --locked --release -p ss-video --lib -- --ignored --skip source:: --nocapture --test-threads=1
cargo run --locked -p sideband-desktop --example viewer_smoke
```

The first command exercises opt-in synthetic hardware tests on macOS.
The second opens a temporary native viewer with generated pictures. Neither
requires a shared desktop, camera or microphone. Both runs of the nine
hardware tests passed. The native viewer completed 290 input frames and
checked that repeating the same revision and overlay skips submission.
Input count does not establish the number of physically visible frames.

| VideoToolbox motion clip, two encoders | 1080p60 p95 | 1440p60 p95 |
| --- | ---: | ---: |
| Initial run | 13.76 ms | 11.22 ms |
| Rebased build during the workspace suite | 29.51 ms | 23.03 ms |
| Rebased build after the suite finished | 10.47 ms | 21.12 ms |

All runs produced 600 full and 150 low pictures per clip, driven without
pacing. A 60 fps frame has 16.67 ms. Counts alone would have missed the
overruns. The device-local recommendation considers the fraction of frames
that missed their deadlines over a busy ten-second window. Manual presets
stay available. These samples do not qualify a machine for gaming.

The regular encoder suite tests 1,800 idle inputs, a return to an IDR,
a second idle interval with no byte growth and a reduced cadence. A software
encoder test holds back one picture across an idle interval. The first output
on wake is discarded and the new keyframe starts playback on the next call.
Both lanes also reject pre-idle keyframes even if their timestamps round to
the same transport tick as a fresh picture. Repeat the stop-watching and
watch-again sequence with a real Windows Media Foundation encoder.

The relay suite tests low-only recovery without any full frames to trigger
the probe, a second upgrade waiting its turn and another viewer retaining
full video. A viewer regression holds a repair acknowledgement while three
synthetic pictures advance, then drops the waiter and checks the old reply
cannot complete. A synthetic encoder counter cannot establish savings on a
real share with control traffic and shared sound.

## Interpreting diagnostics

- `startupMs` starts at Watch, or at the latest route or visibility restart.
  Admission includes decoder preparation. A header can reach the subscription
  before admission completes. The first repair time records a viewer retry.
  The relay's initial admission request happens on the server.
- `submitted` counts distinct scheduled pictures successfully handed to a
  surface. `motion` is the third such submission with gaps no larger than
  250 ms. A static source can produce repeated content.
- `stalledMs` sums completed inter-submission gaps beyond 250 ms.
  `longestGapMs` includes the entire longest completed gap. Surface availability
  cannot prove visibility. Check terminal stalls, intentional occlusion and
  actual moving pixels with an external observer.
- Header peak and timeout counts are connection-wide. Receiver samples carry
  local deltas and the active media ID. Volume, mute, ducking and deafen
  choices stay local.
- The relay exposes per-rendition bytes, bytes offered to probes, maximum
  observed dequeue age, deadline expirations, overflow and cancellation
  counters through `Server::stream_stats`. A queue overflow can also cause a
  cancellation. Do not sum those counters to count distinct failures.

## Installed checks still required

Keep the [screen-sharing acceptance matrix](../tasks/ACCEPTANCE.md#screen-share)
open until measured on each target. Start with a Windows gaming sender, a
focused viewer and a separate healthy viewer. Impair only one receiver at
600 kb/s with 2% loss. Check startup, downshift, recovery, queued voice, game
frame times, physical A/V skew and picture clearing across pause, source
replacement and permission loss. Repeat on Apple Silicon, X11 and Wayland,
then through the deployment relay.

Repeat the 600 kb/s, 2% loss test with only one encoder available. With a
healthy sender uplink, one slow viewer must not reduce the shared target for
the healthy viewer. There is no lower rendition for the slow viewer. Record
that viewer’s stalls, resets, delivered frame rate and time to recover after
removing the limit. Then constrain both viewers and verify that sustained
congestion lowers the target and that recovery is gradual. Check upstream
congestion separately because it can lower the target regardless of viewer
feedback.

Test alternate codecs, another rendition or native surface sharing only
when a measured bottleneck justifies their cost.
