# From a friend’s invitation to the next launch

**18 December 2026 · Current guest flow.** For a clean computer, measure
[installation and return](../../alpha-test-checklist.md#install-from-an-invitation)
separately from joining. Use the [single profile form](../tasks/T-205-first-profile.md#progress)
for both names. The [local headset check](../tasks/T-206-first-voice.md)
is optional. Only a listener can confirm a successful first conversation.

**17 December 2026 · Invitation and trust.** Use [clickable invitations](../tasks/T-203-invitation-links.md#figcraft-review)
and [automatic verification](../tasks/T-204-server-verification.md#figcraft-review)
for new guest trials. Record whether a friend reaches Welcome unaided.
The archived A/B prototypes, original scripts and historical action counts
below include manual fingerprint checks. Keep those results separate from
the new [installed checks](../../alpha-test-checklist.md#mac-and-windows--join-from-a-copied-server-invitation).

**16 December 2026 · Designs and interaction plans approved.** Start with the
invitation. Open the server’s Welcome page after joining. Let a member opt in
to returning there on this device. Neither path selects a channel or opens
the microphone.

- [T-192](../tasks/T-192-invitation-first.md) owns the invitation through
  the first delivered message and backup reminder.
- [T-193](../tasks/T-193-preferred-server.md) owns the optional startup
  preference, cancellation and recovery.
- [T-144](../tasks/T-144-invitation-first-trial.md) still tracks the
  [first-time guest comparison](#how-to-run-the-comparison). A new guest
  who leaves before sending may never see the backup reminder. Check that
  they understand recovery and can find backup later.

## FigCraft walkthroughs

Open [Sideband workspace.figcraft](../../design/Sideband%20workspace.figcraft)
on **Join a server**. Choose a flow
in **Prototype**. Use the controls inside each frame. Selecting a field
enters sample data. The presenter’s next-frame arrows bypass the rules.

| Try | Start here | What to do |
|---|---|---|
| A friend’s first visit | **Guest · Direct link** | Review the destination → Find server → Matches your invitation → enter a name → Continue → Join with profile → Welcome. |
| A verified domain | **Browser · Invitation** | Open Sideband → Find server → Verified domain. |
| A first visit by address | **Address · Entered** | Find server → Security details → Hide security details → Trust and continue. Cancel or Escape returns to the address. |
| A backup or several profiles | **Guest · Name** or **B · Choose profile** | At Name, choose I already have a profile. The archived B route demonstrates profile choice and backup. |
| The host’s side | **Host · Direct link** or **Host · Web link** | Copy link or Copy invitation. Choose the confirmation to follow the guest’s side. |
| Opt in and change your mind | **B · Server Welcome** or **Desktop · Welcome** → **Desktop · Off** | Check Connect to Night Shift when Sideband starts. Open Settings → Startup. Choose Friday Games and close. You stay on Night Shift. Reopen Settings and select **Choose manually** to turn it off. |
| Return to the server | **Launch · Connecting** | Wait 4.5 seconds for the sample success, or Cancel. The timer is for review. **Launch · Manual** shows the default without a preference. Try the settings icon there and close to stay disconnected. |
| Recovery | **Launch · Offline**, **Launch · Profile locked** or **Startup · Identity changed** | Retry after the outage or unlock. A changed identity offers Review change or Stay disconnected. No replacement is available. |
| No custom page | **Default · Welcome** → **Default · Off** or **Voice only · Welcome** → **Voice only · Off** | Compare the visible #general shortcut with a server offering only Channels. The Green Room chat icon opens messages. Its name explicitly joins voice. |
| Earlier ordering | **Archive · A · Profile first** → **A · Welcome** | Create or restore before pasting. Both routes use the same current Welcome and voice actions. |

The flows are scripted examples. Each start resets the example, including
the preferred server. Use **Launch · Connecting** to simulate reopening
after opting in. Other controls outside the walkthrough are illustrative.
No real profile, clipboard, audio, preference or server changes occur.

### Frame directory

For the original comparison on **Join a server**, expand **Archive · B · Invitation first · #144** or
**Archive · A · Profile first · #144** in **Layers**. The frame names begin
with the route letter and a middle dot, for example **B · Name entered**.
**Chat and voice**, **Settings** and **Interaction plan** contain the
other sections listed below. The numbers refer to local plan tasks.

| Route | Frames |
|---|---|
| A only | Welcome → Name → Name entered → Backup reminder → Paste invitation |
| Both | Paste invitation → Address ready → Check fingerprint → Match confirmed. Trust too early shows Comparison required. Optional overlays are Ports and Invitation help. |
| B only | Domain · Paste → Domain · Ready. After verification, Name → Name entered → Join Night Shift. Back from confirmation returns to Verified address. |
| A profile choice | Choose profile → Join Night Shift. Remember profile opens Join and remember. |
| B multiple profiles | Choose profile → Join with saved profile or Join with Studio. Back from the picker returns to Saved profiles · address. |
| Both | Join Night Shift or Join and remember → Server Welcome ↔ Auto-connect on. Welcome channels opens the drawer. B also has Another preference. |
| Conversation | First conversation → Write a message → Message sent. In B, Send first shows Backup reminder with the reply visible. Later or finishing backup shows Message sent. |
| B, existing profile | Existing profile → Link this computer → Pairing details → Compare phrase → Profile linked → Join after restore. Restore from backup opens Choose backup. |
| Both, restore | Choose backup → Enter recovery key → Restore profile → Profile restored. Recovery help returns to file selection. Continue reaches Paste invitation in A and Join after restore in B. |
| B, returning profile | Join after restore, Join with saved profile and Join with Studio each have a **· remember** state. Welcome after restore → Chat after restore → Write after restore → Message sent skips the new-profile prompt. |
| Both, save | Save backup → Recovery words → optional Words copied → Backup ready |
| Both, before sending | Channels before sending → Room chat before sending or Voice before sending |
| Both, after sending | Channels → Room chat or In voice. Leave voice keeps room chat open. Audio and Microphone check are overlays. |

| Section | Exact frame names or shared prefix and suffixes |
|---|---|
| Join a server · Host invitation · #192 | Host · Invitation, Host · Copied |
| Chat and voice · Default Welcome · #192 | **Default ·** Off, Night Shift. **Voice only ·** Off, Night Shift, Channels, Room chat, In voice. |
| Chat and voice · Welcome on launch · #193 | **Desktop ·** Off, Night Shift, Friday Games, General, Room chat, In voice. The first three show the current preference while still on Night Shift. |
| Settings · Startup · #193 | **Startup ·**, **Desktop settings ·** and **Disconnected settings ·** each have Off, Night Shift and Friday Games. The close action returns to the originating view. |
| Join a server · Preferred server · #193 | **Launch ·** Manual, Connecting, Cancelled, Offline, Trust changed, Profile locked, Compare, Verified, Preferred, Other, Stopped. |
| Interaction plan · Invitation trial · #144 | A and B · First conversation, B · Trust and recovery |
| Interaction plan · Welcome and startup · #192, #193 | Arrive on Welcome, Start with a preferred server |

### Revised prototype checks

The self-signed sample uses the same invitation, empty device, name,
server username, unchecked options and 760 × 600 viewport in both routes.
Count one sample field entry, toggle or button activation as one action.
A chooses Later before pasting. B offers backup after sending.

| Simulated milestone | A · Profile first | B · Invitation first |
|---|---:|---:|
| Reach the invitation field | 4 | 0 |
| Reach server Welcome | 10 | 7 |
| Submit the first message | 13 | 10 |

These are paths through the prototype links. Reading, comparing the
fingerprint, copying, network delay, delivery and two-way audio are
unmeasured. Opening #general is a separate action on both paths.

On 16 December the link check reached 128 interactive frames from 13 starts
across the themed pages. The four interaction boards are separate reading
material. The comparison stays available under **Archive · A · Profile first**.
The [replay script](../../design/replay/invitation-trial.py) replaces the
earlier trial and promotes the approved sections. Run
`python3 docs/design/replay/invitation-trial.py` at the repository root
against the pre-promotion workspace from `7c0fc56`. It leaves an already
promoted workspace alone.

## Implemented path on 16 December

Count each field entry or action once. A paste includes placing the cursor.
Checking the fingerprint counts as one checkbox action. The time to compare
the values, switching windows and host preparation are outside this count.
All runs kept the suggested username, Remember and automatic startup unchanged.

| Run | Welcome | First confirmed send | Peer-confirmed delivery |
|---|---:|---:|---|
| Chromium with simulated bridge, 760 × 600 | 7 | 10 simulated | Unmeasured |
| Chromium with simulated bridge, 1440 × 900 | 7 | 10 simulated | Unmeasured |
| Packaged macOS 27.0.1 debug build and isolated localhost server, 1440 × 900 | 7 | 10 persisted | Unmeasured |

The seven actions were paste, Find server, confirm the fingerprint match,
Trust this server, enter a name, Continue and Join with profile. Open #general,
type a greeting and press Enter brought the total to ten. The macOS check
used a real temporary profile. After quitting, reconnecting and explicitly
opening #general, the greeting was still present. These are scripted
observations. The [participant results](#participant-results) remain open.

## Simulated comparison

**Historical run · 14 December 2026.** The maintainer approved a prototype
and comparison that day. The original draft in `7c0fc56` opened chat
directly and used a separate voice preview. The decision to defer adoption
was superseded on 16 December. Keep these results separate from the revised
walkthrough above. The desktop baseline was
[T-143](../tasks/T-143-onboarding-transitions.md#verification) at `57ff993`.

The six routes below use the same 760 × 600 FigCraft controls, invite-only
Night Shift server, Tommy profile, suggested username, filled code, unchecked
Remember option, sample host fingerprint and greeting. One scripted path
per condition counts field activations and clicks from handoff. Voice
counts include opening Channels and previewing Green Room. The restore
case uses a sample backup with no existing membership in Night Shift.

| Scenario | A through Send | B through Send | A through Join voice | B through Join voice |
|---|---:|---:|---:|---:|
| Create, choose Later | 12 | 10 | 15 | 14 |
| Create, save the example backup | 15 | 10 | 18 | 17 |
| Restore, choose Later if offered | 13 | 13 | 16 | 17 |

In B the reminder follows Send, so both new-profile rows reach Send in
10 actions. Going straight to Channels while the reminder is visible
takes 13 actions through Join voice. The restore case still offers the
reminder in B. Check whether guests who just used a backup find it redundant.

The prototypes use one click for sample fields. **I already have a
profile** opens the file step directly and **Done** closes the backup
flow. These shortcuts account for the extra actions in the desktop
measurements below. Neither route exercises device pairing, native file
storage, a real certificate change, network delivery or audio.

The replay script at `7c0fc56` rebuilt only the original draft. A second run produced identical bytes. All 27,970 original
nodes and all nine original pages matched `57ff993`. The link check reached
35 frames per route and checked the six paths above. All six reached
the first reply in the FigCraft player. Both routes required an explicit
Join voice from preview. The B walkthrough also
covered trying Trust too early, cancelling and completing restore, saving
the sample backup, and joining voice with the reminder still visible.

## Baseline measurements

Six scripted passes through the desktop UI used the
[simulated bridge](../../../apps/desktop/e2e/connected-room.mjs) in Chromium,
one per path at each size. Each started with an empty installation, a copied Night
Shift invitation, an invite-only server with a new fingerprint, and voice
off. The test double simulated creation, saving and restoring using a
sample profile named Tommy. The guest kept the suggested username and
left Remember unchecked. The paste carried the host, port 5781, HTTPS
port 8443 and the code. No field needed retyping.

The most direct route through setup used **Later**.

| Milestone | Actions since previous milestone | Cumulative at 760 × 600 | Cumulative at 1440 × 900 |
|---|---|---:|---:|
| Reach invitation field | Get started, enter name, Continue, Later | 4 | 4 |
| Discover destination | Paste invitation, Find server | 6 | 6 |
| Approve fingerprint | Confirm match, Trust this server | 8 | 8 |
| Enter chat | Select Tommy, Join with profile | 10 | 10 |
| Submit first message | Compose, Send | 12 | 12 |
| Request voice | Open Channels if compact, preview Green Room, Join voice | 15 | 14 |

Count one field entry, paste, toggle or activation as one action. Exclude
reading, pointer movement, focus traversal, waiting and the host's work.
The script checked that paste sent nothing, discovery sent only the host
and ports, and no sign-in preceded explicit trust and join. No microphone
test preceded the message. Preview alone issued no voice join.

| Setup path | Actions before paste | Through Send, either size | Through Join voice, compact / wide |
|---|---:|---:|---:|
| Create, choose Later | 4 | 12 | 15 / 14 |
| Create, confirm a sample backup | 8 | 16 | 19 / 18 |
| Restore a sample profile with no prior memberships | 6 | 14 | 17 / 16 |

Saving replaced **Later** with **Save a backup → Save backup file →
I saved my key → Done → Close profile settings**. Restore used **I already
have a profile → Restore from backup → Choose backup file**, entering an
example key, then **Restore profile → Continue**. The file chooser and
storage were simulated. Real file handling and safekeeping take extra work.

The script cannot tell whether someone compared the full
fingerprint, whether a peer received a message or whether either person
heard the other. The installed T-143 check used a manually entered address
and a rejected code. It is separate evidence.

## Reference walkthrough

This is the historical profile-first reference for the measurements above.

In the [workspace](../../design/Sideband%20workspace.figcraft), open the
**Join a server** page. The archived guided setup’s **Later** leads to the general
address form. To exercise a complete paste in the reference prototype,
switch to **Archive · Guest · paste a whole invitation** there. The app measurements
above used a single uninterrupted journey.

| Section | Frames in order |
|---|---|
| Archive · First profile · guided setup | First profile · 1 · welcome → First profile · 2 · name your profile → First profile · 3 · keep it safe |
| Archive · Join from a copied invitation · #71 | Paste a server invitation → Invitation pasted · address ready → Invitation · confirm the fingerprint → Invitation · choose a guest profile → Invitation · join with the filled code. The optional checked state is **Invitation · remember a guest profile**. |
| Archive · After joining · first conversation and voice | Your first conversation → Write a first message → First message sent → Night Shift → Green Room → Your first voice call |

On **Interaction plan**, check **Join a server** for **Archive · New member entry
and recovery**, **Per-server profile choice · pairing and recovery** and
**Archive · Profile-first join**. Under **Chat and voice**, check **Invitations and
interrupted calls** and **Voice and keyboard states**. On **Profiles, sync
and recovery**, **Backup and recovery** contains **MacBook · profile backup**
and **Recovery · choose a backup**.

## Participant results

No first-time participants have run the comparison. No timing, completion
rate or mistake count can be inferred from the scripted passes.

| Outcome | Profile-first | Invitation-first |
|---|---:|---:|
| First-time participants | 0 | 0 |
| Unaided first messages / all assigned | unmeasured | unmeasured |
| Median seconds to first peer-confirmed message | unmeasured | unmeasured |
| Median seconds to first two-way voice | unmeasured | unmeasured |
| Help requests / prompts given | unmeasured | unmeasured |
| Trust mistakes / all assigned | unmeasured | unmeasured |
| Explicit voice joins / voice entries | unmeasured | unmeasured |
| Backups completed by follow-up / all assigned | unmeasured | unmeasured |

## How to run the comparison

Use separate groups of first-time guests. Randomly assign each guest
to one route before showing either. Give both groups the same host,
sample account details, invitation, trusted channel for the fingerprint,
760 × 600 viewport, input method and 15-minute session. Reset state between
sessions. Use **Archive · A · Profile first** and **B · Invitation first** for the
matched self-signed case. Keep other entry points and the startup choice
out of the timed exercise. Keep restore runs separate from new-profile runs. Use the same
medium for both groups. A clickable prototype can test navigation and
understanding. Collect delivery and audio times only with working peers.
The 15-minute follow-up is a proposed test condition. No sessions have
been scored.

For a simulated run, give the guest the following sample invitation.
Supply the matching fingerprint via a separate trusted channel when
requested. Do not include it in the invitation itself.

```text
Join Night Shift on Sideband
Open Sideband and paste this whole message. Already set up? Choose Add server first.
Server: nightshift.example
Advanced HTTPS port: 8443
Invite code: NIGHT-SHIFT
Expires: 23 Dec 2026 at 18:00 UTC
```

The host's sample fingerprint is
`6A92 1F07 B44E D093 8A6C F1D2 703E A41F D8A1 61CC 0927 E10D 516E 29C4 90FE 1A73`.

1. Start the clock when the host hands over the invitation. Ask the
   guest to send a greeting in **#general**, then talk to the host in
   **Green Room**. Do not suggest a path or tell them when to back up.
2. Log each request for help and each prompt given. Asking the host
   for the fingerprint is part of the task and counts as a trust check.
   Mark completion
   unaided only if the guest sends the message without guidance. Record
   the time when the host receives it and when each person has correctly
   repeated a phrase heard from the other. Measure both from handoff.
3. Note skipped comparisons or attempts to proceed without verification.
   Check a mismatched fingerprint separately after the timed run. Stop
   before submitting credentials on a mismatch. Record automatic voice
   entry as a failure even if the guest intended to join.
4. At 15 minutes from handoff, check whether the guest saved the sample
   file and kept the recovery words separately. In the prototype, record
   reaching **Backup ready** as simulated. Actual backup completion stays
   unmeasured. Ask how they would
   restore after losing the device. Never log actual keys or invite codes.
   Keep early exits and timeouts in the assigned count. Report missing
   follow-ups separately and leave unresolved outcomes unmeasured.

Use one row per guest. Record times in seconds and label any prototype
milestone as simulated. Keep simulated outcomes out of live medians.

| Guest ID | Route and medium | Unaided | Message | Two-way voice | Help requests / prompts | Trust mistakes | Explicit voice join | Backup at 15 min | Exit or blocker |
|---|---|---|---:|---:|---|---|---|---|---|

Report raw counts and denominators alongside medians for confirmed
events. Compare unaided completion, time to first delivered message,
trust mistakes and backup completion. Keep uncertainty explicit and
investigate any regressions. Both routes require trust before credentials
and an explicit voice join.

After the timed exercise, ask the guest to make Night Shift open next
time, then change their mind. Ask what opens, which profile signs in,
whether audio starts and whether another device changes. In FigCraft,
record predictions separately from the [installed restart checks](../tasks/T-193-preferred-server.md#acceptance-criteria).
