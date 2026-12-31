---
name: Sideband desktop
description: Desktop workspace for group chat and voice
colors:
  canvas: "#11161C"
  rail: "#0D1116"
  panel: "#171E26"
  raised: "#202A34"
  hover: "#293641"
  edge: "#34414E"
  ink: "#F2F5F6"
  secondary: "#B7C2CA"
  muted: "#98A8B5"
  coral: "#FF766D"
  on-coral: "#17191E"
  mint: "#86DAC3"
  voice-tint: "#1D3937"
  rose-tint: "#432A30"
  alert: "#FFABA5"
  focus: "#A5CFFF"
  avatar-clay: "#EAC0AD"
  avatar-sage: "#AFCEC4"
  avatar-lilac: "#C6BBDC"
  avatar-sand: "#DDC89C"
typography:
  display: { fontFamily: Inter, fontSize: "36px", fontWeight: 700, lineHeight: "45px" }
  room:    { fontFamily: Inter, fontSize: "24px", fontWeight: 700, lineHeight: "32px" }
  heading: { fontFamily: Inter, fontSize: "19px", fontWeight: 600, lineHeight: "26px" }
  body:    { fontFamily: Inter, fontSize: "16px", fontWeight: 400, lineHeight: "24px" }
  control: { fontFamily: Inter, fontSize: "14px", fontWeight: 600, lineHeight: "20px" }
  detail:  { fontFamily: Inter, fontSize: "13px", fontWeight: 400, lineHeight: "20px" }
  caption: { fontFamily: Inter, fontSize: "12px", fontWeight: 500, lineHeight: "18px" }
spacing:
  space-1: "4px"
  space-2: "8px"
  space-3: "12px"
  space-4: "16px"
  space-5: "20px"
  space-6: "24px"
  space-8: "32px"
  space-12: "48px"
rounded:
  control: "8px"
  panel: "12px"
components:
  standard-field: { height: "40px", rounded: "{rounded.control}", typography: "{typography.control}" }
  dense-field: { height: "36px", rounded: "{rounded.control}", typography: "{typography.control}" }
  desktop-action: { height: "36px", rounded: "{rounded.control}", typography: "{typography.control}" }
  settings-row: { inset: "{spacing.space-4}", rounded: "{rounded.control}", typography: "{typography.control}" }
  action-group: { gap: "{spacing.space-2}", typography: "{typography.control}" }
  input-tool: { size: "40px", rounded: "{rounded.control}" }
  send: { height: "40px", backgroundColor: "{colors.coral}", textColor: "{colors.on-coral}", rounded: "{rounded.control}" }
  send-empty: { height: "40px", backgroundColor: "{colors.raised}", textColor: "{colors.muted}", rounded: "{rounded.control}" }
  leave-voice: { height: "36px", backgroundColor: "{colors.rose-tint}", textColor: "{colors.alert}", rounded: "{rounded.control}" }
  onboarding-field: { height: "42px", backgroundColor: "{colors.canvas}", rounded: "{rounded.control}", typography: "{typography.control}" }
  emoji-cell: { size: "40px", rounded: "{rounded.control}" }
  reaction-counter: { height: "28px", backgroundColor: "{colors.panel}", textColor: "{colors.secondary}", rounded: "{rounded.control}", typography: "{typography.caption}" }
  reaction-counter-own: { height: "28px", backgroundColor: "{colors.voice-tint}", textColor: "{colors.mint}", rounded: "{rounded.control}", typography: "{typography.caption}" }
  toast: { width: "440px", backgroundColor: "{colors.raised}", textColor: "{colors.ink}", rounded: "10px", typography: "{typography.detail}" }
---

# Sideband desktop design system

## Overview

The editable source is the **Design system** page in FigCraft. Its **Foundations**, **Component library**, **Onboarding forms** and **Settings controls** boards define the values and states used in the prototypes. The YAML above mirrors the `Sideband` variable collection and the seven text styles. The other variable collections drive the prototype scenarios. [Open the FigCraft workspace](docs/design/Sideband%20workspace.figcraft) · [Prototype walkthroughs and export instructions](docs/design/README.md)

## Colors

Dark is the default. Light uses the same roles with pale surfaces, dark text and deeper accent colors for readable labels. Match system follows the device. Apply the palette to popovers, dialogs and focus rings too. Preserve server artwork and the server’s chosen Welcome accent in both themes.

