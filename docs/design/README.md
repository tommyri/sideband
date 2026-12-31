# Design notes

## What the workspace holds

The [Sideband workspace](Sideband%20workspace.figcraft) shows the finished design in three parts:

- **Design system** has the tokens, components and their states.
- **Interaction plan** has the rules: behavior, keyboard, focus, recovery and limits.
- **Scenes** on the other pages show what the app looks like, one or a few per area. They don't show every state.

A design that isn't built yet has every scenario. When it is built, a few scenes stay and the rest go. [After a design is built](#after-a-design-is-built)

Until 2026-12-30 the file held every scenario. That version is commit `b3b8308`. Its [design guide](https://github.com/tommyri/sideband/blob/b3b83084f5130d79e97a1134e4552e8d935b9883/docs/design/README.md) lists each section and walkthrough, with approval dates and the places where the app and a frame differ. If an issue, task, note or replay script names a section or frame that isn't in the workspace, look there.

```sh
git show b3b8308:"docs/design/Sideband workspace.figcraft" > "$(mktemp -d)/Every scenario.figcraft"
```

## Implementing a design

1. Find the approved frames in the FigCraft workspace. A design that isn't built yet has every scenario. Check **Design system** for the components and tokens and **Interaction plan** for behavior such as keyboard focus and navigation.
2. If the design leaves a user-facing decision open, or you see an opportunity to improve it, tell the maintainer which screen or state is affected, what you propose and why. Wait for explicit confirmation before changing that part of the design or app.
3. To change something that is built, draw the scenarios it affects on a [draft page](#one-workspace-file-and-draft-pages) and get them approved. The app shows the states that the workspace leaves out. If a shared component changes, update its definition and check its instances. [Updating the design](#updating-the-design)
4. Implement the approved design, including its copy, actions, layout and states. Compare the running app with the frames at the designed window sizes and exercise the affected interactions. If this reveals another design decision, bring it back to the maintainer.
5. When the implementation lands, reduce the design to its scenes.

### After a design is built

1. Put every rule that only a frame shows, such as a limit, a time or the words of an error, on **Interaction plan**. Put new components and their states on **Design system**.
2. Keep the scene that shows the feature best at 1440 × 900. Add another only when the layout is different, such as at 760 × 600, 380 × 600 or 125%, or when it is a different view. Hover, focus, loading, errors, light theme and small variations go, unless one of them is the point.
3. Replace the scene of an older design that this one changed. Keep no archive.
4. Remove the other frames, and the links and flows that led to them. Name the last commit with every scenario in the pull request, so that it can be found again.
5. Update the table below.

The maintainer sees which scenes stay before the pull request merges.

## Desktop prototypes

Open the [editable Sideband workspace](Sideband%20workspace.figcraft) in FigCraft. In **File → Pages** on the left, click an area. Expand a section under **Layers**, select a frame and press **Shift+2** to zoom to it. From GitHub, download the raw file and open it locally.

Section names keep the issue number of the work that drew them. All screens use sample data. Some scenes link to each other, so **Present** works between them, but most walkthroughs are only in the version with every scenario. Older scenes can have an earlier channel list and call controls around the part they show. **Chat and voice → Together · #181**, **Navigation · #209**, **Enter and switch · #171** and **People in voice** have the current ones. Where a scene and the app differ, the app is right.

| Page and area | Sections |
|---|---|
| Chat and voice · Workspace | **Together · #181**, **Navigation · #209**, **New messages line**, **Display in chat · #155**, **Small windows** |
| Chat and voice · Voice | **Enter and switch · #171**, **People in voice**, **Return to a draft · #181**, **Call recovery · #203**, **Compact controls · #173**, **Join your first room · #311**, **Cancelled or failed · #311**, **Other voice messages · #311**, **Updates during voice · #169**, **People · #181**, **Participant cards · #176** |
| Chat and voice · Screen sharing | **Broadcast · #184**, **Share details · #197, #198**, **Video checks · #198, #200**, **Watching · #185**, **Cinema · #185**, **Room sound · #210**, **Mini player sound · #210**, **Fullscreen sound · #210**, **Pop out sound · #210**, **First picture · #197** |
| Chat and voice · Channels and people | **Channel list · #168, #170, #180**, **Arrange channels · #213**, **Room settings access · #168**, **Room settings and delegation · #63**, **Invite-only rooms · #64**, **Members · #175**, **Search · #182**, **Larger profile pictures · desktop**, **Inbox · #209**, **Message yourself · desktop**, **Message yourself · compact**, **Server home · Switch now · #60** |
| Chat and voice · Messages | **Inline emoji · #157**, **Emoji suggestions · #309 · dark**, **Emoji picker · #99**, **Custom emoji · #78**, **Reactions · #79**, **GIF draft · #211**, **Chat attachments · #112**, **While waiting · #83**, **Text timeouts · #83** |
| Chat and voice · Links | **Weekend plans · #204**, **Posts and articles · #204**, **Preview controls · #204**, **Link card details · #219**, **Media previews · dark · #223**, **Media previews · light · #223**, **Places, code and event times · dark · #224**, **Game previews · dark · #222**, **Link image viewer · #218** |
| Chat and voice · Cards and apps | **Cards in chat · #89**, **Card states · #89**, **Poster in a card · #89**, **Group and follow · #238**, **Follow without a card · #238**, **Apps outside voice · #244**, **App stopped · #239**, **Sealed data in apps · #243**, **Krillion day · #246**, **Krillion on compact screens · #246**, **Apps in voice rooms · #244**, **Krillion looks back · #246**, **Krillion looks back on compact screens · #246** |
| Join a server · Server home | **Server home · Saved servers · #60**, **Server home · Manage server · #60**, **Server home · Small window · #60**, **Server home · First and second profiles · #60, #206**, **Server home · Startup · #193** |
| Join a server · Invitations | **Install and return · #207**, **Invitation wording · #187**, **First message · #203**, **First profile · #205**, **Server access · #188, #189**, **First visit by address · #204**, **Connection stopped · #204**, **Connection help · #208** |
| Join a server · Your stats | **Your stats · desktop**, **Your stats · compact**, **Half-year review · desktop**, **Half-year review · compact**, **Year in review · desktop** |
| Settings · Settings | **Save and apply · #169**, **Display · #155**, **Link previews · #204**, **Privacy · Your stats · desktop**, **Topics you follow · #238**, **Updates during voice · #169**, **Release history · #169**, **Closing the window · desktop**, **Settings were reset · #273 · desktop** |
| Settings · Audio | **Audio · #205**, **One shortcut · #201**, **Live mic level · #205**, **Headset check · #206** |
| Settings · Profiles | **Local profiles · #206**, **Remove a profile · #206**, **Sync and stored copies · #207**, **Profile photo · #203**, **Back up a profile · #67** |
| Settings · Support | **Report a problem · Time range · #288 · desktop**, **Diagnostics · Storage · #288** |
| Server administration · Community | **Find a section · #169**, **Registration · #188, #189**, **Form rows · #173** |
| Server administration · Access and channels | **Members · #208**, **Roles · #208**, **Channels · #208**, **Organize channels · #180** |
| Server administration · Content | **Custom emoji · #78**, **Upload storage · #98**, **File retention · #97** |
| Server administration · Apps and webhooks | **Preview a card · #89**, **A group is waiting · #238**, **Apps page · #87** |
| Server administration · Offline | **Edits while offline · #267 · desktop**, **Changed while offline · #267 · desktop** |
| Profiles, sync and recovery · Recovery | **When a sync server is offline**, **Backup transfer · #47** |
| Device pairing · Pairing | **Add a computer · #47, #52**, **Phone pairing concept** |

See **Chat and voice → Share details · #197, #198 → Share details · Idle · desktop** for a live share with no viewers. **Interaction plan → Idle sharing · #197, #198 → When nobody is watching** covers the transitions to Measuring… and live metrics. [The approved walkthrough](https://github.com/tommyri/sideband/blob/1149bdd50ccabf557663119444965bf7fe11d603/docs/design/Sideband%20workspace.figcraft) has all three states.

These designs are approved or explored but not built, so every scenario is there:

| Section | What is left |
|---|---|
| Chat and voice · Apps in voice rooms · #244 | Approved on 2026-12-28. Voice rooms for apps aren't built. Present **Apps in voice rooms** and use Left and Right for the scenes. See **Interaction plan → Apps draw anything · #244**. |
| Chat and voice · Krillion looks back · #246 | Approved on 2026-12-29. It adds **Week** and **Trophies** beside **Depth** and **Catch**. Present **Krillion looks back** and use Left and Right for the scenes. See **Interaction plan → Krillion looks back · #246**. |
| Device pairing · Phone pairing concept | An exploration. Present **Explore phone linking**. |

The app's New message dialog still has its earlier checkbox layout instead of **Message yourself · New message · desktop**.

### Usability scenarios

The **Invitations and interrupted calls** board on **Interaction plan** has the expected behavior and prompts for an observer. Try these in the app:

- **Invite a friend and see if they can send you a message.** Watch whether the guest reaches Welcome and sends a first message without asking for missing information.
- **Can anyone hear you? Has your reply been sent?** Ask when the connection drops, when chat returns and when the voice bar changes. **Chat and voice → Call recovery · #203** shows the first and the last of these.
- **Could someone recover tomorrow?** Let someone save a backup and its key, then hide the screen and ask what they would look for if the computer were gone. Listen for both the file and the words, kept in separate places.

For the compact layout, the desktop browser test exercises Send, Leave voice and keyboard focus with a long room name and a two-line reply. [Run the compact browser test](../../apps/desktop/README.md#compact-call-browser-test)

### Updating the design

Edit shared variables, text styles and main components on **Design system**, then review their instances in the affected flows. Record changed values or usage in [DESIGN.md](../../DESIGN.md) and interaction changes on **Interaction plan**.

#### Export a frame for review

Use the [workspace](Sideband%20workspace.figcraft) for design reviews. In documentation and test plans, give the page, section and frame name. Keep review exports out of Git. Before the final release, choose a small set of screenshots that show the finished app.

To export **Chat and voice → Watching · #185 → Watch · Room chat · desktop**, run this example from the repository root with FigCraft CLI 0.18.1. Replace the page and frame names as needed. If several frames share a name, pass the node ID to `--node`.

```sh
workspace="docs/design/Sideband workspace.figcraft"
preview_dir=$(mktemp -d)
figcraft-cli export "$workspace" --page 'Chat and voice' --node 'Watch · Room chat · desktop' -o "$preview_dir/viewer.png"
```

The Welcome artwork on Server home ships with the app. To refresh it after a design change, run this command from the repository root.

```sh
figcraft-cli export "docs/design/Sideband workspace.figcraft" --page 'Join a server' --node 625237 --scale 2 -o apps/desktop/src/assets/home-welcome.png
```

### One workspace file and draft pages

Keep every design in `Sideband workspace.figcraft`. Do not add a second `.figcraft` file or a copy of the workspace. Work the maintainer has not approved yet goes on a temporary page at the end of the page list, named `Drafts · <topic> (#issues)`. Name each section on it after the page it will move to, such as **→ Chat and voice · Emoji picker · #99**, and define new components on the draft page itself, so the themed pages stay unchanged until approval.

When the maintainer approves, move the sections to their themed pages, the components to **Design system** and the entries to **Interaction plan**. Then update this guide and delete the draft page. They keep every scenario until the design is built. [After a design is built](#after-a-design-is-built) Delete a draft page that is abandoned too. While a draft page exists, list it in the **Editor page** table above.

A draft shows every scenario that needs a decision or has to be built. Agents draw the drafts and the maintainer reviews them. Each draft page is built by a replay script in `docs/design/replay/`, which adds its page to whatever the workspace file currently holds. Older scripts expect the version with every scenario, because they copy parts of it. Git cannot merge two versions of the workspace file, even when they changed different pages. When a design branch meets a workspace file that changed on `main`, take the file from `main` and run the branch's replay script on it; never resolve the conflict by keeping one side. Afterwards, check with `figcraft-cli info` that every other page has the same node counts as on `main`. A change made by hand in FigCraft is lost on the next replay, so put it in the script first.

When asking the maintainer to review, open the branch's workspace file for them (`open -a FigCraft "<worktree>/docs/design/Sideband workspace.figcraft"`); the copy in the main checkout has the same name and no draft page. Also give its full path and the page, section and frame name of each state. Ask about a state only once it is drawn.

### Connect FigCraft to Codex over MCP

FigCraft CLI 0.18.1 includes a headless MCP server. On macOS, unzip the `figcraft-cli-0.18.1-macos-universal.zip` release asset and put `figcraft-cli` in a permanent directory on your `PATH`. You can also build the CLI from the tagged FigCraft source with `cargo build --release -p figcraft-cli`. [FigCraft 0.18.1 release](https://github.com/storytold/figcraft/releases/tag/v0.18.1) · [Upstream MCP guide](https://github.com/storytold/figcraft/blob/v0.18.1/docs/mcp.md)

Run these commands from the Sideband repository root. Codex records the absolute executable path and starts FigCraft over standard input and output. The write root lets the tools open and save the workspace under `docs/design`. For a read-only review, use `--automation-read-root` in the same command.

```sh
figcraft-cli --version
codex mcp add sideband-design -- "$(command -v figcraft-cli)" mcp \
  --automation-write-root "$PWD/docs/design"
codex mcp get sideband-design
```

Use this request in a new Codex chat for the checkout.

> Use the sideband-design MCP server to open `docs/design/Sideband workspace.figcraft` by absolute path with `open_file`. Call `inspect_document` with `{"depth":0,"fields":["name","type"]}` and report the document name and pages.

The result should be **Sideband — workspace design**, with **Chat and voice** and **Join a server** at the top of Pages. A new headless session starts with an untitled file, so open the repository file at the start of each session. Before saving, select the editor page reviewers should see when they open the file.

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
