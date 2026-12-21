# T-199 — Pause privately and switch sources in place

Status: in-progress
Phase: 5
Priority: P1
Size: M
Depends on: T-196, T-157, T-159
Paths: `crates/ss-audio/`, `apps/desktop/`, `crates/ss-client-core/`, `crates/ss-video/`, `crates/ss-input/`, `crates/ss-proto/`, `crates/ss-net/`, `crates/ss-server/`, `docs/`

## Goal

Let someone protect their desktop or change games without asking everyone
to watch again.

## Implementation

1. Review Pause, Resume, a configurable shortcut, source picker and paused,
   minimized, closed and permission-loss states in FigCraft.
2. Suspend capture and sound, clear stale frames and show a privacy slate.
   Keep authorized subscriptions. Revalidate permissions and source identity
   before sending a fresh keyframe. A different app or screen needs fresh
   sound consent. Preserve enabled sound only for another window of the
   same verified app instance.
3. Make stop, cancel, leave, moderation and disconnect win over pending
   switches. Keep unrelated voice and other shares running. Preserve a
   sound-off choice. Explain any newly audible apps before committing a
   change from window to display and recheck Sideband exclusion.

## Acceptance criteria

- [ ] Two viewers see the slate instead of the last frame. No captured
      picture or app audio leaves the sender while paused.
- [ ] Change window → display → window without a new Watch. Cancellation,
      failure and source disappearance never reveal a different source.
- [ ] Exercise shortcut conflicts, keyboard controls, concurrent stop and
      access removal on installed clients. Track platform limits explicitly.

## Work order

- [x] Inspect the existing sender, viewer, relay, sound and shortcut behavior.
- [x] Draft the **one-click Pause** agreed on 17 December. Keep the
      single row. Open Change source under LIVE. Resume requires a
      deliberate action. The switch and shortcut choices below were confirmed.
- [x] Review desktop and compact sender controls, all viewer surfaces,
      loss states and keyboard actions in the shared FigCraft workspace.
- [x] Define and test the pause and resume contract across the relay,
      client and protocol docs. Preserve the track, subscribers and
      individual quality preferences. Reject stale media after resume.
- [x] Stop both encoders and app audio before any source selection.
      Revalidate the native source and voice permissions on resume.
      Guard against older asynchronous opens outliving a pause or stop.
- [x] Clear the viewer’s native picture, queued frames, decoder references,
      audio queue and clock. Check room, grid, mini player, fullscreen
      and pop-out with a second live share and voice running.
- [x] Compare the running controls, picker, slate and keyboard settings
      with FigCraft. Verify shortcut conflicts and one action per keypress.
- [ ] Run installed checks with two viewers, starting with a Windows game.
      Check the keyboard toggle while the game has focus.

## Installed verification

