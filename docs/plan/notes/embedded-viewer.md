# Embedding screen shares in the voice room

[Issue #100](https://github.com/tommyri/sideband/issues/100) investigates where
to draw video. [#104](https://github.com/tommyri/sideband/issues/104) will
build the room experience. The experiment changes only the
presentation target. That isolates the cost of embedding while preserving
the QUIC transport and shared audio clock in [rules 5–7](../../design/decisions.md#screen-sharing-must-fit-the-transport-we-have).

## What the current viewer tells us

[T-100 on macOS](screenshare-livekit-research.md#results-2026-11-16-macos)
measured 15–17 ms from capture to decoded frame on QUIC over loopback,
versus 44–107 ms on LiveKit. QUIC sustained 30 fps on full-motion 1080p30.
Those timings end before presentation. [T-072](../tasks/T-072-stream-viewer.md)
still needs physical checks for glass-to-glass latency (under 150 ms on LAN,
300 ms via VPS) and voice alignment (±60 ms).

Today [playback](../../../apps/desktop/src-tauri/src/viewer.rs) schedules
each track independently. Its FPS counter advances when a frame becomes
eligible for display. The [wgpu presenter](../../../apps/desktop/src-tauri/src/viewer_gpu.rs)
can still skip an occluded surface or redraw the same frame on another tick.
Count unique frames separately from draws. The presenter currently reads
its window size and recreates a lost surface from that window. Both must
follow the actual video target when embedded.

## Four options

These are engineering expectations relative to the native viewer. The
measurements below compare the first option with the current window.

| Path | Latency, frame rate and resource cost | Composition and multiple streams |
| --- | --- | --- |
| Native child surface | Reuse native decode, texture rendering and aspect fit. Similar CPU, GPU and frame pacing are plausible if layout updates stay off the frame path. Extra compositor work and swapchain stalls during resize need measuring. | Place a child over each visible tile or draw a whole grid on one surface. The latter saves swapchains but requires shared GPU resources and tile hit testing. DOM overlays need explicit coordination. Fullscreen resizes the host. Pop-out can reuse the current renderer. |
| Rust decode to canvas or WebGL | Readback from a GPU frame, conversion, IPC and upload can add CPU work, GPU transfers and queue delay. Under load, discard stale frames or lose latency as well as FPS. | CSS handles grid, focus, clipping and overlays. Fullscreen the container with controls. Pop-out needs a second webview or a handoff to the native presenter. Each track adds pixel traffic even when CSS shrinks it. |
| WebCodecs to canvas | Send compressed access units. Hardware decode could sustain the source rate with little CPU work. Software decode, decoder queues and browser composition can lower FPS and add latency. GPU cost depends on how the engine imports and draws frames. | Same DOM advantages as canvas. Budget a decoder per active track and test concurrent hardware sessions. Moving playback to another webview or native window may require restarting at a keyframe. |
| Borderless native window | Closest reuse of today's CPU and GPU path. Expect similar steady-state latency and FPS, with added window-manager work and visible lag possible during movement. | One window per tile multiplies focus and stacking problems. A single grid window still needs overlay coordination. Fullscreen and detaching are straightforward in principle. Reliable docking across platforms is the blocker. |

### Native positioning

[Tauri exposes the platform webview](https://docs.rs/tauri/latest/tauri/webview/struct.Webview.html#method.with_webview).
Each adapter must supply [supported display and window handles](https://docs.rs/wgpu/latest/x86_64-apple-darwin/wgpu/enum.SurfaceTarget.html)
and keep the native target alive through surface teardown.

- **macOS** — Start with a sibling [NSView ordered above WKWebView](https://developer.apple.com/documentation/appkit/nsview/addsubview%28_%3Apositioned%3Arelativeto%3A%29).
  A [child NSWindow](https://developer.apple.com/documentation/appkit/nswindow/addchildwindow%28_%3Aordered%3A%29)
  can move with its parent but still needs independent clipping and resizing.
- **Windows** — Test a [child HWND](https://learn.microsoft.com/en-us/windows/win32/winmsg/window-features)
  in parent client coordinates, including sibling clipping against WebView2,
  mixed DPI and focus. An owned popup has separate stacking rules.
- **Linux** — Test an [X11 child](https://www.x.org/docs/X11/xlib.pdf#page=42)
  and a [Wayland subsurface](https://wayland.freedesktop.org/docs/html/apa.html#protocol-spec-wl_subsurface)
  under GTK separately. Wayland applies position with the parent commit and
  does not clip a subsurface to its parent. [GTK cannot read global window
  coordinates on Wayland](https://docs.gtk.org/gtk3/method.Window.get_position.html),
  so a separately positioned top-level window cannot reliably follow a tile.

Both native approaches sit outside CSS stacking. Send the visible tile
rectangle and clip on layout, scroll, scale and monitor changes. Coalesce
updates and reject stale ones. Before showing an overlapping menu, dialog
or toast, hide the affected native surface and confirm it is hidden. Restore
only after the last overlap clears and geometry is current. Test rapid
scroll and input during these transitions. This approach can interrupt
video visibly. Keeping video visible beneath translucent UI would require
additional composition work.

### Moving pixels across the bridge

One tightly packed RGBA pass at 1920 × 1080 × 4 × 60 is **497,664,000
bytes/s per stream**. Four full streams approach 2 GB/s per pass. Eight-bit
4:2:0 reduces one stream to 186,624,000 bytes/s before padding. These are
payload calculations. Actual copies and upload times depend on the path.
[Tauri's custom protocol](https://docs.rs/tauri/latest/tauri/struct.Builder.html#method.register_asynchronous_uri_scheme_protocol)
can serve bytes on demand. Limit requests to the authorized viewer, disable
caching and keep only the latest frame. [WebView2 shared buffers](https://learn.microsoft.com/en-us/dotnet/api/microsoft.web.webview2.core.corewebview2.postsharedbuffertoscript)
can avoid a transfer copy on Windows. Buffer ownership, GPU upload and
equivalent macOS and Linux bridges still need proof.

### WebCodecs availability

[Tauri uses the installed engines](https://v2.tauri.app/reference/webview-versions/).
These are findings from documentation and upstream code. Each packaged app
needs a runtime check on its own origin.

| Engine | VideoDecoder availability | H.264 uncertainty |
| --- | --- | --- |
| WKWebView | [Safari 16.4 shipped WebCodecs video](https://webkit.org/blog/13966/webkit-features-in-safari-16-4/). [WebKit preferences](https://github.com/WebKit/WebKit/blob/main/Source/WTF/Scripts/Preferences/UnifiedWebPreferences.yaml#L7050-L7067) condition Cocoa availability and disable it in Lockdown Mode. | Check the actual OS build and profile. [WebKit fixed H.264 output ordering in 26.4](https://webkit.org/blog/17862/). |
| WebView2 | Expected in modern [Chromium-based WebView2](https://learn.microsoft.com/en-us/microsoft-edge/webview2/webview2-api-reference). [Chrome shipped it in 94](https://developer.chrome.com/blog/new-in-chrome-94) and [Microsoft's listed exclusions](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/browser-features#web-platform-features) omit it. | Verify the installed runtime with the actual stream, including hardware acceleration under concurrent load. |
| WebKitGTK | Current upstream GStreamer builds enable video by default. [WebKitGTK 2.48 documents hardware preference handling](https://www.webkitgtk.org/2025/04/08/webkitgtk-2.48.html). | [GStreamer checks available codecs](https://github.com/WebKit/WebKit/blob/main/Source/WebCore/platform/graphics/gstreamer/GStreamerRegistryScanner.cpp). Installed plugins and profile support vary. The engine can fall back to software. |

Check secure context, `VideoDecoder` and [`isConfigSupported`](https://www.w3.org/TR/webcodecs/)
for each rendition's codec string and dimensions. Decode real
[Annex B access units](../../../crates/ss-video/src/renditions.rs) with
[`description` omitted and parameter sets at the IDR](https://www.w3.org/TR/webcodecs-avc-codec-registration/).
Bound the decode queue, close frames promptly and exercise resets and
rendition switches. A successful probe alone establishes neither sustained
frame rate nor hardware acceleration.

## Requirements shared by all four paths

- Keep one [subscription](../../../crates/ss-client-core/src/media/viewer.rs)
  per watched track. Change the visible target for focus, fullscreen and
  pop-out. Stop, share end, room exit, permission loss or disconnect must
  clear cached pixels, unsubscribe and announce the change.
- Preserve [48 kHz scheduling](../../../crates/ss-video/src/decode.rs), sender
  cadence without audio and late-frame drops. Native paths retain the
  scheduler. Browser paths need a mapping from Rust's audio clock to local
  presentation deadlines, with stale frames dropped again at draw time.
  Keep FPS, bitrate, rendition, drops and estimated skew per track for #106.
- Give each tile a named region and keyboard controls for focus, fullscreen,
  stop and any pop-out. Keep controls outside native pixel bounds and expose
  equivalent controls in a detached window. Use [accessible status messages](https://www.w3.org/WAI/WCAG22/quickref/#status-messages)
  for reconnect and end. Escape closes the [active dialog](https://www.w3.org/WAI/ARIA/apg/patterns/dialog-modal/)
  first, then exits fullscreen and restores focus to the invoking control.
## macOS comparison, 15 December 2026

The [viewer smoke example](../../../apps/desktop/src-tauri/examples/viewer_smoke/surface.rs)
uses the production wgpu presenter in both modes. The standalone window is
the control. The prototype places an AppKit child over a blank WKWebView in
the same window. Only the main thread creates the view and surface. The
worker owns presentation and drops the surface before exiting.

On an M4 Pro running macOS 27.0.1, build the debug example once, then run
these four trials in the foreground on the same display.

```sh
cargo build -p socialspeak-desktop --example viewer_smoke
for mode in window child child window
do
  target/debug/examples/viewer_smoke "$mode"
done
```

Use a 1920 × 1080 physical drawable and a 60 Hz synthetic source. The runs
below used 2× backing scale. Each run warms up for 60 draws and then schedules
300 unique timestamps, cycling eight prebuilt 1080p RGBA images. Count only
draws that reach present. Measure wall time from draw entry through handing
the drawable to the queue. Count missed deadlines against the next 60 Hz
tick. CPU is the process user and system time delta from
[Mach task accounting](https://github.com/apple-oss-distributions/xnu/blob/main/osfmk/kern/task.c)
in units of one core. The process GPU counter returned zero, so the probe
uses [wgpu timestamp queries](https://docs.rs/wgpu/30.0.0/wgpu/struct.RenderPassTimestampWrites.html)
around the final render pass, read back once after timing.

| Target, in run order | Submitted | FPS | Draw p50 / p95 (ms) | CPU | GPU pass p50 / p95 (ms) | Missed deadlines |
|---|---:|---:|---:|---:|---:|---:|
| Window A | 300 | 59.99 | 3.74 / 5.93 | 28.78% | 0.131 / 0.525 | 0 |
| Child A | 300 | 60.00 | 3.39 / 5.96 | 26.84% | 0.249 / 1.320 | 0 |
| Child B | 300 | 59.96 | 3.50 / 5.22 | 27.06% | 0.148 / 0.578 | 0 |
| Window B | 300 | 59.97 | 2.68 / 4.49 | 21.53% | 0.378 / 0.479 | 0 |

All 1,200 frames reached the presentation queue on time. Draw and CPU
ranges overlap. GPU tail cost was higher in the child runs, particularly
Child A. These short runs show feasibility at the target cadence. They
cannot establish performance parity. An exploratory run on a different
960 × 540 drawable had timing outliers in **both** modes, including 151
late child submissions in one run. The harness now checks the physical
dimensions. Repeat across scales and monitor moves before shipping.

This isolates presentation. It excludes network, decode, audio synchronization,
real chat layout, the browser's separate processes, scanout and display
latency. GPU timings exclude texture preparation and compositor work.
Do not add these percentiles to the earlier loopback figures. For #104,
repeat with live video, concurrent tracks, overlays and resizing, including
a run on each supported window system. Compare frame pacing, GPU tails and
glass-to-glass latency with the detached viewer on the same hardware.

## Decision approved 15 December 2026

Keep decode and presentation native. Use a child surface for visible room
video, keeping the existing standalone window for explicit pop-out. Keep
controls in accessible web content and coordinate clipping before showing
overlays. Keep rule 5 unchanged. First validate layout, teardown and overlay
ordering on macOS, then validate the Windows and Linux hosts before enabling
each. Revisit the decision if a host cannot meet those requirements. The current viewer
still opens a separate window. [T-159](../tasks/T-159-in-room-viewer.md)
will implement this change after FigCraft review.
