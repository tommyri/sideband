# T-152 — Customize the server welcome page

Status: done
Phase: 3
Size: L
Depends on: T-148, T-150
Paths: `apps/desktop/`, `crates/ss-server/`, `crates/ss-client-core/`, `crates/ss-proto/`, `docs/plan/02-protocol.md`, `docs/design/`, `DESIGN.md`, `docs/user-guide.md`, `docs/alpha-test-checklist.md`

## Goal

Let admins introduce their community without choosing a conversation or
starting audio for members. Build on the [approved member view](T-150-chat-first-voice-rooms.md#figcraft-review)
and the [settings conflict flow](T-148-live-server-settings.md).

## Customization scope

Use Markdown for the greeting, announcement body and additional text
sections. Provide a formatting toolbar and keyboard shortcuts so admins can
edit without memorizing syntax. Keep titles, button labels and alt text
plain. Store editable source and use the same rendering rules in Preview
and the member view.

The **Layout** tab controls the page’s appearance and reading order.

- Pick an accessible accent color for Welcome from a curated palette.
- Add and reorder sections. The introduction moves as one unit, including
  the cover, Welcome title and greeting. The event can come first.
- Show event dates and times in each reader’s time zone.
- Add resource buttons for sites, documentation and social profiles.
- Insert `{{username}}` and `{{server_name}}` to personalize text.

## Tasks and dependencies

| Step | Depends on | Deliverable |
|---|---|---|
| 1. Review the design | T-148, T-150 | Review the [FigCraft walkthrough](#figcraft-review), including the member views and comparison flow. Obtain frame approval before implementation. |
| 2. Store one publication | 1 | Define a bounded document with stable section IDs, explicit order, accent, Markdown source, cover reference and alt text, one attributed announcement, chat destination IDs, text sections, events and resources. Validate lengths, counts, references and URLs on the server. |
| 3. Publish and reset | 2 | Require Manage server for every edit, upload and reset. Use an independent Welcome revision and reuse the settings transaction and audit helpers. Track the last editor of each changed section, order and accent. |
| 4. Deliver member content | 3 | Fetch after sign-in. Refresh after publish, resync, channel edits, access changes and deletion. Resolve visible channels on the server. Reuse raster checks and authenticated media delivery. Keep image bytes out of sign-in and the public server icon path. |
| 5. Render formatted content | 2 | Share Markdown parsing and URL validation with [chat](T-045B-rich-chat-composer.md) where appropriate. Render the same document in Preview and Welcome. Resolve names per viewer and format event times locally. |
| 6. Edit and review | 3, 5 | Implement the toolbar, accessible Layout controls, section forms, validation, preview, section comparison, separate Publish and confirmed Reset. |
| 7. Verify the complete path | 4, 6 | Test two admins and a member, restart and compact layouts. Compare the running UI with the reviewed frames. Document the protocol and member and admin flows. Update design entry points and previews when implementation lands. |

## Acceptance criteria

- **Formatting.** Round-trip two heading levels, bold, italic, strikethrough,
  ordered and unordered lists, quotes, inline and fenced code, links, emoji
  and dividers. Test keyboard-only editing, selection and focus restoration,
  Ctrl/Cmd+B, I and E, and a long unbroken URL at 760 × 600. Preserve the
  editable source when switching tabs, previewing or resolving conflicts.
- **Names and links.** Two viewers see their own username and the server’s
  name. Substitute tokens as literal text after parsing. Leave code and URLs
  alone. A name containing markup cannot create a link. Do not render raw
  HTML, scripts, embedded images or link previews. Mentions never notify.
  Reject invalid destinations. Only explicit clicks on published HTTP(S)
  links or resource buttons open a browser. Preview performs no navigation.
- **Layout.** Add, edit and remove text, event and resource sections. Reorder
  by keyboard and pointer, including the introduction. Preserve the selected
  accent and order after saving, reconnecting and restarting. Verify contrast,
  visible focus and a selection indicator for Mint, Lilac, Sky and Sand.
  Keep application controls and status colors unchanged.
- **Time.** Persist the instant and source time zone. The same 18 December
  2026 session appears at 20:00 in Oslo and 14:00 in New York. Test local
  date changes, daylight-saving gaps and ambiguous local times. Prevent
  publishing an ambiguous or invalid time until the admin resolves it.
  Event cards never start voice.
- **Concurrent edits.** Clean forms refresh in place. Compare the greeting,
  cover with alt text, announcement, shortcuts, additional sections, accent
  and section order separately. Show each editor and time. Preselect
  independent edits. Require a choice for a conflicting edit or deletion.
  Applying choices updates the draft only. Test racing publishes and resets,
  stale requests, lost permission and another edit during review. Preserve
  existing content and local edits on failure. An unrelated save keeps the
  announcement author.
- **Privacy and navigation.** Filter shortcuts in both member and admin
  reads. Never expose an inaccessible channel’s ID, name or count. Preserve
  hidden shortcuts on unrelated edits. Rename updates the label, deletion
  removes the shortcut and clicking a room shortcut opens only its chat.
  A live update preserves the current page, unread state, drafts and audio.
- **Media and reset.** Run [attachment cleanup](../../../crates/ss-server/src/storage.rs)
  after a failed replacement, successful replacement and reset. The active
  cover survives and abandoned uploads expire. A missing cover leaves the text
  usable. All sections are optional. Cancel preserves the draft. Confirmed
  reset restores the [T-150 default](T-150-chat-first-voice-rooms.md#figcraft-review).
  Compare both 1440 × 900 and 760 × 600 with FigCraft.

## Progress

Started 15 December 2026 after T-150 and T-151 landed in `4ed6dbe`.
The maintainer approved drafting a separate **Server administration →
Welcome page** editor. Preview stays inside the editor. Publish updates
connected members immediately. Reset requires confirmation. Credit the
last person to edit the announcement, even after another admin changes
the greeting.

The maintainer expanded T-152 to include Markdown and all five
customizations. They chose to let admins move the introduction too.
An admin enters the event date, time and time zone. Members see local
time. The draft uses Night Shift as the sample community.

The [replay script](../../design/replay/welcome-editor.py) builds and promotes
the approved sections in the [workspace](../../design/Sideband%20workspace.figcraft).
In-memory replay from `4ed6dbe` produced a byte-identical file. The original
36,208 nodes remain intact, with new sections and starts appended to four pages. All 90 walkthrough screens are
reachable from 12 starts. The script checked 821 prototype actions. The
toolbar master and reference boards stay outside the tours.

Checked the four accents in both sample orders through Preview, Back to
editor and Publish. Verified name substitution, the local times, invalid
resource and event recovery, both conflict choices and reset cancellation.
The maintainer approved all ten sections on 15 December. Promoted the
sections and their flow starts, then removed the temporary page.

### Implementation notes

- Added a separate Welcome revision, authenticated read and write, audited
  attribution and an event that triggers a fresh read. Published covers now
  survive attachment cleanup. Existing uploads stay private until published.
- Live settings integration tests cover two managers and a member,
  including stale reset, a hidden shortcut kept during another edit,
  cover delivery, redacted history and live publication. Restart preserved
  the order, accent, event and cover. Cleanup removed failed uploads and
  superseded covers while retaining the active image until reset.
- The editor, Markdown toolbar, Layout and member renderer are connected.
  Both viewport tests now exercise keyboard formatting, changing the accent,
  moving Introduction, inactive Preview actions, attributed conflict review,
  explicit publication and both reset paths.

## Verification

Completed 15 December 2026. See the [member and admin guide](../../user-guide.md#customize-welcome)
and [protocol](../02-protocol.md#welcome-page).

- `just check` passed, including 1,167 Rust tests, workspace formatting,
  Clippy, protocol checks and documentation links. Ten opt-in tests for
  OS credentials, hardware, screen capture, outages and load were skipped.
- All 603 desktop unit tests and 74 browser tests passed. The desktop
  production build, type checks, lint and formatting passed.
- All seven live settings tests and seven authorization audit checks passed.
  A concurrent publish and reset produced one winner and one conflict.
  Revoking Manage server blocked further writes and uploads and removed
  editor history from the next read.
- Compared running Chromium with **Night Shift · desktop**, **Night Shift · compact**,
  **Markdown greeting**, **Layout · Lilac · introduction first** and Preview.
  Restored the selection before the next keystroke and fit all six sample
  rows above the compact footer. Accent text contrast is at least 8:1 on
  the dark raised panel and 7:1 on the light panel.
- The browser suite uses a simulated native bridge. Covered a second edit
  during review, an event deleted while being edited, clean refresh, failed
  upload, required alt text, keyboard selection and a long URL. The event
  shows 20:00 in Oslo and 14:00 in New York. The server tests use real
  loopback QUIC and pinned HTTPS.
- Added [installed checks](../../alpha-test-checklist.md#mac-and-windows--customize-welcome)
  for a later multi-computer session.

## FigCraft review

Start on **Chat and voice** in **Night Shift Welcome · T-152** at
**Night Shift · desktop**. On **Server administration**, open
**Format Welcome · T-152 → Welcome page · Markdown greeting**
and choose **Personalize** or **Layout**. Move **Introduction** down,
change the accent, and preview. The guided prototype uses fixed sample
values and demonstrates swapping the first two sections. The editor
supports arbitrary section order.

All section names end in **· T-152**. Unqualified sections below are on
**Server administration**. Editor state names start with
**Welcome page ·** unless a different prefix is shown.

| Section | Frames and actions |
|---|---|
| Chat and voice · Night Shift Welcome | Compare **Night Shift · desktop** in Oslo with **Night Shift · compact** in New York. Scroll or open **Night Shift · compact below the fold** for the guide, shortcuts and resources. **Night Shift · event first** moves the introduction below the event. |
| Format Welcome | In **Markdown greeting**, toggle Bold for **bold selection**. Open **personalize** and select **member name** or **server name**. Inspect **heading levels**, **more formatting**, **Markdown announcement** and **Night Shift shortcuts**. Publish leads to **Night Shift published**. |
| Arrange Welcome | In **Layout · before event**, choose **Add section → Event**. In **event**, click Time for **invalid event** and click again to correct it. Apply to draft. In **add section**, try **text section** and **resource buttons**. Select the first resource address for **invalid resource**. |
| Arrange Welcome and Format Welcome | In **text section**, select the link icon for **insert link**. Click Address to inspect **invalid link**. Correct it, then Insert link leads to **Markdown link** in Arrange Welcome. |
| Arrange Welcome and Published layouts | **Layout · Lilac · introduction first** starts the layout tour. Try **Mint**, **Lilac**, **Sky** or **Sand** and move Introduction or Event. Each color has **introduction first** and **event first** states. Publish leads to **published layout · [color] · [order]**. |
| Preview Welcome | **Preview · [color]** and **Preview · [color] · event first** show all four accents. Other **Preview ·** frames show **before event**, **before bold**, **member name** and **server name**. Back to editor returns to the opener. |
| Design system · Markdown toolbar | Inspect **Welcome / Markdown toolbar** and compare the source and rendered text in **Markdown examples**. |
| Interaction plan · Publish Welcome | Read **Write and personalize Welcome** and **Arrange sections and events**. |
| Welcome page | Start **Server administration · Welcome page**. Choose **Welcome page** to see **current**. Click Greeting for **greeting**, Choose image for **cover**, then Publish for **alt text required**. Fill Alt text for **draft**. Replace image shows **upload rejected**. |
| Welcome page | From **draft**, open **announcement** or **shortcuts**. Try Move up for **reordered**. Remove Green Room chat for **one shortcut**. Add shortcut opens **choose a chat**. Restore Green Room chat, open **Preview · draft**, then Back to editor and Publish. From **published**, open **confirm reset**, cancel once and confirm for **default restored**. |
| Review Welcome changes | From **changed by Mina**, open **review changes**. Compare Owen’s greeting and Mina’s announcement. The local shortcut order is already selected. Try **mine selected** or **server selected** for the greeting. Apply choices leads to **combined draft · Mine** or **combined draft · Server**. Publish separately for **published · Mine** or **published · Server**. |
| Welcome variants | Click the announcement title for **announcement edited**, preview the new author and publish for **announcement published**. Other outcomes include **published without cover**, **published · one shortcut** and **published · reordered**. |
| Welcome variants | Compare **Preview ·** frames for **current**, **without cover**, **edited announcement**, **one shortcut**, **reordered**, **default**, **local**, **combined draft · Mine** and **combined draft · Server**. Preview shortcuts do nothing. Back to editor returns to the opening tab. |
| Interaction plan · Publish Welcome | Read **Publish a Welcome page** and **Review a Welcome page update** for access, validation, focus, visibility, concurrent publishing and reset. |