| Role | Tokens | Use |
|---|---|---|
| Surfaces | Canvas, Rail, Panel, Raised, Hover, Edge | Canvas carries history. Rail holds server identities. Panel groups navigation, menus and sheets. Raised gives controls a surface. Hover highlights a row. Edge separates adjacent surfaces. |
| Reading | Ink, Secondary, Muted | Use Ink for messages and active labels, Secondary for names and supporting text, and Muted for timestamps, placeholders and section labels. |
| Primary action | Coral, On coral | Pair a Coral surface with On coral text and icons for Send, Join voice and the primary onboarding action. |
| Voice and connection | Mint, Voice tint | Use Mint for connection indicators and the voice room you’re in. Pair it with Voice tint for a toggled voice control. Name the state in text, such as **In voice** or **Unmute**. |
| Errors and leaving | Alert, Rose tint | Use Alert for an invalid field and its explanation. Pair Alert with Rose tint for **Leave voice**. |
| Keyboard focus | Focus | Use a visible 2 px ring. Keep the indicator visible at panel and window edges. |
| People | Avatar clay, sage, lilac and sand | Set dark initials on a tinted circle. Represent presence with a separate indicator. |

Use the production offset-bands mark for the Sideband logo and application icon. The brand guide records the vector master and its own palette. [Sideband identity assets](apps/desktop/public/brand/README.md)

## Typography

Use Inter throughout the workspace. The desktop app bundles Inter 4.1 as a variable font, so headings, labels and wrapping match FigCraft on Mac and Windows instead of following San Francisco or Segoe UI. Keep every size at Inter's text optical size, as FigCraft draws it, rather than switching large headings to Inter Display. Platform sans-serif fonts only fill in characters that Inter lacks, such as CJK and emoji. Code keeps the platform monospace font. [Font license](THIRD_PARTY_NOTICES.md#bundled-interface-font)

**Display** introduces a flow, **Room** names the current destination, and **Heading** groups content within it. **Body** is the message style. Its larger size and stronger color give what someone said priority over their name and timestamp. Use **Control** for button and field labels, **Detail** for help and descriptions, and **Caption** for timestamps and short status labels.

## Layout

At **1440 × 900**, the [workspace](docs/design/replay/workspace-redesign.md) has a 66 px rail and a 256 px channel list. Users can resize Channels from 220 to 420 px or collapse it. Both lists scroll clear of one account and voice dock. Room chat, Members and Search share a right-hand panel. Joining voice shows the room’s chat in the main area. A header button shows the people instead. Chat stays closed then, and can be opened in the panel beside them. In a small window, starting to watch a share closes that chat. A voice room’s row shows a chat icon on hover, which opens the chat without changing voice. The people in the room are listed below the row, so the row shows no number. Remember each width independently. The handle on a panel's edge appears in Mint on hover, keyboard focus and while dragging. Keep selection of a conversation separate from the connected voice room.

The [channel list](docs/design/replay/invitations-channels.md) follows server order. Only named categories divide the list. Keep creation in the server menu and on the category plus. Room settings belong beside Members and in the channel context menu. Participant cards float beside the list. Reserve channel drag handles for **Manage channels**, where a line marks insertion and a highlighted category accepts a channel. Keep Move for keyboard access.

At **760 × 600**, Channels stays open beside the conversation at a fixed 220 px, and can be collapsed. The voice bar runs along the bottom. There is room for one view next to Channels, so the people in voice replace the room chat. A compact panel slides in over the conversation. When watching with a panel open, or with an app beside the chat, Channels opens as a drawer instead. Keep Send, mute, deafen, leave, pause and stop reachable. When watching, fit the picture beside the panel even at 125% interface size. Never save these temporary widths over desktop preferences.

At **600 px and narrower**, down to the 380 px minimum, Channels fills the window and shows first. Choosing a conversation opens it at full width, and the Channels button returns to the list. A picture and its panel, or an app and the chat, share the height. Settings, dialogs and pickers must fit this width too. The minimum width grows with Text size.

### Scrollbars

Every scroll area uses the same slim pill, without a track or arrows. It takes 10 px beside the content, with a 4 px pill in softened Muted that becomes 6 px and full Muted under the pointer. The styles are in `apps/desktop/src/styles.css`; don't set scrollbar colors or widths on a single area. High contrast keeps the system scrollbars.

