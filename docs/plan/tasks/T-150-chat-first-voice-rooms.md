# T-150 — Server welcome and voice room navigation

Status: done
Phase: 3
Size: M
Depends on: T-149
Paths: `apps/desktop/src/`, `apps/desktop/e2e/`, `docs/design/`, `DESIGN.md`, `docs/alpha-test-checklist.md`, `docs/user-guide.md`

## Goal
Resolve [#103](https://github.com/tommyri/sideband/issues/103). Connect to
the server first. Let the member decide when to read or join voice.

## Scope
- Review the room header, dock, shortcut list and keyboard navigation in
  FigCraft with the maintainer before changing the UI.
- Show Welcome on a fresh connection. Include a design for server-provided
  text, a cover image, one featured announcement and optional shortcuts.
  Keep a plain welcome for servers that have not set anything up.
- Give each voice room separate actions for joining and reading. Retire
  the preview toggle, duplicated participants and microphone panels.
- Remove the voice lobby and its back link. Use Channels to show who is
  in each room, including on voice-only servers and in compact windows.
  Keep the roster usable alongside T-151.

## Out of scope
Embedding watched streams in chat (#104) and changing voice membership rules.
[T-152](T-152-customize-server-welcome.md) covers admin editing, storage,
image delivery and rendering published content. T-150 ships the default
Welcome screen for all servers.

## Acceptance criteria
- A new connection opens Welcome for new and returning members. Do not
  restore a channel or DM, open the first text channel, mark a conversation
  read or join audio. Test servers with text, voice only and no visible rooms.
- The voice room name joins audio and opens its conversation. The bubble
  opens that chat without joining, switching or leaving audio. Text channels,
  Welcome, message links and shortcuts also preserve the call. Never expose
  hidden destinations in shortcuts.
- Keep the room name and bubble separate keyboard targets. Focus the
  heading or requested message on navigation. Preserve unsent drafts.
- Test Join voice, denied access, joining in progress, switching rooms and
  landing on a voice-only server. Keep Channels, Members and Search reachable.
- Verify mute, server mute, listen-only, Audio settings and in-app shortcuts.
- Compare the running desktop and compact views to approved frames. Update
  the walkthrough, previews and user guide.

## Notes from implementation

Started 15 December 2026 alongside T-151. T-149 provides persistent room
history and channel permissions. The maintainer selected a header with
Join voice, Members beside Search and a notice below the controls.
The implementation moves shortcuts into Audio and retains the voice dock.

During review, the maintainer removed the lobby from the scope of #103.
Channels already lists the occupants under each voice room. This supersedes
the original issue's requirement to keep the lobby.

On 15 December the maintainer chose the Discord desktop pattern for the
room row. The room name joins voice and opens its chat. The bubble only
opens chat. The maintainer also chose a server welcome page on every new
connection, superseding restoration of the last channel or DM and the
fallback to #general. The implementation treats brief network recovery during an
existing visit separately. The maintainer approved the revised frames on 15 December.

## Verification

Completed 15 December 2026. Welcome has the server identity, instructions
and a compact Channels action. The published page and admin editor follow in
[T-152](T-152-customize-server-welcome.md). Removed the lobby, preview,
chat toggle and saved-conversation lookups. Explicit message links still
work before a room list arrives. Live recovery keeps the selection.

- 598 Vitest tests passed, including no history or read action on entry,
  account changes, unavailable rooms, pending creation, microphone modes,
  rejected joins and retry. TypeScript, ESLint, Prettier and the build passed.
- All 72 Playwright tests passed against the built UI and simulated native
  bridge. Compared 1440 × 900 and 760 × 600 to FigCraft. Checked Welcome,
  distinct focus targets, reading, joining, switching, leaving, draft return,
  keyboard shortcuts, search, screen sharing and recovery. A fresh reload
  returned to Welcome. The server rail and DMs remain available alongside
  the approved room controls.
- Desktop Rust tests passed with local loopback access (240 passed, two
  OS credential tests ignored). Clippy passed with warnings denied. Live
  multi-computer listening remains part of the installed test matrix.
- Promoted the nine approved sections. Verified four starting routes and
  279 prototype actions, including the future custom content, and compared
  a replay on the earlier workspace with the saved layouts and links.

## FigCraft review

Open [Sideband workspace](../../design/Sideband%20workspace.figcraft) on
**Chat and voice**. The first six rows below refer to sections on that
page ending in **· #103**. The other two rows give the page and section.

| Section | Frames and actions |
|---|---|
| Server welcome | Start **Welcome · desktop** or **Welcome · compact**. Inspect the Night Shift cover and announcement. Select **general** or **Green Room chat** under Shortcuts. Return through **Welcome** in Channels. Compare **Welcome · voice only · desktop** and **Welcome · voice only · compact**. |
| Join voice or open chat | From Welcome, the Green Room bubble leads to **Room chat · before voice · desktop**. The name leads to **Room chat · in voice · desktop**. Check Alex appears under Mina and Owen. |
| Channel controls and Compact navigation | Open **Channels · Welcome** from **Welcome · compact**. Compare **Green Room chat · before voice · compact** with **Green Room chat · in Green Room · compact**. |
| Browse during voice | In Green Room, return to **Welcome · in Green Room · desktop**, select **#general**, then the Backstage bubble. **Backstage chat · in Green Room · desktop** keeps the current room in the dock. Select **Join voice** to switch or **Leave voice** to stay in chat. |
| Room name and chat icon | Compare **Room name · focus**, **Chat bubble · focus** and the room name variants for open microphone, voice activation, listen only and join denied. |
| Voice access and microphone | Inspect **Room chat · joining**, **Room chat · join denied**, the three microphone modes and **Voice controls · Muted**, **Server muted** and **Listen only**. |
| Settings → In-app shortcuts · #103 | Choose **Audio** in the dock. Toggle **Keyboard shortcuts** between **Audio · shortcuts collapsed** and **Audio · shortcuts expanded**. Close settings to return. |
| Interaction plan → Voice room navigation · #103 | Read **Connect to the server** and **Join voice or open chat** for focus, navigation, access and audio behavior. |

## Discord comparison, 15 December 2026

- **Desktop and web.** Selecting the voice channel joins audio. The
  adjacent **Open Chat** bubble opens the room's messages on the right,
  including before joining. It is also available from inside the call.
  [Voice channels](https://support.discord.com/hc/en-us/articles/19583625604887-Voice-Channels-FAQs)
  · [Chat controls](https://support.discord.com/hc/en-us/articles/4412085582359-Text-Channels-Text-Chat-In-Voice-Channels)
  · [Chat without voice](https://discord.com/blog/text-in-voice-chat-channel-announcement-tiv)
- **Mobile.** Selecting a room gives a choice. The chat icon opens its
  messages and **Join Voice** connects audio. Users can set mute before
  connecting. [Mobile call controls](https://support.discord.com/hc/en-us/articles/12654190110999-New-Mobile-App-Updates-Layout)
- **Voice-only first visit.** Discord's [community onboarding guide](https://support.discord.com/hc/en-us/articles/11074987197975-Community-Onboarding-FAQ)
  describes which channels are listed. It does not say which room opens.
  An [older mobile walkthrough](https://wiganwheelers.org/wp-content/uploads/2022/01/Using-discord-1.pdf#page=6)
  shows a “No Text Channels” state with access to Channels. It predates
  text chat in voice rooms. A [2023 member report](https://www.reddit.com/r/wgu_devs/comments/15ax4k8/)
  describes the same message with a voice channel still visible. The
  current desktop fallback remains unverified.

The Welcome page is a Sideband design choice. Discord informed the two
room actions.
