# Voice

The target is TeamSpeak 3 quality at TeamSpeak latency, on a server that
never decodes the audio. Discord uses the same codec and sounds worse
because it caps the rate and forces processing. This document is the encoder
contract. The datagram header is in `docs/plan/02-protocol.md` §4.

`VoiceProfile::encoder_params` in `ss-core` returns the numbers below. Bitrate is decimal: 80 kb/s means 80_000 bits per
second.

## Signal

| Parameter | Value | Why |
|---|---|---|
| Sample rate | 48 kHz | Opus native rate. Device I/O resamples to this before the encoder. |
| Frame, `voice` and `music` | 20 ms (960 samples) | The usual Opus frame. One datagram per frame. |
| Frame, `low_latency` | 10 ms (480 samples) | Shorter algorithmic delay. Costs a few kilobits of efficiency. |
| Channels | 1 for speech, 2 for music | Discord is mono only. Music mode is the stereo path TeamSpeak calls Opus Music. |
| Application | Per profile, below | `VOIP` tunes for speech. `AUDIO` tunes for music. `RESTRICTED_LOWDELAY` disables look-ahead. |
| Complexity | 10 | Encoder and decoder. Desktop CPUs have the budget. |
| VBR | On | Opus is designed for variable rate. |
| DTX | Off | Silence is gated by push-to-talk or the voice-activity detector before the encoder. DTX and the gate both dropping silence is how the tail of a word gets clipped. |
| In-band FEC | On | The next packet can reconstruct a single lost frame. |
| Expected loss | 5% on `voice` only | `OPUS_SET_PACKET_LOSS_PERC`. `music` and `low_latency` leave the control unset; FEC is still enabled. |

## Profiles

A voice channel stores one profile and an optional bitrate. An absent bitrate
means the default. A bitrate outside the range is rejected.

| Profile | `OPUS_APPLICATION_*` | Default | Range | Channels | Frame | FEC | Expected loss |
|---|---|---|---|---|---|---|---|
| `voice` | `VOIP` | 80 kb/s | 48–96 | 1 | 20 ms | on | 5% |
| `music` | `AUDIO` | 128 kb/s | 96–192 | 2 | 20 ms | on | unset |
| `low_latency` | `RESTRICTED_LOWDELAY` | 64 kb/s | 64 only | 1 | 10 ms | on | unset |

`voice` at 80 kb/s is the default. It sits above Discord's unboosted 64 kb/s
cap, in the range treated as matching or beating TeamSpeak 3 Opus Voice
quality 10. `music` at 128 kb/s stereo is the channel for someone playing a
track. `low_latency` spends a frame of efficiency to save 10 ms. It is an
option, and the default stays `voice`.

T-014 sets these through the libopus control interface (`OPUS_SET_BITRATE`,
`OPUS_SET_APPLICATION`, `OPUS_SET_VBR`, `OPUS_SET_COMPLEXITY`,
`OPUS_SET_INBAND_FEC`, `OPUS_SET_PACKET_LOSS_PERC`, `OPUS_SET_DTX`).

## Bitrate under packet loss

The client lowers its own voice bitrate while the link loses many packets,
and raises it again once loss is low. The rule is `BitrateRule` in
`crates/ss-client-core/src/voice/bitrate.rs`.

Loss is packets lost divided by packets sent on the whole QUIC connection:
voice, video and control together. QUIC cannot say which kind was lost, so
both counts cover all of them. They come from one snapshot and leave out MTU
probes, which QUIC does not count as lost. The client checks every 500 ms
and judges the last 5 seconds.

| Loss over the last 5 seconds | Effect |
|---|---|
| Above 8%, sustained | Lower the bitrate by a fifth, never below the profile minimum. Another step needs 5 new seconds. |
| Above 4% up to 8%, sustained | Keep the bitrate, and start the wait for low loss again. |
| Above 4%, not sustained | Keep the bitrate and the wait as they are. |
| Up to 4%, for 30 seconds | Raise the bitrate by a quarter, never above the configured rate. Another step needs 30 new seconds. |
| Fewer than 100 packets sent | No judgement. |

