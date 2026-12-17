# T-197 — Gaming presets and live quality changes

Status: awaiting-acceptance
Phase: 5
Priority: P0
Size: M
Depends on: T-074, T-157, T-159
Paths: `crates/ss-video/`, `crates/ss-client-core/`, `crates/ss-proto/`, `crates/ss-server/src/media/`, `crates/ss-server/tests/`, `experiments/livekit-spike/`, `apps/desktop/`, `docs/`

## Goal

Give sharers a choice between smooth motion and readable detail. Let a
viewer on a slower link cap their own quality.

## Implementation

1. Review picker, live controls and health feedback in FigCraft. Offer
   720p30, 1080p30, 1080p60, 1440p30 and 1440p60 where supported. Recommend
   a preset based on source, encoder and measured uplink. Keep manual choice.
2. Reconfigure the encoder at a decodable boundary without losing viewers.
   Keep the last working setup on failure. Preserve voice and any app audio.
3. Reuse adaptive quality and viewer caps. Show actual quality and reasons
   for reductions. Offer only levels the publisher can provide. Expose caps
   to [T-200](T-200-multi-stream.md) for smaller players.

## Acceptance criteria

- [x] Check unsupported hardware, downsizing, bandwidth changes and failed
      reconfiguration. Only successful choices persist per server.
- [x] Verify independent limits on a two-rendition track. A viewer can
      resume with Data saver already active while another stays on full.
- [x] Keep two viewers subscribed through a publisher change. Exercise
      automatic reduction and recovery and validate an encoder change.
- [x] Exercise desktop and compact controls including keyboard handling,
      failed changes, measured playback and zoomed picker layout.
- [ ] Record actual frame rate, drops, voice and shared sound continuity,
      CPU/GPU and latency on a moving game and a static desktop.

## Notes from implementation

17 December 2026 · The maintainer approved the five sender presets,
live controls and the three playback choices. The approved frames and
interaction boards are now on the themed pages. The audio capture work
in [T-196](T-196-screen-share-audio.md) and its desktop controls in
[T-198](T-198-stream-playback.md) remain separate.

The picker probes each encoder with generated frames off the UI thread.
It uses the source size and an estimate from the QUIC send window and
round-trip time after sufficient traffic. This is an estimate of the
current path and can change with traffic. The desktop keeps sustained encoder
observations in memory. It saves only the successful preset and cursor
setting locally for that server. Every share requires selecting a source.

A quality change opens a new full encoder while the original continues.
The sender verifies the first keyframe locally at the requested dimensions,
updates the existing publication and sends the keyframe in the next
group. It keeps the original capture grant, low encoder, voice connection
and 48 kHz timeline. If validation or the update fails, it retains the old
preset. If a new picture takes longer than five seconds to arrive, the
sender abandons the change before sending any update. Stop and permission
loss cancel pending work. A lost transport ends the share. The receiver reads
the current codec at group boundaries and reports decoded height and
presented FPS. The live dock shows recent sender FPS and throughput.

### Decisions and verification

Use the recommendation for the first share. Keep a successful manual
choice on this device per server. Source selection stays explicit. Prefer
full quality tolerates an isolated queue or reset. A second within two
seconds allows the relay to reduce quality for that viewer. Auto responds
to the first sustained congestion signal. Both retry once the link settles.

The video library adds 2560 × 1440 at 30 and 60 FPS. Initial ceilings
are 8 and 16 Mb/s. Both require hardware. The recommendation considers
the source dimensions and available presets, leaves 20% of a measured
upload estimate for other traffic and favors motion at the same cost.
Without an estimate it uses a 4 Mb/s budget. The desktop offers all
five presets and explains unsupported choices.

Both 1440p presets produced a decodable first keyframe at the requested
dimensions on this Mac. The following release build test used VideoToolbox
and 600 generated I420 frames per scene, submitted as fast as possible.
Each active lower stream produced all 150 expected frames. The full
encoder produced all 600 frames even when it took longer than ten seconds.

