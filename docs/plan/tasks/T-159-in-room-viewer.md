# T-159 — Watch shares in the room

Status: todo
Phase: 5
Size: L
Depends on: T-150, T-151, T-158
Paths: `apps/desktop/`, `docs/design/`, `docs/user-guide.md`

## Goal

Resolve [#104](https://github.com/tommyri/sideband/issues/104). Show watched shares above room chat. Use the built-in player and explicit Pop out approved in [T-158](../notes/embedded-viewer.md#decision-approved-15-december-2026).

## Tasks and dependencies

| Step | Depends on | Deliverable |
|---|---|---|
| 1. Design | T-150, T-151, T-158 | Review one stream, grid, focus, fullscreen, pop-out and stopping in FigCraft before UI work. |
| 2. Integrate | 1 | Reserve a visible rectangle in the room. Render to an AppKit child first. Update bounds on scroll, resize and scale changes. Clip or hide video before overlays appear. Restore the correct target after surface loss. |
| 3. Extend and verify hosts | 2 | Check a child HWND on Windows, X11 child and Wayland subsurface under GTK. Verify each host before rollout. |
| 4. Validate | 3 | Repeat the T-158 comparison, exercise multiple streams, keyboard and permissions, and update the guides. |

## Acceptance criteria

- [ ] Watching opens inside the room. One stream fills the area. Multiple streams support grid and focus.
- [ ] Escape exits fullscreen. Menus, dialogs and toasts stay visible. Explicit Pop out and return keep one subscription per track, the shared 48 kHz clock and accessible controls.
- [ ] Individual stop, share end, leaving the room, disconnect and permission loss release the right surfaces and explain the change.
- [ ] Viewer statistics remain available. Latency and frame rate match or beat the T-158 baseline. Decisions and user guide agree.

## Progress

- The maintainer approved the rendering approach and optional pop-out. Ready for a separate FigCraft design review.

## Verification

Repeat T-158 at matched physical dimensions. Check live latency, CPU, GPU pass tails, missed deadlines and audio alignment under resizing and concurrent streams. Retain the installed multi-client checks in T-072.
