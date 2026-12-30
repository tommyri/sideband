# Chat and voice overview · Approved desktop design

Open [Sideband workspace](../Sideband%20workspace.figcraft) at **Walkthrough index → Everyday review → Start here · Chat and voice** and present **Chat and voice overview**. Select **Desktop** or **Compact** beside a walkthrough. **H** returns to the menu. **D** and **C** switch between matching 1440 × 900 and 760 × 600 examples. Use **Interaction plan** on the menu to open **Interaction plan → Everyday behavior → Everyday interactions**.

All screens use sample data. Each path shows specific decisions, with some surrounding controls present for context. Navigation between examples simulates typing, network events, voice, settings, and publishing. No messages are sent, no audio is captured and no server changes are made. The review keys are prototype shortcuts.

## Suggested walkthrough

1. **Chat and friends.** Compare **Together · Night Shift** at both sizes. Choose a recent channel or open Green Room chat. Opening a room leaves voice off. On Welcome press **Q** to see the quiet server, then **Q** again to return. From Green Room choose **Join voice**, press **W** for **Together · In a call**, then open **#general**. Select the room name in the voice bar to return to the room’s chat. Welcome uses only recent visible channel messages and room membership the viewer can see. Omit private conversations and suppress previews while sharing. Press **N** for a first conversation. When no messages are available, the rows invite the member to chat in visible text channels. Press **P** to see the overview below the published content, preserving its order and shortcuts.
2. **Switch voice.** Check which room is open and which room can hear you. Choose **Switch voice to Backstage**. For an ordinary join, start from Welcome and open Green Room chat. Choose **Join voice**. The room’s chat stays in the main area. Select Alex in Channels to simulate speech, or mute and unmute using the dock. **S** from Voice activation opens the switch example. Before joining, **L** shows listen-only permissions and **K** shows a missing push-to-talk key. In the latter, join silently, choose **Set up key**, select the field twice to simulate Mouse 4, then **Apply**.
3. **Resume a draft.** Choose **Join voice** with text in the composer. The draft stays in the message box. Choose **Send**. On desktop, **People with a draft waiting** shows **Resume draft**, which opens the chat beside the people. Check that only one set of call controls remains visible.
4. **Interrupted call.** Press **Right Arrow** to lose the connection, again to restore chat and again for manual rejoin. Compare **Rejoin voice** with **Dismiss**. Try sending the reply while voice waits. For an automatic return press **A** while retrying. Leave during the retry to cancel. The example starts muted.
5. **Compact controls.** Compare compact with **125%** using **Z**. At 125% the logical viewport measures 608 × 480. Select the room name or press **F** to show the full name. Press **Escape** to return. Check Send and Leave voice at the right edge.
6. **Keyboard and search.** From general press **Tab** and **Enter** to focus the message box. Select the field or press **Enter** to insert the sample greeting, then **Send**. Try Search, select the search field for the example query and open the result. Compare the server label in a direct message using the interaction plan.
7. **Settings and administration.** Toggle **Desktop notifications**, then save or close to try the discard decision. In **Display**, switch message spacing. In **Startup**, choose Home or Night Shift. Open **Administration** and use the section picker in compact mode. Compare **Members** with **Welcome page**, preview the greeting, then return to edit or simulate publishing. Administration groups only the tools a member may use.
8. **First visit.** Check the server, review the verified destination, toggle the remembered profile and join. On the profile step, **Z** compares 125% with compact. From Welcome go to **#general** and send the sample greeting.

## Review criteria

- Can a guest identify which friends are together, open chat and predict the microphone state before joining?
- Can a caller identify who will hear them and where a draft will go without opening a second panel?
- Does the interruption make it clear whether to wait, rejoin or send a message?
- Is the difference between automatic saving, Apply, Save changes and Publish clear at the point of action?

## Replay

The shared workspace already contains these approved sections. To replay from a base that predates them, run `python3 -B docs/design/replay/everyday.py --check` at the repository root to validate links and text bounds in memory. Then run with `--approve` in place of `--check` to place the sections and their flows on the themed pages. Keep existing review threads and never merge workspace binaries.

[chat-first-windows.py](chat-first-windows.py) redrew these sections on 2026-12-30: room chat first after joining, and Channels beside the conversation in every compact frame. If you replay everyday.py on an older base, run that script after it.

## Frame index

Each heading gives the page and section. The two Welcome variants use the same desktop and compact spacing as Night Shift.

### Walkthrough index → Everyday review

- Start here · Chat and voice

### Chat and voice → Together · #181

- Together · Night Shift · desktop
- Together · Night Shift · compact
- Together · Quiet server · desktop
- Together · Quiet server · compact
- Together · In a call · desktop
- Together · In a call · compact
- Together · First conversation · desktop
- Together · First conversation · compact
- Together · Published introduction · desktop
- Together · Published introduction · compact