### Fields and spacing

Follow the [size examples and interaction plan](docs/design/replay/desktop-consistency.md). Use 40 px for single-line forms, 36 px for dense settings and 42 px for onboarding and the main search row. Match an adjacent action to its field. Align labels and field edges across a row. Keep hints and errors below the control they describe. Multiline editors, checkboxes, color inputs, ranges, emoji and custom tools have their own dimensions.

Controls never touch: a new control next to an existing one needs a gap in their shared container, also where the row wraps and in the smallest window. The browser tests fail when two controls on any screen they open are too close (`apps/desktop/e2e/touching.mjs`). Leave 4 px between label and field, 8 px between related actions, 12–16 px between groups and 24 px between sections. In Roles, leave 16 px on both sides of **Create role** and 12 px between rows. Keep the focus outline clear when text wraps. In compact profile setup, scroll the fields and keep the actions in view.

## Shapes

Use the control radius on buttons, fields and selected rows. Use the panel radius on the composer and settings sheets. Circular initials identify people, while server tiles use rounded squares. Standard desktop actions are 36 px high, composer icon tools occupy 40 × 40 px, and onboarding fields and actions are 42 px high.

## Voice rooms and screen shares

A joined room opens on its chat. The people view, behind a header button, uses a stable grid. Highlight simultaneous speakers with a mint tile outline and an avatar glow. Keep names and mute indicators visible. Where the server supplies no photo, use consistent initials and color. Reveal the centered toolbar on activity and begin fading after three idle seconds. Keep it visible during hover, keyboard focus and menus. With reduced motion, skip the transition.

The room player shares the available width with chat. Keep controls clear of native surfaces. Participants sit below the picture, separately from Focus thumbnails. Cinema expands inside the app. Fullscreen isolates one picture. The mini player stays between the header and composer while browsing. A sender starts on the grid, with an optional local preview. Suppress automatic message previews while broadcasting. [Approved layouts and interactions](docs/design/replay/workspace-redesign.md)

The share picker starts with no selection. Put **Screens** and **Windows** above the local previews. Keep **Refresh** visible and the quality, cursor and sharing actions outside the scrolling grid. Separate keyboard focus from the selected check. Wayland offers a single system picker. Show macOS guidance only when access is missing.

## Notification sounds

Under **Settings → Notifications**, group the 13 device switches by Messages, Voice and Connection. Pair each switch with a named **Preview** button. A muted event can still be previewed. While a sound plays, its button is a mint **Stop** of the same width that keeps the keyboard focus. Another preview takes over, and leaving the page stops the sound. Do not disturb and zero volume disable previews and leave the switches editable. Keep the Save action in view when the list scrolls. Above the switches, list Wood and the installed sound packs as radio rows. Installing and removing apply at once; the choice waits for Save. Confirm a removal in its row, with focus on **Remove**. Under a sound that the chosen pack lacks, say **Plays the Wood sound**. See **Settings → Notification sounds · #111 → Sounds · Preview while off**.

**Make your own** opens the sound pack maker in place of the page, with a button back to Notifications. Save the draft as it changes and say **Draft saved**. Place files by name and list the ones that match no sound, or can't be read, under **files need a look**. A sound opens its editor below its row: the waveform with a box to drag, both edges as sliders for the keyboard, and typed start and end times. For a file over a minute, show the whole file above a close-up of 20 seconds. In a narrow window, Preview shows only its icon and keeps its name for screen readers.

Use the original Wood cues for both notifications and previews. The quieter channel sound distinguishes an ordinary message from a mention. Pair each sound with a visible state so members can use Sideband with sounds off.

## Voice terminology

Members **join voice** in a **voice room**. Use **In voice** for the connected state, **voice controls** for the dock actions and **Leave voice** to stop audio. Opening a room’s **chat** only opens messages.

Don’t write “call” for being connected to voice, in the app or its guides. Sideband has rooms people are in, not calls they make. Write **connected to voice**, **the voice room you’re in** or **while you’re in voice**. “Calls” is right for other apps, such as the sounds a shared screen can include.

## Components

