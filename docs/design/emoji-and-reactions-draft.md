# Emoji and reactions · draft design

Status: **draft, pending maintainer review.** Nothing here is approved for UI work yet.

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
| Chat and voice | **Custom emoji · #78** | Inline rendering, `:` suggestions, plain-text places |
| Chat and voice | **Emoji picker · #99** | Picker from the composer and every picker state |
| Chat and voice | **Reactions · #79** | Counters, who reacted, add reaction, failures, channel without Add reactions |
| Server administration | **Custom emoji · #78** | Emoji page for each permission set, limits, add and remove dialogs, role editor, validation copy |
| Server administration | **Reactions · #79** | Reaction limits in Server settings |
| Interaction plan | **Emoji and reactions · #78 #99 #79** | Focus order, keys, Enter and Escape, screen-reader names, announcements, reduced motion |

In FigCraft, open the page under **File → Pages**, expand the section under **Layers**, select a frame and press
**Shift+2**.

## New components

All on **Design system → Emoji and reactions · draft components**. Custom emoji, picker cells, reaction counters,
the add chip and the toolbar in the chat and settings frames are instances of these. Buttons and a few overlays are
still drawn frames; see Known rough edges.
[Components preview](emoji-reactions-components-preview.png)

- **Custom emoji / name**: seven sample server images drawn as vectors (`tapeloop`, `nightshift`, `mic_drop`,
  `vinyl_spin`, `lgtm`, `green_room`, `soundcheck`). `:lgtm:` is 2:1 to show a non-square image centred in its square
  box. `:vinyl_spin:` stands for an animated GIF.
- **Custom emoji 18 / 22 / 28 / 32 / 48 / name**: fixed-size wrappers for reaction counters, message text, picker
  and suggestions, settings list and tooltip, and the add-dialog preview.
- **Emoji cell** (defined once, 40 × 40): emoji, hover, active (keyboard position), custom, custom · active, loading,
  failed.
- **Reaction** counter (defined once, 28 px high, hugs its content): emoji, emoji · yours, custom emoji,
  custom emoji · yours, removed custom emoji; **Reaction / add** chip. Your own reaction uses Voice tint with a Mint
  edge and count, the same "on" treatment as Unmute.
- **Message actions · add reaction**: the existing hover toolbar with Add reaction before Reply.
- **Emoji** composer tool and **Emoji · picker open**: a third tool after Attach and Format.

## #78 · Custom emoji

On **Chat and voice → Custom emoji · #78**:

| Frame | Shows |
| --- | --- |
| Custom emoji in messages · desktop | 22 px emoji on the text line, a non-square emoji, an animated one, `:tapeloop:` in a code span staying text, removed `:old_logo:` as typed, tooltip “:soundcheck: / Added by Owen” |
| Custom emoji · : suggestions · compact | `:ta` list with `:tapeloop:` first and “Night Shift” on the right, keyboard position on it |
| Custom emoji · : suggestions · desktop | The same at desktop width |
| Custom emoji as text · reply preview | Reply bar quoting “Rough mix is up :tapeloop: …” as plain text |
| Notes · What to look for, Plain-text places | Reduced motion, screen-reader text, copy behaviour |

On **Server administration → Custom emoji · #78**:

| Frame | Shows |
| --- | --- |
| Server administration · Emoji entry · compact | New **Emoji** row in Server administration |
| Emoji · Create emoji and Manage emoji · compact | Add emoji, Limits row, Remove on every emoji |
| Emoji · Create emoji only · compact | Add emoji, Remove only on your own (`:mic_drop:`) |
| Emoji · Manage emoji only · compact | Limits and Remove on every emoji, no Add emoji, a line saying why |
| Emoji · no emoji permissions · compact | The set to look at, Remove still on emoji you added earlier |
| Emoji · Create emoji and Manage emoji · wide | 852 px sheet, keyboard focus on Remove :tapeloop: |
| Emoji · server at its limit · compact | 1,000 of 1,000, Add emoji disabled, Alert line |
| Emoji limits · compact | Image size, Animation frames, Emoji on Night Shift, Adds per member, each with the operator's range |
| Emoji limits · value above the maximum · compact | 600 KiB refused with “Enter a number from 1 to 512.” |
| Add emoji · choose an image | Empty dialog, Add emoji disabled |
| Add emoji · crop a still image | Crop square, live preview in a message, a picker cell, a list size and a reaction, name focused |
| Add emoji · animated GIF | GIF without crop, preview |
| Add emoji · name held after removal | `:old_logo:` refused for 30 days |
| Add emoji · too many frames | 72 frames refused |
| Add emoji · added too many recently | Rate limit with retry time |
| Remove :tapeloop:? · compact | Confirmation |
| Create role · emoji and reaction permissions | Role editor with **Create emoji**, **Manage emoji** (Server) and **Add reactions** (Text and voice), outlined in coral for review only |
| Add emoji · validation messages | Every error: where it shows, when, and its copy |

