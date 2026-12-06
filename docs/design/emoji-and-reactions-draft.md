# Emoji and reactions · draft design

Status: **draft, pending maintainer review.** The maintainer answered the 12 design questions on 2026-12-06 and this
revision draws those answers. The frames still carry the pending-review label until the revised drawings are
approved.

This draft covers three decided specs:

- [#78 · Custom emoji](https://github.com/tommyri/sideband/issues/78)
- [#99 · Emoji picker and catalog](https://github.com/tommyri/sideband/issues/99)
- [#79 · Reactions](https://github.com/tommyri/sideband/issues/79)

The frames are in a copy of the workspace, [Emoji and reactions draft.figcraft](Emoji%20and%20reactions%20draft.figcraft).
[Sideband workspace.figcraft](Sideband%20workspace.figcraft) is unchanged. The copy only adds nodes: no existing
frame, text or component was edited. Every new section carries a coral **Draft · pending maintainer review** label.

The Sideband design system has one colour mode, Dark, so there are no light frames. Compact frames are 760 × 600 and
desktop frames 1440 × 900, as elsewhere in the workspace. Settings sheets reuse the existing 720 × 556 compact and
852 × 556 wide Settings frames.

## Where to look

| Page | Section | What it holds |
| --- | --- | --- |
| Design system | **Emoji and reactions · draft components** (board below the existing foundations) | New components, each defined once |
| Chat and voice | **Custom emoji · #78** | Inline rendering, `:` suggestions, plain-text places, the Add emoji dialog opened from the picker, validation copy |
| Chat and voice | **Emoji picker · #99** | Picker from the composer, every picker state, Add emoji, right-click Remove on your own emoji |
| Chat and voice | **Reactions · #79** | Counters, who reacted and the full list, add reaction, toast on failure, channel without Add reactions |
| Server administration | **Custom emoji · #78** | Emoji management page for Manage emoji, limits, remove, role editor |
| Server administration | **Reactions · #79** | Reaction limits in Server settings |
| Interaction plan | **Emoji and reactions · #78 #99 #79** | Focus order, keys, Enter and Escape, screen-reader names, announcements, reduced motion |

In FigCraft, open the page under **File → Pages**, expand the section under **Layers**, select a frame and press
**Shift+2**.

## The maintainer's answers

| # | Question | Answer | Where it is drawn |
| --- | --- | --- | --- |
| 1 | Where the emoji page lives | Members add emoji from the picker only: **Add emoji** in the picker, shown only with Create emoji, opens the add flow. With Create emoji, right-click an emoji you added in the picker to remove it, with confirmation. Without Create emoji there is no Remove, even on emoji you added earlier. The management page is under Server administration, for Manage emoji only: the whole set, Remove on every emoji, the limits. | Picker frames, **Add emoji · opened from the picker · compact**, **Emoji picker · right-click your own emoji**, **Remove :mic_drop:? · from the picker**, **Emoji picker · without Create emoji**, **Emoji · Manage emoji · compact / wide**. The member-facing page variants are gone. |
| 2 | Composer layout | Kept: **Emoji** is the composer's third tool, after Attach and Format. | Composer in every chat frame |
| 3 | Your own reaction | Kept: mint highlight (Voice tint, Mint edge, Mint count). | **Reaction** components, all counters |
| 4 | Picker naming and order | Kept, and the custom section comes first, named after the server. Its tab is now the first tab, before Recently used. | All picker frames |
| 5 | Skin tones | Kept: default from the button beside Search; Shift+Enter or right-click for one emoji. | **Emoji picker · default skin tone**, **· skin tone for one emoji** |
| 6 | Reaction errors | Changed: a toast, not the inline line. | **Reaction not added · toast · compact**, **Reaction not added · toast messages**, new **Toast** component |
| 7 | Who reacted | Changed: the hover and focus popover shows up to 10 names, then “and N others”, which opens a list of everyone, grouped by emoji. | **Who reacted · more than 10 names · desktop**, **Who reacted · everyone, grouped by emoji · compact**, **Who reacted · variants** |
| 8 | Own reactions without Add reactions | Kept: your own counters can still be clicked to remove them. | **Reactions · channel without Add reactions · compact**, Interaction plan |
| 9 | Crop | Changed: the crop starts square, and **Keep square** can be turned off to keep the image's own shape. | **Add emoji · crop kept square**, **Add emoji · crop unlocked, image keeps its shape** (2:1 `:lgtm:` art, centred in square boxes in the preview) |
| 10 | Suggestions header | Kept: “EMOJI MATCHING :TA” above the `:` list. | **Custom emoji · : suggestions** frames |
| 11 | Message menu | Kept: Add reaction first. | **Message menu · Add reaction** |
| 12 | Reaction limits | Kept: a Reactions part of Server settings. | **Server settings · reaction limits** frames |

## Decided while drawing the answers

These were not in the answers or the specs, so I chose them. Each needs a yes or a change.

1. **Toast.** The workspace and the app have no toast, so there was no existing pattern to reuse. The draft defines a
   **Toast** component once: Raised, Edge stroke, 10 px radius, the popover shadow, 440 px wide, Alert icon, a
   Detail message and Close. It sits centred above the composer, is announced as a status without taking focus,
   and leaves after 8 seconds (longer while hovered or focused). Close or Escape (while it has focus) dismisses it.
   The 50-reaction message lost its second sentence (“You can still add one of the reactions already here.”) to fit
   two lines.
2. **Add emoji in the picker** is a secondary button at the right of the picker footer, beside the emoji preview. It
   comes after the grid in tab order. It is hidden without Create emoji and on servers without the `custom-emoji`
   feature, and not shown in the no-results state.
3. **Right-click menu.** On an emoji you added, right-click, Shift+F10 or the menu key opens one item, “Remove
   :mic_drop:”, in Alert with the trash icon. Other people's custom emoji have no menu. The confirmation is the same
   dialog as on the management page, with “You added it on 3 Dec.”, and focus starts on **Keep emoji**.
4. **After adding**, the dialog closes and the picker shows the new emoji under the keyboard position. Escape returns
   focus to Add emoji.
5. **At the emoji limit**, Add emoji stays in the picker and the dialog shows “Night Shift has 1,000 emoji, the most
   it allows. Ask someone with Manage emoji to make room.” The management page shows “Members can’t add more until
   you remove some or raise the limit.”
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

## New components

All on **Design system → Emoji and reactions · draft components**. Custom emoji, picker cells, reaction counters,
the add chip, the toolbar and toasts in the chat and settings frames are instances of these. Buttons and a few
overlays are still drawn frames; see Known rough edges.
[Components preview](emoji-reactions-components-preview.png)

- **Custom emoji / name**: seven sample server images drawn as vectors (`tapeloop`, `nightshift`, `mic_drop`,
  `vinyl_spin`, `lgtm`, `green_room`, `soundcheck`). `:lgtm:` is 2:1 to show a non-square image centred in its square
  box. `:vinyl_spin:` stands for an animated GIF.
- **Custom emoji 18 / 22 / 28 / 32 / 48 / name**: fixed-size wrappers for reaction counters, message text, picker
  and suggestions, settings list and tooltip, and the add-dialog preview.
- **Emoji cell** (defined once, 40 × 40): emoji, hover, active (keyboard position), custom, custom · active, loading,
  failed.
- **Reaction** counter (defined once, 28 px high, hugs its content): emoji, emoji · yours, custom emoji,
  custom emoji · yours, removed custom emoji; **Reaction / add** chip.
- **Message actions · add reaction**: the existing hover toolbar with Add reaction before Reply.
- **Emoji** composer tool and **Emoji · picker open**.
- **Toast** (new in this revision, defined once): see decision 1 above.

## #78 · Custom emoji

On **Chat and voice → Custom emoji · #78**:

| Frame | Shows |
| --- | --- |
| Custom emoji in messages · desktop | 22 px emoji on the text line, a non-square emoji, an animated one, `:tapeloop:` in a code span staying text, removed `:old_logo:` as typed, tooltip “:soundcheck: / Added by Owen” |
| Custom emoji · : suggestions · compact | `:ta` list with `:tapeloop:` first and “Night Shift” on the right, keyboard position on it |
| Custom emoji · : suggestions · desktop | The same at desktop width |
| Custom emoji as text · reply preview | Reply bar quoting “Rough mix is up :tapeloop: …” as plain text |
| Add emoji · opened from the picker · compact | The dialog over the conversation after Add emoji in the picker |
| Add emoji · choose an image | Empty dialog, Add emoji disabled |
| Add emoji · crop kept square | Square crop, **Keep square** on, live preview in a message, a picker cell, a list size and a reaction, name focused |
| Add emoji · crop unlocked, image keeps its shape | **Keep square** off with keyboard focus, a 2:1 crop, the preview showing the non-square emoji centred in square boxes |
| Add emoji · animated GIF | GIF without crop, preview |
| Add emoji · name held after removal | `:old_logo:` refused for 30 days |
| Add emoji · too many frames | 72 frames refused |
| Add emoji · added too many recently | Rate limit with retry time |
| Add emoji · validation messages | Every error: where it shows, when, and its copy |
| Notes · What to look for, Plain-text places, Where Add emoji lives | Reduced motion, screen-reader text, copy behaviour, the picker as the only place to add |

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
| Create role · emoji and reaction permissions | Role editor with **Create emoji**, **Manage emoji** (Server) and **Add reactions** (Text and voice), outlined in coral for review only |

Removed in this revision: **Emoji · Create emoji and Manage emoji** (compact and wide), **Emoji · Create emoji only**,
**Emoji · Manage emoji only** and **Emoji · no emoji permissions**.

Previews: [inline](custom-emoji-inline-preview.png) · [suggestions](custom-emoji-suggestions-preview.png) ·
[management page](custom-emoji-settings-preview.png) · [crop kept square](custom-emoji-add-preview.png) ·
[crop unlocked](custom-emoji-crop-unlocked-preview.png) · [validation copy](custom-emoji-validation-preview.png) ·
[role editor](emoji-permissions-preview.png)

## #99 · Emoji picker

On **Chat and voice → Emoji picker · #99**. The picker is 352 × 420 and opens above the composer's Emoji tool. Night
Shift is the first tab and section, then Recently used and the standard categories.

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
| Emoji picker · without Create emoji | No Add emoji; keyboard position on `:mic_drop:`, “Added by you”, with no menu |
| Emoji picker · right-click your own emoji | Menu with “Remove :mic_drop:” on an emoji you added |
| Remove :mic_drop:? · from the picker | Confirmation, “You added it on 3 Dec.” |
| Note · Reduced motion | First frame of animated emoji |

Previews: [desktop](emoji-picker-preview.png) · [compact](emoji-picker-compact-preview.png) ·
[right-click Remove](emoji-picker-remove-preview.png) · [without Create emoji](emoji-picker-no-create-preview.png)

## #79 · Reactions

On **Chat and voice → Reactions · #79**:

| Frame | Shows |
| --- | --- |
| Reactions · counters and hover · desktop | Counters with yours highlighted, a removed custom emoji as `:old_logo:` text, hover toolbar with Add reaction, the add chip, who-reacted popover |
| Reactions · wrapping and keyboard focus · compact | 26 counters wrapping to three rows, keyboard focus on `:tapeloop:` with its popover |
| Add reaction · picker from the message · desktop / compact | The shared picker opened under the message |
| Message menu · Add reaction | Existing message menu with Add reaction first |
| Message menu · no Add reaction | The menu where you can't react |
| Reaction not added · toast · compact | Counter rolled back, toast above the composer |
| Reaction not added · toast messages | The three toasts: 50 different emoji, 23 from you, no permission |
| Reactions · channel without Add reactions · compact | #announcements: others' counters without hover, plain toolbar, popover “You can’t add reactions in #announcements.” |
| Who reacted · variants | Up to 10 names, more than 10 with the link, someone who left, loading, names unavailable |
| Who reacted · more than 10 names · desktop | Keyboard focus on 🎉 24 with “… Theo and 14 others reacted with 🎉”, the link in Mint |
| Who reacted · everyone, grouped by emoji · compact | The full list: 🎉 24, 👍 6, `:green_room:` 3 with a member who left, `:old_logo:` 2 |

On **Server administration → Reactions · #79**: **Server settings · reaction limits · compact**,
**· reaction limit above the maximum · compact** (120 refused with “Enter a number from 1 to 100.”) and
**· reaction limits · wide**.

Previews: [desktop](reactions-preview.png) · [compact wrapping and focus](reactions-compact-preview.png) ·
[add reaction](add-reaction-preview.png) · [toast](reaction-toast-preview.png) ·
[who reacted, more than 10](who-reacted-preview.png) · [everyone who reacted](who-reacted-everyone-preview.png) ·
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
  **Keep emoji**, **Remove emoji**. Picker menu item: “Remove :mic_drop:”.
- Validation messages: the full table is the **Add emoji · validation messages** frame, for example “Use 2 to 32
  letters, numbers, _, + or -.”, “:tada: is a standard emoji. Choose another name.”, “Choose a PNG, JPEG or GIF.
  WebP, SVG and animated PNG aren’t supported.”, “This GIF has 72 frames. Night Shift allows up to 50.”,
  “You’ve added 30 emoji in the last 10 minutes. Try again at 18:52.”, “Night Shift has 1,000 emoji, the most it
  allows. Ask someone with Manage emoji to make room.”
- Picker: “Search emoji”, tabs Night Shift, Recently used, Smileys and people, Animals and nature, Food and drink,
  Activities, Travel and places, Objects, Symbols, Flags. Footer “Type to search. Arrow keys move through the grid.”
  and **Add emoji**. Skin tone menu “DEFAULT SKIN TONE” with No skin tone, Light, Medium-light, Medium, Medium-dark,
  Dark.
- Suggestions header: “EMOJI MATCHING :TA”.
- Reactions: popover “Mina, Owen and you reacted with :tapeloop:”, “Mina, Owen, Jules, Sam, Riley, Kai, Noor, Lee,
  Ada, Theo and 14 others reacted with 🎉” (link: “and 14 others”), “Mina and Riley (left Night Shift) reacted with
  🔥”, “Loading who reacted with 🎉…”, “24 reactions with 🎉. Names couldn’t load.”, “This custom emoji was removed
  from Night Shift.” Full list: “Reactions”, “Owen’s message in #general · 35 reactions”. Toasts: “Couldn’t add 🎸.
  This message already has 50 different reactions, the most Night Shift allows.”, “Couldn’t add 🎸. You’ve added 23
  reactions to this message, the most one member can add.”, “Couldn’t add 🎸. You can’t add reactions in #general any
  more.” Server settings: “Different emoji per message”, “Reactions per member”, “Limits for each message. Any number
  of members can add the same emoji. Lowering a limit keeps reactions already on messages.”

## Not drawn, or in tension with the specs

- **Animation and reduced motion** cannot be shown in still frames. They are notes on Chat and voice and in the
  Interaction plan.
- **Direct and group messages.** #79 includes them. The workspace has no DM screens, so reactions there are not drawn;
  they would use the same counters, toast and list.
- **Link text, tables and headings** with custom emoji (#78) are not drawn; only plain text and a code span are.
- **Performance** with the full catalog and 1,000 custom emoji, the 256 MiB cache and newest emoji showing as empty
  boxes on older systems (#99) are not visual and are not drawn.
- **Light theme.** The design system has only a Dark mode.
- **A toast at desktop width** is not drawn; it uses the same component, centred over the conversation above the
  composer.
- **The picker at the emoji limit** is not drawn separately; see decision 5 above.
- #78's acceptance criteria still say “A FigCraft design for … the emoji settings page”. In this draft that page is
  the Manage emoji page under Server administration, and adding lives in the picker.

## Proposed edits to README.md and DESIGN.md

Not applied; for after approval.

`docs/design/README.md`, Chat and voice row, append:

> Expand **Custom emoji · #78** for inline images, removed names as text, the `:` suggestions and the Add emoji dialog opened from the picker. [Inline preview](custom-emoji-inline-preview.png) · Expand **Emoji picker · #99** for the picker from the composer, Add emoji, Remove on your own emoji, and its search, skin tone, loading and empty states. [Picker preview](emoji-picker-preview.png) · Expand **Reactions · #79** for counters, who reacted and the full list, Add reaction, failure toasts and a channel without Add reactions. [Reactions preview](reactions-preview.png)

Server administration row, append:

> Expand **Custom emoji · #78** for the Emoji page for Manage emoji, emoji limits, removal and the role editor's emoji and reaction permissions. [Emoji page](custom-emoji-settings-preview.png) · **Reactions · #79** has the reaction limits in Server settings. [Reaction limits](reaction-limits-preview.png)

Add to the export command list:

```sh
figcraft-cli export "$workspace" --node 'Custom emoji in messages · desktop' -o docs/design/custom-emoji-inline-preview.png
figcraft-cli export "$workspace" --node 'Emoji · Manage emoji · compact' -o docs/design/custom-emoji-settings-preview.png
figcraft-cli export "$workspace" --node 'Emoji picker · from the composer · desktop' -o docs/design/emoji-picker-preview.png
figcraft-cli export "$workspace" --node 'Reactions · counters and hover · desktop' -o docs/design/reactions-preview.png
figcraft-cli export "$workspace" --node 'Server settings · reaction limits · compact' -o docs/design/reaction-limits-preview.png
```

`DESIGN.md`, Components, add:

> **Reaction counter.** 28 px high, control radius, 18 px emoji and a Caption count with 6 px between them and 9 px side padding. Default is Panel with an Edge stroke and a Secondary count. Your own reaction uses Voice tint, a Mint stroke and a Mint count. A removed custom emoji shows `:name:` in Caption. Counters wrap with 6 px between them and 6 px between rows. Keyboard focus is the standard Focus ring.
>
> **Emoji cell.** 40 × 40 with an 8 px radius in a 352 px wide picker. Standard emoji at 24 px, custom emoji at 28 px, centred without stretching. Hover uses Hover; the keyboard position adds the Focus ring. A loading cell is a Raised square; a failed one shows the image icon in Muted.
>
> **Custom emoji sizes.** 18 px in counters, 22 px in message text, 28 px in the picker and suggestions, 32 px in settings lists and tooltips, 48 px in the Add emoji preview.
>
> **Toast.** 440 px wide, Raised with an Edge stroke, 10 px radius and the popover shadow. Alert icon, Detail message in Ink, Close. Centred above the composer, announced as a status, 8 seconds.

## How it was made

The copy was built by a script that drives the FigCraft CLI (0.18) through its MCP server, so it can be rebuilt from
the workspace file:

```sh
python3 docs/design/replay/emoji-and-reactions/run.py customchat pickerframes reactions admin plan
```

It reads `Sideband workspace.figcraft`, writes `Emoji and reactions draft.figcraft` and exports check images to a
temporary folder. Source node ids refer to the workspace at this branch's base commit. The previews were exported with:

```sh
draft="docs/design/Emoji and reactions draft.figcraft"
figcraft-cli export "$draft" --node 'Custom emoji in messages · desktop' -o docs/design/custom-emoji-inline-preview.png
figcraft-cli export "$draft" --node 'Custom emoji · : suggestions · compact' -o docs/design/custom-emoji-suggestions-preview.png
figcraft-cli export "$draft" --node 'Emoji · Manage emoji · compact' -o docs/design/custom-emoji-settings-preview.png
figcraft-cli export "$draft" --node 'Add emoji · crop kept square' -o docs/design/custom-emoji-add-preview.png
figcraft-cli export "$draft" --node 'Add emoji · crop unlocked, image keeps its shape' -o docs/design/custom-emoji-crop-unlocked-preview.png
figcraft-cli export "$draft" --node 'Add emoji · validation messages' -o docs/design/custom-emoji-validation-preview.png
figcraft-cli export "$draft" --node 'Create role · emoji and reaction permissions' -o docs/design/emoji-permissions-preview.png
figcraft-cli export "$draft" --node 'Emoji picker · from the composer · desktop' -o docs/design/emoji-picker-preview.png
figcraft-cli export "$draft" --node 'Emoji picker · from the composer · compact' -o docs/design/emoji-picker-compact-preview.png
figcraft-cli export "$draft" --node 'Emoji picker · right-click your own emoji' -o docs/design/emoji-picker-remove-preview.png
figcraft-cli export "$draft" --node 'Emoji picker · without Create emoji' -o docs/design/emoji-picker-no-create-preview.png
figcraft-cli export "$draft" --node 'Reactions · counters and hover · desktop' -o docs/design/reactions-preview.png
figcraft-cli export "$draft" --node 'Reactions · wrapping and keyboard focus · compact' -o docs/design/reactions-compact-preview.png
figcraft-cli export "$draft" --node 'Add reaction · picker from the message · desktop' -o docs/design/add-reaction-preview.png
figcraft-cli export "$draft" --node 'Reaction not added · toast · compact' -o docs/design/reaction-toast-preview.png
figcraft-cli export "$draft" --node 'Who reacted · more than 10 names · desktop' -o docs/design/who-reacted-preview.png
figcraft-cli export "$draft" --node 'Who reacted · everyone, grouped by emoji · compact' -o docs/design/who-reacted-everyone-preview.png
figcraft-cli export "$draft" --node 'Server settings · reaction limits · compact' -o docs/design/reaction-limits-preview.png
figcraft-cli export "$draft" --node 'Emoji and reactions · draft components' -o docs/design/emoji-reactions-components-preview.png
```

Known rough edges:

- Buttons (Add emoji, Remove, Cancel, Save limits and the like) are drawn frames with the Settings button colours,
  not instances of **Settings action / secondary** and **primary**, because those components have a fixed 132 px
  label width. The open state of Add reaction in the toolbar is a Hover rectangle over the toolbar instance. The
  right-click menu, the everyone list and the scrims are drawn frames.
- The “and 14 others” link colour is a hex Mint on a text range, because FigCraft binds variables per layer, not per
  range.
- In **Emoji picker · right-click your own emoji** both the cell (keyboard position) and the menu item show a Focus
  ring.
- The management pages show the first three of seven emoji; the scrolled list and its scroll bar are not drawn.
- The replay folder `docs/design/replay/emoji-and-reactions/` follows the `replay/server-local-names.py` example. It
  is not needed to review the draft and can be dropped.
- The frames are absolutely positioned like the rest of the workspace; only the reaction counter, the toast and the
  review label use auto layout.
- FigCraft draws standard emoji with the system emoji font. Text-style emoji (✋, ✅, 🎙 and similar) drew badly, so
  the samples avoid them, and skin tones are shown only on emoji that default to colour.
- No prototype links were added; the frames are static states. The Interaction plan boards describe the behaviour.
- The custom emoji art is placeholder vector art, not real server images.
