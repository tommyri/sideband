# Compare server layouts

Open [Sideband workspace](../Sideband%20workspace.figcraft) → **Join a server → Present → Home · Your servers**. Cards open first. Sideband remembers the last layout on this computer. To compare from the same starting point, open **Walkthrough index → Present → Compare server layouts** and click a preview. The layout buttons on Home preserve the current state. In Present, **L** jumps to the list, **C** to cards and **B** back to the comparison. Escape closes a menu or dialog.

## Try the same tasks in each layout

1. On **Friday Games**, open the **Tommy** default and choose **Studio**. The connection still reads **Connected as @riska**. Compare both layouts at this point. Choose **Switch…** and try **Cancel**. Then confirm **Switch to @studio**. Night Shift stays connected. Switch back to Tommy to see that Studio remains the default.
2. Choose **⋯ → Disconnect** on Friday Games, then **Connect**. Studio signs in. Change the default to **Ask each time**, disconnect again and connect for one visit as Tommy. The next connection still asks.
3. Return to the comparison and enter either preview again for each new example. Try **⋯** on Friday Games to rename the server locally, inspect removal or change startup. Select the name field to try Friday Club. **On startup → Change…** remembers a server and account on this computer. Choose **Show Home** to turn it off.
4. Try **Connect** on Norwegian CS with its one account, or on Work with **Ask each time**. A server with only one account shows the profile without a picker. Choose **Open** on Friday Games, then the Sideband mark to return Home.
5. From **First launch**, choose **Join a server**, select the invitation field, find Friday Games and join. Return **Home** from Welcome. Open **Your profiles → Create profile**, select the name field and create Studio. Close the dialog, then use **⋯ → Join with another profile…**. Select the invitation field for a fresh invitation. After joining, try **Switch…**. Creating a separate profile leaves Tommy connected.
6. Use **Small window** to compare 760 × 600 with the main 1280 × 800 examples. Try the default, switch and management controls on Friday Games.

