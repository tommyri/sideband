# T-200 — Prioritize the focused share in a group

Status: in-progress
Phase: 5
Priority: P1
Size: M
Depends on: T-197, T-198, T-159
Paths: `apps/desktop/`, `crates/ss-client-core/src/media/`, `crates/ss-server/tests/`, `docs/`

## Goal

Watch several friends while keeping the important picture sharp and the
sound understandable.

## Implementation

1. Review focus switching, double-click, keyboard alternatives, optional
   live thumbnail strip, per-stream mix and grid return in FigCraft.
2. Use actual tile dimensions, focus and visibility to set viewer caps.
   Preserve manual limits, pause hidden deliveries and keep pop-outs
   independent. Avoid resubscription churn when resizing.
3. Default to one audible focused stream. Allow deliberate mixing. Keep
   individual mute and gain choices through transitions. Respect deafen.

## Acceptance criteria

- [x] With three shares, switch focus and compare received bytes and
      decoded frames for the main player, thumbnails and hidden players.
- [ ] Switching, remote stop, pause, fullscreen, mini player, pop-out and
      return preserve the intended subscriptions and sound without overlap.
- [x] Verify keyboard and compact layouts, single-rendition fallback
      and the independence of another viewer's playback preferences.
- [ ] Verify voice under load in an installed game session.

## Work order

- [x] Review the current grid, focus, sound, playback quality and privacy
      behavior. Measure delivery with three concurrent shares.
- [x] Agree on switching, keyboard controls, compact layouts and which
      sounds follow focus.
- [x] Draft the interactions in FigCraft for review.
- [x] Review the frames and interaction plan with the maintainer.
- [x] Promote the four sections and interaction plan. Preserve the draft
      walkthroughs and remove the temporary page.
- [x] Connect the grid, focus strip, compact names and keyboard actions.
- [x] Apply physical picture limits, coalesce resize changes and suspend
      hidden viewers without stopping a visible player under a menu.
- [x] Follow deliberate focus changes and preserve manual sound choices.
- [x] Exercise the audio mix and video budgets across player transitions,
      including a paused publisher and a second independent viewer.
- [x] Compare the running UI to the approved desktop and compact frames.
- [ ] Test a game on Windows with voice, one full-size share and two
      smaller shares. Repeat the player checks on macOS and Linux.

## Notes from implementation

The desktop strip and compact names now share one selection. Focus, Grid
and fullscreen reuse each subscription. Auto compares physical picture
bounds to the smaller rendition and coalesces resize events over 120 ms.
Hidden players suspend delivery. A temporary menu only hides the native
surface. Manual mute and unmute take precedence over focus, with gain
and conversation attenuation kept separately. The three-share transport
test and the audio tests pass on localhost.

**17 December 2026 · Started from `9c49f96`.** The [in-room viewer](T-159-in-room-viewer.md),
[playback quality](T-197-share-quality.md) and [sound controls](T-198-stream-playback.md)
and [privacy pause](T-199-share-privacy.md) provide the existing players
and media controls. Their installed checks remain open.

### Confirmed direction

- On desktop, open Focus with a live strip on the right. Let viewers hide
  it. Use names on compact screens. Choose a name or thumbnail to switch.
  Double-click a picture or use a keyboard-accessible Focus or Grid button.
- Start sound at 50% and follow focus by default. Grid keeps the last
  selection. Preserve manual mute, gain and intentional mixes. Silence
  hidden shares and keep pop-outs independent. A publisher pausing must
  never turn on another sound.
- Auto may request the lower level for thumbnails and small grid pictures.
  Give the main picture priority. Distinguish deliberate reductions from
  congestion. Preserve explicit Data saver and Prefer full quality choices.

### Delivery baseline

At `9c49f96`, `ViewerStage` passes the mini player flag as `pauseHidden`
to `useVideoLayout`. Focus and fullscreen hide other pictures but still
let their subscriptions decode and mix audio. A menu covering a picture
briefly also hides the native surface. Keep those cases distinct. The
client already changes quality on a live subscription and applies limits
before the first group on resume. No new wire messages are needed.

On macOS, a temporary harness used the authenticated QUIC server in
`crates/ss-server/tests/video_streams.rs`, three publishers, one viewer
and Sideband's software decoder. It sent one second of synthetic H.264
per track at each step. The harness chose the existing subscription
settings directly. Each cell gives received video payload bytes and
decoded pictures returned before closing the decoder.

