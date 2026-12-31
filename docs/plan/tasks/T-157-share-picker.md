# T-157 — Choose a screen or window

Status: done
Phase: 5
Size: M
Depends on: T-071, T-073, T-153
Paths: `crates/ss-video/`, `apps/desktop/`, `docs/design/`, `docs/user-guide.md`, `DESIGN.md`, `docs/plan/tasks/ACCEPTANCE.md`

## Goal

Resolve [#107](https://github.com/tommyri/sideband/issues/107). Make it easy to identify the right source before sending any video.

## Tasks and dependencies

| Step | Depends on | Deliverable |
|---|---|---|
| 1. Design | T-153 | Review the two tabs, thumbnail states, keyboard path, compact footer, permission and portal flows in FigCraft. Get approval before implementing the UI. |
| 2. Enumerate | T-071 | Name screens and applications, omit unusable and own windows, bound local thumbnails and distinguish missing permission from ordinary failures. |
| 3. Choose and share | 1, 2, T-073 | Refresh, navigate with keyboard and screen reader, start only a deliberate selection and remember successful quality and cursor settings per server. |
| 4. Verify | 3 | Compare the running dialog to the design, exercise the native boundary, update the guide and record installed checks. |

## Acceptance criteria

- [x] The approved Screens and Windows tabs have readable labels, app icons, local previews and Refresh. Sideband, empty and untitled windows are absent.
- [x] Arrow keys move between choices and Enter shares. Switching tabs and refreshing clear selection. No source, title or preview is persisted.
- [x] Only missing macOS access prompts for Screen Recording. Wayland offers one system picker without previewing it.
- [x] The compact footer, per-server defaults, error recovery and accessible names have test coverage. The user guide matches.

## Progress

- The maintainer chose tabs and Refresh. Remember quality and cursor per server, never a source. Defer sharing every window of one app.
- Approved the 14 picker frames and **Choosing a share**. Promoted them to Chat and voice and Interaction plan. Updated the voice dock links and retained the original light example for reference.

- Added native app icons with a window symbol fallback, screen names, local JPEG thumbnails capped at 320 pixels on the longer side, and two concurrent captures at most. Only the active tab requests previews. A failed preview leaves a named source selectable.
- Wait for capture consent and server acceptance before saving quality and cursor. Keep the picker open on failure. Added keyboard and screen reader labels and updated the [user guide](../../user-guide.md#share-your-screen-or-a-window).

## Verification

- Replayed the approved design against the previous workspace in memory. The result was byte-identical. Checked the voice dock links and inspected the dark, light, keyboard, compact, permission and portal states against the running UI with synthetic sources.
- `just check` passed, including window filtering, preview geometry and JPEG encoding. `pnpm check` passed 624 tests. The 80 Playwright cases include selecting a window by keyboard, refreshing, using Enter and reopening at the 608 × 480 CSS viewport equivalent to 125% at 760 × 600.
- Verified a bundled macOS system application icon renders as a 64 × 64 PNG. Cross-checked the isolated Windows and X11 adapter modules with Clippy against the Windows MSVC and Linux GNU targets.
- Browser fixtures simulate the native bridge. Installed permission prompts, screen readers, actual captured sources and the end-to-end stream remain in the [T-073 matrix](ACCEPTANCE.md#screen-share).