### Chat and voice → Enter and switch · #171

- Read Green Room · desktop
- Read Green Room · compact
- Read Backstage · desktop
- Read Backstage · compact
- Switch from Green Room · desktop
- Switch from Green Room · compact
- No key yet · desktop
- No key yet · compact
- Before joining · Listen only · desktop
- Before joining · Listen only · compact
- Voice activation · desktop
- Voice activation · compact
- Transmitting · desktop
- Transmitting · compact
- Muted · desktop
- Muted · compact
- Now in Backstage · desktop
- Now in Backstage · compact
- Joined silently · desktop
- Joined silently · compact
- Set up later · desktop
- Set up later · compact
- Push-to-talk ready · desktop
- Push-to-talk ready · compact
- Listen only · desktop
- Listen only · compact

### Chat and voice → Return to a draft · #181

- Typing in Green Room · desktop
- Typing in Green Room · compact
- Draft waiting · desktop
- Draft waiting · compact
- Resume message · desktop
- Resume message · compact
- Message sent · desktop
- Message sent · compact
- Room chat open · desktop
- Room chat open · compact

### Chat and voice → Call recovery · #203

- Reply in progress · desktop
- Reply in progress · compact
- Network lost · desktop
- Network lost · compact
- Voice retry · desktop
- Voice retry · compact
- Manual rejoin · desktop
- Manual rejoin · compact
- Back in voice · desktop
- Back in voice · compact
- Return cancelled · desktop
- Return cancelled · compact
- Reply delivered · desktop
- Reply delivered · compact
- Sent without voice · desktop
- Sent without voice · compact
- Sent while rejoining · desktop
- Sent while rejoining · compact
- Sent before rejoining · desktop
- Sent before rejoining · compact
- Sent before outage · desktop
- Sent before outage · compact

### Chat and voice → Compact controls · #173

- Long room · Reply · desktop
- Long room · Reply · compact
- Long room · Sent · desktop
- Long room · Sent · compact
- Long room · Reply · 125%
- Full name on focus · 125%
- Long room · Sent · 125%

### Chat and voice → Navigation · #209

- Read general · desktop
- Read general · compact
- Skip to composer · desktop
- Skip to composer · compact
- Write in general · desktop
- Write in general · compact
- First hello · desktop
- First hello · compact
- Hello sent · desktop
- Hello sent · compact
- Mina on Night Shift · desktop
- Mina on Night Shift · compact
- Read music · desktop
- Read music · compact
- General while talking · desktop
- General while talking · compact
- Music while talking · desktop
- Music while talking · compact
- Mina while talking · desktop
- Mina while talking · compact
- Find messages · desktop
- Find messages · compact
- Search for ridge · desktop
- Search for ridge · compact

### Chat and voice → People in voice

- People in voice · desktop
- People in voice · compact
- People with a draft waiting · desktop
- People with a draft waiting · compact
- Chat icon on hover · desktop
- Chat icon on hover · compact

### Chat and voice → New messages line

- New messages · desktop
- New messages · compact
- New messages · seen · desktop
- New messages · seen · compact

### Chat and voice → Small windows

- Channels collapsed · compact
- Channels · 380 × 600
- Read general · 380 × 600
- Green Room chat · 380 × 600
- People in voice · 380 × 600
- Watch with chat · 380 × 600
- Settings · 380 × 600
- Server administration · 380 × 600
- Set up key · 380 × 600

### Settings → Save and apply · #169

- Notifications · Saved settings · desktop
- Notifications · Saved settings · compact
- Notifications · Edited · desktop
- Notifications · Edited · compact
- Keep or discard · desktop
- Keep or discard · compact
- Notifications · Changes saved · desktop
- Notifications · Changes saved · compact
- Display · Comfortable layout · desktop
- Display · Comfortable layout · compact
- Display · Compact layout · desktop
- Display · Compact layout · compact
- Audio devices · desktop
- Audio devices · compact
- Choose a shortcut · desktop
- Choose a shortcut · compact
- Capture a key · desktop
- Capture a key · compact
- Apply Mouse 4 · desktop
- Apply Mouse 4 · compact
- Startup · Home · desktop
- Startup · Home · compact
- Startup · Night Shift · desktop
- Startup · Night Shift · compact

### Server administration → Find a section · #169

- Community settings · desktop
- Community settings · compact
- Access · Members · desktop
- Access · Members · compact
- Edit Welcome · desktop
- Edit Welcome · compact
- Review before publishing · desktop
- Review before publishing · compact
- Published Welcome · desktop
- Published Welcome · compact
- Administration sections · compact

### Join a server → First message · #203

- Check invitation · desktop
- Check invitation · compact
- Choose profile · desktop
- Choose profile · compact
- Profile remembered · desktop
- Profile remembered · compact
- Choose profile · 125%
- Profile remembered · 125%

### Interaction plan → Everyday behavior

- Everyday interactions