| Requested delivery | Mina | Owen | Jules |
|---|---:|---:|---:|
| All full | 1,155,188 / 29 | 1,155,188 / 29 | 1,155,188 / 29 |
| Mina full, two small | 1,155,188 / 29 | 60,346 / 14 | 60,346 / 14 |
| Owen full, Mina small, Jules hidden | 60,346 / 14 | 1,155,188 / 29 | 0 / 0 |
| Owen only | 0 / 0 | 1,155,188 / 29 | 0 / 0 |

**After the change.** Repeating the sample using Auto with physical
272 × 153 tiles and no size limit on the large picture reproduced all
four rows. Full delivery used 3,465,564 bytes across the three tracks.
One full picture and two small pictures used 1,275,880 bytes. The harness
sent the requested rendition per track. A separate integration test,
`three_shares_trade_focus_without_affecting_another_viewer`, exercises
the relay with competing levels, a second viewer, a hidden player,
manual preferences and a resize. Live game results depend on the scene,
codec, hardware and network.

**Both versions available.** A second run published both resolutions
continuously, with the smaller group starting 20 ms after the full one.
A second viewer stayed on Mina at full quality. All three tracks matched
the table except Owen during the switch to Focus. The relay probes full
quality while keeping the smaller stream available for recovery. For
that one group the harness counted 1,215,534 bytes and 43 decoded
pictures across both versions. The next group was back to 1,155,188
bytes and 29 pictures. The second viewer received 1,155,188 bytes and 29
pictures in each step, including when Mina was hidden for the first
viewer. The harness decodes both versions to count the work offered.
Each player shows a single version.

To compare, use the same FFmpeg `testsrc2` pattern at 1920 × 1080,
30 FPS, with a scaled 640 × 360, 15 FPS copy. Encode with libx264,
`veryfast`, `zerolatency`, two threads and one keyframe group per second.
Send each access unit at its timestamp. One picture per stream remained
buffered at the end of each sample. These samples exclude transport
overhead, GPU work and sound.

### Automated checks

- The desktop production build, TypeScript checks, lint, formatting and
  715 frontend tests passed. The desktop browser suite passed all 100
  cases. The eight player cases passed again after the resize fix. They
  use simulated native players to check up to four shares, mouse and
  keyboard focus, scrolling, hidden delivery, manual mixes, pause,
  fullscreen, pop-out, mini player return to Grid and remote stop.
- Compared the running web UI with the approved frames at 1440 × 900
  and 760 × 600 using the sample artwork. At 608 × 480 (125% interface
  size) a short tile clipped the privacy slate. It now fits on one line.
  A four-share resize test also caught the selected name scrolling out of
  view. The compact name list now reveals it whenever its width changes.
- The 15 relay tests and three shared-audio tests passed locally.
  The workspace audit exposed a missing policy entry for the existing
  pause command. It now checks voice membership, view rights and ownership
  of the screen in the same room. All seven audit tests passed.
- Three Welcome fixtures from the privacy work used the maximum possible
  media ID. Voice uses zero and a fresh screen starts with its track ID.
  After correcting the fixtures, all 17 Welcome tests passed with the
  original size limits and snapshot comparisons.
- The workspace run and follow-up Welcome, video and documentation runs
  passed 1,284 Rust tests in total. Thirteen opt-in tests were skipped.
  Workspace Clippy, formatting, dependency and plan checks passed.
- The Windows child window code passed isolated cross-target Clippy
  against the Windows APIs with a stub Tauri host. The browser tests
  simulate click and wheel events from a native window. Real Windows
  input, decoding, GPU presentation and sound still need an installed run.

## Installed verification

Start on a Windows gaming PC. Use a matched server and desktop build,
three senders (including a game with sound) and a second viewer. Repeat
on macOS and Linux. Record OS, GPU, display scale and sender presets.

1. While talking, switch between three pictures by mouse and keyboard,
   then double-click the native picture to return to Grid. Hide and show
   thumbnails, resize across compact mode and verify focus stays visible.
2. Compare received video bytes and decoded frames over equal intervals.
   Check small and large tiles on Auto, Data saver in Focus, Prefer full
   quality in Grid and a sender offering just one version. Watch for
   keyframe stalls and verify voice remains clear under load.
