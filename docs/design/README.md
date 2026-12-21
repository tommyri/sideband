# Design notes

## Implementing a design

1. Find the approved frame and flow in the repository’s FigCraft workspace. Check **Design system** for the components and tokens and **Interaction plan** for behavior such as keyboard focus and navigation.
2. If the design leaves a user-facing decision open, or you see an opportunity to improve it, tell the maintainer which screen or state is affected, what you propose and why. Wait for explicit confirmation before changing that part of the design or app.
3. For an approved change, revise the affected frames and interactions in the editable FigCraft file first. If a shared component changes, update its definition and check its instances. [Updating the design](#updating-the-design)
4. Implement the approved design, including its copy, actions, layout and states. Compare the running app with the relevant frames at the designed window sizes and exercise the affected interactions. If this reveals another design decision, bring it back to the maintainer.
5. When the implementation lands, follow the affected prototype from its entry point through completion, cancel and return. Redirect stale links before removing redundant frames. File retained alternatives under **Archive** on the relevant page so their comments remain attached. Replace pending-review labels, update the walkthrough index or guide, and regenerate previews that show a changed frame or page list.

## Desktop prototypes

Open the [editable Sideband workspace](Sideband%20workspace.figcraft) in FigCraft. In **File → Pages** on the left, click the area you want to edit. For a page with several states, expand its section under **Layers**, select a frame and press **Shift+2** to zoom to it. From GitHub, download the raw file and open it locally. [See the editor and its sidebar](start-here-preview.png)

The page list starts with **Chat and voice** and **Join a server**. Every page groups its frames into named sections in **Layers**. Sections for a tracked change end with the issue number. Resolved FigCraft threads preserve the decisions behind them.

| Editor page | Where to look |
|---|---|
| Settings · Local profiles, Remove a profile, Sync and stored copies and Profile photo (#203, #206, #207) | For profiles, start at **Profiles · Gaming PC**, **Two sync servers** or **Existing private photo**. [Walkthrough and states](replay/profiles-viewer.md) |
| Chat and voice · Published photos, First picture and sound controls (#203, #197, #210) | For screen sharing, start at **Watch Mina** or **Room · Playing**. Select the speaker to try the volume strip. [Review paths, interaction plans and frame names](replay/profiles-viewer.md) |
| Chat and voice → Video checks · #198, #200 and Live quality · #200 | Try **Couldn’t prepare · compact** → **Try again**, select the preparation message and choose **Share**. Compare [repeated failure](share-preparation-preview.png) with [live controls](share-live-quality-preview.png). Open **Quality**, try 720p and select **Applying** to simulate a rejected change. See **Interaction plan → Share quality · #198, #200 → Find a working quality**. [Frame index](replay/windows-sharing-voice.md) · [Replay from `5404401`](replay/windows-sharing-voice.py) |
| Chat and voice → Source recovery · #199 | Start at **Choose Screen 2 · desktop**. Compare [Switch failed](share-recovery-preview.png) with **Original disconnected**. The interaction plan is **Recover a paused share**. |
| Settings → Audio · #205, One shortcut · #201 and Release delay · #202 | Start at **Audio setup · desktop** or **First join · compact**. Try **Review Space**, [Mouse 4 active](audio-shortcut-preview.png) and [350 ms pending at 125%](audio-release-preview.png). **Interaction plan → Voice setup** covers capture, permission, delay and Apply. These flows supersede the separate in-app push-to-talk control and the older Windows shortcut editor. [All frames and replay instructions](replay/windows-sharing-voice.md) |
| Walkthrough index → Set up a server · #162 | Present **Set up a server**. See [Administration](server-admin-preview.png), [cover images](welcome-cover-preview.png), [roles](default-roles-preview.png), [Open](open-registration-preview.png), [joining](joining-password-preview.png) and [reconnecting](saved-password-preview.png). Try the two administration entry points, edit the name, switch sections and return. Review Welcome covers, Mod, Open registration and server passwords on desktop and compact screens. The five interaction plans are linked along the bottom. [All sections, frames and steps](replay/server-setup.md) · [Replay](replay/server-setup.py) |
| Design system → Fields and spacing · #173, #179 | Present [Fields and spacing](field-sizes-preview.png). Choose Desktop, Compact or 125% for a walkthrough. Try [Welcome and emoji](greeting-editor-preview.png) → **Expand** or drag the Greeting grip, then scroll to the cover. Also try **Emoji → first smile**, **Move channel → Position** and **Profile setup → 125% → Down arrow**. **Field plan** and **Spacing plan** open the two interaction boards. [All sections and frames](replay/desktop-consistency.md) · [Replay](replay/desktop-consistency.py) |
| Invitations and Channels · #187, #168, #170, #176, #180 | **Join a server → Invitation wording → Invitation · Browser** leads to [Join server](onboarding-preview.png). From **Chat and voice → Channel list →** [Channels · Mixed order](workspace-chat-preview.png), select Night Shift for creation and categories or Backstage for room settings. In **Server administration → Organize channels → Organize · Manage channels**, drag the handle beside music or Game night. Select the line to drop or press Escape to cancel. Try **Organize · Weekend created** to [move music into the new category](organize-channels-preview.png). Compare **Participant cards** and the five boards under **Interaction plan → Invitations and Channels**. [Walkthroughs and all frame names](replay/invitations-channels.md) · [Replay](replay/invitations-channels.py) |
| Chat and voice · Workspace · #181 | Start with **Start here · Workspace review**. Present the desktop workspace or choose compact. Open Green Room, type a draft, join voice and return to room chat. The account and Settings routes continue on **Settings → One gear · #169**. See **Interaction plan → Workspace redesign · #181** for eight behavior boards. [Walkthrough and full frame index](replay/workspace-redesign.md) · [Replay](replay/workspace-redesign.py) |
| Chat and voice · Enter and return, People, Members, Search and Room controls | **People · Green Room · desktop** shows the [joined room](workspace-people-preview.png). Open Room chat, switch to Members, then Search. Check return to the room, the brief message preview, keyboard controls and the three-second toolbar timer. See [voice navigation](https://github.com/tommyri/sideband/issues/171), [Members](https://github.com/tommyri/sideband/issues/175), [Search](https://github.com/tommyri/sideband/issues/182) and [controls](https://github.com/tommyri/sideband/issues/183). |
| Chat and voice · Broadcast, Watching and Cinema | **Broadcast · #184** covers sharing and local preview. In **Watching · #185** try [Watch · Room chat · desktop](workspace-watch-preview.png), focus another picture and switch to **Cinema · #185**. Compare [the compact viewer at 125%](workspace-compact-preview.png) under **Larger interface · #181**. |
| Join a server · Connection help and Reconnect · #208 | Start at **Connection · Invitation · compact**, choose **Join server**, open [Summary for host](host-summary-preview.png), then go back and retry. Try **Profile ready**, **Saved server** and **Automatic startup**. See **Interaction plan → Connection help · #208** and [all states](../plan/tasks/T-208-connection-troubleshooting.md#figcraft-review). |
| Settings · Report a problem and Report offline · #209 | Start at **Report · Diagnostics · desktop** or **Offline · Help · compact**. Type a note, review it, then opt in and compare the [text](problem-report-preview.png) with the [ZIP contents](problem-files-preview.png). See **Interaction plan → Report a problem · #209**, the [frame list](../plan/tasks/T-209-report-a-problem.md#figcraft-review) and the [replay for both tasks](replay/troubleshooting-reports.py) from `3ecee3b`. |
| Join a server · Install and return · #207 | Start at [Browser · Invitation · compact](install-return-preview.png) or **· desktop**. Choose **Get Sideband**, return and choose **Open Sideband**. **Private invitation · #207** → [Private · Host · compact](invitation-preview.png) shows both copy options. **After installation · #207** covers review, paste and expired codes. See **Interaction plan → Install and return · #207**. [All states and interaction boards](../plan/tasks/T-207-download-to-join.md#figcraft-review) · [Replay](replay/install-return.py) |
| Join a server · First profile · #205 | **First profile · #205** → **Profile · Invitation · compact** or **· desktop**. Choose **Join server**, [fill both names](guest-invitation-preview.png) and join. For alternative routes see **Profile after verification · #205**. [Profile frames and interaction plan](../plan/tasks/T-205-first-profile.md#figcraft-review) · [Replay](replay/first-setup.py) |
| Chat and voice · Headset on Welcome · #206 | From [Welcome · First visit · compact](invitation-welcome-preview.png) try **Check your headset** or **Dismiss**. **Settings → Headset check · #206** includes the [input meter](headset-check-preview.png). For key setup, follow **One shortcut · #201 → Check headset** into Audio. [Headset frames and interaction plan](../plan/tasks/T-206-first-voice.md#figcraft-review) · [Replay](replay/first-setup.py) |
| Join a server → Share an invitation and Open an invitation · #203 | Start at [Private · Host · compact](invitation-preview.png) or **Host · Web link**. Select **Copy link**, then the confirmation. The web route continues in **Install and return · #207**. Choose **Join server** in [Invitation · Direct link](onboarding-preview.png), [choose both names](guest-invitation-preview.png) and join. Also try **Guest · Replace invitation**. [Frame list](../plan/tasks/T-203-invitation-links.md#figcraft-review) · [Replay](replay/invitation-links.py) |
| Earlier multi-share layout · #200 | **Watching together · #200** → **Grid · Mina · desktop**. Focus Jules, select Owen and hide the strip. Try **Grid · Mina · compact** to [switch by name](watching-compact-preview.png). From [Focus · Mina · desktop](watching-together-preview.png) open Owen’s volume and unmute him. [Review routes and frame names](../plan/tasks/T-200-multi-stream.md#figcraft-review) · [Replay](replay/multi-stream.py) |
| Chat and voice · Share privacy · #199 | **Share privacy · #199** → **Window · Live · desktop** or **· compact**. [Pause](share-privacy-preview.png) and Resume, then LIVE → [Change source](share-switch-preview.png). Try Studio, Notes or Screen 1. [Watching · Two shares · compact](share-slate-preview.png) shows one paused player. Under **Settings · Share shortcut · #199**, start at **Share shortcut · Unassigned** and [save a shortcut](share-shortcut-preview.png). [Review guide and frame names](../plan/tasks/T-199-share-privacy.md#figcraft-review) · [Replay](replay/share-privacy.py) |
| Chat and voice → One row · #198 | Start [Sharing screen · desktop](live-share-preview.png). Select LIVE to see [share details](live-details-preview.png). Choose Quality to change the preset or 2 watching to simulate loss of sound. Stop sound keeps video live. Stop sharing → Share screen starts fresh. See **Interaction plan → Live sharing bar → One row while sharing**. |
| Chat and voice → Sound by source, Listening to a share and Sound across players · #198 | Start **Screen fresh · desktop** or [Window on · compact](share-sound-picker-preview.png). Compare computer audio with Studio. Turn Share sound off, change tabs and try a fresh share. For the current sound strip see [Room · Sound at 50%](viewer-volume-preview.png) in **Room sound · #210**. The [original speaker](share-volume-preview.png) documents the earlier overlay. Start **Two shares · compact** to unmute Owen. [All states and interaction boards](../plan/tasks/T-198-stream-playback.md#figcraft-review) · [Replay](replay/share-sound.py) |
| Chat and voice → Choose share quality, Change quality live and Playback quality · #197 | Start **First share · desktop** or **First share · compact**. Select Screen 1 or Studio, open [Quality](share-options-preview.png), choose 1440p at 30 FPS and Share. The [original live change](share-change-preview.png) illustrates preset switches. Use **Share privacy · #199** for the current dock. Start **Playback · Auto** to compare [viewer preferences](share-playback-preview.png). [Frame list and interaction plans](../plan/tasks/T-197-share-quality.md#figcraft-review) · [Replay](replay/share-quality.py) |
| Chat and voice → Inline emoji · #157 | Choose the tape under **Inline emoji · Suggestions · desktop**. Check [selection](composer-emoji-preview.png), send and choose the row to edit it. **Writing on compact screens · #157** includes the [compact editor](composer-edit-preview.png), code and removal. [Frame list and interaction plan](../plan/tasks/T-164-inline-composer-emoji.md#figcraft-review) |
| Chat and voice → Text timeouts · #83 | Open Alex Morgan in **Time out · Members**, [give a reason](member-timeout-preview.png) and lift the timeout. Check **Server administration → Time out members · #83** for the independent role permission. **Slow mode · #83** covers [channel settings](channel-slow-mode-preview.png). In **While waiting · #83**, select the [notice](posting-wait-preview.png) to simulate expiry. [Frame list and interaction plan](../plan/tasks/T-165-text-moderation.md#figcraft-review) · [Replay both issues from `c9d2d9c`](replay/composer-moderation.py) |
| Server administration → Upload storage · #98 | Start **Server administration · Storage**. Compare [Overview](upload-storage-preview.png) by channel and member. Select a file or try **Clean up by rule → Larger than → Include private uploads**. [Review removal](cleanup-review-preview.png) shows only combined private totals. Cancel returns to the rule. **Chat and voice → Removed file · #98** shows [Removed by an admin](upload-removed-preview.png). [All states and interaction boards](../plan/tasks/T-163-upload-storage.md#figcraft-review) |
| Server administration → File retention · #97 | Start [Retention · Upgraded server](upload-retention-preview.png). Choose **Set a period → Review changes** and cancel or save. In **Chat and voice → File expiry · #97** try removing a pending file and compare [Expired](upload-expired-preview.png) at both widths. [All states and interaction boards](../plan/tasks/T-162-upload-retention.md#figcraft-review) · [Replay both flows](replay/upload-storage.py) |
| Settings → Diagnostics · #106 | Start [Diagnostics · Overview](diagnostics-preview.png), open [Screen sharing](diagnostics-sharing-preview.png) and choose **Preview report**. Inspect **Offline** and the compact light example. **Interaction plan → Diagnostics · #106** covers collection and report privacy. [Frame list](../plan/tasks/T-160-live-diagnostics.md#figcraft-review) |
| Chat and voice → Chat attachments · #112 | Open a picture in [Attachments · Gallery](chat-gallery-preview.png), [zoom](image-zoom-preview.png), browse and close it. Try **Download** and select the progress bar to simulate completion. [Attachments · Video](video-attachment-preview.png) opens fullscreen. On Settings, toggle [Display · Automatic previews on](media-display-preview.png) and close Settings for the manual state. [Frame list](../plan/tasks/T-161-chat-media.md#figcraft-review) · [Replay both issues from `9a509b0`](replay/diagnostics-attachments.py) |
| Settings · Notification sounds · #111 | Start **Notifications · Overview**. Select **Sounds**, turn off **Direct messages**, [preview it while off](notification-sounds-preview.png) and choose **Save settings**. Select **Voice** under **Sounds · Messages** for [the remaining controls](notification-voice-preview.png). Check the [light keyboard state](notification-light-preview.png), 125% layout, quiet states and unavailable output. **Interaction plan → Notification sounds · #111** covers preview and save behavior. |
| Settings · Display · #155 | Start [Display · Dark](display-preview.png), choose [Light](display-light-preview.png), 12-hour and Compact, then close Settings. **Chat and voice → Light theme** includes Welcome, chat, screen sharing, reactions and dialogs. [Frame list](../plan/tasks/T-153-display-settings.md#figcraft-review) · [Replay from `4349457`](replay/display-and-microphone.py) |
| Chat and voice · Speaking in voice · #105 | Start **First join · before voice**, then **Join voice**. For the current prompt, use **Settings → One shortcut · #201 → First join**. The [earlier prompt](push-to-talk-setup-preview.png) records the original setup. **Transmitting · compact** and **Voice controls** show passive indicators. See **Voice connection · #131** for switching and reconnecting. [Voice frames](../plan/tasks/T-154-microphone-controls.md#figcraft-review) |
| Settings · Talking mode · #105 | **Audio · updated talking mode** explains the move to Voice activation. Choose **Got it**, open **Talking mode** and select **Push-to-talk**. The original recording field is historical. Use **Settings → One shortcut · #201** for capture and **Interaction plan → Voice setup** for global bindings. |
| Chat and voice · Night Shift Welcome · T-152 | Compare [Night Shift · desktop](welcome-custom-preview.png) in Oslo with [Night Shift · compact](welcome-custom-compact-preview.png) in New York. Both show the same listening session. Open the channel shortcuts to read messages without joining voice. |
| Server administration · T-152 | Use [Welcome controls](greeting-editor-preview.png) for the current greeting and picker. **Format Welcome** retains the [earlier Markdown greeting](welcome-editor-preview.png). Try Personalize and open [Layout](welcome-layout-preview.png) under **Arrange Welcome**. Move Introduction below Event and change the accent. **Preview Welcome** and **Published layouts** show each order. **Welcome page**, **Review Welcome changes** and **Welcome variants** cover publication, simultaneous edits and reset. [Frame index](../plan/tasks/T-152-customize-server-welcome.md#figcraft-review) · [Replay from `4ed6dbe`](replay/welcome-editor.py) |
| Design system and Interaction plan · T-152 | **Markdown toolbar** has the component and examples. **Publish Welcome** covers formatting, layout, local event times, publication and review. |
| Chat and voice · Server welcome · #103 | Start **Welcome · desktop** or **Welcome · compact** for the original navigation walkthrough. [Welcome · voice only · desktop](server-welcome-preview.png) and [compact](server-welcome-compact-preview.png) demonstrate the default. [Walkthrough](../plan/tasks/T-150-chat-first-voice-rooms.md#figcraft-review) · [Replay from the pre-#102 and #103 workspace](replay/voice-rooms-and-shares.py) |
| Earlier voice navigation · #103 | The archived [join](room-chat-preview.png) and [chat](room-chat-before-preview.png) frames document the previous interaction. For single-click reading, joining and returning, use **Enter and return · #171**. **In-app shortcuts · #103** remains on Settings. |
| Chat and voice · Watching screen shares · #102 | In [Watch · Channels](watch-share-preview.png), select **LIVE** or **Watch** beside Mina, or open [Members](watch-members-preview.png). **Channels · Ready** shows the transition through **Opening** to **Watching**. Compare the paired Channels and Members states from **Hover** through **Share ended**. See **Interaction plan → Watch a share · #102 → Watching a screen share**. |
| Server administration · Live settings · #156 | Start **Server settings · changed by Mina** or **Reaction limits · changed by Mina**, then [Review changes](settings-review-preview.png). The author of each server value appears beside the original. Select **Mine** for the first field and **Apply choices** to inspect the combined draft. Saving is separate. See **Interaction plan → Concurrent settings changes**. [Replay both sections](replay/room-chat-live-settings.py) with `--approve-settings`. |
| Chat and voice → Share picker · #107 | Start at [Screens · Fresh](share-screens-preview.png) or **Share screen** in the voice dock. Select Windows, Studio and Share to test recovery. Check [keyboard focus](share-windows-preview.png), 125%, light, empty, unavailable preview, macOS permission and Wayland frames. **Interaction plan → Share picker · #107** → **Choosing a share** covers local previews and per-server choices. [Replay](replay/share-picker.py) |
| Earlier viewer layout · #104 | In the archived **In-room viewer · #104**, see **Watch a share · desktop**. Watch [Mina and Owen](room-viewer-preview.png), focus Mina and open #general. For the current Focus and Grid controls with multiple shares, start at **Watching · #185**. In **Chat and voice → Mini player · #104**, [select Owen](mini-player-preview.png) and use the grip to change corners. Check the [compact layout](mini-player-compact-preview.png). Also see **Chat and voice → Fullscreen and pop-out · #104** and **Interaction plan → In-room viewer · #104**. [Frame list](../plan/tasks/T-159-in-room-viewer.md#figcraft-review) · [Replay](replay/room-viewer.py) |
| Join a server → First visit by address, Connection stopped and Certificate change · #204 | Choose **Find server** in **Address · Entered**. Expand **Security details** in [Address · Trust](server-trust-preview.png). Try **Stopped · Invitation mismatch** and **Startup · Identity changed**. See **Interaction plan → Invitation links and verification · #203, #204**. [Frame list](../plan/tasks/T-204-server-verification.md#figcraft-review) |
| Join a server → Preferred server · #193 | On Welcome, choose **Connect to Night Shift when Sideband starts**. Change it in **Settings → Startup · #193** at [Startup · Night Shift](startup-settings-preview.png). Present [Launch · Connecting](startup-connect-preview.png), cancel or let it finish. Try **Connection · Automatic startup · compact**, **Startup · Identity changed** and **Launch · Profile locked**. See **Chat and voice → Welcome on launch · #193** and **Interaction plan → Welcome and startup · #192, #193**. |
| Join a server · Unsupported profiles · #143 | Start **Unsupported profiles · First launch** or **Unsupported profiles · Saved server**. Close or Escape returns to the opener when the platform has no credential backend. [States](unsupported-profiles-preview.png) · [Interaction plan → Profile-first join](profile-first-interaction-preview.png) · [Replay with `--approved`](replay/unsupported-profiles.py) |
| Join a server · Profile access · #133 | Start **Profile access** for No Secret Service, Locked keyring, Missing key or Cancelled request. **Try again** shows the successful read. [States](profile-access-preview.png) · [Interaction plan → Join a server](join-interaction-preview.png) · [Replay with `--approved`](replay/profile-access.py) |
| Chat and voice | **Conversation and replies**, **Enter and return · #171**, **Menus and popovers** and **Call recovery** hold the core screens. Expand **Members · #175** for the roster and member actions. [Earlier Members preview](chat-members-preview.png) · Expand **Create channels · #62** for earlier lists and additional form states. [Channel form](create-channel-preview.png) · Expand **Room settings and delegation · #63** for the earlier channel-row action, access rules, appointments and deletion. [Room settings preview](room-settings-preview.png) · Expand **Invite-only rooms · #64** for room creation, invitations, voice entry and removal. [Private room access](private-room-access.png) · Expand **Name a server · local names** for the Rename… menu item, the rail's right-click menu, the rename dialog's states and the renamed server page. Present **Rename a server** to try it, and see **Interaction plan → Name a server · local names** for focus and sync rules. [Rename dialog](server-rename-preview.png) · [Compact call](compact-call-preview.png) · Expand **DM unread counts · #108** for the DM list with each conversation's unread count, capped at 99+, beside the dot that servers without `dm-unread-counts` keep. [`replay/dm-unread-counts.py`](replay/dm-unread-counts.py) rebuilds it. [DM unread counts](dm-unread-counts-preview.png) · Expand **Drag members between voice rooms · #113** for dragging a member onto another room, dragging yourself (rooms you can't join are dimmed with the reason), and the refusal message when the member's role is above yours. [`replay/drag-members.py`](replay/drag-members.py) rebuilds it. [Drag members](drag-members-preview.png) · Expand **Custom emoji · #78** for inline images while they load and after they fail, removed names as text, the `:` suggestions (up to 8 rows), the Add emoji dialog opened from the picker with its refusals, upload and footer errors, and the server at its emoji limit. [Inline preview](custom-emoji-inline-preview.png) · Expand **Emoji picker · #99** for the picker from the composer, Add emoji, the right-click menu with Copy and Remove, and its search, skin tone, loading and empty states; the tabs follow the catalog's order. [Picker preview](emoji-picker-preview.png) · Expand **Reactions · #79** for counters, who reacted and the full list, Add reaction, the message menu, every toast when a reaction isn't added, a channel without Add reactions, direct messages, your own message, a full row and the picker in short windows. [Reactions preview](reactions-preview.png) · [Emoji and reactions notes](emoji-and-reactions.md) · [`replay/emoji-and-reactions/`](replay/emoji-and-reactions/run.py) built the sections approved on 2026-12-07; [`replay/emoji-reactions-as-built-approved.py`](replay/emoji-reactions-as-built-approved.py) adds the states approved as built on 2026-12-11 and is the record of that change; [`replay/emoji-rate-limit-wording.py`](replay/emoji-rate-limit-wording.py) records the Add emoji rate-limit line approved later that day (T-129). |
| Settings | **Settings · main pages** has the editable Profile and devices screen and the earlier Windows footer. Current **Cancel** and **Apply** actions are in **Audio · #205 → Global shortcut entry**. [Shortcuts preview](settings-shortcuts-preview.png) · **Profile and devices**, **Sync servers**, **Audio** and **Notifications** hold wide layouts and alternate states. · In **Updates and build info**, **Stable** is selected while the installed build is **Alpha**, and the drawing on the right shows the full report available for manual copying when clipboard access fails. [Clipboard fallback preview](settings-build-fallback-preview.png) · **Walkthrough starting screens** has the profile card and first-time sync starts. · Tracked changes include **Keep profile edits across Settings · #75**, **Remove a lost device · #51**, **Task headings on nested pages · #73**, **Back up a profile · #67**, **Display · #155**, **Talking mode · #105** (the earlier #68 designs are in Archive), and **Server identity in the avatar card · #70**. |
| Server administration | **Members** and **Roles and permissions** have separate rows. Expand **Create and assign a Moderator · #66** for the role editor and assignment states. [Moderator starting point](moderator-role-preview.png) Expand **Archive · grouped admin tools (#54)** for the earlier alternative and its decision thread. · Expand **Custom emoji · #78** for the Emoji page for Manage emoji (loading, failed, empty and over its limit too), emoji limits with their leave guard, removal and the role editor's emoji and reaction permissions. [Emoji page](custom-emoji-settings-preview.png) · **Reactions · #79** has the reaction limits, a section of the Server settings dialog, in each of its states. [Reaction limits](reaction-limits-preview.png) |
| Device pairing | **Start pairing** has the first Mac and Windows pairing screen. Code entry, phrase comparison, consent, retry states and phone pairing follow in their own sections. |
| Join a server | Present **B · Multiple profiles** to choose a profile before confirming an invitation. **Server profile selection · #60** covers defaults, pairing and recovery. [Picker](server-profile-picker-preview.png) · [Decisions](server-profile-selection.md). **Share an invitation · #203** and **Reconnect a saved server** cover the host and returning member. **Archive · A · Profile first · #144** preserves the matched [guest comparison](../plan/notes/invitation-trial.md). Older guided setup, password and profile-first routes remain archived for reference. |
| Profiles, sync and recovery | Create a profile. **Archive · Link existing accounts (removed)** keeps the retired account-linking design. Choose sync servers, handle an outage, save a backup and recover a lost device. [Relay outage preview](profile-relay-outage-preview.png) |
| Design system | Foundations, component library, onboarding forms and settings controls. **Emoji and reactions · components** holds custom emoji, the emoji cell, the reaction counter and the toast. [Design system reference](../../DESIGN.md) · [Emoji and reactions components](emoji-reactions-components-preview.png) |
| Interaction plan | Expected transitions, keyboard behavior and acceptance checks. **Emoji and reactions · #78 #99 #79** covers custom emoji, the picker and reactions, with **Focus, limits and retries**. |
| Walkthrough index | Starting points for clickable presentations, including the Settings directory. |

### Alpha 2 follow-up designs

The approved designs are on their themed pages. Expand a named section in **Layers** and select a frame to inspect it. Compact and wide settings sheets correspond to the 760 × 600 and 1440 × 900 reference windows.

| Issue | Try it in FigCraft | What to check |
|---|---|---|
| [#67 · Recovery words](https://github.com/tommyri/sideband/issues/67) | Under **Back up a profile · #67**, start **Keep your recovery words · compact**. Choose **Copy words**, then **Audio**. Try **Return to recovery words**, then try leaving again. | Returning keeps the same example words. **Leave backup** continues to Audio. **I saved my key** completes the handoff and ordinary navigation resumes. Close, Back and Escape also exercise the safeguard. [Exit confirmation](backup-exit-preview.png) |
| [#68 · Microphone mode](https://github.com/tommyri/sideband/issues/68) | Use **Talking mode · #105** on Settings. Start **Audio · switch · key needed**, assign Space, and try closing with an edit pending. Start **Audio · apply failed** for Retry. | The live mode remains visible alongside [the pending change](microphone-apply-preview.png). The three-mode variants remain in Archive. |
| [#69 · Reply drafts](https://github.com/tommyri/sideband/issues/69) | On **Chat and voice**, expand **Preserve a reply draft · #69**. Start **Original message unavailable · compact** or its wide counterpart. Choose **Continue as new message**, then **Send**. | The draft stays in the editor until Send. **Interaction plan → Return to a reply draft · #69** covers visiting room chat, separate memberships and older messages. [Unavailable original](reply-draft-preview.png) |
| [#70 · Avatar card](https://github.com/tommyri/sideband/issues/70) | Under **Server identity in the avatar card · #70**, select **Studio · connected identity · card**. For the chat walkthrough, use **Join a server → Present → See the server identity and open the device profile** and click the avatar. | Studio and **@desk.mix** appear first for Friday Games. **Device profile · Tommy** opens Tommy’s profile settings. Closing returns to Studio’s chat. The section also shows matching identities and the disconnected card. [Connected card](connected-profile-card-preview.png) |
| [#71 · Guest invitations](https://github.com/tommyri/sideband/issues/71) | Present **Walkthrough index → Join a server** or **Guest · Paste** on **Join a server**. Review both ports and select **Join server**. | Check **Matches your invitation**, enter Tommy and nightowl and confirm with **Join with profile**. [Guest preview](guest-invitation-preview.png) · [Alpha checks](../alpha-test-checklist.md#mac-and-windows--join-from-a-copied-server-invitation) |
| [#72 · Remember before connecting](https://github.com/tommyri/sideband/issues/72) | On **Join a server**, present **Choose between two profiles** or **Resolve different choices after sync**. The invitation picker follows the same order. | Read the unchecked remember choice and its paired-device explanation before selecting a membership. A known membership connects in one action. [Picker preview](server-profile-picker-preview.png) · [Alpha checks](../alpha-test-checklist.md#discover-the-remember-choice-before-connecting) |
| [#73 · Nested page headings](https://github.com/tommyri/sideband/issues/73) | On **Settings**, expand **Task headings on nested pages · #73**. For the earlier path present **Archive · Open a nested settings task · compact** or the archived wide flow, or choose **Nested page headings** in the Settings directory, and open **Link a device**, **Link existing accounts** or **Manage backup**. **Back up your profile · device profile · compact** shows the page opened from the avatar card. | The task is the page heading below **Settings**, and later steps replace it. **‹ Profile and devices** sits above it and returns to the row that opened the page. From the avatar card, Back names **Device profile · Tommy**. **Interaction plan → Name the task, keep the way back** records heading levels and focus order. [Nested task heading](nested-settings-task-preview.png) |
| [#51 · Remove a lost device](https://github.com/tommyri/sideband/issues/51) | On **Settings**, expand **Remove a lost device · #51**. Present **Remove a lost device · compact** or the wide flow, or choose **Devices** on Profile and devices. Choose **Remove** beside MacBook, then **Remove MacBook**, then **Check again**. | Gaming PC is marked **This device** and has no Remove. The confirmation names the computer that stays linked, the offline server and what the lost Mac keeps. North Studio stays pending until it reconnects. Afterwards, **Save a new backup** opens Manage backup. **Interaction plan → Remove a lost device · #51** records focus and announcements. |
| [#75 · Unsaved profile edits](https://github.com/tommyri/sideband/issues/75) | On **Settings**, expand **Keep profile edits across Settings · #75**. Present **Keep a profile edit across Settings · compact** or the wide flow. Select **Audio** and return to **Profile and devices**. Try closing from either page. | **Keep editing** returns to the same name and photo. **Discard changes** closes Settings. **Save profile** applies both and allows an ordinary close. [Close confirmation](profile-edits-exit-preview.png) · [Alpha checks](../alpha-test-checklist.md#keep-profile-edits-across-settings-pages) |
| [#78 · Custom emoji](https://github.com/tommyri/sideband/issues/78) | On **Chat and voice**, expand **Custom emoji · #78**. Select **Custom emoji in messages · desktop**, then **Add emoji · crop kept square** and **Add emoji · server at its emoji limit · desktop**. On **Server administration**, expand **Custom emoji · #78** and select **Emoji · Manage emoji · compact**. Below each section's approved frames, the states added on 2026-12-11 follow. | Custom emoji sit on the text line at 22 px and keep their place while they load; a failed image, a removed name and a code span stay text. The `:` list shows up to 8 rows. Members with Create emoji add emoji from the picker only; the emoji page is for Manage emoji. **Keep square** starts on; turned off, the image keeps its shape, centred in a square. Add emoji stays available after every footer error. [Inline preview](custom-emoji-inline-preview.png) · [Notes](emoji-and-reactions.md) |
| [#99 · Emoji picker](https://github.com/tommyri/sideband/issues/99) | On **Chat and voice**, expand **Emoji picker · #99**. Start with **Emoji picker · from the composer · desktop**, then the state pickers, **Emoji picker · right-click your own emoji** and **Emoji picker · right-click someone else’s emoji**. | Night Shift is the first tab and section, and the standard categories follow the catalog, Travel and places before Activities. **Add emoji** shows only with Create emoji. Right-click, Shift+F10 or the menu key on a custom emoji offers Copy, and Remove too on your own while you have Create emoji. Standard emoji have no menu. [Picker preview](emoji-picker-preview.png) · [Notes](emoji-and-reactions.md) |
| [#79 · Reactions](https://github.com/tommyri/sideband/issues/79) | On **Chat and voice**, expand **Reactions · #79**. Select **Reactions · counters and hover · desktop**, **Who reacted · more than 10 names · desktop** and **Reaction not added · toast · desktop**. **Server administration → Reactions · #79** has the limits, a section of the Server settings dialog. | Your own reactions use the Mint highlight. The popover names up to 10 people, then “and 14 others” opens the full list, grouped by emoji. A reaction the server refuses rolls back, and a toast in the bottom-right corner says why without covering Send. The message menu is the app's own, with Add reaction first. When the add chip has no room in a full row it starts a new line. [Reactions preview](reactions-preview.png) · [Notes](emoji-and-reactions.md) |

The desktop implements these designs, and the design matches it. #78, #99 and #79 were approved on 2026-12-07 and implemented in T-124 to T-127 ([T-125](../plan/tasks/T-125-emoji-picker.md), [T-127](../plan/tasks/T-127-reactions-desktop.md)); the states the app has beyond those frames, and the places it differed, were drawn from the app and approved as built on 2026-12-11. [Emoji and reactions notes](emoji-and-reactions.md#approved-as-built-2026-12-11) · [Replaced frames](decisions.md#emoji-and-reactions-as-built-2026-12-11) The [backup and microphone checks](../alpha-test-checklist.md#mac-and-windows--keep-the-recovery-words-when-leaving-backup), [reply draft checks](../alpha-test-checklist.md#mac-and-windows--return-to-a-reply-draft) and [avatar card checks](../alpha-test-checklist.md#mac-and-windows--identify-the-profile-in-the-avatar-card) cover both reference sizes.

**Walkthrough index → Settings directory** links to Startup, automatic connection, storage, file retention, diagnostics, automatic previews, backup, display, notification sounds, microphone, connected identity, unsaved profile edit and nested page heading flows. **Interaction plan** records the focus, navigation and state transitions for implementation.

On **Chat and voice**, choose **Present** and select a starting flow.

| Flow | What to try |
|---|---|
| Desktop · from chat to voice | Choose Green Room to join voice and open its chat. Open #general while staying in voice. |
| Compact · reply in voice | At 760 × 600, open Audio and return to the draft. Send the reply or leave voice and keep editing. |
| Welcome · voice only · desktop / compact | Open Channels in compact mode. Try the chat bubble to read, then choose Join voice. Leave voice keeps the current page open. |
| Host · invite a friend | Starts on **Join a server**. Create a one-use invite and copy the complete invitation. |
| Voice interrupted · automatic return | Keep replying as chat reconnects and voice resumes in push-to-talk mode. |
| Voice interrupted · rejoin voice | Wait for chat, choose **Rejoin voice**, and finish the reply. |
| Windows · open a linked server | Starts on **Join a server**. Begin with a disconnected membership on a paired computer. **Connect as alex** opens Welcome, and **Sign-in options** opens the profile choice (the drawn manual login is archived). **Windows · connect a saved server** shows the saved-session variant. [Saved server preview](windows-saved-server-preview.png) |

On **Server administration**, present **Set up a Moderator and find them in chat**. Choose **Create role → Moderator → Save role**, then **Member roles**. Assign Moderator to Mina alongside Audio crew. Save, close the editor and Settings, then open **Members → Mina** in chat to see both roles. The **Member details · Moderator and Audio crew** frame shows the same state directly in the editor.

For the Members walkthrough, start **Browse members · compact** or **Browse members · desktop** on **Chat and voice**. Open **Members** and select a person. Close member actions to return to that row. The compact example has one member. The desktop example has a scrollable list with Alex Morgan at the end. The **Members · identity, scrolling and focus** board on **Interaction plan** records the keyboard behavior.

On **Chat and voice**, expand **Invite-only rooms · #64** in Layers to see the creator and member screens side by side. The **Create and invite to a private room**, **Enter a private voice room**, and **Remove room access** flows show each perspective. The **Invite-only rooms · immediate access** board on **Interaction plan** describes what changes on the second computer.

For delegated room administration, open **Chat and voice → Room settings access · #168**. Use **Room settings** beside Members or open a channel context menu. The prototype uses F10 to simulate Shift+F10. **Room settings and delegation · #63** retains the permission cases. The **Room settings · authority and recovery** board on **Interaction plan** describes role access, revocation and focus.

For channel creation, start at **Chat and voice → Channel list → Channels · Mixed order**. Choose **Night Shift → Create channel** for a top-level channel or use the plus beside a category. Open **Manage channels** to create a category, drag a room or category, or use **Move** for an exact position. **Create channels · #62** retains additional form states and validation errors.

For a clickable Settings walkthrough, use **Walkthrough index → Present → Settings directory**. **Profile and devices** opens the local list and **Sync servers** opens a paired profile. The earlier single-profile task examples remain under Archive in the flow list. The Windows keyboard walkthrough starts on **Walkthrough index**.

| Flow | What to try |
|---|---|
| Open your profile card | Open **Manage profile → Edit profile**. Try the [one-time choice for an existing photo](profile-consent-preview.png). |
| Settings · profile and devices | Choose **Manage** to edit, link another device, review devices or save a backup. **Link this computer** and **Restore from backup** work with existing profiles. [Profile settings preview](settings-profile-preview.png) |
| Settings · first-time sync | For an existing profile see [Two sync servers](profile-servers-preview.png). For first setup open Sync servers before creating a profile and choose **Create a profile**. The separate **Settings · no sync servers** frame shows the recovery and retry actions for an existing profile. |
| Settings · Windows keyboard and updates | For current shortcut behavior, start at **Audio · #205 → Global shortcut entry**. In the older walkthrough compare Cancel and Save shortcuts, then choose Stable or Alpha under Updates and build. Choose **Copy build info** to see the confirmation. The **Build information · clipboard unavailable** flow on **Settings** shows manual copying. [Windows shortcuts preview](settings-shortcuts-preview.png) |

The workspace boards cover the [compact call dock](https://github.com/tommyri/sideband/issues/35), [intentional voice entry](https://github.com/tommyri/sideband/issues/36), [server landing](https://github.com/tommyri/sideband/issues/37), [chat layout](https://github.com/tommyri/sideband/issues/38) and [personal audio settings](https://github.com/tommyri/sideband/issues/39).

The **Settings behavior and acceptance** link in the Settings directory opens the **Settings, profile and desktop updates** board on **Interaction plan**. It records compact navigation, focus return, protected-key access and the expected Windows connection path.

For first-time setup, present **Join a server → Open an invitation · #203 → Guest · Direct link**. Find the server, choose a profile name and a username, then choose **Join with profile**. Continue from **Welcome · First visit** to **Open #general** or **Check your headset**. The prototype simulates account creation, messages and voice.

Try **Guest · Web link** for a verified domain. On **Interaction plan**, read **Share an invitation**, **Open a link safely** and **Verify a server**. The archived invitation-first and profile-first routes preserve the [original comparison](../plan/notes/invitation-trial.md).

For #60, start **Choose between two profiles** to try a one-time sign-in. **Remember on Mac and connect on Windows** shows both computers after the preference syncs. **Resolve different choices after sync** shows what happens when they disagree. [Paired-computer preview](server-profile-pairing-preview.png)

For #59, present **Profile · join an open server** or **Profile · join with an invitation** on **Join a server**. Follow **Find server** to see the profile name and photo or initial. **Back** returns to the entered address. To try the returning-member path, start **Windows · open a linked server** on **Join a server**. **Connect as alex** opens Welcome in one action. **Sign-in options** opens the profile picker. Close returns to the same server.

The desktop profile name and photo belong to the portable Sideband profile. New backups
and device transfers include them. After editing, **Sync servers → Save current profile**
refreshes the encrypted relay copy. Opening the page uses saved membership information
and public server capabilities. Sideband unlocks the profile key when saving or verifying
a copy. Server usernames and public identities remain specific to each community.

### Profile and devices concept

For the relay outage walkthrough, open **Profiles, sync and recovery → Present**. Desktop and phone pairing are on **Device pairing**. Use the flow menu at the top left to choose **My usual sync server is down**. Each paired desktop view shows two 760 × 600 app windows. Click the controls in the window labeled for the device you are using. Pairing links, credentials, account proofs, sync updates and outages are simulated. Clicking an empty field fills it with example data.

| Starting flow | What to try |
|---|---|
| My usual sync server is down | Join Tape Loop on Windows while Friday Games is down. At **Synced to 1 of 2 servers**, close Sideband on Windows. Open it on the Mac, enter Tape Loop and check sync activity. **Check again** simulates Friday Games coming back. [Outage preview](profile-relay-outage-preview.png) |
| Choose and manage sync servers | Choose Friday Games, add North Studio as a second server, then replace an offline host with Soundcheck. The replacement receives a current copy. **Manage backup** opens the separate recovery flow. |
| No joined server offers sync | Check availability again, open a host’s invitation, and choose the newly joined community for sync. |
| Both sync servers are offline | Join Tape Loop on Windows. The status shows that the change is saved on this device. **Check again** brings North Studio online and delivers the queued update. |
| Outage states · #49 | Under **When a sync server is offline**, the third row has **Sync settings · replacing Friday Games · #49**, **Sync settings · replacement not confirmed · #49** and **Sync settings · server states · #49** (Sign in to sync, Waiting to sync). **Interaction plan → Sync through relay outages · #49** records the status wording, focus and the deferred Latest change row, which waits for device labels (#51). |
| Offer sync and preview the server logo | Toggle member sync and public logo visibility independently. Preview an invitation and the member’s picker with each setting on or off. Both identify the community by name and hostname. The public logo falls back to initials. Public server information omits the software build. |
| Link a Windows PC from a Mac | Choose **Link a device** on the trusted Mac. Open its pairing link on Windows or enter the sync server address and one-time code. Compare the phrases and allow or deny on the Mac. [Linking preview](profile-link-preview.png) |
| Sync an eleventh server | Join Tape Loop on Windows while the Mac sleeps. Open Sideband on the Mac and select Tape Loop to enter the same channel. North Studio stays listed while offline. [Server sync preview](profile-sync-preview.png) · Under **Sync memberships across devices**, **Sync settings · waiting to sync · #48** and **Sync settings · latest update synced · #48** show the Sync servers line while this computer holds a change and after the sync server has it. The line is separate from the server's connection state and is announced when it changes. [Sync status preview](profile-sync-status-preview.png) |
| Save a backup and its key | The walkthrough suggests a private iCloud Drive or Google Drive folder for the encrypted file and a password manager or paper for the recovery words. Someone who keeps the file as a password manager attachment can keep the words on paper. Choose **I saved my key** to see how to restore on a new computer. [Backup setup preview](profile-backup-preview.png) |
| Recover after losing the Mac | Choose the saved backup file, then enter the words that open that file. The help screen gives separate steps for a missing file and a missing key. After restoring, review devices and remove MacBook. North Studio reports pending removal until it reconnects. **Review devices** continues into the Settings Devices page from #51. [Recovery preview](profile-recovery-preview.png) |
| Retry a recovery key | Select the invalid field to supply the corrected sample key, or open the help for a missing file or key. |
| Explore phone linking | Choose **Scan QR code** to simulate a scan, or enter the server address and code shown on the Mac. Compare the phrase and approve on MacBook. [Phone preview](profile-phone-preview.png) |

The **Profile portability and device access** and **Sync servers and existing memberships** boards on **Interaction plan** record the assumptions and acceptance checks. During the outage walkthrough, ask which server delivered the change, whether the PC still needs to be on, and what the user would need if they lost both computers.

**Could someone recover tomorrow?** Have a first-time user try **Save a backup and its key** with the example data. Then hide the screen and ask, “Your Mac is gone. What would you look for, where would you look, and what would you do on your new computer?” Listen for both the file and the words, kept in separate places they can still reach. Use **Recover after losing the Mac** to see whether they can follow through without coaching.

### Usability scenarios

The desktop app implements both flows. The reference designs are on **Chat and voice**. The **Invitations and interrupted calls** board on **Interaction plan** records the expected behavior and prompts for an observer.

**Invite a friend and see if they can send you a message.** Present **Join a server → Share an invitation · #203 → Invites**. Create the example invite. Try **Copy link**, **Copy invitation** and **Host · Clipboard unavailable**. For the guest, start at **Guest · Paste** or **Browser · Invitation**. Watch whether the guest reaches Welcome and sends a first message without asking for missing information. [Invitation preview](invitation-preview.png)

**Can anyone hear you? Has your reply been sent?** Ask at the moment the connection drops, when chat returns, and when the dock changes. Both dropped-call flows start with the same two-line reply to Mina. Wait about eight seconds for each simulated network change. Send becomes available as soon as chat returns. On the manual path, voice waits for **Rejoin voice**. Try **Leave voice** during recovery to cancel the return. The prototype models a previously active push-to-talk call. These timings are for the walkthrough. [Call recovery preview](call-recovery-preview.png)

For the implemented compact layout, the desktop browser test exercises Send, Leave voice and keyboard focus with a long room name and a two-line reply. [Run the compact browser test](../../apps/desktop/README.md#compact-call-browser-test)

### Updating the design

Edit shared variables, text styles and main components on **Design system**, then review their instances in the affected flows. Record changed values or usage in [DESIGN.md](../../DESIGN.md) and interaction changes on **Interaction plan**. Update the corresponding preview when its frame changes so reviewers can see the result in Git.

#### Which previews to keep

Keep previews linked from this guide, component notes, test instructions and task records. The sidebar preview is a capture of the editor window, so exporting a frame cannot replace it. Review any further removals with the maintainer and point readers to the replacement preview or the exact page, section and frame.

For one-off comparisons, export to a temporary directory. For example, on **Join a server**, the sections **Archive · First profile · guided setup** and **First join with a profile · #59** preserve two earlier onboarding flows. Run these commands from the repository root with FigCraft CLI 0.18.1.

```sh
workspace="docs/design/Sideband workspace.figcraft"
preview_dir=$(mktemp -d)
figcraft-cli export "$workspace" --page 'Join a server' --node 'First profile · 1 · welcome' -o "$preview_dir/profile-first-preview.png"
figcraft-cli export "$workspace" --page 'Join a server' --node 'First join · invitation and profile initial' -o "$preview_dir/profile-join-preview.png"
```

#### Refresh checked-in previews

Inspect the workspace and run just the exports for the frames that changed.

```sh
workspace="docs/design/Sideband workspace.figcraft"
figcraft-cli info "$workspace"
figcraft-cli export "$workspace" --page 'Design system' --node 'Fields and spacing' -o docs/design/field-sizes-preview.png
figcraft-cli export "$workspace" --page 'Server administration' --node 'Welcome · Formatting · 125%' -o docs/design/greeting-editor-preview.png
figcraft-cli export "$workspace" --page 'Chat and voice' --node 'Channels · Mixed order · desktop' -o docs/design/workspace-chat-preview.png
figcraft-cli export "$workspace" --page 'Server administration' --node 'Organize · Drop into Weekend · compact' -o docs/design/organize-channels-preview.png
figcraft-cli export "$workspace" --page 'Chat and voice' --node 'People · Green Room · desktop' -o docs/design/workspace-people-preview.png
figcraft-cli export "$workspace" --page 'Chat and voice' --node 'Watch · Room chat · desktop' -o docs/design/workspace-watch-preview.png
figcraft-cli export "$workspace" --page 'Chat and voice' --node '125% · Watch · Room chat · compact' -o docs/design/workspace-compact-preview.png
figcraft-cli export "$workspace" --page 'Chat and voice' --node 'Window · Paused details · compact' -o docs/design/share-privacy-preview.png
figcraft-cli export "$workspace" --page 'Chat and voice' --node 'Watching · Two shares · compact' -o docs/design/share-slate-preview.png
figcraft-cli export "$workspace" --page 'Chat and voice' --node 'From window · Studio on · desktop' -o docs/design/share-switch-preview.png
figcraft-cli export "$workspace" --page 'Settings' --node 'Share shortcut · Saved' -o docs/design/share-shortcut-preview.png
figcraft-cli export "$workspace" --page 'Chat and voice' --node 'Sharing unavailable · compact' -o docs/design/share-preparation-preview.png
figcraft-cli export "$workspace" --page 'Chat and voice' --node 'Sharing Screen 1 · compact' -o docs/design/share-live-quality-preview.png
figcraft-cli export "$workspace" --page 'Chat and voice' --node 'Options · 1080p60 · compact' -o docs/design/share-options-preview.png
figcraft-cli export "$workspace" --page 'Chat and voice' --node 'Change quality · 1440p30 · desktop' -o docs/design/share-change-preview.png
figcraft-cli export "$workspace" --page 'Chat and voice' --node 'Playback menu · Prefer full quality · compact' -o docs/design/share-playback-preview.png
figcraft-cli export "$workspace" --page 'Chat and voice' --node 'Inline emoji · Selection · desktop' -o docs/design/composer-emoji-preview.png
figcraft-cli export "$workspace" --page 'Chat and voice' --node 'Inline emoji · Edit · compact' -o docs/design/composer-edit-preview.png
figcraft-cli export "$workspace" --page 'Chat and voice' --node 'Time out · With reason' -o docs/design/member-timeout-preview.png
figcraft-cli export "$workspace" --page 'Chat and voice' --node 'Slow mode · Text channel' -o docs/design/channel-slow-mode-preview.png
figcraft-cli export "$workspace" --page 'Chat and voice' --node 'Draft · Slow mode · compact' -o docs/design/posting-wait-preview.png
figcraft-cli export "$workspace" --node 'Create role · Moderator starting point' -o docs/design/moderator-role-preview.png
figcraft-cli export "$workspace" --node 'Room creator · Settings' -o docs/design/room-settings-preview.png
figcraft-cli export "$workspace" --node 'Night Shift · desktop' -o docs/design/welcome-custom-preview.png
figcraft-cli export "$workspace" --node 'Night Shift · compact' -o docs/design/welcome-custom-compact-preview.png
figcraft-cli export "$workspace" --node 'Welcome page · Markdown greeting' -o docs/design/welcome-editor-preview.png
figcraft-cli export "$workspace" --node 'Welcome page · Layout · Lilac · introduction first' -o docs/design/welcome-layout-preview.png
figcraft-cli export "$workspace" --node 'Welcome · voice only · desktop' -o docs/design/server-welcome-preview.png
figcraft-cli export "$workspace" --node 'Welcome · voice only · compact' -o docs/design/server-welcome-compact-preview.png
figcraft-cli export "$workspace" --node 'Room chat · before voice · desktop' -o docs/design/room-chat-before-preview.png
figcraft-cli export "$workspace" --node 'Room chat · in voice · desktop' -o docs/design/room-chat-preview.png
figcraft-cli export "$workspace" --node 'Screens · Fresh' -o docs/design/share-screens-preview.png
figcraft-cli export "$workspace" --page 'Settings' --node 'Mouse 4 active · desktop' -o docs/design/audio-shortcut-preview.png
figcraft-cli export "$workspace" --page 'Settings' --node '350 ms pending · 125%' -o docs/design/audio-release-preview.png
figcraft-cli export "$workspace" --page 'Chat and voice' --node 'Switch failed · compact' -o docs/design/share-recovery-preview.png
figcraft-cli export "$workspace" --node 'Windows · Keyboard focus' -o docs/design/share-windows-preview.png
figcraft-cli export "$workspace" --node 'Watch · Channels' -o docs/design/watch-share-preview.png
figcraft-cli export "$workspace" --page 'Join a server' --node 'Connection · Server details · Summary · compact' -o docs/design/host-summary-preview.png
figcraft-cli export "$workspace" --page Settings --node 'Report · Note included · desktop' -o docs/design/problem-report-preview.png
figcraft-cli export "$workspace" --page Settings --node 'Report · ZIP contents · With note · compact' -o docs/design/problem-files-preview.png
figcraft-cli export "$workspace" --page Settings --node 'Diagnostics · Overview' -o docs/design/diagnostics-preview.png
figcraft-cli export "$workspace" --page Settings --node 'Diagnostics · Screen sharing' -o docs/design/diagnostics-sharing-preview.png
figcraft-cli export "$workspace" --page Settings --node 'Display · Automatic previews on' -o docs/design/media-display-preview.png
figcraft-cli export "$workspace" --node 'Attachments · Gallery' -o docs/design/chat-gallery-preview.png
figcraft-cli export "$workspace" --node 'Viewer · Night Shift.png · 150% · compact' -o docs/design/image-zoom-preview.png
figcraft-cli export "$workspace" --node 'Attachments · Video' -o docs/design/video-attachment-preview.png
figcraft-cli export "$workspace" --node 'Two shares · desktop' -o docs/design/room-viewer-preview.png
figcraft-cli export "$workspace" --node 'Mini player · Choose share from Owen' -o docs/design/mini-player-preview.png
figcraft-cli export "$workspace" --node 'Mini player · Browsing #general · compact' -o docs/design/mini-player-compact-preview.png
figcraft-cli export "$workspace" --node 'Members · Focus' -o docs/design/watch-members-preview.png
figcraft-cli export "$workspace" --node 'Server settings · review changes' -o docs/design/settings-review-preview.png
figcraft-cli export "$workspace" --node 'Private room · member invited' -o docs/design/private-room-access.png
figcraft-cli export "$workspace" --node 'Members · role groups and focused row' -o docs/design/chat-members-preview.png
figcraft-cli export "$workspace" --node 'In Social · voice · filled · compact' -o docs/design/create-channel-preview.png
figcraft-cli export "$workspace" --node 'Rename server · named' -o docs/design/server-rename-preview.png
figcraft-cli export "$workspace" --node 'DM list · desktop' -o docs/design/dm-unread-counts-preview.png
figcraft-cli export "$workspace" --node 'Drag a member · Backstage under the pointer' -o docs/design/drag-members-preview.png
figcraft-cli export "$workspace" --node 'Custom emoji in messages · desktop' -o docs/design/custom-emoji-inline-preview.png
figcraft-cli export "$workspace" --node 'Emoji · Manage emoji · compact' -o docs/design/custom-emoji-settings-preview.png
figcraft-cli export "$workspace" --node 'Emoji picker · from the composer · desktop' -o docs/design/emoji-picker-preview.png
figcraft-cli export "$workspace" --node 'Reactions · counters and hover · desktop' -o docs/design/reactions-preview.png
figcraft-cli export "$workspace" --node 'Server settings · Reactions · edited · compact' -o docs/design/reaction-limits-preview.png
figcraft-cli export "$workspace" --node 'Emoji and reactions · components' -o docs/design/emoji-reactions-components-preview.png
figcraft-cli export "$workspace" --node 'Foundations' -o docs/design/foundations.png
figcraft-cli export "$workspace" --node 'Original message unavailable · compact' -o docs/design/reply-draft-preview.png
figcraft-cli export "$workspace" --node 'Reply during a call · 760 × 600' -o docs/design/compact-call-preview.png
figcraft-cli export "$workspace" --page 'Join a server' --node 'Invitation · Direct link · compact' -o docs/design/onboarding-preview.png
figcraft-cli export "$workspace" --page 'Join a server' --node 'Profile · Ready · compact' -o docs/design/guest-invitation-preview.png
figcraft-cli export "$workspace" --page 'Join a server' --node 'Private · Host · compact' -o docs/design/invitation-preview.png
figcraft-cli export "$workspace" --page 'Join a server' --node 'Browser · Invitation · compact' -o docs/design/install-return-preview.png
figcraft-cli export "$workspace" --page 'Join a server' --node 'Address · Trust' -o docs/design/server-trust-preview.png
figcraft-cli export "$workspace" --node 'Welcome · First visit · compact' -o docs/design/invitation-welcome-preview.png
figcraft-cli export "$workspace" --node 'Headset · Mic active · compact' -o docs/design/headset-check-preview.png
figcraft-cli export "$workspace" --node 'B · Backup reminder' -o docs/design/backup-reminder-preview.png
figcraft-cli export "$workspace" --node 'Startup · Night Shift' -o docs/design/startup-settings-preview.png
figcraft-cli export "$workspace" --node 'Launch · Connecting' -o docs/design/startup-connect-preview.png
figcraft-cli export "$workspace" --node 'Two profiles · choose once' -o docs/design/server-profile-picker-preview.png
figcraft-cli export "$workspace" --node 'Paired devices · Studio after sync' -o docs/design/server-profile-pairing-preview.png
figcraft-cli export "$workspace" --node 'Chat restored · voice reconnecting' -o docs/design/call-recovery-preview.png
figcraft-cli export "$workspace" --node 'Link a computer · compare the phrase' -o docs/design/profile-link-preview.png
figcraft-cli export "$workspace" --node 'Sync servers · eleventh membership' -o docs/design/profile-sync-preview.png
figcraft-cli export "$workspace" --node 'Sync settings · waiting to sync · #48' -o docs/design/profile-sync-status-preview.png
figcraft-cli export "$workspace" --node 'Recovery · unlock backup' -o docs/design/profile-recovery-preview.png
figcraft-cli export "$workspace" --node 'MacBook · profile backup' -o docs/design/profile-backup-preview.png
figcraft-cli export "$workspace" --node 'Phone concept · scan or enter code' -o docs/design/profile-phone-preview.png
figcraft-cli export "$workspace" --node 'Relay outage · one copy delivered' -o docs/design/profile-relay-outage-preview.png
figcraft-cli export "$workspace" --node 'Profiles · Both accounts · compact' -o docs/design/settings-profile-preview.png
figcraft-cli export "$workspace" --node 'Existing private photo · compact' -o docs/design/profile-consent-preview.png
figcraft-cli export "$workspace" --node 'Two sync servers · compact' -o docs/design/profile-servers-preview.png
figcraft-cli export "$workspace" --node 'Room · Sound at 50% · desktop' -o docs/design/viewer-volume-preview.png
figcraft-cli export "$workspace" --node 'Back up your profile · compact' -o docs/design/nested-settings-task-preview.png
figcraft-cli export "$workspace" --node 'Discard profile changes? · compact' -o docs/design/profile-edits-exit-preview.png
figcraft-cli export "$workspace" --node 'Leave before saving the words? · compact' -o docs/design/backup-exit-preview.png
figcraft-cli export "$workspace" --node 'Sounds · Preview while off' -o docs/design/notification-sounds-preview.png
figcraft-cli export "$workspace" --node 'Sounds · Voice and connection' -o docs/design/notification-voice-preview.png
figcraft-cli export "$workspace" --node 'Sounds · Light and keyboard' -o docs/design/notification-light-preview.png
figcraft-cli export "$workspace" --node 'Display · Dark' -o docs/design/display-preview.png
figcraft-cli export "$workspace" --node 'Display · Light' -o docs/design/display-light-preview.png
figcraft-cli export "$workspace" --node 'First join · choose a key' -o docs/design/push-to-talk-setup-preview.png
figcraft-cli export "$workspace" --node 'Audio · switch · Space selected' -o docs/design/microphone-apply-preview.png
figcraft-cli export "$workspace" --node 'Studio · connected identity · card' -o docs/design/connected-profile-card-preview.png
figcraft-cli export "$workspace" --node 'Settings · Windows global shortcuts' -o docs/design/settings-shortcuts-preview.png
figcraft-cli export "$workspace" --node 'Clipboard unavailable · Stable' -o docs/design/settings-build-fallback-preview.png
figcraft-cli export "$workspace" --node 'Windows · connect a linked membership' -o docs/design/windows-saved-server-preview.png
```

### One workspace file and draft pages

Keep every design in `Sideband workspace.figcraft`. Do not add a second `.figcraft` file or a copy of the workspace. Work the maintainer has not approved yet goes on a temporary page at the end of the page list, named `Drafts · <topic> (#issues)`. Name each section on it after the page it will move to, such as **→ Chat and voice · Emoji picker · #99**, and define new components on the draft page itself, so the themed pages stay unchanged until approval.

When the maintainer approves, move the sections to their themed pages, the components to **Design system** and the entries to **Interaction plan**. Then update the previews and this guide, and delete the draft page. Delete a draft page that is abandoned too. While a draft page exists, list it in the **Editor page** table above.

Agents draw the drafts and the maintainer reviews them. Each draft page is built by a replay script in `docs/design/replay/`, which adds its page to whatever the workspace file currently holds. Git cannot merge two versions of the workspace file, even when they changed different pages. When a design branch meets a workspace file that changed on `main`, take the file from `main` and run the branch's replay script on it; never resolve the conflict by keeping one side. Afterwards, check with `figcraft-cli info` that every other page has the same node counts as on `main`. A change made by hand in FigCraft is lost on the next replay, so put it in the script first.

When asking the maintainer to review, open the branch's workspace file for them (`open -a FigCraft "<worktree>/docs/design/Sideband workspace.figcraft"`); the copy in the main checkout has the same name and no draft page. Also give its full path and the page, section and frame name of each state. Ask about a state only once it is drawn.

### Connect FigCraft to Codex over MCP

FigCraft CLI 0.18.1 includes a headless MCP server. On macOS, unzip the `figcraft-cli-0.18.1-macos-universal.zip` release asset and put `figcraft-cli` in a permanent directory on your `PATH`. You can also build the CLI from the tagged FigCraft source with `cargo build --release -p figcraft-cli`. [FigCraft 0.18.1 release](https://github.com/storytold/figcraft/releases/tag/v0.18.1) · [Upstream MCP guide](https://github.com/storytold/figcraft/blob/v0.18.1/docs/mcp.md)

Run these commands from the Sideband repository root. Codex records the absolute executable path and starts FigCraft over standard input and output. The write root lets the tools open the workspace, save design changes, and export previews under `docs/design`. For a read-only review, use `--automation-read-root` in the same command.

```sh
figcraft-cli --version
codex mcp add sideband-design -- "$(command -v figcraft-cli)" mcp \
  --automation-write-root "$PWD/docs/design"
codex mcp get sideband-design
```

Use this request in a new Codex chat for the checkout.

> Use the sideband-design MCP server to open `docs/design/Sideband workspace.figcraft` by absolute path with `open_file`. Call `inspect_document` with `{"depth":0,"fields":["name","type"]}` and report the document name and pages.

The result should be **Sideband — workspace design**, with **Chat and voice** and **Settings** at the top of Pages. A new headless session starts with an untitled file, so open the repository file at the start of each session. Before saving, select the editor page reviewers should see when they open the file. Regenerate any affected frame previews with the CLI commands above.

## Technical design notes

The [project plan](../plan/00-overview.md) sets the order of implementation.
These notes record the underlying technical decisions, especially the voice codec.

| Document | What it settles |
|---|---|
| [decisions.md](decisions.md) | Numbered decisions D1–D12, with the constraints later tasks must keep |
| [voice.md](voice.md) | Opus profiles, encoder contract, processing, devices, latency budget |

The wire layout is in `docs/plan/02-protocol.md`. If a number there and a
number here disagree, the protocol document wins for bytes on the wire and
`voice.md` wins for encoder behavior. Update both in the same change.

The profile numbers are implemented as `VoiceProfile::encoder_params` in
`ss-core`, merged into `main` with T-003. Keep the code, these documents, and
the protocol table in agreement.

T-018 (the listening test against TeamSpeak 3) may revise bitrates, frame
size, and the jitter target. Until that note exists, `voice.md` is what
implementers code against.