Use three clients and a server from this revision. See the two
[acceptance rows](ACCEPTANCE.md#desktop-app). Record the OS, GPU, game,
window mode and shortcut backend for each run.

1. Share a game window with sound. Mix at 50% and 25% on the viewers.
   Have another person share too. With the game focused, press and hold
   the assigned shortcut. Both viewers should see **Sharing paused** and
   hear only voice and the other share. Verify no frozen picture, sound
   or capture activity. A new watcher should see the same slate.
2. Release and press again. Check the first picture and both mixes. Open
   LIVE → Change source. Check same-app windows, a restarted app and a
   display. Cancel, then switch window → display → window. Sound starts
   off when the scope changes. No new Watch should be needed.
3. Minimize a live game. Both viewers should see **Sharing paused**
   and hear no game sound. Choose a lower quality under PAUSED.
   Restore the game. Both viewers should get the game back automatically
   at the chosen quality without another Watch. Repeat after Pause and
   after Change source → Cancel. Both should wait for Resume.
   Close a live game, then repeat after minimizing it. Both viewers
   should lose the picture, shared audio and Watch action. Check the
   other share and voice continue. Repeat after choosing Pause or Change
   source. The share should stay paused and allow a replacement.
   Restore a minimized window or revoke recording access and check that
   only a valid source can resume. Test Stop, Cancel, a room move,
   permission removal and disconnect during a slow switch. Confirm the
   old source stays private and the user can still end the share.
4. Repeat with the room, fullscreen, mini player and pop-out. Check
   access to global shortcuts on macOS and Windows. A compositor-managed
   Linux session uses the in-app shortcut. Wayland reopens its system
   picker. On X11 verify the window stays mapped to the same owner.

## Notes from implementation

**Two viewers over QUIC.** The new synthetic playback test measured a
shared tone at 50% and 25% on separate clients, paused it on the sender,
checked for silent output from both, rejected late input from the old
sender and verified the same ratio after resuming. All three playback
integration tests passed. Windows cross-target checks covered the input
listener, audio backend and native window and monitor identity in an
isolated build. They did not run the Windows app.

**Automated checks.** The production desktop build, type check, lint,
formatting and all 715 web tests passed. Eight Playwright cases exercise
the dock at 1440 × 900, 760 × 600 and 608 × 480 (125%), grid playback,
fullscreen, mini player and pop-out with simulated native events.
Compared the running picker and dock to the approved frames and fixed
the compact row wrapping. All 274 enabled desktop Rust tests and three
protocol round-trip tests passed, along with the audio, client, shortcut
and video suites and workspace Clippy. Two desktop credential-store tests
and eight native video tests are opt-in and were skipped. Installed
sender, viewer and game checks remain.

**Desktop.** Capture and audio are dropped together. Window ownership and
visibility are checked separately from sound support. The single-row
controls, source picker, paused viewer states and local mix restoration
are wired. Cancel also interrupts pending capture. Before releasing a
new keyframe the worker checks that the user still has access and the
same source is available. The optional shortcut starts unassigned.

**Relay and playback.** All 14 video stream integration tests passed,
including two watchers, a forged pause, stale groups and delayed app
audio. The stable watch ID survives. Pausing retires the media ID and
resuming allocates a new one. The sender stages a decodable keyframe
and the viewer clears the native surface, decoder, timing and sound
queues on a route change. Installed playback still needs verification.

**17 December 2026 · Started on `6ab4730`.** The [picker](T-157-share-picker.md)
is complete. The [viewer](T-159-in-room-viewer.md) is implemented with
installed checks outstanding. The [audio task](T-196-screen-share-audio.md)
remains in progress. Its source binding, independent Stop sound control
and bounded delivery are available for integration. Windows audio still
needs a hardware check. Keep that separate from privacy verification.

The implementation builds on the approved [one-row controls](T-198-stream-playback.md#figcraft-review),
the existing source picker and every viewer surface. Prioritize
Windows games, including shortcuts while another app has focus.

**Code review.** The existing viewer pause unsubscribes one listener.
It cannot protect the publisher’s desktop. The quality switch keeps the
old picture and shared sound live during preparation. Its relay update
also requires unchanged sound and low-rendition metadata. Keep this
behavior for quality changes only.

A privacy pause must cancel upstream groups and each subscriber’s
downstream groups, block shared audio at the relay, and invalidate late
packets even after a rapid resume. Control messages, video streams and
audio datagrams can arrive in different orders. Test delayed packets in
both directions across a resume. Keep the Watch subscription, mix and
quality preferences, and wait for a verified new keyframe. Clear the
native surface immediately on the pause event instead of waiting for
the viewer’s one-second reconnect timeout. Never transmit window titles,
process IDs or the reason the sender paused.

### Transport baseline

On 17 December, all 13 existing video stream tests passed on macOS at
`6ab4730`. They cover both viewers during a live quality change,
local subscription pause, bounded forwarding, access revocation,
disconnection and rejection of stale or unauthorized audio. Publisher
privacy pause coverage was added in the 14th test above.

```sh
cargo test --locked -p ss-server --features ss-client-core/screen-share --test video_streams
```

### Confirmed interactions

- Restoring the same window resumes a live share paused by minimization.
  After Pause, Change source, access loss or failed recovery, only Resume
  or the configured toggle can resume the same share.
- Change source under LIVE pauses before showing the picker. Cancel,
  failure, minimization, closure or access loss leave viewers on the slate.
  A selection needs explicit confirmation before it goes live.
- Carry over enabled sound only between windows of the same verified app
  instance. An explicit off choice persists. A different app, a restarted
  app or a move to computer audio requires new consent. Explain the scope
  before confirming. Fresh shares still use the T-198 default.
- The optional shortcut toggles pause and resume. Leave it unassigned
  initially, detect conflicts and explain background availability. Test a
  single action per physical press, including repeats while a game has focus.

## FigCraft review

**Approved 17 December.** Open [Sideband workspace](../../design/Sideband%20workspace.figcraft)
on **Chat and voice**, **Settings** and **Interaction plan**. The
[replay script](../../design/replay/share-privacy.py) promotes the approved
sections to these pages and removes the temporary draft. Each walkthrough below simulates the operating system, capture
and media delivery.

1. Start at **Window · Live · desktop**. Pause, open PAUSED, check what
   sound will return, close the panel and Resume. Stop sound and repeat.
2. From LIVE, choose **Change source**. Studio is another window from
   the same running app. Notes starts silent and simulates closing just
   before Resume. Try Screens → Screen 1, then enable computer audio or
   leave it off. Resume, change back to Studio and check sound again.
3. Open **Watching · Two shares · compact**. Mina has paused. Stop
   watching either share. From **Watching · Room · desktop**, open
   #general, return to the room or move the player to a separate window.
4. Open **Auto pause · Window · Minimized · compact**. Select the notice
   to restore and resume automatically. Repeat with Change source and Cancel.
   Select the notice text to simulate restoring the window. It stays
   paused. Access lost also simulates restored permission this way.
5. Start at **Share shortcut · Unassigned**. Set shortcut, select
   **Press keys…** to simulate a conflict with Space, then select it
   again for Ctrl + Shift + 9. Save or clear. The example key combination
   is a simulation. The shortcut will be unassigned by default.

### Frame names

All **Chat and voice** frame names end in **· desktop** or **· compact**.
For example, **From window · silent · Studio off · compact** starts with
an explicitly silent share. The suffix on a pop-out or fullscreen example
indicates which size room it returns to.

| Approved section | Frames before the size suffix |
|---|---|
| Chat and voice · Share privacy · #199 | **Window ·** Live, Details, Paused, Paused details, Stopped and Keyboard focus. The first four also end in **· sound off**. |
| Chat and voice · Watching a paused share · #199 | **Watching ·** Room, Two shares, Mini player, Fullscreen, Pop out, Stopped in room, Stopped in chat and Owen only. |
| Chat and voice · After a switch · #199 | **Screen ·** Live, Details, Paused and Paused details. **Window · Switch failed** and **Screen · Switch failed**. All six also end in **· sound off**. |
| Chat and voice · Change source · #199 | **From window**, **From window · silent**, **From screen** or **From screen · silent**, followed by **·** and Windows, Studio on, Studio off, Notes off, Notes on, Screens, Screen 1 off or Screen 1 on. **From window** also has **Windows · muted** and **Screens · muted** for an explicit opt-out inside the picker. |
| Chat and voice · Source unavailable · #199 | **Window ·** Minimized, Closed and Access lost. |
| Chat and voice · Return to a source · #199 | **Minimized**, **Closed** or **Access lost** followed by **·** and Screens, Windows, Screen 1 off or Screen 1 on. |
| Settings · Share shortcut · #199 | **Share shortcut ·** Unassigned, Listening, Conflict, Ready, Saved, Cleared, In app only, Focus and Reassigning. No size suffix. |
| Interaction plan · Share privacy · #199 | **Pause and resume**, **Watching a paused share**, **Change source privately** and **Toggle sharing from a game**. No size suffix. |

**Prototype checks.** Replaying twice produced identical bytes. Before
promotion, all 114,443 original nodes matched `6ab4730` and all added
nodes belonged to the draft. After promotion, FigCraft reports the same
nine approved pages. The replay
checks the placement of frames and sections, reachability of all 167
interactive examples, sound defaults, return from Cancel, failed switches
and disabled Resume on source loss. Inspected exported sender, picker,
viewer, shortcut and interaction frames. These checks do not establish
capture isolation or prove that a real shortcut is available in a game.