3. Unmute a second share at 25%. Check the mix, deafen and voice while
   hiding thumbnails, switching conversations, entering fullscreen,
   popping out and returning. Check the second viewer remains independent.
4. Pause a publisher and switch sources, then end the focused share.
   Check the privacy slate, no stale audio, no automatic replacement
   sound, and keyboard focus on a remaining control.

## FigCraft review

Open [Sideband workspace](../../design/Sideband%20workspace.figcraft) on
**Chat and voice** and **Interaction plan**. The [replay script](../../design/replay/multi-stream.py)
promotes the approved examples and removes the temporary page. The prototype uses sample
pictures. A single click on the main picture simulates a double-click.
Volume, network changes and remote events are simulated.

1. **Grid · Mina · desktop** → Focus Jules. Switch to Owen and Mina using
   thumbnails. Toggle the side panel beside the speaker to hide previews,
   switch by name and return to Grid. Check the active speaker each time.
   At **Grid · Mina · compact**, focus a share and try the names.
2. At **Focus · Mina · desktop**, select Owen’s speaker. Unmute, select
   the slider for 25%, mute and unmute again. Close, then focus Jules.
   Owen stays audible beside Jules. Hide the strip to silence him, then
   show it again. On compact screens start in Grid to adjust Owen’s mix.
3. At **Grid · Mina** open Mina’s quality menu. Compare the size explanation
   with Data saver and Prefer full quality. Focus Mina and return. In
   **Focus · Mina** on Auto, select the resolution to simulate congestion.
4. In **Grid · Mina** select Mina’s dot to simulate pausing, then focus
   Owen. Check the privacy slate on desktop. Return to Mina in Grid and
   use the dot to simulate resume. Compare Stop watching with selecting
   Mina’s LIVE badge in Channels to simulate her ending the share.
5. From **Focus · Mina · desktop**, visit #general, fullscreen or pop-out
   and return. Existing player controls outside these paths are examples.

### Frame names

The names below use **·** between parts. Each group of room frames ends
in **desktop** or **compact**. A *view* is **Grid** or **Focus** on both
sizes, plus **Names** and **Grid after names** on desktop. A *person* is
**Mina**, **Owen** or **Jules**. For example, **Mix at 25% · Focus · Jules · desktop**
shows Jules in front with Owen explicitly unmuted.

| Approved section | Frames |
|---|---|
| Chat and voice · Watching together · #200 | *View · person* and **Keyboard · Focus · Mina**. |
| Chat and voice · Mixing shares · #200 | **Owen’s volume · Mina**. Prefix it or any *view · person* with **Mix at 50%**, **Mix at 25%**, **Muted at 50%** or **Muted at 25%**. |
| Chat and voice · Quality by size · #200 | **Playback quality · Mina**. Prefix it or any *view · Mina* with **Data saver** or **Prefer full quality**. Also **Slow connection · Focus · Mina** and **One quality · Focus · Mina**. |
| Chat and voice · Moving between players · #200 | **Paused ·** then *view · person*. **Ended** or **Stopped** followed by **Grid** alone or by *view · Owen* or *view · Jules*. Also **Mini player · Mina · desktop**, **Fullscreen · Mina** and **Pop out · Mina**. |
| Interaction plan · Watching together · #200 | **Switch focus**, **Choose what to hear**, **Choose the right picture**, **Move or pause a share**. |

### Draft verification

Replaying twice produced identical bytes. All 135,908 nodes from
`9c49f96` are unchanged. FigCraft lists the five new sections on the
temporary page. The script checks reachability of 173 example screens
through 986 actions and verifies the return to Grid, speaker choices,
mute at 25%, hidden sound, privacy slates and quality preferences.
Reviewed desktop and compact exports, including keyboard focus in light
mode. Shortened the compact name tabs to leave room for Prefer full
quality and kept the thumbnail volume menu clear of the main picture.
The maintainer approved the designs and interaction plan. The sections
now live on the two themed pages. All 173 screens remain reachable from
the 13 entry points after promotion. For the original layout, open
**Chat and voice → Archive · Watching together · #200** and compare
**Focus · Mina · desktop** with **Focus · Mina · compact**.