Previews: [inline](custom-emoji-inline-preview.png) · [suggestions](custom-emoji-suggestions-preview.png) ·
[emoji page](custom-emoji-settings-preview.png) · [add dialog](custom-emoji-add-preview.png) ·
[validation copy](custom-emoji-validation-preview.png) · [role editor](emoji-permissions-preview.png)

## #99 · Emoji picker

On **Chat and voice → Emoji picker · #99**. The picker is 352 × 420 and opens above the composer's Emoji tool.

| Frame | Shows |
| --- | --- |
| Emoji picker · from the composer · desktop | Picker over a conversation, focus in Search |
| Emoji picker · from the composer · compact | The same at 760 × 600 |
| Emoji picker · keyboard in the grid | Keyboard position on `:tapeloop:`, footer “Night Shift · Added by Mina” |
| Emoji picker · search results | `mic`: custom `:mic_drop:` first, then 🎤 🎧 |
| Emoji picker · no results | “No emoji match “bassline”. Try a shorter word, such as “bass”.” |
| Emoji picker · images loading and failed | Loading cells and a failed `:lgtm:` that can still be chosen |
| Emoji picker · default skin tone | Default skin tone menu, six choices |
| Emoji picker · skin tone for one emoji | Popover on 👍 for this time only |
| Emoji picker · no custom emoji yet | Night Shift section empty, with **Add emoji** for members with Create emoji |
| Emoji picker · server without custom emoji | No Night Shift tab or section when the server lacks the `custom-emoji` feature |
| Note · Reduced motion | First frame of animated emoji |

Previews: [desktop](emoji-picker-preview.png) · [compact](emoji-picker-compact-preview.png)

## #79 · Reactions

On **Chat and voice → Reactions · #79**:

| Frame | Shows |
| --- | --- |
| Reactions · counters and hover · desktop | Counters with yours highlighted, a removed custom emoji as `:old_logo:` text, hover toolbar with Add reaction, the add chip, who-reacted tooltip |
| Reactions · wrapping and keyboard focus · compact | 26 counters wrapping to three rows, keyboard focus on `:tapeloop:` with its tooltip |
| Add reaction · picker from the message · desktop / compact | The shared picker opened under the message |
| Message menu · Add reaction | Existing message menu with Add reaction first |
| Message menu · no Add reaction | The menu where you can't react |
| Reaction not added · 50 different emoji | “Couldn’t add 🎸. This message already has 50 different reactions, the most Night Shift allows. You can still add one of the reactions already here.” |
| Reaction not added · 23 from you | “Couldn’t add 🎸. You’ve added 23 reactions to this message, the most one member can add.” |
| Reaction not added · no permission | “Couldn’t add 🎸. You can’t add reactions in #general any more.” |
| Reactions · channel without Add reactions · compact | #announcements: counters without hover, plain toolbar, tooltip “You can’t add reactions in #announcements.” |
| Who reacted · variants | Up to 10 names, more than 10, someone who left, loading, names unavailable |

On **Server administration → Reactions · #79**: **Server settings · reaction limits · compact**,
**· reaction limit above the maximum · compact** (120 refused with “Enter a number from 1 to 100.”) and
**· reaction limits · wide**.

Previews: [desktop](reactions-preview.png) · [compact wrapping and focus](reactions-compact-preview.png) ·
[add reaction](add-reaction-preview.png) · [reaction limits](reaction-limits-preview.png)

## Copy used

Server and people names are samples: Night Shift, Mina, Owen, Jules, Alex, Sam, Riley.

- Emoji page: “Custom emoji for Night Shift. Members type :name: in a message or choose one in the emoji picker.”
  Rows: “:tapeloop: / Added by Mina · 2 Dec”, “Added by you”, “· Animated”. Count: “7 of 1,000 emoji”.
  Limits row: “128 KiB · 50 frames · 1,000 emoji · 30 adds per 10 min”.
- Permission notes: “Adding emoji needs the Create emoji permission.” At the limit: “Night Shift has 1,000 emoji,
  the most it allows. Someone with Manage emoji can remove one or raise the limit.”
- Role editor: **Create emoji** “Add custom emoji and remove the ones you added.” **Manage emoji** “Remove any custom
  emoji and change emoji limits.” **Add reactions** “React to messages; also requires View channel.”
- Emoji limits: “Apply to new emoji. Lowering a limit keeps the emoji Night Shift already has. The server operator
  sets each maximum.” Fields: Image size (1 to 512 KiB), Animation frames (1 to 100), Emoji on Night Shift
  (1 to 5,000), Adds per member (1 to 100, per 10 min). Button **Save limits**. “Changes apply to the next upload and
  are recorded in the audit log.”