- **Sustained** means that at least 6 of the 10 checks saw loss. One outage or
  a path change is over sooner. So is the late news after a silence: QUIC
  finds lost acknowledgements only when the server next answers something, so
  a listener's losses arrive together.
- **4% to raise** is half the limit to lower and below the 5% loss that the
  `voice` encoder is set up for. A link with a steady 1–2% loss recovers. The
  gap between the limits, the longer wait and the single steps keep the
  bitrate from jumping back and forth: at worst it moves one step up and one
  down every 35 seconds.
- **100 packets** is 2 seconds of speech. The few packets of a silent voice
  channel stay below it, so they move the bitrate in neither direction.
- A reconnect starts the judgement over at the current bitrate. A path change
  keeps the connection and its counts.
- A change counts only once the audio worker's queue takes it. Otherwise the
  next check decides again.

## Screen-share sound

The [screen-share plan](../plan/tasks/T-198-stream-playback.md) starts
each fresh share with sound on when supported. Keep a choice of off
within that picker. Begin capture only after Share. A window includes its
app’s other windows. A display includes computer audio across all displays.
Exclude Sideband in both cases. If that cannot be guaranteed, use video
only. Never broaden a window capture when its app is silent or unavailable.
In the live row, LIVE opens share details
with the viewer count, sound scope, quality, frame rate, bitrate and
connection status. The compact row uses labeled icons for both stop
actions and voice controls. Stop sound releases capture until a new
share. Stop sharing ends both. Keep permission and quality warnings
visible even with details closed.

In the viewer, the first share with sound
starts at 50%. Each additional share starts muted. Keep volume, mute and
**Lower sound during conversation** with that share while it moves
between the room, fullscreen, mini player and pop-out. Escape closes the
volume panel before leaving fullscreen. Video-only shares have no speaker.

In the [FigCraft workspace](Sideband%20workspace.figcraft), open **Chat and voice**.
Under **One row · #198**, compare **One row · Sharing screen · desktop** and
**One row · Details screen · desktop**. The volume strip is in **Room sound · #210 →
Room · Sound at 50% · desktop**. The earlier overlay is in **Listening to a share · #198 →
Room · Volume · 50% · desktop**.

