# Navigation and richer chat

In [Sideband workspace.figcraft](../Sideband%20workspace.figcraft), use **Chat and voice**, **Settings** and **Interaction plan**. Each section pairs desktop (1440 × 900) with compact (760 × 600). Present a named frame to try it. For comparison, the earlier sidebar is on **Chat and voice** in **Channels · Mixed order · desktop** or **Channels · Mixed order · compact**.

## Review routes

- **Direct messages (#209)**. Start at **Inbox · Channels**. Choose **Direct messages**, then **Mina**. Two of the three unread messages belong to Mina. The list stays beside chat on desktop. On compact, use **Back** to see the remaining unread group. Open **Raid crew**. Compare with the initial list, select the search field to simulate filtering or try **New message** and choose Mina. Opening the list leaves the conversation unread. No message snippets appear in the list.
- **Move channels and categories (#213)**. Start at **Arrange · Original order**. Select **maps** to simulate dragging the row. Click the line below **Backstage** to drop there or select **maps** again to highlight **Shared**. Select **Shared** to drop inside it. Select **Shared** again to move the entire category, then click the line above **Game night** to drop it. Try Escape while moving. The compact example starts scrolled to the channel list. In the app these are direct drags, with no handles. A click on its own keeps the usual navigation or category toggle.
- **Link previews (#204)**. Start at **Privacy · Show link previews on**. Close to see the YouTube card with an automatically loaded thumbnail. Use the desktop gear to return or start the frame again. Turn the switch off and close for **Link · Previews off**. Compare **Link · X post**, **Link · Text only**, **Link · Private post** and **Link · Image unavailable**. Try **Try again**. Select the thumbnail area in **Link · Fetching thumbnail** to simulate completion.
- **GIFs (#211)**. Start at **GIF · Reply draft**. Select **GIF**, the first illustration, **Pause** or **Play**, **Add to message** and the send arrow. Select **Remove** to keep the reply without the GIF. Search simulates an empty result. Escape backs out of preview or closes the picker.
- **GIF playback (#211)**. Open **Display · Autoplay GIFs on**, switch autoplay off and close. Try **Play → Pause** in chat, then **GIF → first still → Play → Add to message → Send**. **Display · Reduced motion** keeps the saved switch on and shows why motion waits for Play. The Display examples are scrolled to the message controls.
- **Independent preferences**. Turn off previews in Privacy, select Display, turn off autoplay and return to Privacy. Each section keeps its choice during the visit. Closing a section opens the relevant sample conversation for review. The numbered flows simulate a session, with no changes to saved preferences.

The GIF search trial uses Gifbox through the Sideband server. All artwork comes from the existing design library. The prototype simulates search, playback and thumbnail delivery without an API key or external requests. Other workspace controls are context. All four designs and their interaction plans are approved. Replay with `python3 -B docs/design/replay/navigation-chat.py` from the repository root on the base workspace or review draft.

## Frame index

### Chat and voice · Inbox · #209

| Desktop | Compact |
| --- | --- |
| Inbox · Channels · desktop | Inbox · Channels · compact |
| Inbox · Welcome · desktop | Inbox · Welcome · compact |
| Inbox · General · desktop | Inbox · General · compact |
| Inbox · From general · desktop | Inbox · From general · compact |
| Inbox · Recent · desktop | Inbox · Recent · compact |
| Inbox · Search · desktop | Inbox · Search · compact |
| Inbox · New message · desktop | Inbox · New message · compact |
| Inbox · Empty · desktop | Inbox · Empty · compact |
| Inbox · Mina · desktop | Inbox · Mina · compact |
| Inbox · Raid crew · desktop | Inbox · Raid crew · compact |
| Inbox · Back to list · desktop | Inbox · Back to list · compact |
| Inbox · Group read · desktop | Inbox · Group read · compact |
| Inbox · All read · desktop | Inbox · All read · compact |
| Inbox · Mina after group · desktop | Inbox · Mina after group · compact |
| Inbox · Group after Mina · desktop | Inbox · Group after Mina · compact |

### Chat and voice · Arrange channels · #213

| Desktop | Compact |
| --- | --- |
| Arrange · Original order · desktop | Arrange · Original order · compact |
| Arrange · Between rooms · desktop | Arrange · Between rooms · compact |
| Arrange · Moved past Backstage · desktop | Arrange · Moved past Backstage · compact |
| Arrange · Into Shared · desktop | Arrange · Into Shared · compact |
| Arrange · Channel moved · desktop | Arrange · Channel moved · compact |
| Arrange · Move Shared · desktop | Arrange · Move Shared · compact |
| Arrange · Category moved · desktop | Arrange · Category moved · compact |
| Arrange · Permission lost · desktop | Arrange · Permission lost · compact |

### Chat and voice · Link previews · #204

| Desktop | Compact |
| --- | --- |
| Link · YouTube · desktop | Link · YouTube · compact |
| Link · Fetching thumbnail · desktop | Link · Fetching thumbnail · compact |
| Link · Keyboard focus · desktop | Link · Keyboard focus · compact |
| Link · X post · desktop | Link · X post · compact |
| Link · Trail guide · desktop | Link · Trail guide · compact |
| Link · Image unavailable · desktop | Link · Image unavailable · compact |
| Link · Text only · desktop | Link · Text only · compact |
| Link · Private post · desktop | Link · Private post · compact |
| Link · Previews off · desktop | Link · Previews off · compact |

### Chat and voice · GIF draft · #211

| Desktop | Compact |
| --- | --- |
| GIF · Reply draft · desktop | GIF · Reply draft · compact |
| GIF · Search results · desktop | GIF · Search results · compact |
| GIF · Keyboard focus · desktop | GIF · Keyboard focus · compact |
| GIF · Preview · desktop | GIF · Preview · compact |
| GIF · Added to draft · desktop | GIF · Added to draft · compact |
| GIF · Sent · desktop | GIF · Sent · compact |
| GIF · Paused · desktop | GIF · Paused · compact |
| GIF · No results · desktop | GIF · No results · compact |
| GIF · Unavailable · desktop | GIF · Unavailable · compact |
| GIF · Preview paused · desktop | GIF · Preview paused · compact |
| GIF · Autoplay off · desktop | GIF · Autoplay off · compact |
| GIF · Playing once · desktop | GIF · Playing once · compact |
| GIF · Still results · desktop | GIF · Still results · compact |
| GIF · Still preview · desktop | GIF · Still preview · compact |
| GIF · Play selection · desktop | GIF · Play selection · compact |
| GIF · Still in draft · desktop | GIF · Still in draft · compact |
| GIF · Removed from Gifbox · desktop | GIF · Removed from Gifbox · compact |
| GIF · Draft with autoplay off · desktop | GIF · Draft with autoplay off · compact |
| GIF · No results with autoplay off · desktop | GIF · No results with autoplay off · compact |

### Settings · Link previews · #204

| Desktop | Compact |
| --- | --- |
| Privacy · Show link previews on · desktop | Privacy · Show link previews on · compact |
| Privacy · Show link previews off · desktop | Privacy · Show link previews off · compact |
| Privacy · Show link previews on · Autoplay off · desktop | Privacy · Show link previews on · Autoplay off · compact |
| Privacy · Show link previews off · Autoplay off · desktop | Privacy · Show link previews off · Autoplay off · compact |
| Privacy · Show link previews on · Reduced motion · desktop | Privacy · Show link previews on · Reduced motion · compact |
| Privacy · Show link previews off · Reduced motion · desktop | Privacy · Show link previews off · Reduced motion · compact |
| Privacy · Show link previews on · Autoplay off · Reduced motion · desktop | Privacy · Show link previews on · Autoplay off · Reduced motion · compact |
| Privacy · Show link previews off · Autoplay off · Reduced motion · desktop | Privacy · Show link previews off · Autoplay off · Reduced motion · compact |

### Settings · GIF playback · #211

| Desktop | Compact |
| --- | --- |
| Display · Autoplay GIFs on · desktop | Display · Autoplay GIFs on · compact |
| Display · Autoplay GIFs off · desktop | Display · Autoplay GIFs off · compact |
| Display · Autoplay GIFs on · Previews off · desktop | Display · Autoplay GIFs on · Previews off · compact |
| Display · Autoplay GIFs off · Previews off · desktop | Display · Autoplay GIFs off · Previews off · compact |
| Display · Reduced motion · desktop | Display · Reduced motion · compact |
| Display · Autoplay GIFs off · Reduced motion · desktop | Display · Autoplay GIFs off · Reduced motion · compact |
| Display · Autoplay GIFs on · Previews off · Reduced motion · desktop | Display · Autoplay GIFs on · Previews off · Reduced motion · compact |
| Display · Autoplay GIFs off · Previews off · Reduced motion · desktop | Display · Autoplay GIFs off · Previews off · Reduced motion · compact |

### Interaction plan · Inbox and ordering · #209, #213

- Find a conversation
- Drag without handles

### Interaction plan · Richer chat · #204, #211

- Read a shared link
- Choose a GIF

### Interaction plan · Media preferences · #204, #211

- Preview links on this device
- Control GIF playback