| Pattern | Behavior to preserve |
|---|---|
| Server welcome | Fresh connections focus Welcome. Show **Open #general** once when the text channel is visible. Keep channel and DM selection empty. Use server identity and navigation guidance until a server publishes its own Welcome. Keep the selected accent inside Welcome. Resolve names and event times for the reader. Shortcuts open chat without changing audio. |
| Welcome page editor | **Manage server** opens the editor under Server administration. Greeting starts at 120 px below the toolbar. Drag its corner vertically or use **Expand** and **Collapse**. Keep the tabs on one line, wrap formatting tools in groups and scroll the form above Preview and Publish. The standard emoji picker keeps its own controls and returns focus to the greeting. **Layout** can move the introduction as a unit. Preview uses the member layout with links and shortcuts inactive. Review simultaneous changes per section. **Apply choices** updates the draft. **Publish** makes it live. [T-152 states](docs/plan/tasks/T-152-customize-server-welcome.md#figcraft-review) |
| Channel and voice rows | Use a hash for text and a speaker with a count for voice. One click reads chat or returns to the active room. Join from the header or double-click an unjoined room in the persistent desktop list. A fresh join shows people with chat closed. |
| Composer and message actions | Start with one line, keep Attach and Send available, and disclose formatting on demand. **Reply** is directly accessible on hover or keyboard focus. **More** holds secondary actions. Enter sends, Shift+Enter inserts a line, and a failed send retains the draft. |
| Attachments and link previews | Set files and link previews in a card with an Edge border on every side, the control radius and no accent. A link preview shows its site in Muted, its title as a Mint underlined link, and its description in Secondary. A left rule marks a quotation. Rose tint with Alert marks an error or recovery state, so neither belongs on a preview. |
| Voice dock | Keep the active room, Mute, Deafen, Share screen and Leave voice available across channel changes. Update labels to **Unmute** and **Undeafen** as appropriate. Put one icon tile before the room name in every state, so the name never moves. The tile shows a speaker when quiet, moving sound waves on solid Mint while your microphone sends audio, and signal bars in Amber when the connection is slow or lost. The line under the name shows the server, and changes only for what stops your voice, such as **Muted** or **Mic off · No key assigned**, or for **Slow connection**. Never write there that you are talking; tell screen readers. With no key, offer **Set up key** and keep the microphone off until the member assigns and holds a shortcut. While a join waits, show the room and **Cancel** after 0.5 seconds, or **Leave voice** in its place for someone who was in voice. Keep a failed join in the same bar with **Try again**. Give every other voice message a row of its own below the message box, start an error with what failed, and never use a timer or a floating box. |
| Live voice volume | Use the same [member controls](docs/design/replay/roles-volume.md) from People and Members. Show the level next to Playback volume. Listen immediately and save on release, keyboard pause or close. Reset to 100% keeps local mute unchanged. Separate local playback from server moderation. Move participants by dragging in Channels. |
| Chat attachments | Keep the same footprint as previews decode. Respect the device switch and leave videos paused. Group pictures from one message, restore focus after browsing and always make file actions explicit. [Attachment frames](docs/plan/tasks/T-161-chat-media.md#figcraft-review) |
| Diagnostics | Keep a separate resizable window alongside the app. Report missing values with reasons. Keep the report preview frozen and local labels out of exports. [Diagnostics frames](docs/plan/tasks/T-160-live-diagnostics.md#figcraft-review) |
| Display | Group Theme, Text size, Time format and Message spacing as labeled radio groups. Tab reaches the checked choice and arrows apply the next choice. Use a check or line as well as Mint to indicate selection. Keep focus on a resized control. Place the automatic media switch below Message spacing. The section picker replaces the sidebar at 650 logical pixels or less. [Display frames](docs/plan/tasks/T-153-display-settings.md#figcraft-review) |
| Server administration | Both the server menu and Settings open one window with permission-filtered sections. Use a section picker at compact widths. Preserve drafts between sections and keep Save and Publish separate. Welcome covers accept a file drop or chooser and optional descriptions. Role levels show the automatic baseline and explicit grants. Open registration starts without a password. Ask for a password only after verification on protected servers. [All states and interaction plans](docs/design/replay/server-setup.md) |
| Roles and permissions | Open **Members** for role assignments. Keep Roles and Channels searchable too. Show details beside the list on desktop and use Back on compact screens. Pin the change summary and actions below the scrollable editor. Check access explains the relevant rule or missing invitation before Save changes. Preserve drafts during review and ask before discarding them. |
| [Server Home](docs/design/replay/server-home.md) | The Sideband mark returns to all saved servers. Start with cards and remember the list on this computer. Both layouts keep the connected account, manual default and startup choice separate. Show one account directly. Confirm a live switch and keep drafts with their author. |
| Settings and server menu | Settings opens a single workspace for Profile and devices, Sync servers, Audio, Global shortcuts, Notifications, Display, Startup, Updates and build, Help and permitted server administration. The account gear opens Settings. The voice toolbar’s More menu links directly to Audio. Name the active server on the administration page. **Disconnect from server** lives in the server menu. |
| Server profile picker | Place **Remember for this server** and its paired-device explanation above the profile rows. From the heading, Tab reaches the checkbox first. Leave it clear to connect once, or check it before choosing the membership to remember. A known membership connects in one action. [Profile choices](docs/design/server-profile-selection.md) |
| Profile card | The connected card leads with the community, signed-in identity and server username. **Manage profile** opens the profile editor. The disconnected card shows the device profile and **Profile settings**. Name the target of device linking and backup in the editor. |
| Profile editor | Keep the name and photo draft throughout a Settings visit. **Save profile** applies both. Closing Settings with edits pending offers **Keep editing** and **Discard changes**. Keep editing returns focus to the name. [Check the confirmation](docs/alpha-test-checklist.md#keep-profile-edits-across-settings-pages) |
| Settings navigation and actions | Keep the section list visible at 760 × 600. For narrower windows, provide a labeled section picker. Give highlighted action rows 16 px of horizontal padding and keep the chevron in the hit area. Align paired buttons by baseline and height, with an 8 px gap and the same Control type. Desktop actions are at least 36 px high. |
| Voice activation | In Audio → Talking, show **Sensitivity** when Voice activation is selected. Moving right picks up quieter speech. Show the threshold in dBFS and keep Apply and Cancel visible. Auto-calibration in Advanced audio updates the same value. [States and keyboard controls](docs/design/replay/voice-sensitivity.md) |
| Live mic level | On the live slider, the bar grows left from silence and turns mint above the white threshold dot. The bar previews edits. **Transmitting** follows what is actually sent, including the brief pause after speech. Outside voice, **Test mic** starts a local 10-second check. [Meter states](docs/design/replay/live-mic.md) |
| Sync and updates | Opening Sync servers shows what is available. A new user can create a profile, and someone with no eligible server can retry or manage a recovery backup. Reserve access to protected keys for explicit operations. In Updates and build, **Stable** and **Alpha** control the next update check. Show the installed build’s version, platform, channel, revision and origin. Confirm a successful copy. If copying fails, show the complete report in one selectable field. |
| Saved server on a new device | Show the server name, address, connection status and a primary Connect action before channel navigation. Where profile membership is available, include its account name in the action. Keep manual sign-in available. |
| Onboarding fields | Use persistent labels and the empty, filled, focused and invalid field states. Explain a validation error beside its field and focus the first invalid input on submit. Show the invite field only when the server requires one. Chat is available before microphone setup. |
| Menus and sheets | Keep keyboard order aligned with reading order. Escape dismisses the surface and returns focus to its opener. Opening members or audio settings preserves the current channel and draft. |
| Help menu | **Get help** comes first: **Join a server**, **Fix my microphone**, **Link another computer** and **User guide**. A divider and the **Testing** heading set **Guided voice tests** apart. Section headings use the Muted 12/18 label in capitals. They are not focusable, and arrow keys skip them. Each entry opens an existing destination and returns focus to Help when it closes. |
| Emoji picker | Opens above the composer's Emoji tool at 352 × 420. The server's own section and tab come first, then Recently used and the standard categories. Search, Skin tone, the category tabs and the grid are one tab stop each, followed by **Add emoji** for members with Create emoji. Right-click, Shift+F10 or the menu key on a custom emoji opens **Copy**, and **Remove** in Alert on your own emoji while you have Create emoji. Standard emoji have no menu. [Emoji and reactions notes](docs/design/emoji-and-reactions.md) |
| Emoji cell and custom emoji | Cells are 40 × 40 with an 8 px radius. Standard emoji are 24 px and custom emoji 28 px, centred without stretching. Hover uses Hover; the keyboard position adds the Focus ring. A loading cell is a Raised square; a failed one shows the image icon in Muted. Custom emoji are 18 px in reaction counters, 22 px in message text and the `:` suggestions, 28 px in the picker, 32 px in settings lists and tooltips, and 48 px in the Add emoji preview. |
| Reaction counter | 28 px high with the control radius, an 18 px emoji and a Caption count 6 px apart, and 9 px side padding. Default is Panel with an Edge stroke and a Secondary count. Your own reaction uses Voice tint, a Mint stroke and a Mint count. A removed custom emoji shows `:name:` in Caption. Counters wrap with 6 px between them and between rows. Keyboard focus is the standard Focus ring. [Reaction states](docs/design/emoji-and-reactions.md#walk-through-the-design) |
| Card in a post | Up to 520 px wide, Panel with an Edge stroke and a 12 px radius, with 16 px inside. The author chooses the content and Sideband chooses the look. Title uses Heading, a line of detail uses Detail and a paragraph uses Body. A wide picture fills the top, and a small square or a 2:3 poster sits beside the text. A link button names the site it opens in Muted. The sender has a square icon and an **APP** tag, while members stay round. Text folds after six lines behind **Show more**. Approved for #89, not built yet. [Frames](docs/design/README.md#desktop-prototypes) |
| Toast | 440 px wide, Raised with an Edge stroke, a 10 px radius and the popover shadow, with the Alert icon, a Detail message in Ink and Close. It sits in the bottom-right corner of the window, 24 px from the right edge and 16 px above the composer's top edge, so it never covers Send. It is announced as a status, does not take focus, and leaves after 8 seconds, longer while hovered or focused. |

For an implementation review, exercise an empty composer, a draft and an active reply at both reference sizes, before and after joining voice. For onboarding, follow the address-to-first-message flow and the trust or recovery path affected by the change. The **Interaction plan** page records the acceptance checks. [Design walkthroughs](docs/design/README.md)

### Invitations and voice recovery

- **Updates during voice.** [Download update](docs/design/replay/voice-updates.md) keeps voice and any share active during verification. **Leave voice and restart** ends them together. **Later** keeps you in voice. On the next launch of the updated version, offer **Rejoin muted** or **Dismiss**. Keep server, profile, membership and room together. Never rejoin automatically.

- **Host invitation.** Show the server and expiry with **Copy link** and **Copy invitation**. Both carry the same private link. Show the selectable value on clipboard failure. Keep it available until dismissal.
- **Guest invitation.** Opening a link pauses automatic startup. Destination review shows the address and ports. For a complete invitation focus **Join server** and explain the identity check and profile step. Keep **Find server** for a manual address. **Join with profile** confirms membership. Keep voice, a draft or a pairing request intact. For a second distinct invitation focus **Keep current**. Explain a match by the address. A first visit by address has one trust action and optional details. A changed identity, mismatched invitation or failed domain check stops sign-in without an override. [First profile](docs/plan/tasks/T-205-first-profile.md#figcraft-review)
- **Join and recover.** Show the verified destination while creating, linking or restoring a profile. Keep the invitation in memory for that destination. A single profile goes straight to confirmation. Multiple profiles can require a choice. After a new profile’s first acknowledged message, offer backup without moving the caret.
- **Startup.** Keep the opt-in below published content and in **Personal settings → Startup and closing**. Name the server and profile. Default to manual choice. A pending connection can be cancelled. A trust change requires explicit comparison. Never resume a conversation, share or voice on launch.
- **Closing.** The close button on the main window keeps Sideband running by default. **Personal settings → Startup and closing** can make it quit. Quitting leaves voice and disconnects without a question. Say menu bar on macOS and tray elsewhere.
- **Return to a reply.** Keep the draft and its original message together when someone opens a voice room’s chat. Scope them to the current server, membership and conversation. If the original is unavailable, keep the text editable and disable Send. **Continue as new message** removes the reference and returns focus to the editor. Sending takes a separate action. [Reply draft checks](docs/alpha-test-checklist.md#mac-and-windows--return-to-a-reply-draft)
- **Interrupted voice connection.** Use the chat status to explain when sending is available. Use the dock to explain whether the microphone can transmit and whether the user needs to rejoin. Keep an unsent reply attached to its original message through both transitions. [FigCraft scenarios](docs/design/README.md#usability-scenarios)
