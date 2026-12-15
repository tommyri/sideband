# T-156 — Redesign notification sounds

Status: done
Phase: 3
Size: M
Depends on: T-041, T-051, T-055
Paths: `crates/ss-client-core/src/voice/`, `apps/desktop/src-tauri/src/notifications.rs`, `docs/design/`, `docs/user-guide.md`, `apps/desktop/src-tauri/src/voice.rs`

## Goal

Resolve [#110](https://github.com/tommyri/sideband/issues/110). Make events
recognizable at low volume with short sounds that are comfortable to hear
repeatedly. Keep playback native and local.

## Tasks and dependencies

| Step | Depends on | Deliverable |
|---|---|---|
| 1. Inventory playback | T-041, T-051, T-055 | Identify events, source format, mixer limits, idle playback and the current volume reference. Agree on the event list with [T-155](T-155-notification-sounds.md). |
| 2. Produce candidates | 1 | Render original alternatives in the same order at matched levels. Include individual samples and a short listening sequence. Check duration, peaks, loudness, distinctness and fades. |
| 3. Select a set | 2 | Record the maintainer’s choice after listening. Keep the shipping cues unchanged until approval. |
| 4. Integrate | 3 | Use one approved source for voice, idle playback and previews. Keep the queue bounded and keep synthesis and file I/O off the audio callback. |
| 5. Verify and document | 4 | Check gains, quiet modes, event mapping, startup and cancellation. Compare package size with the same target and build configuration. Record provenance, measurements and listening results. |

## Acceptance criteria

- Each event has a distinct approved sound. Rising and falling pairs
  distinguish opposite actions. The set is loudness-matched with headroom.
- The selected output, both gain controls, Do not disturb and server mutes
  apply in and out of voice. The idle player never opens a microphone.
- Bursts cannot accumulate a long queue. Silence takes effect without
  waiting for a backlog. No alternative sound sets ship with the app.
- Record the source and any required license, the installer size delta
  for the PR, and the user guide changes. Separate measured results from
  subjective approval.

## Progress

Started on 15 December in parallel with [T-155](T-155-notification-sounds.md).
The nine existing sounds share a 60 ms sine envelope at 48 kHz. Both
playback paths consume 10 ms stereo frames. The mixer currently admits
a cue with up to 12 frames already queued and tests assume an 18-frame
maximum. Keep that budget explicit when replacing the tones.
The maintainer approved **Wood** on 15 December after reviewing Wood,
Glass and Air. Each set had ten original cues, including a quieter
ordinary channel message. Only Wood enters the client. The approved
samples are stored once as 48 kHz mono signed 16-bit little-endian PCM,
130,560 bytes in total. Each output renders them as identical left and
right channels in 10 ms frames. Playback uses a single cursor so repeated
alerts cannot build a backlog.

## Verification

FFmpeg measured the 30 candidates in equal 400 ms windows, padded with
silence and duplicated to stereo. All came within 0.2 LU of −34 LUFS,
or −36 LUFS for an ordinary channel message. Wood is 90–180 ms per
event. Its sample peaks range from −21.3 to −18.1 dBFS. No samples
clip. The preview recordings shared a 9 dB listening boost that is
absent from the app.
The native tests verify that all ten clips are distinct and start and
end at zero, volume controls apply before playback, notifications cannot
build a queue and Do not disturb cuts a preview short. The desktop tests
also verify independent server mutes and preview volume on idle output.

The [original score](../../design/replay/wood.py) reproduces all ten PCM
files byte for byte. The macOS executable contains every approved clip
and none of the other candidates. Leaving voice silences the microphone
immediately and allows the 140 ms leave cue to finish. A disabled leave
sound skips the delay.

### Package comparison

On the same Mac, built the same isolated Tauri debug app before and after
the two sound tasks. Used `hdiutil create -format UDZO -fs HFS+` on each
bundle with the same volume name and Applications link. Both images passed
`hdiutil verify`. The first build already had the message classification
change and used the original sine tones.

| Local test package | Before | After | Change |
|---|---:|---:|---:|
| macOS DMG | 49,202,013 B | 49,308,609 B | +106,596 B (0.22%) |
| Zipped macOS app | 43,297,204 B | 43,431,515 B | +134,311 B |

These figures include the controls and the sound files. Release signing,
optimization and installer format can change the delta. T-055 retains
the [installed listening and latency checks](ACCEPTANCE.md).
