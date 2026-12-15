# T-151 — Show live shares and Watch on member rows

Status: done
Phase: 5
Size: M
Depends on: T-073, T-141
Paths: `apps/desktop/src/`, `apps/desktop/src-tauri/src/`, `apps/desktop/e2e/`, `docs/design/`, `docs/user-guide.md`

## Goal
Resolve [#102](https://github.com/tommyri/sideband/issues/102). Identify
who is sharing and offer a clear action in Channels and Members.

## Scope
- Confirm controls and states in FigCraft before UI implementation.
- Reuse the member row and current track permissions in both surfaces.
  Keep the separate native viewer. Handle opening, watching and closing.

## Out of scope
Selecting capture sources (#107) and embedding the viewer (#100 and #104).

## Acceptance criteria
- Keep the indicator and action on one row with the sharer, including
  long names and compact layouts. Preserve member actions and drag behavior.
- Test the sharer, another room, the same room and an active viewer.
  Show why joining is required in place and never join automatically.
- Support activation from the indicator or Watch. Name the sharer for
  assistive technology. Check contrast, hover, focus, busy and disabled
  states, failed opens and ended shares. Avoid duplicate subscriptions.
- Compare both surfaces to the approved frames and update the walkthrough,
  previews and user guide.

## Notes from implementation

Started 15 December 2026 alongside T-150. The server already limits track
visibility to authorized rooms and subscriptions to the current voice room.
The maintainer chose to bring the viewer forward with Watching. The
[approved design](../../design/README.md) pairs Channels and Members.

Both lists share a single opening state for each server and track. The
viewer command restores and focuses a matching native window before
requesting a new subscription. The screen snapshot reads the watched
track IDs directly without cloning diagnostic data for every viewer.

## Verification

- Compared Channels and Members to the [approved frames](../../design/README.md)
  in Chromium at 760 × 600 and 1440 × 900. Checked keyboard focus, both click
  targets, long names, voice flags, hover and disabled states. Text contrast
  was at least 5.5:1 in light and dark themes.
- 70 browser tests passed, including both layouts with simultaneous shares,
  delayed opens, repeated activation, viewer close and a stopped share.
  The 599 frontend tests include failed opens, focus failures and retry.
- 240 Rust desktop tests passed with two existing credential tests ignored.
  A Tauri mock verifies matching the server and track through window removal.
  Check actual window restoration and playback during the
  [multi-computer test](../../testing-app.md#adaptive-screen-share-quality-t-074). The browser bridge simulates
  screen shares.