Use an independent music encoder and receiver for each such publication.
Skip mic processing and local speaking gates. The [app audio datagram](../plan/02-protocol.md#42-screen-share-audio-kind-2)
uses the video timeline and subscription. Moderator mute and speaking
permission still apply. Deafen silences both voice and shared sound.

## Decoder

| Control | Setting | Why |
|---|---|---|
| Deep packet-loss concealment | On | Ships in libopus 1.5 and 1.6. It is decoder-side, roughly 1% CPU, and it does not change the bitstream. A peer on an older libopus still decodes the stream. |
| DRED | Off, behind the `dred` build flag | Deep REDundancy (Opus 1.5, revised in 1.6) puts up to about a second of redundant speech in each packet for roughly 12–32 kb/s extra. It repairs burst loss that in-band FEC cannot. The IETF extension is not finished, and a 1.5 payload is invisible to a 1.6 decoder (the payload is skipped, not mis-decoded). That makes it safe to experiment with and unsafe to turn on for everyone. |
| Bandwidth extension (BWE) | Off | The 1.6 neural bandwidth extender rebuilds 8–20 kHz from wideband speech. The `voice` profile is already fullband, so BWE would not add content. |
| Opus HD (96 kHz, up to 2 Mb/s) | Not a voice profile | Experimental extension for rates past 20 kHz. Irrelevant for speech. A future music experiment can use it without a protocol change, because the server does not parse the payload. |

T-014 pins `opusic-c` 1.6.1, resolved through `opusic-sys` 0.7.6 to bundled
libopus 1.6.1. Upstream defaults do **not** compile Deep PLC. We enable
`opusic-c/osce`, which includes Deep PLC and the low-rate LACE/NoLACE
enhancers, and explicitly set decoder complexity 10. BWE stays disabled by
CTL even though OSCE compiles it. A private native bridge supplies the
decoder complexity control missing from the binding without DRED, plus
packet framing validation and DRED offsets. The `ss-audio/dred` feature
additionally compiles DRED; the encoder still starts with redundancy off.
Its duration control enables 0–1000 ms in 10 ms steps.

## What we are not using

Neural codecs aimed at very low bitrates are the wrong tool on a home
connection.

- EnCodec at 24 kb/s scored below Opus in the Interspeech 2024 listening
  tests. Its operating range is about 1.5–24 kb/s.
- Opus 1.6 with NoLACE and bandwidth extension beats EnCodec from 9 kb/s up.
  The voice profile runs far above that region.
- DAC can sound transparent near 8 kb/s and adds on the order of 190 ms of
  delay because the network is non-causal.
- Lyra V2 runs at 3.2, 6, or 9.2 kb/s with a 20 ms frame. It is a low-rate
  speech codec, and fullband Opus at 80 kb/s is the quality target here.
- ZipCodec (2026) reaches 0.80 kb/s at 160 ms theoretical latency with 842M
  parameters. That is a speech-model token codec.

At 64–128 kb/s, Opus is effectively transparent for speech. The useful
machine-learning work is inside Opus: Deep PLC, DRED, and the low-rate
enhancers. Replacing the codec would spend latency to solve a bitrate
problem we do not have.

## Path through the client

```
capture device
  → 48 kHz, mono or stereo (rubato only when the device rate is not 48 kHz)
  → optional chain: echo cancellation, noise suppression, automatic gain
  → desktop gate (push-to-talk or voice activation)
  → Opus encode, one frame
  → datagram header + payload

datagram
  → one jitter buffer and one decoder per track
  → per-user gain
  → mix, soft limiter
  → device rate, if needed
  → playback device
```

The real-time callback does not allocate, lock, log, or await. Frames cross
to the rest of the process through `rtrb` rings.

The gate, not the encoder, decides when packets flow. The first packet of a
burst sets `TALK_START`. The last flushed packet sets `TALK_END`. A receiver
shows the speaker as talking from `TALK_START` until `TALK_END` or until
200 ms pass with no packet.

Voice activation keeps a two-frame pre-roll so the start of a word is not
cut off, and it holds the gate open for a hangover (default 300 ms) after
the level drops.

## Processing chain

Every stage is off unless the user enables it. With all of them off, the
samples that reach the encoder are the samples that left the resampler:
`ss_audio::processing::Chain` returns without reading or writing the frame.

Order when enabled: echo cancellation, then noise suppression, then
automatic gain. The chain runs on the capture worker, never in the device
callback, one 10 ms frame at a time. The echo canceller needs a reference
from the mix: the playback worker copies each mixer frame into a lock-free
render tap before the playback ring, and the capture worker hands the frames
that arrived to the canceller. Its delay hint is the playback queue plus the
measured playback and capture device delays plus the capture queue.

| Stage | Implementation | Added latency | When to use it |
|---|---|---|---|
| Echo cancellation | `sonora` AEC3 (feature `aec`), with its high-pass filter | 4.96 ms (4 ms block framing, band split) | Speakers, or a microphone that hears the room |
| Noise suppression | RNNoise via `nnnoiseless` (feature `rnnoise`) | 10 ms (one overlap-add frame) | Fans, mechanical keyboards. The recommended suppressor. |
| Noise suppression | `sonora` WebRTC suppressor (feature `aec`) | 6.96 ms | No model; loses slightly more speech than RNNoise |
| Automatic gain | `sonora` AGC2 adaptive digital gain and limiter (feature `aec`) | 0 | A microphone whose level wanders |
| macOS alternative | `AUVoiceIO` | Apple's voice-processing I/O unit | One switch. It replaces the three stages above and follows the system's mic mode (Standard, Voice Isolation, Wide Spectrum). |

`sonora` runs at its full 48 kHz internal rate so nothing above 16 kHz is
dropped. Each stage is its own instance, so it can be measured alone; the
settings UI reads each stage's added latency and CPU per frame from the
chain's monitor. All three stages run on the capture worker.

DeepFilterNet3 (feature `deepfilter`) is reserved and not built. The
crates.io `deep_filter` release has no inference, the inference crate is
only published from git, and the low-latency model is 36 MB against a 10 MB
budget. GTCRN (ICASSP 2024) is the strongest small noise model we looked at
and needs an integration we have not done. Both are in the backlog.

Each enabled stage must finish well under the frame duration. T-053 budgets
3 ms for the chain per 10 ms frame, and under 1.5 ms per stage;
`cargo bench -p ss-audio --all-features --bench processing` enforces both.

## Devices

`cpal` 0.18 selects PipeWire, then PulseAudio, then ALSA on Linux. Windows
uses WASAPI shared mode. macOS uses CoreAudio. The per-OS reasons are
decision D7 in [decisions.md](decisions.md).

Mono capture takes one device input, the first unless the user picks
another in audio settings (`CaptureChannel`). Averaging every input stays
available as an option: on a two-input interface with the microphone on
input 1 it costs 6 dB, on an eight-input one 18 dB plus the noise of the
unused inputs. Stereo capture takes inputs 1 and 2. VoiceProcessingIO
chooses its own microphone and ignores the setting. Every callback moves
whole frames between device and ring, so left and right cannot swap.

The device list reports each capture device's input count
(`DeviceInfo::input_channels`), and the picker offers only those inputs
(T-118). The count is the most channels any of the device's input configs
offers. A plug-in that converts any layout lists every count from 1 to 31
or more (ALSA `plug` and `default`, PulseAudio); it counts as two inputs. A
choice other than input 1 opens the device at that full count, even when
the host also offers mono. A saved input the device lacks uses input 1, in
the picker and in the stream, and the setting keeps it for the next device.

The capture and playback streams expose `cpal`'s hardware timestamps
(`StreamTrait::now` in 0.18). Mouth-to-ear measurement and, later, lining a
screen share up with a voice both use that clock.

A device that disappears, or a new default device, reopens the stream
without leaving the voice channel. `ss_audio::device::Recovery` holds the
policy, shared with the loopback example. A stream that cannot reopen is
retried at once, on every device that appears or default that changes, and
every 500 ms (`RETRY_INTERVAL`). A missing selected device runs on the
system default until it opens again. The new stream opens before the old one
closes. Settings Apply retries at once. The UI gets
`VoiceDeviceState::Routes` (wanted, fallback, missing) on each change, and
one `Unavailable` notice per outage, which the desktop app clears once both
streams are open again. The notice names the direction and a fixed cause
(`Error::category`) that is safe to log. Apple's VoiceProcessingIO unit follows
the defaults and has no fallback. It is reopened on the worker, so each
failed retry costs the worker a short stall while no device is there.

A moderator's move restarts the audio with the settings in use, muted. A
selected device that is missing at that moment is handled as above: only its
direction uses the system default, the selection stays, and every other
setting is kept. An explicit join still fails with an error instead.

## Notification sounds

Sideband uses the original [Wood score](replay/wood.py) for ten local
sounds. Each strike combines four damped partials with a short pitch
bend. Join and leave use opposite intervals. A channel message is 2 LU
quieter than a mention. The main set targets −34 LUFS
and ordinary channel messages target −36 LUFS, measured in a 400 ms window
with zero padding and the mono signal on both stereo channels.

Run `python3 -B docs/design/replay/wood.py` to compare the score with
the [bundled samples](../../crates/ss-client-core/src/voice/wood/).
The script’s `--write` option regenerates them after an approved change.
Sideband synthesizes all sounds from the score. No third-party samples are used.

The voice mixer and output-only player read the same PCM in 10 ms frames.
The voice worker holds one playback cursor. Repeated alerts coalesce,
while mute, unmute, deafen, leave and explicit previews take priority.
Do not disturb stops previews and automatic cues. Muting a server leaves
alerts from other servers alone. See [T-155](../plan/tasks/T-155-notification-sounds.md)
for the distinction between desktop delivery and audible alerts.

## Playback queue

The audio worker renders one 10 ms quantum every 10 ms of the monotonic
clock, which is also the jitter buffers' clock. The device takes audio on its
own clock, so the ring between them drifts by the clock difference (100 ppm
is 360 ms an hour). Each underrun that the worker later replays would also
stay queued. A pacer in the worker keeps the queue bounded:

- It measures the lowest queue ahead of a new quantum over half a second.
  That is what the device leaves when it has just taken its share, so it does
  not depend on the device period. The queue includes a resampler's
  device-rate ring when the output is not 48 kHz.
- Target band: 2.5–20 ms. Above 20 ms it drops quanta until about 10 ms is
  left. Below 2.5 ms, or when the device ran dry and the queue is still empty
  a quantum later, it inserts one silent quantum.
- It drops or pads next to a quantum below −60 dBFS, waiting up to 3 s for
  one. For continuous signals such as music, it may need to cut with
  2.5 ms fades on both sides.
- The ring holds at most 250 ms. A quantum that does not fit is dropped and
  counted. With a resampler, 50 ms of that is at 48 kHz and 200 ms at the
  device rate. The resampler stops reading the 48 kHz ring while the device
  ring is full, so overflow shows up, and is counted, at the worker.
- The echo canceller's delay hint uses the measured queue on both sides
  instead of a fixed 10 ms.

Overflow, trim, pad and forced-cut counts, the current queue, and whether
the worker thread got real-time priority, and why not, are in the voice
diagnostics snapshot (`details.playback`, `details.workerRealtime`,
`details.workerRealtimeError`).

The worker thread and the resampler threads ask for the operating system's
real-time audio class through `audio_thread_priority`, the crate behind
`cpal`'s `realtime` feature. macOS: a Mach time-constraint policy, accepted
without privileges (a unit test checks it). Windows: MMCSS, expected to work
for normal users, not yet run. Linux: rtkit over the system D-Bus
(`audio_thread_priority/with_dbus`, Linux only, T-117), which grants
`SCHED_RR`. Feature unification turns it on for `cpal`'s Linux threads too.
rtkit needs `RLIMIT_RTTIME`, and the crate sets its soft limit to one audio
period; a real-time thread that runs that long without blocking gets
`SIGXCPU`, which would end the process. `ss-audio` catches that signal
(`signal-hook`) once a `DeviceManager` exists or a thread is promoted, so
only the hard limit, rtkit's maximum (200 ms by default), stops a runaway
thread. The device callbacks themselves run on the host's own real-time
threads (CoreAudio, WASAPI, PipeWire). A refusal (on Linux: rtkit missing
or stopped, no system bus, a container, limits too low) leaves normal
priority; the worker logs "voice worker keeps normal priority" once with
the reason, and voice stays connected. Settings changes, device
reopens and device teardown run on a separate setup thread so the worker
does not stall, except Apple's VoiceProcessingIO unit, which is not `Send`
and stays on the worker.

The desktop app's network threads carry the packets. With normal priority they
wait when app code in Sideband's own web view keeps every core busy. On one Mac,
14 other busy programs didn't delay them. The threads ask for the
`USER_INTERACTIVE` class on macOS and `THREAD_PRIORITY_TIME_CRITICAL` on
Windows. `THREAD_PRIORITY_HIGHEST` was not enough there. Linux needed nothing.
They don't use the audio class, which is for the threads above. The runtime's
threads for blocking work, such as saving files, keep normal priority. The code
is in `network_threads.rs`, and the measurements are in the
[app isolation test](../../experiments/app-isolation/README.md#protecting-voice-on-windows).

## Jitter buffer

One buffer per track. Packets are ordered by the datagram sequence number.
The target delay starts at 40 ms and tracks the 95th percentile of
inter-arrival deviation over the last 2 seconds, clamped to 20–200 ms. The
buffer grows or shrinks at a talk-burst boundary or in decoded silence, by
inserting a concealment frame or dropping a frame. Time-stretching inside a
word is deferred; it is in the backlog.

Recovery decisions happen before audio is released to the playback ring. A
missing slot uses the following packet's in-band FEC when that packet is
already buffered; otherwise it uses PLC. Already-committed slots cannot be
replaced or replayed when originals arrive late. Late forward observations
still inform the jitter estimate. With `dred`, buffered redundancy can recover
several missing slots before release; those slots are then committed together.

T-015 bounds each track to 64 queued packets and estimates the 95th percentile
from up to 200 forward inter-arrival deviations in a rolling two-second window.
The estimate adds the configured minimum (20 ms by default) and rounds up to
the profile frame duration. Below 1 ms of deviation the target drops to the
minimum. With at least 20 observations and no missing slots in the last
two seconds, a target already at the minimum stays there until the deviation
reaches 3 ms. This keeps small timing changes from inserting and removing
entire frames. During startup and after loss, the receiver still responds
at 1 ms to keep the next packet available for recovery. Inside a burst the
receiver only takes whole steps that fit between the applied delay and the
target, even if the configured bounds fall between frames.

A new burst reanchors playout; a whole-frame capture-clock gap can identify a
boundary when flags are lost. When the worker stalls (30–200 ms; a longer
stall drops the queue as an underrun), releases run a frame or more behind
their deadlines. The buffer then skips one queued frame per release while the
decoded audio is below −60 dBFS. If it has not caught up after 500 ms, it
skips the whole lag at once and decodes the last skipped packet to keep the
decoder's prediction. Output delay is back within one frame of the applied
delay within 0.5 s, for a sender that never ends its burst. After a long pause with no recent observations,
the estimate restarts at 40 ms. Inside a burst, only decoded PCM below
−60 dBFS permits delay expansion/contraction. Contraction decodes the discarded
packet to preserve codec prediction state. Sequence and sample timestamps wrap.

The playback worker emits 10 ms stereo quanta. Per-track and per-user linear
gains range from 0 to 4; master gain includes UI sounds. A linked stereo limiter
starts its soft knee at amplitude 0.8 and approaches 1.0 without changing the
left/right balance. Device callbacks only consume the resulting ring buffer.

This is the same shape as WebRTC's NetEQ: adaptive target, concealment,
expand and accelerate at the edges. T-015 tests it with a simulated network
(30 ms ± 10 ms jitter and 2% loss should underrun never, and should stay
under about 70 ms of buffer).

## Latency budget

Design targets, not yet measured. T-017 measures them and T-018 compares
them with TeamSpeak on the same VPS. If the measured figure is worse than
TeamSpeak, the profile table changes.

| Piece | `voice` / `music` | `low_latency` |
|---|---|---|
| Encoder frame | 20 ms | 10 ms |
| Device period, both ends | about 10 ms each | about 10 ms each |
| Jitter target, clean path | 40 ms initially, 20 ms minimum | 40 ms initially, 20 ms minimum |
| Encode and decode | under 1 ms each | under 1 ms each |
| Network | one way | one way |

Adding the rows gives about 80 ms plus the one-way network time, before any
processing the user turned on. The processing chain adds its own delay on
top: about 5 ms for echo cancellation and 10 ms for RNNoise (7 ms for the
WebRTC suppressor), which is one reason it stays off by default.

## Server

The server does not link libopus. It checks that the track id belongs to the
sending connection, that the sender has `speak`, and that the sender is not
server-muted. It then copies the datagram to every other member of the
channel who is not self-deafened.

A 10-person channel at 80 kb/s is under 1 Mb/s toward each listener and a
small fraction of a core on the VPS. The expensive work is decode and mix,
and that stays on the clients.

## Sources

- Opus 1.5: Deep PLC, DRED (~12–32 kb/s extra, up to about a second of
  redundant features), LACE and NoLACE.
  <https://www.opus-codec.org/demo/opus-1.5/>
- Opus 1.6: revised DRED (a 1.5 payload is ignored, not mis-decoded) and
  neural bandwidth extension. With NoLACE, fullband quality from about
  9 kb/s, and better than EnCodec at that rate and above.
- DRED extension: IETF draft `draft-ietf-mlcodec-opus-dred`. Experimental
  builds have used extension id 126; the draft uses 32. That is why DRED
  stays behind a flag.
- Interspeech 2024 codec listening test: EnCodec at 24 kb/s scored below
  Opus; DAC approaches transparency near 8 kb/s with about 190 ms of delay
  from non-causal layers.
- Lyra V2: 3.2 / 6 / 9.2 kb/s, 20 ms frames. A low-rate speech codec.
- ZipCodec (2026): 0.80 kb/s at 6.25 Hz, 160 ms theoretical latency, 842M
  parameters. A speech-model token codec.
- Rust bindings: `opusic-sys` 0.7.6 (libopus 1.6.1), `opusic-c` with `dred`
  and `osce` features.
- Jitter buffer shape: WebRTC NetEQ. Receiver-side release scheduling (Luby,
  ARC, 2025) is a backlog idea, not the v1 algorithm.