- Add emoji: title “Add emoji”, subtitle “Night Shift · PNG, JPEG or GIF”. “Square images work best. Still images are
  cropped and scaled to 128 × 128.” “Drag the square to crop. Saved at 128 × 128 without location or other photo
  details.” Name help: “Letters, numbers, _, + or -. Starts and ends with a letter or number.” Buttons **Cancel**,
  **Add emoji**, **Choose image**, **Choose another image**.
- Remove: “Remove :tapeloop:?”, “Mina added it on 2 Dec. The image stops loading for everyone straight away.”,
  “Messages that use it will show :tapeloop: as text. Reactions with it stay and show as text too.”, “For 30 days only
  members with Manage emoji can add a new emoji named :tapeloop:.” Buttons **Cancel**, **Remove emoji**.
- Validation messages: the full table is the **Add emoji · validation messages** frame, for example “Use 2 to 32
  letters, numbers, _, + or -.”, “:tada: is a standard emoji. Choose another name.”, “Choose a PNG, JPEG or GIF.
  WebP, SVG and animated PNG aren’t supported.”, “This GIF has 72 frames. Night Shift allows up to 50.”,
  “You’ve added 30 emoji in the last 10 minutes. Try again at 18:52.”
- Picker: “Search emoji”, tabs Recently used, Night Shift, Smileys and people, Animals and nature, Food and drink,
  Activities, Travel and places, Objects, Symbols, Flags. Footer “Type to search. Arrow keys move through the grid.”
  Skin tone menu “DEFAULT SKIN TONE” with No skin tone, Light, Medium-light, Medium, Medium-dark, Dark.
  “Night Shift has no custom emoji yet.” with **Add emoji**.
- Suggestions header: “EMOJI MATCHING :TA”.
- Reactions: tooltip “Mina, Owen and you reacted with :tapeloop:”, “… and 14 others reacted with 🎉”,
  “Mina and Riley (left Night Shift) reacted with 🔥”, “Loading who reacted with 🎉…”, “24 reactions with 🎉. Names
  couldn’t load.”, “This custom emoji was removed from Night Shift.” Server settings: “Different emoji per message”,
  “Reactions per member”, “Limits for each message. Any number of members can add the same emoji. Lowering a limit
  keeps reactions already on messages.”

## Decisions for the maintainer

1. **Where the emoji page lives.** #78 says “Server settings get an emoji page”, but Server settings needs Manage
   server and the emoji page must open for members with only Create emoji, and for members who can only remove what
   they added earlier. The draft adds **Emoji** as its own row in Server administration, shown to every member on a
   server with the `custom-emoji` feature; the page then shows only the actions their permissions allow. Today
   Server administration lists only the tools a member has a permission for (`adminTools`), so this makes it appear
   for every member on such a server.
   Alternative: a section inside Server settings with its own permission check.
2. **Composer layout.** The composer gains a third tool, **Emoji**, after Attach and Format, and the text starts
   further right. Format › Emoji keeps inserting `:`. Alternative: open the picker from Format › Emoji instead and
   keep two tools.
3. **Your own reaction** uses Voice tint, a Mint edge and a Mint count (the Unmute “on” treatment), not Coral, so it
   doesn't compete with primary buttons.
4. **Picker naming and order.** The custom section and its tab are named after the server (“Night Shift”) and come
   right after Recently used. In search and in the `:` suggestions custom emoji rank first. The specs say only
   “ranked with the built-in ones”.
5. **Skin tone controls.** A 👋 button beside Search opens the default menu; Shift+Enter or right-click on an emoji
   opens a one-time choice. Slack uses a similar split; a long-press is not drawn.
6. **Reaction errors** appear as one Alert line under the message's reactions, not as a toast, and clear after the
   next reaction on that message or when you leave the channel.
7. **Who reacted** lists up to 10 names, then “and N others”. Members who left show “(left Night Shift)”.
8. **Without Add reactions** other members' counters are not buttons and have no hover, and Add reaction is hidden in
   the toolbar and the message menu. Counters stay focusable so who reacted can be read. Your own counters stay
   toggle buttons, since #79 says removing your own reaction is always allowed; the #announcements frame shows your
   👍 highlighted but does not draw its hover.
9. **Crop shape.** #78 has the app crop a still image, scale it to fit 128 × 128 and re-encode it without metadata,
   while an animated GIF must already fit. The draft's crop is always square. #78 also allows non-square images
   (shown centred, like `:lgtm:`), so the crop could instead be free or optional. Please choose; with a square-only
   crop, a 2:1 emoji like `:lgtm:` could only come from an image that already fits.
