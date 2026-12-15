# T-158 — Decide how to embed watched shares

Status: done
Phase: 5
Size: M
Depends on: T-072, T-100, T-150, T-151
Paths: `docs/plan/notes/`, `docs/design/decisions.md`, `apps/desktop/src-tauri/examples/`, `apps/desktop/src-tauri/src/viewer_gpu.rs`

## Goal

Resolve [#100](https://github.com/tommyri/sideband/issues/100). Choose how to present watched video inside a room while preserving the shared audio clock.

## Tasks and dependencies

| Step | Depends on | Deliverable |
|---|---|---|
| 1. Compare | T-072, T-100 | Research native children, decoded frames in the webview, WebCodecs and docked windows. Cover all three platforms, overlays, focus, accessibility and multiple streams. |
| 2. Measure | 1 | Compare a macOS prototype to the current viewer on the same workload. Report latency, throughput, CPU and GPU costs with limits. |
| 3. Decide | 2, T-150, T-151 | Get maintainer approval, record rule 6 and align #104 with the decision. |

## Acceptance criteria

- [x] A sourced research note covers all four options including fullscreen, pop-out and synchronization.
- [x] A reproducible macOS comparison separates presentation costs from network and decode.
- [x] The maintainer approves the decision, rule 6 records it and #104 reflects it.

## Progress

- Compared four approaches and measured an AppKit child over WKWebView against the native window. Both submitted all 600 frames at roughly 60 FPS. The child had higher GPU tail times. The maintainer approved the built-in player with explicit pop-out.
- Updated [rule 6](../../design/decisions.md#screen-sharing-must-fit-the-transport-we-have), [#104](https://github.com/tommyri/sideband/issues/104) and [T-159](T-159-in-room-viewer.md). The current viewer still opens a separate window.

## Verification

See the four-run comparison, limitations and commands in [the research note](../notes/embedded-viewer.md).
