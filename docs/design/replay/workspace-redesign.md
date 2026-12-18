# Workspace redesign review

Open the [Sideband workspace](../Sideband%20workspace.figcraft) in FigCraft. Choose **Chat and voice**, expand **Workspace · #181** and select **Start here · Workspace review**. Use Shift+2 to fit the selection, then Present. Choose a row and Desktop or Compact. To examine one state directly, use the section and full layer name below.

The approved designs span Chat and voice, Settings and Interaction plan. Each heading below gives the page and section.

## Suggested walkthrough

1. From General, open Green Room once. On compact screens open Channels first. Select the composer to enter “Count me in!”, then Join voice. Open Room chat to recover the draft. On desktop, selecting the same room again simulates double-clicking the persistent row.
2. Try the avatar, gear and pre-join controls from General. Use the channel divider to widen the list, collapse it and reopen. Open Backstage while talking in Green Room, then use Join voice to see the solo state. Select Alex twice to simulate people arriving and speaking.
3. In People, select Mina for tile actions, Jules for an incoming message or Alex for the idle timer. The preview expires with a badge. Open Room chat, Members and Search in turn. Choose a sunset result, then the other. Compact uses Back to results. Try Escape and the close controls.
4. In Controls, wait three seconds and point to or tap the lower edge. Try Tab and More. The timed transitions run on the two timer examples. The remaining frames hold still for inspection.
5. In Share a screen, select Screen 1 and Share. On Alex’s tile select Preview, then close it to simulate a private incoming message. The badge remains. Try Pause, Change source, Resume and Stop sharing. Repeat with the Studio window.
6. In Watch together, open chat, then general. Return from the mini player or connected-room label. Choose Watch beside Owen or select him in the people strip. Select Jules in the strip for the third stream example. Use Focus, try the other picture, open chat, enter Cinema and exit. Compare separate fullscreen and pop-out examples.

## How to read the prototype

Desktop is 1440 × 900. Compact is 760 × 600. The larger-interface section shows 125% at the same window size. A click on a grid picture stands in for a double-click. The divider demonstrates preset widths. Typing, roster scrolling, device and permission changes, updates, audio, playback, native windows, external notifications and system shortcuts are simulated. Use the named frames for alternate states. Only the illustrated routes are connected. Settings and the source picker show relevant controls and example content. No microphone, capture, download, installation or server action occurs.

## Replay