These are linked review scenarios with example data. Friday Games has the full default and switch loop. Secondary examples and small-window results demonstrate individual decisions. Other controls, including chat, backup and device linking, provide context. The earlier **Drafts · Profile switching (#60, #206)** remains available for comparison. The approved Home takes over the server choices from its **Settings · Next connection** section.

To replay on a workspace that predates this change, run `python3 -B docs/design/replay/server-home.py --approve` from the repository root. The script builds the draft, checks that every state is reachable, moves the sections onto the pages below and removes the temporary page. Omit `--approve` to review the draft before promotion. Preserve the independent profile switching exploration when replaying both changes.

## Frame index

Each heading gives the page and section. Select a frame in Layers and press **Shift+2** to inspect it.

### Walkthrough index → Server home · #60

- Compare server layouts

### Interaction plan → Server home · #60, #193, #206

- Home and profile choices

### Join a server → Server home · Saved servers · #60

| Compact list | Server cards |
| --- | --- |
| List · Home | Cards · Home |
| List · Studio next | Cards · Studio next |
| List · Studio now | Cards · Studio now |
| List · Studio now and next | Cards · Studio now and next |
| List · Tommy · Ask next | Cards · Tommy · Ask next |
| List · Studio · Ask next | Cards · Studio · Ask next |
| List · Offline · Tommy | Cards · Offline · Tommy |
| List · Offline · Studio | Cards · Offline · Studio |
| List · Offline · Ask | Cards · Offline · Ask |
| List · Choose for this visit | Cards · Choose for this visit |

### Join a server → Server home · Default profile · #60

| Compact list | Server cards |
| --- | --- |
| List · Default · Home | Cards · Default · Home |
| List · Default · Studio next | Cards · Default · Studio next |
| List · Default · Studio now | Cards · Default · Studio now |
| List · Default · Studio now and next | Cards · Default · Studio now and next |
| List · Default · Tommy · Ask next | Cards · Default · Tommy · Ask next |
| List · Default · Studio · Ask next | Cards · Default · Studio · Ask next |
| List · Default · Offline · Tommy | Cards · Default · Offline · Tommy |
| List · Default · Offline · Studio | Cards · Default · Offline · Studio |
| List · Default · Offline · Ask | Cards · Default · Offline · Ask |

### Chat and voice → Server home · Switch now · #60

| Compact list | Server cards |
| --- | --- |
| List · Switch · Home | Cards · Switch · Home |
| List · Switch · Studio next | Cards · Switch · Studio next |
| List · Switch · Studio now | Cards · Switch · Studio now |
| List · Switch · Studio now and next | Cards · Switch · Studio now and next |
| List · Switch · Tommy · Ask next | Cards · Switch · Tommy · Ask next |
| List · Switch · Studio · Ask next | Cards · Switch · Studio · Ask next |

### Join a server → Server home · Manage server · #60

| Compact list | Server cards |
| --- | --- |
| List · Manage · Home | Cards · Manage · Home |
| List · Manage · Studio next | Cards · Manage · Studio next |
| List · Manage · Studio now | Cards · Manage · Studio now |
| List · Manage · Studio now and next | Cards · Manage · Studio now and next |
| List · Manage · Tommy · Ask next | Cards · Manage · Tommy · Ask next |
| List · Manage · Studio · Ask next | Cards · Manage · Studio · Ask next |
| List · Manage · Offline · Tommy | Cards · Manage · Offline · Tommy |
| List · Manage · Offline · Studio | Cards · Manage · Offline · Studio |
| List · Manage · Offline · Ask | Cards · Manage · Offline · Ask |

### Chat and voice → Server home · Return home · #60

| Compact list | Server cards |
| --- | --- |
| List · Open · Home | Cards · Open · Home |
| List · Open · Studio next | Cards · Open · Studio next |
| List · Open · Studio now | Cards · Open · Studio now |
| List · Open · Studio now and next | Cards · Open · Studio now and next |
| List · Open · Tommy · Ask next | Cards · Open · Tommy · Ask next |
| List · Open · Studio · Ask next | Cards · Open · Studio · Ask next |
| List · Your profiles | Cards · Your profiles |

### Join a server → Server home · Local server changes · #60

| Compact list | Server cards |
| --- | --- |
| List · Renamed | Cards · Renamed |
| List · Manage · Renamed | Cards · Manage · Renamed |
| List · Rename | Cards · Rename |
| List · Name saved | Cards · Name saved |
| List · New name | Cards · New name |
| List · Remove Friday Games | Cards · Remove Friday Games |
| List · Removed | Cards · Removed |

### Join a server → Server home · Startup · #193

| Compact list | Server cards |
| --- | --- |
| List · On startup | Cards · On startup |
| List · Start · Friday Games · Tommy | Cards · Start · Friday Games · Tommy |
| List · On startup · Start · Friday Games · Tommy | Cards · On startup · Start · Friday Games · Tommy |
| List · Start · Friday Games · Studio | Cards · Start · Friday Games · Studio |
| List · On startup · Start · Friday Games · Studio | Cards · On startup · Start · Friday Games · Studio |
| List · Start · Night Shift · Studio | Cards · Start · Night Shift · Studio |
| List · On startup · Start · Night Shift · Studio | Cards · On startup · Start · Night Shift · Studio |
| List · Start · Norwegian CS · Tommy | Cards · Start · Norwegian CS · Tommy |
| List · On startup · Start · Norwegian CS · Tommy | Cards · On startup · Start · Norwegian CS · Tommy |
| List · Start · Work · Tommy | Cards · Start · Work · Tommy |
| List · On startup · Start · Work · Tommy | Cards · On startup · Start · Work · Tommy |
| List · Start · Work · Studio | Cards · Start · Work · Studio |
| List · On startup · Start · Work · Studio | Cards · On startup · Start · Work · Studio |

### Join a server → Server home · Small window · #60

| Compact list | Server cards |
| --- | --- |
| List · Small window | Cards · Small window |
| List · Default · Small | Cards · Default · Small |
| List · Manage · Small | Cards · Manage · Small |
| List · Switch · Small | Cards · Switch · Small |
| List · Small · Studio next | Cards · Small · Studio next |
| List · Small · Ask next | Cards · Small · Ask next |
| List · Small · Studio now | Cards · Small · Studio now |

### Join a server → Server home · First and second profiles · #60, #206

| Compact list | Server cards |
| --- | --- |
| List · First launch | Cards · First launch |
| List · First invitation | Cards · First invitation |
| List · Invitation entered | Cards · Invitation entered |
| List · First profile | Cards · First profile |
| List · One server | Cards · One server |
| List · Manage · One server | Cards · Manage · One server |
| List · Open · One server | Cards · Open · One server |
| List · One profile | Cards · One profile |
| List · Studio ready | Cards · Studio ready |
| List · Manage · Studio ready | Cards · Manage · Studio ready |
| List · Open · Studio ready | Cards · Open · Studio ready |
| List · Two profiles | Cards · Two profiles |
| List · Create Studio | Cards · Create Studio |
| List · Studio named | Cards · Studio named |
| List · Join as Studio | Cards · Join as Studio |
| List · New invitation | Cards · New invitation |
| List · Two accounts | Cards · Two accounts |
| List · Manage · Two accounts | Cards · Manage · Two accounts |
| List · Switch · Two accounts | Cards · Switch · Two accounts |
| List · Default · Two accounts | Cards · Default · Two accounts |
| List · First · Studio next | Cards · First · Studio next |
| List · First · Ask next | Cards · First · Ask next |
| List · First · Studio now | Cards · First · Studio now |
| List · Add server | Cards · Add server |
| List · Add example | Cards · Add example |

### Join a server → Server home · Other servers · #60

| Compact list | Server cards |
| --- | --- |
| List · Manage · Night Shift | Cards · Manage · Night Shift |
| List · Manage · Norwegian CS | Cards · Manage · Norwegian CS |
| List · Manage · Work | Cards · Manage · Work |
| List · Open · Night Shift | Cards · Open · Night Shift |
| List · Night offline | Cards · Night offline |
| List · Manage · Night offline | Cards · Manage · Night offline |
| List · CS connected | Cards · CS connected |
| List · Manage · CS connected | Cards · Manage · CS connected |
| List · Pick a Work profile | Cards · Pick a Work profile |
| List · Default · Work | Cards · Default · Work |
| List · Work default · Tommy | Cards · Work default · Tommy |
| List · Default · Work default · Tommy | Cards · Default · Work default · Tommy |
| List · Connect Work · Tommy | Cards · Connect Work · Tommy |
| List · Work as Tommy | Cards · Work as Tommy |
| List · Manage · Work as Tommy | Cards · Manage · Work as Tommy |
| List · Switch · Work as Tommy | Cards · Switch · Work as Tommy |
| List · Work default · Studio | Cards · Work default · Studio |
| List · Default · Work default · Studio | Cards · Default · Work default · Studio |
| List · Connect Work · Studio | Cards · Connect Work · Studio |
| List · Work as Studio | Cards · Work as Studio |
| List · Manage · Work as Studio | Cards · Manage · Work as Studio |
| List · Switch · Work as Studio | Cards · Switch · Work as Studio |
