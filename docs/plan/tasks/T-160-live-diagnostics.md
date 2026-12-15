# T-160 — Live diagnostics and private support reports

Status: awaiting-acceptance
Phase: 4
Size: L
Depends on: T-063, T-076, T-096, T-159
Paths: `apps/desktop/`, `crates/ss-client-core/`, `crates/ss-server/`, `crates/ss-proto/`, `docs/design/`, `docs/user-guide.md`, `docs/testing-app.md`

## Goal

Resolve [#106](https://github.com/tommyri/sideband/issues/106). Keep connection, voice and screen share measurements visible while reproducing a problem. Let a member inspect and share a safe local report.

## Tasks and dependencies

| Step | Depends on | Deliverable |
|---|---|---|
| 1. Design | T-063, T-159 | Review FigCraft navigation, disconnected states, live measurements, storage, recent events and export before changing the UI. |
| 2. Measurements | T-063, T-159 | Inventory available counters and reasons for gaps. Sample transport rates, voice and sender and per-viewer statistics. Collect storage separately from live sampling. |
| 3. Reports | T-076, T-096, 2 | Extend the existing redacted support report and local ZIP. Test that seeded sensitive values stay out of every output. |
| 4. Window | 1, 2, 3 | Connect the approved entry points and views. Reuse one window, follow the current session, preserve history gaps and stop polling on close. |
| 5. Verify | 4 | Compare the running UI with FigCraft. Test lifecycle, reconnects, two streams, export and the effect on CPU and voice. Update the user and testing guides. |

## Acceptance criteria

- Open and refocus from a menu and Ctrl+Shift+D. Resize the window and continue using the main app. Refresh live values at least once per second while open. No stale values after switching servers.
- Cover app version, build, OS, architecture, uptime and folders. Show server and host locally, protocol, RTT, directional loss, packet and byte totals, throughput, reconnects and last disconnect reason.
- Include codec, bitrate, frame duration, jitter, per-speaker loss, late and concealed packets, input level, voice activation, processing, devices and rates. Keep existing graphs and global input diagnostics.
- Include source, resolution, FPS, encoder, target and actual bitrate, renditions and viewer count when sending. Track FPS, bitrate, drops, decode errors, rendition and audio alignment for each watched stream across room, mini player and pop-out.
- Show per-server and attachment caches, database and log sizes, folder actions and recent copyable events. Give a reason for each unavailable metric, including while offline.
- Copy and ZIP cover every section without message text, hostnames, local paths, user identifiers, credentials, keys or tokens. No automatic upload. Compare performance with the window open and closed on installed builds.

## Progress

- Started 15 December 2026 alongside T-161. T-063 already samples transport and audio while its panel is open. T-159 shares a playback worker across presentation modes. Started tracing those sources and the T-076 export boundary. Design decisions requested.
- The maintainer chose a separate resizable window, six sections, folder actions without cache deletion, and redacted reports. Quinn measures loss on the sending side. Work started on an authenticated request for the other end of the current connection.
- Drew the window and interaction boards in the shared workspace. Checked the desktop, compact light, offline and report layouts and opened the draft for review. All 60,233 earlier nodes remain unchanged.
- The maintainer approved #106 and both interaction boards on 15 December. Promoted them to Settings and Interaction plan. Build → Diagnostics, Ctrl+Shift+D and Audio settings use the same native window. Its webview runs independently of the main account and chat subscriptions.
- Added GetConnectionStats for the authenticated connection only. A loopback test verified guest counters against the server and checked stale traffic samples, peer loss and reconnects across a server restart. Sender FPS and bitrate are full-rendition session averages.
- The report previews a frozen snapshot. The window displays host, room and folder names separately. Only categorized events and measurements enter the ZIP. Browser checks exercised two shares, switching tabs, a folder action, a private report and disconnect. Corrected accidental redaction of recorder timestamps found during visual review.

## FigCraft review

Open [Sideband workspace](../../design/Sideband%20workspace.figcraft) on **Settings**. In **Settings → Diagnostics · #106**, all frame names start with **Diagnostics ·**.

- Start **Overview**. Choose **Connection**, **Voice**, **Screen sharing**, **Storage** or **Logs**. Use Copy logs to see **Logs copied**.
- Choose Preview report for **Report preview**. Copy or save to see **Report copied** or **Bundle saved**.
- Inspect **Offline** and **Overview · compact and light**.
- In **Interaction plan → Diagnostics · #106**, read **Inspect a live session** and **Read the measurements**.

## Verification

- Replayed the [approved sections](../../design/replay/diagnostics-attachments.py) from `9a509b0`. The result was byte-identical. Across both tasks, 16 flows reach 45 screens through 179 links.
- Compared the running window with the desktop and compact light frames using a simulated bridge. Adjusted hover styling and added a regression test to preserve complete ISO timestamps when redacting reports.
- The server authorization audit now checks that the reply uses the authenticated connection ID. All seven audit checks passed. Native tests also cover bounded event history and exclusion of private text and speaker identities.
- All 632 desktop unit tests and 86 browser checks passed, including live updates, two watched shares, report preview and disconnect. TypeScript, ESLint, formatting and the production build passed.
- `just check` passed on macOS with 1,197 Rust tests passing and 10 ignored. Formatting, Clippy, protocol documentation and plan checks passed. `just check-deps` also passed.
- [Installed checks](ACCEPTANCE.md) remain open for window behavior, device changes, live streams, folder actions and local ZIP export. Compare CPU, audio underruns and playback with the window open and closed using the [test procedure](../../testing-app.md#live-diagnostics).
