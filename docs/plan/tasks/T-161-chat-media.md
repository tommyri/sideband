# T-161 — Media previews and file cards in chat and DMs

Status: awaiting-acceptance
Phase: 3
Size: L
Depends on: T-045C, T-149, T-153
Paths: `apps/desktop/`, `crates/ss-client-core/`, `docs/design/`, `docs/user-guide.md`

## Goal

Resolve [#112](https://github.com/tommyri/sideband/issues/112). Let members see photos and play videos where they were posted, browse several photos and control downloads in channels, room chat and DMs.

## Tasks and dependencies

| Step | Depends on | Deliverable |
|---|---|---|
| 1. Design | T-045C, T-149, T-153 | Confirm preview policy and file actions. Review FigCraft desktop, compact, keyboard, loading and failure states before UI changes. |
| 2. Native transfers | T-045C | Expose bounded progress, cancellation, typed failures and safe operations on completed downloads. Preserve authenticated, pinned requests and unique filenames. |
| 3. Preview policy | T-045C | Carry available dimensions into the bridge, bound automatic loads, reserve space for missing metadata, release previews and keep external link images opt-in. |
| 4. Conversations | 1, 2, 3 | Implement a shared grid, image viewer, inline video, file cards and accessible transfer controls. Respect device settings in all conversations. |
| 5. Verify | 4 | Test permissions, media limits, layout stability, keyboard use, cancellation and retries. Compare running layouts to FigCraft and update the user guide. Record installed codec and file manager checks separately. |

## Acceptance criteria

- Eligible media loads within the approved limits. Images keep their proportions without moving the transcript as they decode. Multiple images form a grid. Open, zoom, move between images, save and close with focus restored.
- Video has a poster, inline controls and fullscreen. Unsupported playback, over-limit media and expired or removed files have distinct explanations and appropriate actions. Retention policy and cleanup stay with #97 and #98.
- File cards expose the type, icon, filename, size, progress, cancel and completed file actions. Aborted and failed saves leave no partial file. A webview cannot supply an arbitrary path to open.
- Keyboard and accessible names work in channels, room chat and DMs at desktop and compact sizes. No attachment credentials cross into the webview. External images still need consent.

## Progress

- Started 15 December 2026 alongside T-160. T-045C provides pinned native requests, click-to-load previews and unique downloads. The protocol has optional width and height but the desktop attachment bridge currently omits them. Started work on native transfer controls and requested design decisions.
- The maintainer chose visible-only automatic loading up to 5 MiB for images and 10 MiB for videos, a device switch under Display, local posters without autoplay and manual loads for larger files. Open applies only to verified media and documents. Show in folder applies to all completed downloads.
- Added dimensions to the generated bridge type. Authenticated loopback checks passed for progress, exact-limit transfer and refusal above the limit. Work continues on native file actions.
- Opened the draft for review. The [replay](../../design/replay/diagnostics-attachments.py) was byte-identical on two runs. Across both issues 16 flows reach all 45 screens with 179 links.
- The maintainer approved #112 and both interaction boards on 15 December. Promoted them to Chat and voice, Settings and Interaction plan. Added the Display switch, visible-only loads with three concurrent automatic transfers, local posters, a keyboard image viewer and native download controls.
- Twelve native attachment tests passed. Downloads are staged until complete. Open requires a matching file type and extension. Both actions check the saved bytes against their digest and accept a handle from a successful save. The latest 256 native receipts stay available during the app session.
- Compared the running chat against the approved desktop and compact frames. Browser tests used a simulated bridge and locally generated media. The grid measured 552 × 266 and 552 × 174 before and after decode. Checked zoom and focus return, progress, cancellation and retry, saved actions, removed files, unsupported media, video fullscreen, and the preview switch across reload.

## FigCraft review

Open [Sideband workspace](../../design/Sideband%20workspace.figcraft) on **Chat and voice**.

| Section | Frames and actions |
|---|---|
| Chat and voice → Chat attachments · #112 | Start **Attachments · Gallery**. Choose Download for **Downloading**, then Cancel for **Cancelled** or the progress bar for **Saved**. **Loading**, **Manual**, **Removed**, **Reveal only**, **Compact**, **Focus**, **Direct message**, **Single image** and **Image over limit** use the same prefix. |
| Chat and voice → Chat attachments · #112 | Start **Attachments · Video**. Try Play for **Playing** and the fullscreen control. Also see **Large**, **Unsupported** and **Compact video**. |
| Chat and voice → Image viewer · #112 | **Viewer · Night Shift.png**, **After the rain.jpg** and **Blue hour.jpg** have fit and **· 150%** versions, each ending in **· desktop** or **· compact**. Use the arrows and zoom buttons. **Video · Fullscreen** returns to inline playback. |
| Settings → Automatic previews · #112 | **Display · Automatic previews on** and **Display · Automatic previews off**. Close the dialog to see the chosen behavior. |
| Interaction plan → Chat attachments · #112 | **Preview media in a conversation** and **Control a download**. |

## Verification

- Replaying the approved sections from `9a509b0` reproduced the workspace byte for byte. The desktop and compact browser checks used real image and video data with a simulated native bridge.
- Removing the empty attachment container let paragraph and reaction margins collapse on text-only messages. Kept paragraph margins inside the message body to restore the 8 px gap without coupling the two stylesheets.
- All 632 desktop unit tests and 86 browser checks passed. These include the media flows at 760 and 1440 px wide and reaction spacing at 760 and 1280 px wide. TypeScript, ESLint, formatting and the production build passed.
- `just check` passed on macOS with 1,197 Rust tests passing and 10 ignored. Formatting, Clippy, protocol documentation and plan checks passed. `just check-deps` also passed.
- [Installed checks](ACCEPTANCE.md) remain open for screen readers, platform codecs, fullscreen playback, cancellation, file manager actions and download markings. The native macOS quarantine test passed.