10. **Suggestions header.** The `:` list gets a visible header (“EMOJI MATCHING :TA”) and the server name on custom
    rows. Today the list has no visible header and is labelled “Message completions” for screen readers.
11. **Message menu.** Add reaction is first, above the existing Copy message link and Copy text.
12. **Reaction limits location.** Drawn as a **Reactions** part of Server settings, as #79 says. The workspace has no
    drawn Server settings page, so only that part is drawn.

## Not drawn, or in tension with the specs

- **Animation and reduced motion** cannot be shown in still frames. They are notes on Chat and voice and in the
  Interaction plan.
- **Direct and group messages.** #79 includes them. The workspace has no DM screens, so reactions there are not drawn;
  they would use the same counters.
- **Link text, tables and headings** with custom emoji (#78) are not drawn; only plain text and a code span are.
- **Performance** with the full catalog and 1,000 custom emoji, the 256 MiB cache and newest emoji showing as empty
  boxes on older systems (#99) are not visual and are not drawn.
- **Light theme.** The design system has only a Dark mode.
- #78 puts the emoji page under “server settings”; see decision 1.

## Proposed edits to README.md and DESIGN.md

Not applied; for after approval.

`docs/design/README.md`, Chat and voice row, append:

> Expand **Custom emoji · #78** for inline images, removed names as text and the `:` suggestions. [Inline preview](custom-emoji-inline-preview.png) · Expand **Emoji picker · #99** for the picker from the composer and its search, skin tone, loading and empty states. [Picker preview](emoji-picker-preview.png) · Expand **Reactions · #79** for counters, who reacted, Add reaction, failures and a channel without Add reactions. [Reactions preview](reactions-preview.png)

Server administration row, append:

> Expand **Custom emoji · #78** for the Emoji page under each permission set, emoji limits, Add emoji and Remove dialogs, and the role editor's emoji and reaction permissions. [Emoji page](custom-emoji-settings-preview.png) · **Reactions · #79** has the reaction limits in Server settings. [Reaction limits](reaction-limits-preview.png)

Add to the export command list:

```sh
figcraft-cli export "$workspace" --node 'Custom emoji in messages · desktop' -o docs/design/custom-emoji-inline-preview.png
figcraft-cli export "$workspace" --node 'Emoji · Create emoji and Manage emoji · compact' -o docs/design/custom-emoji-settings-preview.png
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
figcraft-cli export "$draft" --node 'Emoji · Create emoji and Manage emoji · compact' -o docs/design/custom-emoji-settings-preview.png
figcraft-cli export "$draft" --node 'Add emoji · crop a still image' -o docs/design/custom-emoji-add-preview.png
figcraft-cli export "$draft" --node 'Add emoji · validation messages' -o docs/design/custom-emoji-validation-preview.png
figcraft-cli export "$draft" --node 'Create role · emoji and reaction permissions' -o docs/design/emoji-permissions-preview.png
figcraft-cli export "$draft" --node 'Emoji picker · from the composer · desktop' -o docs/design/emoji-picker-preview.png
figcraft-cli export "$draft" --node 'Emoji picker · from the composer · compact' -o docs/design/emoji-picker-compact-preview.png
figcraft-cli export "$draft" --node 'Reactions · counters and hover · desktop' -o docs/design/reactions-preview.png
figcraft-cli export "$draft" --node 'Reactions · wrapping and keyboard focus · compact' -o docs/design/reactions-compact-preview.png
figcraft-cli export "$draft" --node 'Add reaction · picker from the message · desktop' -o docs/design/add-reaction-preview.png
figcraft-cli export "$draft" --node 'Server settings · reaction limits · compact' -o docs/design/reaction-limits-preview.png
figcraft-cli export "$draft" --node 'Emoji and reactions · draft components' -o docs/design/emoji-reactions-components-preview.png
```

Known rough edges:

- Buttons (Add emoji, Remove, Cancel, Save limits and the like) are drawn frames with the Settings button colours,
  not instances of **Settings action / secondary** and **primary**, because those components have a fixed 132 px
  label width. The open state of Add reaction in the toolbar is a Hover rectangle over the toolbar instance.
- The compact emoji pages show the first three of seven emoji; the scrolled list and its scroll bar are not drawn.
- The replay folder `docs/design/replay/emoji-and-reactions/` follows the `replay/server-local-names.py` example. It
  is not needed to review the draft and can be dropped.

- The frames are absolutely positioned like the rest of the workspace; only the reaction counter and the review
  label use auto layout.
- FigCraft draws standard emoji with the system emoji font. Text-style emoji (✋, ✅, 🎙 and similar) drew badly, so
  the samples avoid them, and skin tones are shown only on emoji that default to colour.
- No prototype links were added; the frames are static states. The Interaction plan boards describe the behaviour.
- The custom emoji art is placeholder vector art, not real server images.
