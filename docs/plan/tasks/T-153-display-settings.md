# T-153 — Display settings

Status: done
Phase: 3
Size: L
Depends on: T-042, T-126, T-127, T-152
Paths: `apps/desktop/`, `docs/design/`, `DESIGN.md`, `docs/user-guide.md`, `docs/alpha-test-checklist.md`, `docs/plan/tasks/ACCEPTANCE.md`

## Goal

Resolve [#155](https://github.com/tommyri/sideband/issues/155). Let a member
choose a readable theme, interface size, clock and conversation density.
Use one set of preferences across Settings, conversations, Welcome and dialogs.
Keep the current appearance for an untouched installation.

## Tasks and dependencies

| Step | Depends on | Deliverable |
|---|---|---|
| 1. Agree on the settings | T-042 | Settle defaults, storage scope and sizing. Draft the controls, compact layout, main screens in light mode and keyboard behavior in FigCraft. Get frame approval. |
| 2. Apply display preferences | 1 | Replace the placeholder switch with a single source of truth. Load a validated preference before the first paint. Update the native window, webview, dialogs and popovers together. Track OS changes in system mode. |
| 3. Check both themes | 2, T-126, T-127, T-152 | Map shared and local colors, including focus, status, disabled and selected states. Check chat, Welcome, voice, settings, emoji, reactions, toasts and screen sharing. |
| 4. Fit controls and messages | 2 | Scale text and controls together. Keep actions reachable at 760 × 600. Compact spacing changes the message layout while preserving links, controls, replies, reactions, attachments and scroll position. |
| 5. Format dates and times | 2, T-152 | Use one formatting policy for visible dates and times, including message history, search, retries, reactions, admin history, devices and Welcome events. Keep stored instants and event input zones intact. |
| 6. Verify and document | 3–5 | Exercise immediate changes, relaunch, keyboard and screen reader use, system changes, compact and wide layouts. Revisit the [light-theme acceptance row](ACCEPTANCE.md) and report installed checks separately. Update the design guide and user guide. |

## Acceptance criteria

- Every change applies immediately. Reopening Settings and restarting retain
  the choice. Damaged settings cannot prevent startup. Switching away from
  system theme stops following the OS.
- Dark, Light and Match system work from first paint. Verify contrast in
  both palettes, visible keyboard focus, accessible names and selected states.
- At every size the smallest supported window can still reach the settings,
  composer, voice controls and dialog actions. Both message densities preserve
  reading order and keep the author, timestamp and interaction targets usable.
- Check midnight, noon, a date boundary and a time-zone change in both clock
  formats and with system preferences. Preserve the instant shown to each
  member for the same Welcome event.

## Progress

Started 15 December 2026 alongside [T-154](T-154-microphone-controls.md).
The initial review found the only theme switch in the placeholder
conversation and separate time formatters throughout the desktop app.

On 15 December the maintainer confirmed per-device choices with Dark,
100%, 24-hour and Comfortable as defaults. Changes apply immediately.
Keep emoji motion tied to reduced motion and skin tone in the per-server
picker. The first light-theme export revealed that emphasized Markdown
had a separate color from the surrounding text. The revised example
includes both emphasized text and the server’s accent on light surfaces.
The maintainer approved the frames and interaction plans on 15 December.
Moved the [Display designs](../../design/replay/display_settings.py) to the
themed pages with the [joint replay](../../design/replay/display-and-microphone.py).

The desktop loads validated preferences before showing the native window.
Shared colors cover dialogs,
Welcome, highlighted code and reaction surfaces. The selected clock also
controls displayed dates. The 24-hour option puts the day first and the
12-hour option puts the month first. Match system uses the device locale.
All three show events in the member’s local time zone.

Native webview zoom reflows the settings picker and composer at the
smallest window. Compact messages retain the original font size and
interaction targets.

## FigCraft review

Open [Sideband workspace.figcraft](../../design/Sideband%20workspace.figcraft)
on **Settings** or **Chat and voice**. In **Display · Dark**,
choose **Light**, **12-hour** and **Compact**, then close Settings. Compare
the conversation with **Chat · Comfortable**. From **Display · Dark** try
125% and compare the scrolled example. The prototype links selected routes.
Each setting works independently in the app.

Start **Light · Welcome** for the member flow. Select **Green Room chat**,
**Join voice** and **Share screen** to see the picker. Cancel to return to
the room. **Light · Audio** shows the controls from
[T-154](T-154-microphone-controls.md#figcraft-review).

| Section | Frame names |
|---|---|
| Settings · Display · #155 | Display · Dark, Display · Light, Display · Match system in dark, Display · Match system in light, Display · Keyboard focus |
| Settings · Display · #155 | Display · 90%, Display · 110%, Display · 125% at 760 × 600, Display · 125% scrolled |
| Settings · Display · #155 | Display · 12-hour, Display · System clock, Display · Compact, Display · Light · 12-hour, Display · Light · Compact, Display · Light · 12-hour · Compact, Light · Audio |
| Chat and voice · Display in chat · #155 | Chat · Comfortable, Light · Comfortable, Chat · Compact, Light · Compact · 12-hour |
| Chat and voice · Light theme · #155 | Light · Welcome, Light · Before voice, Light · In voice and screen sharing, Light · Choose what to share |
| Chat and voice · Light theme · #155 | Light · Reactions and focus, Light · Emoji picker, Light · Who reacted, Light · Reaction limit toast, Light · Remove emoji |
| Interaction plan · Display preferences · #155 | Display on this device, Size, time and message spacing |

## Verification

On 15 December, compared the running app with the approved frames at
760 × 600 and 1440 × 900. Fixed the selected light swatch and wrapping
of the composer actions with Channels open at 125%. Checked the smallest
layout at a simulated 608 × 480 logical viewport.

- Replaying the design from the previous workspace gave identical bytes.
  Checked frame bounds, links and focus examples. Solid text and background
  pairs sampled in the design met 4.5:1 contrast.
- The desktop checks passed, including 617 unit and component tests.
  They cover invalid or unavailable storage, following and leaving the
  system theme, midnight, noon, date boundaries and time-zone changes.
- All 78 Chromium tests passed with the desktop bridge fixture. The
  light-theme check exercised the reaction toast, Who reacted and both
  Remove emoji dialogs. T-126 and T-127 retain the installed checks in the
  [acceptance matrix](ACCEPTANCE.md).
- An isolated macOS debug build opened in Dark on first launch. Native
  theme changes, zoom, restart with a profile and screen readers still
  need the [installed checks](../../alpha-test-checklist.md#mac-and-windows--display-settings).
