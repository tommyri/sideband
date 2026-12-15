# T-159 — Watch shares in the room

Status: awaiting-acceptance
Phase: 5
Size: L
Depends on: T-150, T-151, T-158
Paths: `DESIGN.md`, `crates/ss-client-core/src/media/`, `crates/ss-server/tests/video_streams.rs`, `apps/desktop/`, `docs/design/`, `docs/user-guide.md`

## Goal

Resolve [#104](https://github.com/tommyri/sideband/issues/104). Show watched shares above room chat. Use the built-in player and explicit Pop out approved in [T-158](../notes/embedded-viewer.md#decision-approved-15-december-2026).

## Tasks and dependencies

| Step | Depends on | Deliverable |
|---|---|---|
| 1. Design | T-150, T-151, T-158 | Review the FigCraft room, mini player, fullscreen and pop-out flows and both interaction boards before UI work. |
| 2. Media and rendering | T-158 | Separate the drawable from the window, test moving an AppKit child and pause an individual share while reserving its slot. |
| 3. Room playback | 1, 2 | Connect Watch and Watching to room chat. Position the native picture on scroll, resize and scale changes. Hide it before overlays appear. Restore the right target after surface loss. Keep one session through grid, focus, fullscreen, pop-out and return. |
| 4. Browsing | 3 | Move the chosen picture into one mini player. Switch by name, handle drag and keyboard placement, resume on return and release on access loss. |
| 5. Extend and verify hosts | 3, 4 | Check a child HWND on Windows, X11 child and Wayland subsurface under GTK. Verify each host before rollout. |
| 6. Validate | 5 | Repeat the T-158 comparison, exercise multiple streams, keyboard and permissions, and update the guides. |

## Acceptance criteria

- [x] The room, mini player, fullscreen and pop-out designs and both interaction boards are approved. The active workspace and walkthrough guide reflect the decision.
- [x] Watching opens inside the room. One stream fills the area. Multiple streams support grid and focus.
- [x] Browsing shows one mini player above the composer with the focused or most recently watched share. Dragging or using arrow keys changes corners without changing the share. The header, composer and dock stay usable at 760 × 600.
- [ ] Switching by name resumes that share and pauses the other hidden deliveries. Pop-outs continue independently. Stopping reveals the next watched share or leaves the current conversation open. Return to room focuses the selected share.
- [ ] Escape exits fullscreen. Menus, dialogs and toasts stay visible. Explicit Pop out and return keep one subscription per track, the shared 48 kHz clock and accessible controls.
- [ ] Individual stop, share end, leaving the room, disconnect and permission loss release the right surfaces and explain the change.
- [x] Viewer statistics remain available. Decisions and user guide agree.
- [ ] Live latency and frame rate match or beat the T-158 baseline on macOS, Windows, X11 and Wayland.

## Progress

- The maintainer approved the rendering approach and optional pop-out. Started 15 December 2026 after #107 and #100 landed in `9afbb7f`.
- Reviewed the #102 Watch and Watching actions, #103 room navigation and T-158 presentation prototype. The maintainer confirmed the single player, grid, focus, fullscreen and compact layout.
- While browsing, keep one watched share in a floating mini player. Start with the focused or most recent share. Allow dragging to a corner, switching by name, returning to the room, popping out and stopping. Pause delivery for other hidden shares. Keep popped-out shares playing. Closing the pop-out stops only that share.
- Built the [draft walkthrough](#figcraft-review) and corrected corner, switching and stop transitions on both screen sizes. The maintainer approved the revised frames and both interaction boards on 15 December. Moved them to Chat and voice and Interaction plan. Linked the #102 Watch entry points and archived the earlier window example.
- Added independent drawable sizing and lost-surface recovery to the renderer. The room and pop-out use the same per-track playback worker, decoder, audio clock and diagnostics. Only bounds and controls cross the webview bridge.
- Added per-track pause and resume to the media client. The shared receiver discards queued and late groups while paused and keeps the reserved slot. A connection can watch up to eight tracks.
- Connected Channels and Members to room playback, grid, focus, fullscreen, stop, moving and switching the mini player, and explicit pop-out and return. Screen shares do not trigger a voice join.
- Added AppKit views, child HWNDs and GTK native children for X11 and Wayland. Installed checks are [tracked separately](ACCEPTANCE.md). Keep rollout pending live platform measurements.

## FigCraft review

Open [Sideband workspace.figcraft](../../design/Sideband%20workspace.figcraft) on **Chat and voice**. Start at **Watch a share · desktop**. Watch Mina, then Owen. Focus Mina and choose #general. Open Mina’s name and select Owen. Use the grip to simulate moving the player. Stop twice to stay in #general, or use **Return to room** before stopping.

| Section | Frames |
|---|---|
| Chat and voice → In-room viewer · #104 | **One share**, **Two shares**, **Focus Mina**, **Focus Owen**, **Owen only**, **Stopped watching** and **Stopped watching Owen** each end with **· desktop** or **· compact**. **Watch a share**, **Reconnecting**, **Share ended** and **In a separate window** end with **· desktop**. |
| Chat and voice → Mini player · #104 | **Mini player ·** followed by **Browsing #general**, **Choose share**, **Mina only**, **Watching Owen**, **Choose share from Owen** or **Owen only**. Each has a **· Top left** variant. **Mini player · Stopped watching** ends the flow. All 13 have matching **· compact** frames. |
| Chat and voice → Fullscreen and pop-out · #104 | **Fullscreen · Mina**, **Fullscreen · Owen**, **Pop out · Mina** and **Pop out · Owen**. |
| Interaction plan → In-room viewer · #104 | **Watching in a room** and **Browsing with a mini player**. |

## Verification

- [Replay](../../design/replay/room-viewer.py) produced the same file twice. Eight flows reach all 48 screens through 309 links. Checked 128 transitions across the 26 mini player frames for the correct share, corner, viewport and destination. Before promotion all 53,141 existing nodes were unchanged, including the picker and invitation trial.
- The authenticated two-track test `client_viewers_demux_two_tracks_and_release` passed. Pausing the first track retained its exclusive local slot and disabled keyframe requests for that track alone. The second track delivered another frame during the pause. The first resumed with fresh video on the same slot.
- `cargo test -p socialspeak-desktop --example viewer_smoke` passed for picture sizing and stale or empty bounds. On macOS, run `cargo run -p socialspeak-desktop --example viewer_smoke -- layout`, then repeat with `window` for the comparison.
- The synthetic macOS layout run hid a child, moved and resized it to 640 × 360, recreated its GPU surface, rejected stale bounds and restored 1920 × 1080. The child submitted 300 frames at 59.99 FPS with one missed deadline and p95 draw time of 5.58 ms. The separate window submitted 300 at 59.96 FPS with no misses and 4.93 ms p95. Keep the performance criterion open.
- The second synthetic run confirmed that the pop-out survives until the last surface reference is released. Both targets submitted all 300 frames without missing a deadline. The child delivered 59.96 FPS, 5.05 ms p95 draw and 0.93 ms p95 GPU pass. The window delivered 59.98 FPS, 5.34 ms and 0.67 ms respectively. This measures presentation alone.
- Compared the running browser layout against the approved desktop and compact frames using a simulated media bridge. Single and focused tiles measure 1080 × 423 and 724 × 250. Mini players measure 368 × 249 and 288 × 204. Checked a 608 × 480 viewport for 125% size. Fixed a hit test that mistook the rounded lower corners for an obstruction.
- Isolated type and Clippy checks against Windows and GTK bindings passed for x86_64 Windows and Linux. They used a small Tauri interface stub with GTK linking disabled. Full builds and installed playback on these systems remain open.
- Replayed from `9afbb7f` after promotion. The result is byte-identical. Changes to existing nodes were limited to the two destination pages, the #102 entry points, archived example and return instructions.
- All 83 desktop browser tests passed. The five focused checks covered Watch from both lists, focus and fullscreen with Escape, dialog occlusion, keyboard and pointer movement, switch and return, independent pop-out controls, stop and remote end. All 624 desktop unit tests passed with TypeScript, ESLint and formatting.
- `just check` passed on macOS, including formatting, workspace Clippy, 1,181 passing Rust tests, 10 ignored tests and the plan checks. The pop-out capability is tested separately from the main window. The pop-out only needs the notification plugin’s startup permission check.
- Repeat T-158 at matched physical dimensions. Check live latency, CPU, GPU pass tails, missed deadlines and audio alignment under resizing and concurrent streams. Retain the installed multi-client checks in T-072.
