# Emoji and reactions

[Issue #78](https://github.com/tommyri/sideband/issues/78) adds custom emoji for each server,
[#99](https://github.com/tommyri/sideband/issues/99) the emoji picker and catalog, and
[#79](https://github.com/tommyri/sideband/issues/79) reactions on messages. The maintainer approved the designs as
drawn on 2026-12-07. The desktop app implements all three (T-124 to T-127) and the server side is in place. The
states the app has beyond those frames, and the places where it differed, were drawn from the app and approved as
built on 2026-12-11 (see [Approved as built](#approved-as-built-2026-12-11)), so the frames and the app match. This
page records where the frames are, the decisions behind them, the copy, and what the frames do not show.

The original emoji frames use Dark. See [Display](README.md#desktop-prototypes) for light examples. Compact frames are 760 × 600 and
desktop frames 1440 × 900, as elsewhere in the workspace. Settings sheets reuse the existing 720 × 556 compact and
852 × 556 wide Settings frames.

## Writing with server emoji · #157

The [approved editor walkthrough](../plan/tasks/T-164-inline-composer-emoji.md#figcraft-review)
starts in **Chat and voice → Inline emoji · #157**. See the [desktop selection](composer-emoji-preview.png)
and [compact edit](composer-edit-preview.png). Move the caret across a custom emoji in
one step. Copy, cut and send preserve the spelling of each shortcode. Code, mentions
and standard shortcodes stay literal in the draft. A removed image returns to its
original text even when a later upload uses the same name.

## Walk through the design

Open the [editable workspace](Sideband%20workspace.figcraft). Each section starts with an approval line that gives
both dates. In **Custom emoji · #78** on both pages and **Reactions · #79** on Chat and voice, the states approved on
2026-12-11 follow the line “Added 2026-12-11”, below the frames approved first. **Reactions · #79** on Server
administration was redrawn as a whole, the picker frames were corrected in place, and the Interaction plan section
gained **Focus, limits and retries**.

| Page | Section | What it holds |
| --- | --- | --- |
| Chat and voice | **Custom emoji · #78** | Inline rendering, images loading and failed, `:` suggestions, plain-text places, the Add emoji dialog opened from the picker with its refusals, upload and footer errors, validation copy, the server at its emoji limit |
| Chat and voice | **Emoji picker · #99** | Picker from the composer, every picker state, Add emoji, the picker after adding, the right-click menu with Copy, and Remove on your own emoji, the tab order |
| Chat and voice | **Reactions · #79** | Counters, who reacted and the full list, Add reaction, the message menu, every toast when a reaction isn't added, a channel without Add reactions, direct messages, your own message, a full row, the picker in short windows |
| Server administration | **Custom emoji · #78** | Emoji management page for Manage emoji with its loading, failed, empty and over-the-limit states, limits and their leave guard, removal, role editor |
| Server administration | **Reactions · #79** | Reaction limits, a section of the Server settings dialog, in eight states |
| Design system | **Emoji and reactions · components** (board after Settings controls) | The new components, each defined once |
| Interaction plan | **Emoji and reactions · #78 #99 #79** | Focus order, keys, Enter and Escape, screen-reader names, announcements, reduced motion; **Focus, limits and retries** (2026-12-11) |

In FigCraft, open the page under **File → Pages**, expand the section under **Layers**, select a frame and press
**Shift+2**.

## Decisions

The maintainer answered twelve design questions on 2026-12-06 and approved the drawings on 2026-12-07.

| # | Question | Answer | Where it is drawn |
| --- | --- | --- | --- |
| 1 | Where the emoji page lives | Members add emoji from the picker only: **Add emoji** in the picker, shown only with Create emoji, opens the add flow. With Create emoji, right-click an emoji you added in the picker to remove it, with confirmation. Without Create emoji there is no Remove, even on emoji you added earlier. Later: every custom emoji's right-click menu has Copy, with Remove below it only on your own. The management page is under Server administration, for Manage emoji only: the whole set, Remove on every emoji, the limits. | Picker frames, **Add emoji · opened from the picker · compact**, **Emoji picker · right-click your own emoji**, **Emoji picker · right-click someone else’s emoji**, **Remove :mic_drop:? · from the picker**, **Emoji picker · without Create emoji**, **Emoji · Manage emoji · compact / wide**. The member-facing page variants are gone. |
| 2 | Composer layout | Kept: **Emoji** is the composer's third tool, after Attach and Format. | Composer in every chat frame |
| 3 | Your own reaction | Kept: mint highlight (Voice tint, Mint edge, Mint count). | **Reaction** components, all counters |
| 4 | Picker naming and order | Kept, and the custom section comes first, named after the server. Its tab is now the first tab, before Recently used. The standard categories follow the emoji catalog, Travel and places before Activities (T-125; frames corrected 2026-12-11). | All picker frames, **Note · Tab order** |
| 5 | Skin tones | Kept: default from the button beside Search; Shift+Enter or right-click for one emoji. | **Emoji picker · default skin tone**, **· skin tone for one emoji** |
| 6 | Reaction errors | Changed: a toast, not the inline line, in the bottom-right corner of the window. | **Reaction not added · toast · compact / desktop**, **Reaction not added · toast messages**, new **Toast** component |
| 7 | Who reacted | Changed: the hover and focus popover shows up to 10 names, then “and N others”, which opens a list of everyone, grouped by emoji. | **Who reacted · more than 10 names · desktop**, **Who reacted · everyone, grouped by emoji · compact / desktop**, **Who reacted · variants** |
| 8 | Own reactions without Add reactions | Kept: your own counters can still be clicked to remove them. | **Reactions · channel without Add reactions · compact**, Interaction plan |
| 9 | Crop | Changed: the crop starts square, and **Keep square** can be turned off to keep the image's own shape. | **Add emoji · crop kept square**, **Add emoji · crop unlocked, image keeps its shape** (2:1 `:lgtm:` art, centred in square boxes in the preview) |
| 10 | Suggestions header | Kept: “EMOJI MATCHING :TA” above the `:` list. | **Custom emoji · : suggestions** frames |
| 11 | Message menu | Kept: Add reaction first, in the app's existing message menu (as built, 2026-12-11). | **Message menu · Add reaction · compact**, **· your own message · compact**, **Message menu · no Add reaction · compact** |
| 12 | Reaction limits | Kept: a Reactions part of Server settings, which is a section of the Server settings dialog with **Save reaction limits** (as built, 2026-12-11). | **Server settings · Reactions** frames |

### Decided while drawing

These were not in the answers or the specs. They were approved with the drawings.

1. **Toast.** The workspace and the app had no toast, so there was no existing pattern to reuse. The design defines a
   **Toast** component once: Raised, Edge stroke, 10 px radius, the popover shadow, 440 px wide, Alert icon, a
   Detail message and Close. It sits in the bottom-right corner of the window, 24 px from the window's right edge and
   16 px above the composer's top edge, so it never covers Send at any width. It is announced as a status without taking focus, and leaves after 8 seconds (longer while hovered or
   focused). Close or Escape (while it has focus) dismisses it.
   The 50-reaction message lost its second sentence (“You can still add one of the reactions already here.”) to fit
   two lines.
2. **Add emoji in the picker** is a secondary button at the right of the picker footer, beside the emoji preview. It
   comes after the grid in tab order. It is hidden without Create emoji and on servers without the `custom-emoji`
   feature, and not shown in the no-results state.
3. **Right-click menu on custom emoji.** Right-click, Shift+F10 or the menu key on a custom emoji in the picker opens
   a menu, 220 px wide with a 36 px row per item. “Copy :name:” is on every custom emoji. “Remove :name:”, in Alert
   with the trash icon, follows it only on an emoji you added and only while you have Create emoji. Someone else's
   emoji, and your own without Create emoji, show Copy only. Opened from the keyboard, focus starts on the first item;
   Up and Down move, Enter chooses, Escape closes the menu and returns focus to the cell. Copy puts `:name:` on the
   clipboard as text, closes the menu and returns focus to the cell, with no toast; screen readers hear
   “Copied :soundcheck:”. Remove asks for confirmation in the same dialog as on the management page, with “You added
   it on 3 Dec.”, and focus starts on **Keep emoji**. Standard emoji have no menu: a right-click on one with skin
   tones opens the skin-tone choice.
4. **After adding**, the dialog closes and the picker shows the new emoji under the keyboard position (drawn as
   **Emoji picker · after adding :tapeloop:**). Escape returns focus to Add emoji.
5. **At the emoji limit**, Add emoji stays in the picker and opens a short dialog instead of the add flow: title
   “Add emoji”, subtitle “Night Shift · 1,000 of 1,000 emoji”, the Alert icon and “Night Shift has 1,000 emoji, the
   most it allows. Ask someone with Manage emoji to make room.”, and **OK**, which has focus. OK, Close or Escape
   returns focus to Add emoji. The picker footer also says “Night Shift is at its limit of 1,000 emoji.” beside Add
   emoji, so the limit shows before anyone presses it. If the server reaches the limit while the
   add dialog is already open, the same message shows in the dialog's footer when Add emoji is pressed; that row is
   in **Add emoji · validation messages**. The management page shows “Members can’t
   add more until you remove some or raise the limit.”
6. **The Emoji row in Server administration** shows only with Manage emoji, matching how `adminTools` lists tools by
   permission. Its description is “Remove custom emoji and change emoji limits.”
7. **Keep square** is a checkbox under the crop, on at first. With it off, all eight handles move independently.
8. **Image processing copy** follows #78's revised metadata rule (the server strips personal metadata without
   re-encoding): “Square images work best. A larger image is scaled to fit 128 × 128. Location and camera details are
   removed.” The earlier “Saved … without location or other photo details” line is gone.
9. **The “and 14 others” link** is Mint text inside the popover. The pointer can move onto the popover; from the
   keyboard, Tab from the focused counter moves to the link before leaving the reaction row, and Enter opens the list.
10. **The everyone list** is a dialog titled “Reactions” with “Owen’s message in #general · 35 reactions”, one group
    per emoji in counter order, names in three columns, “Alex (you)” for yourself and “Riley (left Night Shift)” in
    Muted. Escape or Close returns focus to the counter.

## Components

All on **Design system → Emoji and reactions · components**, and summarised in [DESIGN.md](../../DESIGN.md#components). Custom emoji, picker cells, reaction counters,
the add chip, the toolbar and toasts in the chat and settings frames are instances of these. Buttons and a few
overlays are still drawn frames; see Known rough edges.
[Components preview](emoji-reactions-components-preview.png)

- **Custom emoji / name**: seven sample server images drawn as vectors (`tapeloop`, `nightshift`, `mic_drop`,
  `vinyl_spin`, `lgtm`, `green_room`, `soundcheck`). `:lgtm:` is 2:1 to show a non-square image centred in its square
  box. `:vinyl_spin:` stands for an animated GIF.
- **Custom emoji 18 / 22 / 28 / 32 / 48 / name**: fixed-size wrappers for reaction counters, message text and the
  `:` suggestions, the picker, settings list and tooltip, and the add-dialog preview.
- **Emoji cell** (defined once, 40 × 40): emoji, hover, active (keyboard position), custom, custom · active, loading,
  failed.
- **Reaction** counter (defined once, 28 px high, hugs its content): emoji, emoji · yours, custom emoji,
  custom emoji · yours, removed custom emoji; **Reaction / add** chip.
- **Message actions · add reaction**: the existing hover toolbar with Add reaction before Reply.
- **Emoji** composer tool and **Emoji · picker open**.
- **Toast** (defined once): see decision 1 above.

## #78 · Custom emoji

On **Chat and voice → Custom emoji · #78**:

| Frame | Shows |
| --- | --- |
| Custom emoji in messages · desktop | 22 px emoji on the text line, a non-square emoji, an animated one, `:tapeloop:` in a code span staying text, removed `:old_logo:` as typed, tooltip “:soundcheck: / Added by Owen” |
| Custom emoji · : suggestions · compact | `:ta` list of 8 rows with `:tapeloop:` first and “Night Shift” on the right, keyboard position on it, then standard emoji in catalog order |
| Custom emoji · : suggestions · desktop | The same at desktop width |
| Custom emoji as text · reply preview | Reply bar quoting “Rough mix is up :tapeloop: …” as plain text |
| Add emoji · opened from the picker · compact | The dialog over the conversation after Add emoji in the picker |
| Add emoji · choose an image | Empty dialog, Add emoji disabled |
| Add emoji · crop kept square | Square crop, **Keep square** on, live preview in a message, a picker cell, a list size and a reaction, name focused |
| Add emoji · crop unlocked, image keeps its shape | **Keep square** off with keyboard focus, a 2:1 crop, the preview showing the non-square emoji centred in square boxes |
| Add emoji · animated GIF | GIF without crop, preview |
| Add emoji · name held after removal | `:old_logo:` refused for 30 days, without dates |
| Add emoji · too many frames | 72 frames refused |
| Add emoji · added too many recently | Rate limit with retry time; Add emoji stays available |
| Add emoji · validation messages | Every error: where it shows, when, and its copy |
| Emoji picker · server at its emoji limit · compact | Picker with Add emoji focused and the footer “Night Shift is at its limit of 1,000 emoji.” |
| Add emoji · server at its emoji limit · compact | The short dialog Add emoji opens at the limit, OK focused |
| Emoji picker · server at its emoji limit · desktop | The same picker at 1440 × 900 |
| Add emoji · server at its emoji limit · desktop | The same dialog at 1440 × 900 |
| Notes · What to look for, Plain-text places, Where Add emoji lives, At the emoji limit | Reduced motion, screen-reader text, copy behaviour, the picker as the only place to add, the limit |
| Custom emoji in messages · image loading · compact | The 22 px place kept empty while `:tapeloop:` loads |
| Custom emoji in messages · image failed · compact | The name as text, tried again after 2, 4, 8… seconds |
| Custom emoji · : suggestions · image failed · compact | A failed image's place left empty in the list |
| Add emoji · file too large to open | A file over 25 MiB refused before it is read |
| Add emoji · image too large to open | An image over 50 megapixels or 16,384 px on a side refused |
| Add emoji · adding, cannot be dismissed | Close, Cancel and Add emoji dimmed while the image uploads |
| Add emoji · footer errors | The six footer errors, each with Add emoji available |

On **Server administration → Custom emoji · #78** (Manage emoji only):

| Frame | Shows |
| --- | --- |
| Server administration · Emoji entry · compact | **Emoji** row, shown only with Manage emoji |
| Emoji · Manage emoji · compact | The whole set, Limits, Remove on every emoji, no Add emoji |
| Emoji · Manage emoji · wide | 852 px sheet, keyboard focus on Remove :tapeloop: |
| Emoji · server at its limit · compact | 1,000 of 1,000 with an Alert line |
| Emoji limits · compact | Image size, Animation frames, Emoji on Night Shift, Adds per member, each with the operator's range |
| Emoji limits · value above the maximum · compact | 600 KiB refused with “Enter a number from 1 to 512.” |
| Remove :tapeloop:? · compact | Confirmation, Keep emoji focused |
| Create role · emoji and reaction permissions | Role editor with **Create emoji**, **Manage emoji** (Server) and **Add reactions** (Text and voice) |
| Emoji · loading · compact | “Loading emoji…” before the set arrives |
| Emoji · could not load · compact | “Couldn’t load emoji from Night Shift.” with Retry |
| Emoji · no custom emoji yet · compact | “Night Shift has no custom emoji yet.” |
| Emoji · more emoji than the limit · compact | 7 of 4 with the Alert line |
| Emoji · creator no longer a member · compact | “Added by Unknown member · 2 Dec” |
| Emoji · image size not a whole KiB · compact | 97.65625 KiB in the Limits row |
| Emoji limits · image size not a whole KiB · compact | The same value in its field |
| Emoji limits · saved · compact | “Emoji limits saved.” beside Save limits |
| Discard the emoji limit changes? · compact | The Settings leave guard, Keep editing focused |

Previews: [inline](custom-emoji-inline-preview.png) · [suggestions](custom-emoji-suggestions-preview.png) ·
[management page](custom-emoji-settings-preview.png) · [crop kept square](custom-emoji-add-preview.png) ·
[crop unlocked](custom-emoji-crop-unlocked-preview.png) · [validation copy](custom-emoji-validation-preview.png) ·
[role editor](emoji-permissions-preview.png) · [picker at the limit](emoji-limit-picker-preview.png) ·
[picker at the limit, compact](emoji-limit-picker-compact-preview.png) · [limit dialog](emoji-limit-dialog-preview.png) ·
[limit dialog, compact](emoji-limit-dialog-compact-preview.png)

## #99 · Emoji picker

On **Chat and voice → Emoji picker · #99**. The picker is 352 × 420 and opens above the composer's Emoji tool. Night
Shift is the first tab and section, then Recently used and the standard categories in the catalog's order.

| Frame | Shows |
| --- | --- |
| Emoji picker · from the composer · desktop | Picker over a conversation, focus in Search, Add emoji in the footer |
| Emoji picker · from the composer · compact | The same at 760 × 600 |
| Emoji picker · keyboard in the grid | Keyboard position on `:tapeloop:`, footer “Night Shift · Added by Mina” |
| Emoji picker · search results | `mic`: custom `:mic_drop:` first, then 🎤 🎧 |
| Emoji picker · no results | “No emoji match “bassline”. Try a shorter word, such as “bass”.” |
| Emoji picker · images loading and failed | Loading cells and a failed `:lgtm:` that can still be chosen |
| Emoji picker · default skin tone | Default skin tone menu, six choices |
| Emoji picker · skin tone for one emoji | Popover on 👍 for this time only |
| Emoji picker · no custom emoji yet | Night Shift empty: “Night Shift has no custom emoji yet. Add the first one with Add emoji.” |
| Emoji picker · server without custom emoji | No Night Shift tab or section and no Add emoji when the server lacks the `custom-emoji` feature |
| Emoji picker · without Create emoji | No Add emoji; keyboard position on `:mic_drop:`, “Added by you”. The label says right-click shows only Copy here |
| Emoji picker · right-click your own emoji | Menu with “Copy :mic_drop:” and “Remove :mic_drop:” on an emoji you added |
| Remove :mic_drop:? · from the picker | Confirmation, “You added it on 3 Dec.” |
| Emoji picker · right-click someone else’s emoji | Menu with only “Copy :soundcheck:” on Owen's emoji |
| Emoji picker · after adding :tapeloop: | The picker back after Add emoji, keyboard position on the new emoji, “Night Shift · Added by you” |
| Note · Reduced motion | First frame of animated emoji |
| Note · Tab order | The tabs in order, and when Recently used and Night Shift are hidden |

Previews: [desktop](emoji-picker-preview.png) · [compact](emoji-picker-compact-preview.png) ·
[right-click your own](emoji-picker-remove-preview.png) · [right-click someone else’s](emoji-picker-copy-preview.png) ·
[without Create emoji](emoji-picker-no-create-preview.png) ·
[after adding](emoji-picker-after-adding-preview.png)

## #79 · Reactions

On **Chat and voice → Reactions · #79**:

| Frame | Shows |
| --- | --- |
| Reactions · counters and hover · desktop | Counters with yours highlighted, a removed custom emoji as `:old_logo:` text, hover toolbar with Add reaction, the add chip, who-reacted popover |
| Reactions · wrapping and keyboard focus · compact | 26 counters wrapping to three rows, keyboard focus on `:tapeloop:` with its popover |
| Add reaction · picker from the message · desktop / compact | The shared picker opened under the message |
| Message menu · Add reaction · compact | The app's message menu from More, with Add reaction first |
| Message menu · Add reaction · your own message · compact | The same with Edit and Delete |
| Message menu · no Add reaction · compact | The menu and toolbar where you can't react |
| Reaction not added · toast · compact | Counter rolled back, toast in the bottom-right corner above the composer |
| Reaction not added · toast · desktop | The same at 1440 × 900: 24 px from the right edge, 16 px above the composer, clear of Send |
| Reaction not added · toast messages | The three toasts: 50 different emoji, 23 from you, no permission |
| Reactions · channel without Add reactions · compact | #announcements: others' counters without hover, plain toolbar, popover “You can’t add reactions in #announcements.” |
| Who reacted · variants | Up to 10 names, more than 10 with the link, someone who left, loading, names unavailable |
| Who reacted · more than 10 names · desktop | Keyboard focus on 🎉 24 with “… Theo and 14 others reacted with 🎉”, the link in Mint |
| Who reacted · everyone, grouped by emoji · compact | The full list: 🎉 24, 👍 6, `:green_room:` 3 with a member who left, `:old_logo:` 2 |
| Who reacted · everyone, grouped by emoji · desktop | The same list centred over the conversation at 1440 × 900 |
| Reaction not added · more toast messages | The other refusals: limits without the number, rate limited, disconnected, deleted, removed emoji, timed out, anything else, removing, a direct message |
| Reactions · direct message, without Add reactions · compact | “You can’t add reactions in this conversation.” |
| Who reacted · everyone · direct message · compact | “Mina’s message in this conversation · 3 reactions” |
| Add reaction · picker on your own message · compact | “Choose an emoji to react to your message.” |
| Who reacted · everyone · your own message · compact | “Your message in #general · 35 reactions” |
| Who reacted · singular forms | “and 1 other”, “1 reaction with 🎉. Names couldn’t load.” |
| Who reacted · everyone · a group loading / · names couldn’t load | One group loading or failed in the full list |
| Who reacted · more than 10 names · compact | Keyboard focus on 🎉 24 with the link |
| Reactions · another member’s removed custom emoji · compact | No hover fill: the counter is not a button |
| Reactions · full row · compact / · full row, add chip on a new line · compact | Eleven counters; on hover the add chip wraps and the message grows by 34 px |
| Add reaction · picker 380 px tall · compact | The picker in a compact window |
| Add reaction · picker shrunk to fit · 760 × 440 | The picker shrunk to the larger side |

On **Server administration → Reactions · #79**, the Reactions section of the Server settings dialog, scrolled to
it: **Server settings · Reactions · nothing changed · compact**, **· edited**, **· saving**, **· saved**,
**· save failed**, **· value above the maximum** (120 refused with “Enter a number from 1 to 100.”), **· loading**
and **· could not load**, with **Note · Who sees this**.

Previews: [desktop](reactions-preview.png) · [compact wrapping and focus](reactions-compact-preview.png) ·
[add reaction](add-reaction-preview.png) · [toast](reaction-toast-preview.png) ·
[toast, desktop](reaction-toast-desktop-preview.png) · [who reacted, more than 10](who-reacted-preview.png) ·
[everyone who reacted](who-reacted-everyone-preview.png) ·
[everyone who reacted, desktop](who-reacted-everyone-desktop-preview.png) ·
[reaction limits](reaction-limits-preview.png)

## Copy used

Server and people names are samples: Night Shift, Mina, Owen, Jules, Alex, Sam, Riley and others.

- Management page: “All custom emoji on Night Shift. Members with Create emoji add them from the emoji picker; only
  members with Manage emoji see this page.” Rows: “:tapeloop: / Added by Mina · 2 Dec”, “Added by you”,
  “· Animated”. Count: “7 of 1,000 emoji”. Limits row: “128 KiB · 50 frames · 1,000 emoji · 30 adds per 10 min”.
  At the limit: “Night Shift has 1,000 emoji, the most it allows. Members can’t add more until you remove some or
  raise the limit.” Server administration row: “Emoji / Remove custom emoji and change emoji limits.”
- Role editor: **Create emoji** “Add custom emoji and remove the ones you added.” **Manage emoji** “Remove any custom
  emoji and change emoji limits.” **Add reactions** “React to messages; also requires View channel.”
- Emoji limits: “Apply to new emoji. Lowering a limit keeps the emoji Night Shift already has. The server operator
  sets each maximum.” Fields: Image size (1 to 512 KiB), Animation frames (1 to 100), Emoji on Night Shift
  (1 to 5,000), Adds per member (1 to 100, per 10 min). Button **Save limits**. “Changes apply to the next upload and
  are recorded in the audit log.”
- Add emoji: title “Add emoji”, subtitle “Night Shift · PNG, JPEG or GIF”. Empty: “Square images work best. A larger
  image is scaled to fit 128 × 128. Location and camera details are removed.” Square: **Keep square**, “Drag the
  square to crop. The crop is scaled to fit 128 × 128.” Unlocked: “Drag any edge. The emoji keeps this shape,
  centred in a square.” Name help: “Letters, numbers, _, + or -. Starts and ends with a letter or number.” Buttons
  **Cancel**, **Add emoji**, **Choose image**, **Choose another image**.
- Remove: “Remove :tapeloop:?”, “Mina added it on 2 Dec. The image stops loading for everyone straight away.” (from
  the picker: “You added it on 3 Dec. …”), “Messages that use it will show :tapeloop: as text. Reactions with it stay
  and show as text too.”, “For 30 days only members with Manage emoji can add a new emoji named :tapeloop:.” Buttons
  **Keep emoji**, **Remove emoji**. Picker menu items: “Copy :mic_drop:”, “Remove :mic_drop:”; screen-reader
  announcement after Copy: “Copied :soundcheck:”.
- Validation messages: the full table is the **Add emoji · validation messages** frame, for example “Use 2 to 32
  letters, numbers, _, + or -.”, “:tada: is a standard emoji. Choose another name.”, “Choose a PNG, JPEG or GIF.
  WebP, SVG and animated PNG aren’t supported.”, “This GIF has 72 frames. Night Shift allows up to 50.”,
  “You’ve reached the limit for emoji added in the last 10 minutes. Try again at 18:52.” (T-129, below), “Night
  Shift has 1,000 emoji, the most it allows. Ask someone with Manage emoji to make room.”
- Picker: “Search emoji”, tabs Night Shift, Recently used, Smileys and people, Animals and nature, Food and drink,
  Travel and places, Activities, Objects, Symbols, Flags. Footer “Type to search. Arrow keys move through the grid.”
  and **Add emoji**. Skin tone menu “DEFAULT SKIN TONE” with No skin tone, Light, Medium-light, Medium, Medium-dark,
  Dark. At the limit: footer “Night Shift is at its limit of 1,000 emoji.”; dialog “Add emoji”, “Night Shift ·
  1,000 of 1,000 emoji”, “Night Shift has 1,000 emoji, the most it allows. Ask someone with Manage emoji to make
  room.”, **OK**.
- Suggestions header: “EMOJI MATCHING :TA”.
- Reactions: popover “Mina, Owen and you reacted with :tapeloop:”, “Mina, Owen, Jules, Sam, Riley, Kai, Noor, Lee,
  Ada, Theo and 14 others reacted with 🎉” (link: “and 14 others”), “Mina and Riley (left Night Shift) reacted with
  🔥”, “Loading who reacted with 🎉…”, “24 reactions with 🎉. Names couldn’t load.”, “This custom emoji was removed
  from Night Shift.” Full list: “Reactions”, “Owen’s message in #general · 35 reactions”. Toasts: “Couldn’t add 🎸.
  This message already has 50 different reactions, the most Night Shift allows.”, “Couldn’t add 🎸. You’ve added 23
  reactions to this message, the most one member can add.”, “Couldn’t add 🎸. You can’t add reactions in #general any
  more.” Server settings: “Different emoji per message”, “Reactions per member”, “Limits for each message. Any number
  of members can add the same emoji. Lowering a limit keeps reactions already on messages.”

Approved as built on 2026-12-11, word for word:

- Custom emoji in messages: the tooltip on your own emoji says “Added by you”; when the member who added it is not
  in the member list, the tooltip has only the name, “:soundcheck:”, with no “Added by” line. The `:` list is named
  “Emoji matching :ta” for screen readers, in the case typed (the visible heading stays “EMOJI MATCHING :TA”).
- Emoji page: above Limits when the set is over a lowered limit, in Alert, “Night Shift has 7 emoji, more than its
  limit of 4. Members can’t add more until you remove some or raise the limit.” Below Limits with no custom emoji,
  “Night Shift has no custom emoji yet.” Below the count before the set arrives, “Loading emoji…”. In place of the
  list, with **Retry**, when no set arrives within 10 seconds, “Couldn’t load emoji from Night Shift.” (while
  disconnected, the existing “Reconnect to manage this server.”). When the creator is no longer a member, the row
  says “Added by Unknown member · 2 Dec” and the remove dialog “Unknown member added it on 2 Dec. …”. An animated
  emoji's row reads “:vinyl_spin:, added by Mina, 4 December, animated” for screen readers.
- Emoji limits: after a save that sent changes, “Emoji limits saved.” in place of the note beside **Save limits**.
  Leaving with unsaved edits: “Discard the emoji limit changes?”, “Your emoji limits have unsaved changes. Return to
  Emoji limits to save them, or discard them.”, **Keep editing**, **Discard changes**.
- Add emoji: under the image, “This file is 28 MiB, too large to open. Choose one under 25 MiB.” for a file over
  25 MiB and “This image is 20,000 × 9,000 px, too large to open. Choose a smaller one.” for an image over 50
  megapixels or 16,384 px on a side. Under Name, for a name removed less than 30 days ago, “:old_logo: was removed
  less than 30 days ago. Only members with Manage emoji can use this name.” (the server sends no dates). In the
  footer, “You’ve reached the limit for emoji added in the last 10 minutes.” when the retry time is unknown (T-129,
  below), and “Couldn’t add :tapeloop:. Check the connection and try again.” for the upload rate limit, too many
  transfers or rate limiting.
- Picker: when nothing matches and no shorter word does, “No emoji match “zzz”.” without “Try a shorter word …”.
  For screen readers, the search field's clear button is “Clear search”, one emoji's tone choice “Skin tone for
  :thumbsup:”, and an emoji with a skin tone is named from its shortcode, “thumbsup, medium skin tone”.
- Reaction toasts: “Couldn’t add 🎸. This message already has the most different reactions Night Shift allows.” and
  “Couldn’t add 🎸. You’ve added the most reactions one member can add to this message.” when the limit is not
  known; “Couldn’t add 🎸. You’re reacting too quickly. Wait a moment and try again.”; “Couldn’t add 🎸. Night Shift
  isn’t connected. Try again when it reconnects.”; “Couldn’t add 🎸. The message was deleted.”; “Couldn’t add
  :old_logo:. This custom emoji was removed from Night Shift.”; “Couldn’t add 🎸. Night Shift didn’t answer in
  time.”; “Couldn’t add 🎸. Try again.” for anything else; in a direct message, “Couldn’t add 🎸. You can’t add
  reactions in this conversation any more.” Removing uses “Couldn’t remove 🎸. …” with the same reasons, except
  that a removal refused for permission reads “Couldn’t remove 🎸. Try again.” When the server's or channel's name
  is unknown, “This server” and “#channel”. The toast's and the full list's close button is named “Close”.
- Who reacted: in a direct message without Add reactions, “You can’t add reactions in this conversation.”; one more
  name or one reaction, “and 1 other” and “1 reaction”. The full list's subtitle on your own message is “Your message
  in #general · 35 reactions”; in a direct message, “Mina’s message in this conversation · 3 reactions” or “Your
  message in this conversation · 3 reactions”; an author without a name is “Unknown author”, and a reactor without
  one “Unknown member”. A group loading or failed in the full list uses the popover's lines, “Loading who reacted
  with 🎉…” and “24 reactions with 🎉. Names couldn’t load.” The picker footer on your own message says “Choose an
  emoji to react to your message.”
- Reaction limits: the section's button is **Save reaction limits** (maintainer, 2026-12-11); “Loading reaction
  limits…” before they arrive; “Saving…” on the button while saving; “Reaction limits saved.” beside it after a save.
  When a read or save fails, the shell's message: “That server is not connected.”, “The server did not answer in
  time. The change may still have happened.”, “The request failed.”, “This server has no reactions.”, “The server
  sent no limits.”, or the server's own message.
- Screen readers: standard emoji use their Unicode names (maintainer), as in “thumbs up, 4 reactions”, “Added party
  popper”, “hundred points, 2 reactions” and the full-list heading “party popper, 24 reactions”; skin tones as in
  “thumbs up, medium-dark skin tone” and, for two people, “handshake, light and medium-light skin tones”. A removed
  custom emoji is “:old_logo:, 2 reactions, removed emoji”. The counter row is a toolbar named “Reactions”.

Changed by T-129 (real-app pass) and approved by the maintainer on 2026-12-11, word for word:

- Add emoji footer, emoji rate limit: “You’ve reached the limit for emoji added in the last 10 minutes. Try again at
  18:52.”, and “You’ve reached the limit for emoji added in the last 10 minutes.” when the retry time is unknown. It
  replaces “You’ve added 30 emoji in the last 10 minutes. …”, whose number was the limit, not a count: the server
  sends no count, and after a lowered limit a member may have added more than it. **Add emoji · added too many
  recently**, the Add rate limit reached row of **Add emoji · validation messages** and both rate-limit footers of
  **Add emoji · footer errors** show it. [Changed frames](decisions.md#emoji-rate-limit-wording-2026-12-11)
- Chat alert, when a page of messages (older, newer or around a search result) does not load: “Couldn’t load
  messages. Wait a moment and try again.” beside Retry when the server limits the rate; “Couldn’t load messages.
  Try again.” when the page changed three times while loading, the server's reply could not be read, or the server
  failed or refused the session; “Couldn’t load messages. The server didn’t answer in time.” when the request timed
  out; “Couldn’t load messages. Check the connection and try again.” when it did not reach the server. They replace
  the client's own text, such as “history rate limited”. This is chat copy, not part of #78, #99 or #79, and no
  frame in the workspace draws the chat alert.

Changed by T-129 (real-app pass) and approved by the maintainer on 2026-12-12:

- Both remove confirmations, from the picker and from the Manage emoji page, date the emoji in the system's format
  (“3 Dec” or “Dec 3”), with the year when it is not this year, as the Manage emoji page already did.

## Not drawn

Implementers decide these from the text here, or bring them back to the maintainer:

- **Group messages and the rest of a DM conversation.** Reactions in a direct message are drawn
  (**Reactions · direct message, without Add reactions · compact**), but the workspace has no approved DM
  conversation screen; that frame's header and composer are drawn from the app only to place the reactions.
- **Validation errors shown only as copy.** The **Add emoji · validation messages** board gives the place and wording
  of all 17 errors and help lines. The dialog frames draw the name held after removal, too many frames, added too
  many recently, a file or image too large to open, and every footer error (**Add emoji · footer errors**). The other
  name and image errors appear only on the board. Each shows under the field it concerns, as the drawn ones do.
- **Copy failing.** The design does not cover a clipboard write that fails. Copy has no success toast, so a failure
  would go unnoticed; ask the maintainer before adding feedback for it.
- **Animation and reduced motion** cannot be shown in still frames. They are notes in the Chat and voice sections and
  in the Interaction plan section.
- **Timing and focus rules.** The toast staying while hovered or focused, Escape returning focus to Add emoji or to
  the counter, and focus moving to the grid after Remove are described in the Interaction plan.
- **Link text, tables and headings** with custom emoji (#78) are not drawn; only plain text and a code span are.
- **Performance** with the full catalog and 1,000 custom emoji, the 256 MiB cache and newest emoji showing as empty
  boxes on older systems (#99) are not visual and are not drawn.
- **Light theme.** The design system has only a Dark mode.
- #78's acceptance criteria say “A FigCraft design for … the emoji settings page”. That page is the Manage emoji
  page under Server administration; adding lives in the picker.

## Approved as built (2026-12-11)

T-124 to T-128 built states the frames approved on 2026-12-07 leave out, and a few that differ from them. They were
drawn from the app's components on a draft page and approved as drawn on 2026-12-11. They now sit in the sections
above (see [Walk through the design](#walk-through-the-design)), and the tables above list them. What that approval
settled:

- The `:` suggestions show up to 8 rows in the built order: the emoji named exactly as typed, then the server's
  custom emoji by name, then standard emoji in catalog order.
- The picker's standard categories follow the catalog, Travel and places before Activities, in every picker.
- The message menu is the app's existing menu with Add reaction first.
- Reaction limits are a section of the Server settings dialog with **Save reaction limits**. Their load error is in
  Secondary.
- Add emoji stays available after a rate limit and every other footer error. The name-held message has no dates.
- Another member's removed custom emoji is not a button and has no hover fill.
- A full reaction row grows by one line when the add chip appears on hover or focus.
- “and 14 others” stays Mint and underlined only on hover. The always-underlined alternative was not chosen; its
  contrast limitation is recorded in [decisions.md](decisions.md#emoji-and-reactions-as-built-2026-12-11).
- Every string the app shows beyond the earlier copy is in **Copy used** above.
- **Interaction plan → Emoji and reactions · #78 #99 #79** has **Focus, limits and retries**: Escape, focus when a
  counter goes away, re-reading names, the picker's size, leave guards, Add emoji while it adds and the Emoji page's
  retry.

The frames this replaced, with what each superseded, are listed in
[decisions.md](decisions.md#emoji-and-reactions-as-built-2026-12-11).

## Rebuilding the sections and previews

[`replay/emoji-and-reactions/run.py`](replay/emoji-and-reactions/run.py) rebuilds the sections, like the other
scripts in `replay/`. It drives the FigCraft CLI (0.18) through its MCP server:

```sh
python3 docs/design/replay/emoji-and-reactions/run.py BASE.figcraft "docs/design/Sideband workspace.figcraft"
```

`BASE.figcraft` is a workspace without these sections. The script checks that every source node it copies from
(pages, shells, avatars, components) still has the expected name, refuses a base that already has a `#78` section,
adds each section below the content already on its page and the components board after **Settings controls**,
restores the open page and writes the output.

The states approved as built on 2026-12-11 were added by
[`replay/emoji-reactions-as-built-approved.py`](replay/emoji-reactions-as-built-approved.py), which is the record
of that change. It takes the workspace from before that approval, runs
[`replay/emoji-reactions-as-built.py`](replay/emoji-reactions-as-built.py) (the drawing stage, not run on its own any
more) to draw the draft page, moves its frames into the sections above, replaces the superseded frames and deletes
the draft page. It refuses a workspace it has already changed:

```sh
python3 -I docs/design/replay/emoji-reactions-as-built-approved.py BEFORE.figcraft "docs/design/Sideband workspace.figcraft"
```

Check images go to a temporary folder (`EMOJI_CHECKS` to choose one).

The rate-limit line approved on 2026-12-11 (T-129) was changed by
[`replay/emoji-rate-limit-wording.py`](replay/emoji-rate-limit-wording.py), the record of that change. It takes the
workspace from before it and refuses one it has already changed:

```sh
python3 -I docs/design/replay/emoji-rate-limit-wording.py BEFORE.figcraft "docs/design/Sideband workspace.figcraft"
```

The previews are exported with:

```sh
workspace="docs/design/Sideband workspace.figcraft"
figcraft-cli export "$workspace" --node 'Custom emoji in messages · desktop' -o docs/design/custom-emoji-inline-preview.png
figcraft-cli export "$workspace" --node 'Custom emoji · : suggestions · compact' -o docs/design/custom-emoji-suggestions-preview.png
figcraft-cli export "$workspace" --node 'Emoji · Manage emoji · compact' -o docs/design/custom-emoji-settings-preview.png
figcraft-cli export "$workspace" --node 'Add emoji · crop kept square' -o docs/design/custom-emoji-add-preview.png
figcraft-cli export "$workspace" --node 'Add emoji · crop unlocked, image keeps its shape' -o docs/design/custom-emoji-crop-unlocked-preview.png
figcraft-cli export "$workspace" --node 'Add emoji · validation messages' -o docs/design/custom-emoji-validation-preview.png
figcraft-cli export "$workspace" --node 'Create role · emoji and reaction permissions' -o docs/design/emoji-permissions-preview.png
figcraft-cli export "$workspace" --node 'Emoji picker · server at its emoji limit · desktop' -o docs/design/emoji-limit-picker-preview.png
figcraft-cli export "$workspace" --node 'Emoji picker · server at its emoji limit · compact' -o docs/design/emoji-limit-picker-compact-preview.png
figcraft-cli export "$workspace" --node 'Add emoji · server at its emoji limit · desktop' -o docs/design/emoji-limit-dialog-preview.png
figcraft-cli export "$workspace" --node 'Add emoji · server at its emoji limit · compact' -o docs/design/emoji-limit-dialog-compact-preview.png
figcraft-cli export "$workspace" --node 'Emoji picker · from the composer · desktop' -o docs/design/emoji-picker-preview.png
figcraft-cli export "$workspace" --node 'Emoji picker · from the composer · compact' -o docs/design/emoji-picker-compact-preview.png
figcraft-cli export "$workspace" --node 'Emoji picker · right-click your own emoji' -o docs/design/emoji-picker-remove-preview.png
figcraft-cli export "$workspace" --node 'Emoji picker · right-click someone else’s emoji' -o docs/design/emoji-picker-copy-preview.png
figcraft-cli export "$workspace" --node 'Emoji picker · without Create emoji' -o docs/design/emoji-picker-no-create-preview.png
figcraft-cli export "$workspace" --node 'Emoji picker · after adding :tapeloop:' -o docs/design/emoji-picker-after-adding-preview.png
figcraft-cli export "$workspace" --node 'Reactions · counters and hover · desktop' -o docs/design/reactions-preview.png
figcraft-cli export "$workspace" --node 'Reactions · wrapping and keyboard focus · compact' -o docs/design/reactions-compact-preview.png
figcraft-cli export "$workspace" --node 'Add reaction · picker from the message · desktop' -o docs/design/add-reaction-preview.png
figcraft-cli export "$workspace" --node 'Reaction not added · toast · compact' -o docs/design/reaction-toast-preview.png
figcraft-cli export "$workspace" --node 'Reaction not added · toast · desktop' -o docs/design/reaction-toast-desktop-preview.png
figcraft-cli export "$workspace" --node 'Who reacted · more than 10 names · desktop' -o docs/design/who-reacted-preview.png
figcraft-cli export "$workspace" --node 'Who reacted · everyone, grouped by emoji · compact' -o docs/design/who-reacted-everyone-preview.png
figcraft-cli export "$workspace" --node 'Who reacted · everyone, grouped by emoji · desktop' -o docs/design/who-reacted-everyone-desktop-preview.png
figcraft-cli export "$workspace" --node 'Server settings · Reactions · edited · compact' -o docs/design/reaction-limits-preview.png
figcraft-cli export "$workspace" --node 'Emoji and reactions · components' -o docs/design/emoji-reactions-components-preview.png
```

## Known rough edges


- Buttons (Add emoji, Remove, Cancel, Save limits and the like) are drawn frames with the Settings button colours,
  not instances of **Settings action / secondary** and **primary**, because those components have a fixed 132 px
  label width. The open state of Add reaction in the toolbar is a Hover rectangle over the toolbar instance. The
  right-click menu, the message menu, the everyone list and the scrims are drawn frames.
- The “and 14 others” link colour is a hex Mint on a text range, because FigCraft binds variables per layer, not per
  range. Against the sentence's Ink it has a contrast of 1.49:1; see
  [decisions.md](decisions.md#emoji-and-reactions-as-built-2026-12-11).
- In the two right-click frames both the cell (keyboard position) and the first menu item show a Focus ring.
- The management pages show the first three of seven emoji; the scrolled list and its scroll bar are not drawn.
- The frames are absolutely positioned like the rest of the workspace; only the reaction counter and the toast use auto
  layout.
- FigCraft draws standard emoji with the system emoji font. Text-style emoji (✋, ✅, 🎙 and similar) drew badly, so
  the samples avoid them, and skin tones are shown only on emoji that default to colour.
- No prototype links were added; the frames are static states. The Interaction plan boards describe the behaviour.
- The custom emoji art is placeholder vector art, not real server images.
