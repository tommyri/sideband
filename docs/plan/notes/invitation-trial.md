# Does starting with an invitation help a new member reach chat?

[T-144](../tasks/T-144-invitation-first-trial.md) · 14 December 2026 ·
Baseline [T-143](../tasks/T-143-onboarding-transitions.md#verification), `57ff993`

**Defer adoption.** In FigCraft, invitation-first took two fewer actions
to reach Send when a new guest chose Later and no fewer after a restore.
It removes the
welcome action and moves the backup decision past the first message.
A guest who leaves early might never see the reminder. Losing the only
device before making a backup could leave them unable to recover their
profile. We need first-time guest results to weigh that risk.

On 14 December 2026 the maintainer approved the prototype and comparison
only. Profile-first remains active. Keep the draft for the participant
trial and record a separate adoption decision before any implementation.

## FigCraft walkthroughs

Open [Sideband workspace.figcraft](../../design/Sideband%20workspace.figcraft)
on **Drafts · Invitation-first trial (#144)**. In **Prototype**, present
one flow per guest. Selecting a field supplies sample data. Use the
controls inside the frame. FigCraft’s next-frame arrows bypass the checks.

| Section | Flow and first frame | Backup decision |
|---|---|---|
| → Join a server · A · Profile first · #144 | **A · Profile first** starts at **A · Welcome** | **A · Backup reminder** follows the name and precedes the invitation field. |
| → Join a server · B · Invitation first · #144 | **B · Invitation first** starts at **B · Paste invitation** | **B · Backup reminder** appears inline under the first reply. The channel menu stays available. |
| → Interaction plan · Invitation trial · #144 | **A and B · First conversation** and **B · Trust and recovery** | Observer instructions and proposed behavior. Keep these boards out of the guest’s view. |

Each frame below starts with its route letter and a middle dot, for
example **B · Match confirmed**. These names also locate the branches in
**Layers**.

| State | Frame names in the corresponding section |
|---|---|
| A through profile creation | Welcome → Name → Name entered → Backup reminder → Paste invitation |
| Both through trust | Paste invitation → Address ready → Check fingerprint → Match confirmed. Pressing Trust too soon opens **Comparison required**. Back returns to **Address ready**. |
| B after trust | Name → Name entered → Choose profile. **Verified address** is the way back after creation. |
| Join | Choose profile → Join Night Shift → First conversation. Optional states are **Remember profile** and **Join and remember**. |
| First reply | First conversation → Write a message → Message sent in A. In B, Send opens **Backup reminder** with the sent reply visible. Later or completing backup opens **Message sent**. |
| Restore instead of creating | Choose backup → Enter recovery key → Restore profile → Profile restored. **Recovery help** returns to file selection. Continue reaches **Paste invitation** in A and **Choose profile** in B. |
| Save a backup | Save backup → Recovery words → optional Words copied → Backup ready |
| Voice after the message | Channels → Voice preview → In voice. Leave voice returns to the conversation. |
| Voice before the message | Channels before sending → Preview before sending → Voice before sending |
| Optional overlays | Ports, Invitation help, Audio, Microphone check |

## Simulated comparison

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

The [replay script](../../design/replay/invitation-trial.py) rebuilds just
this draft with `python3 docs/design/replay/invitation-trial.py` from the
repository root. A second run produced identical bytes. All 27,970 original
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

In the [workspace](../../design/Sideband%20workspace.figcraft), open the
**Join a server** page. The guided setup's **Later** leads to the general
address form. To exercise a complete paste in the reference prototype,
switch to **Guest · paste a whole invitation** there. The app measurements
above used a single uninterrupted journey.

| Section | Frames in order |
|---|---|
| First profile · guided setup | First profile · 1 · welcome → First profile · 2 · name your profile → First profile · 3 · keep it safe |
| Join from a copied invitation · #71 | Paste a server invitation → Invitation pasted · address ready → Invitation · confirm the fingerprint → Invitation · choose a guest profile → Invitation · join with the filled code. The optional checked state is **Invitation · remember a guest profile**. |
| After joining · first conversation and voice | Your first conversation → Write a first message → First message sent → Night Shift → Green Room → Your first voice call |

On **Interaction plan**, check **Join a server** for **New member entry
and recovery**, **Per-server profile choice · pairing and recovery** and
**Profile-first join**. Under **Chat and voice**, check **Invitations and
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
sessions. Keep restore runs separate from new-profile runs. Use the same
medium for both groups. A clickable prototype can test navigation and
understanding. Collect delivery and audio times only with working peers.
The 15-minute follow-up is a proposed test condition. No sessions have
been scored.

For a simulated run, give the guest the following sample invitation.
Supply the matching fingerprint via a separate trusted channel when
requested. Do not include it in the invitation itself.

```text
Join Night Shift on Sideband
Server: nightshift.example
Invite code: NIGHT-SHIFT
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
events. Recommend a change only if the median time to first delivered
message falls, unaided completion and backup completion hold or improve,
and trust checks remain at least as strong. Both routes must require
trust before credentials and an explicit voice join. Without comparable
evidence, defer adoption.