On the pre-redesign workspace at 0dcca8d with the desktop dependencies installed and FigCraft CLI 0.18.1 on PATH, run [the replay script](workspace-redesign.py) with `python3 docs/design/replay/workspace-redesign.py`. It builds the approved frames, checks the example routes and promotes the sections to the themed pages. Retain review threads and follow the [draft workflow](../README.md#one-workspace-file-and-draft-pages).

## Frame index

### Chat and voice → Workspace · #181

- Start here · Workspace review
- Workspace · General · desktop
- Workspace · Welcome · desktop
- Workspace · Resized · desktop
- Workspace · Collapsed · desktop
- Workspace · Light · desktop
- Account · Profile · desktop
- Account · Mic off · desktop
- Account · Deafened · desktop
- Workspace · General · compact
- Workspace · Welcome · compact
- Workspace · Channels · compact
- Workspace · Light · compact
- Account · Profile · compact
- Account · Mic off · compact
- Account · Deafened · compact
- Account · Prepared mic off · compact
- Account · Prepared deafen · compact

### Settings → One gear · #169

- Settings · Notifications · desktop
- Settings · Previews off · desktop
- Settings · Updates and build · desktop
- Settings · Help · desktop
- Settings · Audio · desktop
- Settings · Before joining · desktop
- In voice · Settings · desktop
- In voice · Previews off · desktop
- In voice · Updates and build · desktop
- In voice · Help · desktop
- In voice · Account · desktop
- Settings · Notifications · compact
- Settings · Previews off · compact
- Settings · Updates and build · compact
- Settings · Help · compact
- Settings · Audio · compact
- Settings · Before joining · compact
- In voice · Settings · compact
- In voice · Previews off · compact
- In voice · Updates and build · compact
- In voice · Help · compact
- In voice · Account · compact

### Chat and voice → Enter and return · #171

- Enter · Room chat · desktop
- Enter · Draft · desktop
- Enter · Mic off · desktop
- Enter · Deafened · desktop
- Return · General · desktop
- Return · Another room · desktop
- Enter · Alone · desktop
- Enter · Friends arrive · desktop
- Enter · Chat only · desktop
- Enter · Could not join · desktop
- Enter · Room chat · compact
- Enter · Draft · compact
- Enter · Mic off · compact
- Enter · Deafened · compact
- Return · General · compact
- Return · Another room · compact
- Enter · Alone · compact
- Enter · Friends arrive · compact
- Enter · Chat only · compact
- Enter · Could not join · compact

### Chat and voice → People · #181

- People · Green Room · desktop
- People · Two speakers · desktop
- People · Tile actions · desktop
- People · Larger group · desktop
- People · Light · desktop
- People · New message · desktop
- People · Unread · desktop
- Room chat · Draft · desktop
- Room chat · Sent · desktop
- Room chat · Resized · desktop
- Room chat · Browse elsewhere · desktop
- People · Green Room · compact
- People · Two speakers · compact
- People · Tile actions · compact
- People · Larger group · compact
- People · Light · compact
- People · New message · compact
- People · Unread · compact
- Room chat · Draft · compact
- Room chat · Sent · compact
- Room chat · Browse elsewhere · compact
- People · Channels · compact

### Chat and voice → Members · #175

- Members · In voice · desktop
- Members · Actions · desktop
- Members · In general · desktop
- Members · Direct message · desktop
- Members · Scrolled · desktop
- Members · Resized · desktop
- Members · In voice · compact
- Members · Actions · compact
- Members · In general · compact
- Members · Direct message · compact
- Members · Scrolled · compact

### Chat and voice → Search · #182

- Search · Results · desktop
- Search · Filters · desktop
- Search · General match · desktop
- Search · Music match · desktop
- Search · Loading · desktop
- Search · No results · desktop
- Search · Retry · desktop
- Search · Resized · desktop
- Text search · Results · desktop
- Text search · Filters · desktop
- Text search · Loading · desktop
- Text search · General match · desktop
- Text search · Music match · desktop
- Search · Results · compact
- Search · Filters · compact
- Search · General match · compact
- Search · Music match · compact
- Search · Loading · compact
- Search · No results · compact
- Search · Retry · compact
- Text search · Results · compact
- Text search · Filters · compact
- Text search · Loading · compact
- Text search · General match · compact
- Text search · Music match · compact

### Chat and voice → Room controls · #183

- Controls · Three seconds · desktop
- Controls · At rest · desktop
- Controls · Keyboard · desktop
- Controls · More · desktop
- Controls · Mic off · desktop
- Controls · Deafened · desktop
- Controls · Watching · desktop
- Controls · Video at rest · desktop
- Controls · Three seconds · compact
- Controls · At rest · compact
- Controls · Keyboard · compact
- Controls · More · compact
- Controls · Mic off · compact
- Controls · Deafened · compact
- Controls · Watching · compact
- Controls · Video at rest · compact

### Chat and voice → Broadcast · #184

- Broadcast · Choose source · desktop
- Broadcast · Screen · desktop
- Broadcast · Window · desktop
- Broadcast · Live · desktop
- Broadcast · Local preview · desktop
- Broadcast · Badge only · desktop
- Broadcast · Paused · desktop
- Broadcast · Change source · desktop
- Broadcast · Source lost · desktop
- Broadcast · Browsing · desktop
- Broadcast · Stopped · desktop
- Broadcast · Also watching · desktop
- While watching · Choose source · desktop
- While watching · Screen · desktop
- While watching · Paused · desktop
- Window · Live · desktop
- Window · Local preview · desktop
- Window · Badge only · desktop
- Window · Paused · desktop
- Broadcast · Choose source · compact
- Broadcast · Screen · compact
- Broadcast · Window · compact
- Broadcast · Live · compact
- Broadcast · Local preview · compact
- Broadcast · Badge only · compact
- Broadcast · Paused · compact
- Broadcast · Change source · compact
- Broadcast · Source lost · compact
- Broadcast · Browsing · compact
- Broadcast · Stopped · compact
- Broadcast · Also watching · compact
- While watching · Choose source · compact
- While watching · Screen · compact
- While watching · Paused · compact
- Window · Live · compact
- Window · Local preview · compact
- Window · Badge only · compact
- Window · Paused · compact

### Chat and voice → Watching · #185

- Watch · Mina · desktop
- Watch · People hidden · desktop
- Watch · Room chat · desktop
- Watch · Wider chat · desktop
- Watch · Browse with chat · desktop
- Watch · Browse without chat · desktop
- Watch · Two shares · desktop
- Watch · Three shares · desktop
- Watch · Focus Mina · desktop
- Watch · Focus Owen · desktop
- Watch · Focus and chat · desktop
- Watch · Grid and chat · desktop
- Watch · Focus without people · desktop
- Watch · Sound · desktop
- Watch · Mina paused · desktop
- Watch · Pop out · desktop
- Watch · Mina · compact
- Watch · People hidden · compact
- Watch · Room chat · compact
- Watch · Browse with chat · compact
- Watch · Browse without chat · compact
- Watch · Two shares · compact
- Watch · Three shares · compact
- Watch · Focus Mina · compact
- Watch · Focus Owen · compact
- Watch · Focus and chat · compact
- Watch · Grid and chat · compact
- Watch · Focus without people · compact
- Watch · Sound · compact
- Watch · Mina paused · compact
- Watch · Pop out · compact

### Chat and voice → Cinema · #185

- Cinema · Mina · desktop
- Cinema · From chat · desktop
- Cinema · Grid · desktop
- Cinema · Focus · desktop
- Cinema · Owen · desktop
- Fullscreen · Mina · desktop
- Fullscreen · From focus · desktop
- Cinema · From focus and chat · desktop
- Cinema · From grid and chat · desktop
- Cinema · From hidden strip · desktop
- Cinema · From focus without people · desktop
- Cinema · From wider chat · desktop
- Cinema · Three shares · desktop
- Cinema · Mina · compact
- Cinema · From chat · compact
- Cinema · Grid · compact
- Cinema · Focus · compact
- Cinema · Owen · compact
- Fullscreen · Mina · compact
- Fullscreen · From focus · compact
- Cinema · From focus and chat · compact
- Cinema · From grid and chat · compact
- Cinema · From hidden strip · compact
- Cinema · From focus without people · compact
- Cinema · Three shares · compact

### Chat and voice → Compact navigation · #181

- Channels · Workspace · Welcome · compact
- Channels · Enter · Room chat · compact
- Channels · Enter · Draft · compact
- Channels · Return · General · compact
- Channels · Room chat · Browse elsewhere · compact
- Channels · Return · Another room · compact
- Channels · Room chat · Draft · compact
- Channels · Watch · Mina · compact
- Channels · Watch · Room chat · compact
- Channels · Watch · Browse with chat · compact
- Channels · Watch · Browse without chat · compact
- Channels · Broadcast · Live · compact
- Channels · Broadcast · Badge only · compact
- Channels · Broadcast · Browsing · compact
- Channels · Controls · Mic off · compact
- Channels · Controls · Deafened · compact
- Channels · Watch · Two shares · compact
- Channels · Watch · Focus Mina · compact

### Chat and voice → Larger interface · #181

- 125% · People · Larger group · compact
- 125% · Broadcast · Badge only · compact
- 125% · Watch · Room chat · compact
- 125% · Search · Filters · compact
- 125% · Broadcast · Browsing · compact
- 125% · Members · In voice · compact

### Interaction plan → Workspace redesign · #181

- The workspace
- Join and return
- People in the room
- One right panel
- Search across chats
- Controls at rest
- Share privately
- Watch together