| Full target | Scene | 360p15 active | Full frames/s | 95th percentile encode time |
|---|---|---|---:|---:|
| 1440p60 | Motion | No | 49.3 | 28.3 ms |
| 1440p60 | Motion | Yes | 45.4 | 33.4 ms |
| 1440p60 | Static | Yes | 53.4 | 28.8 ms |
| 1080p60 | Motion | Yes | 96.5 | 19.5 ms |

This measures encoding throughput on one machine. Native capture surfaces,
game load, networking, voice and end-to-end latency still need live checks.
The recommendation now excludes 1440p60 until a sustained measurement
reaches 60 FPS. A known shortfall also excludes any other preset from
recommendations. Manual selection remains available on supported hardware.
A release test on this Mac also switched from 1080p60 to 1440p30
while preserving the 360p15 encoder and the capture clock. The native
decoder confirmed the new keyframe. A separate test discarded a staged
encoder and verified that the original kept encoding.

Run the startup and throughput checks on a machine with two hardware sessions.

```sh
cargo test --release -p ss-video --lib live_hardware_change -- --ignored
cargo test --release -p ss-video --lib quad_hd_ -- --ignored --nocapture --test-threads=1
```

Client core exposes Auto, Prefer full quality and Data saver for each
subscription. It
reads the actual lower rendition and rejects Data saver if none exists.
The viewer sends limits with the initial subscription or resume request.
This removes a window where a full group could arrive before a separate
limit command. An active viewer still changes limits without resubscribing.

All 13 local QUIC relay tests passed. One viewer received 360p15 before
and after a pause while the other continued at 1080p30. Choosing Auto
while hidden kept the viewer paused and restored full video on resume.
The tests also checked invalid limits, retained both viewers during
a live metadata change, and rejected foreign updates and changes to the
app-audio flag.

All 702 desktop unit tests passed. Eight browser scenarios exercised the
picker, a failed and successful change, viewer preferences and navigation
using a simulated native bridge. Compared the running controls with the
approved frames at 1440 and 760 pixels wide and checked 125% scaling at
the compact size. No real screen, game or personal audio was captured.

```sh
cargo test -p ss-server --test video_streams
cd apps/desktop
pnpm check
pnpm run test:compact
```

### Remaining live check

Use a publisher and two viewers on the same revision. Try a desktop
with fine text and a moving game. Compare 1080p60 with 1440p30, then
1440p60 where offered. Keep one viewer on Data saver. Record sender
and receiver statistics from Diagnostics, watch for dropped frames,
measure CPU, GPU and end-to-end latency, and listen for any voice gaps.
Slow the other viewer's connection, check recovery in Auto and Prefer
full quality, and return through mini player, fullscreen and pop-out.
Repeat with shared sound once the audio controls land.

### FigCraft review

Open **Chat and voice** and **Interaction plan** in the
[workspace](../../design/Sideband%20workspace.figcraft). Each screen
below ends with **· desktop** or **· compact**. Each preset stands for
one of **720p30**, **1080p30**, **1080p60**, **1440p30** or **1440p60**.
Only the new quality paths are interactive. Measurements and network
changes are simulated.

| Section | Frames and actions |
|---|---|
| Chat and voice · Choose share quality · #197 | **First share** → Screen 1 or Studio → **Picker · 1080p60**. **Picker · [preset]** and **Options · [preset]** cover all five. Also inspect **Hardware unavailable · 1080p60** and **Light and keyboard · 1080p60**. |
| Chat and voice · Change quality live · #197 | **Live · [preset]** and **Change quality · [preset]** cover all five. Change 1440p30 to 1440p60 for **Change failed**. At 1080p60 click Stable connection for **Upload limited**. Stop sharing leads to **Stopped**. |
| Chat and voice · Playback quality · #197 | **Playback ·** and **Playback menu ·** each have **Auto**, **Data saver**, **Prefer full quality**, **Auto · reduced** and **Prefer full quality · reduced**. Click the resolution in either adaptive mode to simulate slowdown and recovery. **Playback · One quality** has no selector. |
| Interaction plan · Screen-share quality · #197 | **Choose a starting quality**, **Change a live share** and **Choose playback quality**. |

The [replay script](../../design/replay/share-quality.py) creates
74 screens and three interaction boards and promotes them to the approved pages.
