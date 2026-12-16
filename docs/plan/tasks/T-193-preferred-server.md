# T-193 — Opt in to a preferred server on launch

Status: awaiting-acceptance
Phase: 3
Priority: P0
Size: M
Depends on: T-143, T-150, T-153
Paths: `crates/ss-client-core/src/profile/`, `apps/desktop/src/`, `apps/desktop/src-tauri/src/`, `apps/desktop/e2e/`, `docs/design/`, `docs/user-guide.md`, `docs/alpha-test-checklist.md`

## Goal

Let a returning member choose one saved server and profile on this device.
A successful automatic connection opens that server's Welcome page. Everyone
else starts manually. See the [approved startup frames](../notes/invitation-trial.md#figcraft-walkthroughs).

## Implementation

1. Use one device preference, absent by default. Store only stable references
   to an established server and its local profile. Resolve them against
   current membership and trust data. Keep this separate from synced profile
   defaults, the last server visited and any remembered channel.
2. Offer the choice on the connected Welcome page and in Personal settings →
   Startup. Show the server and profile together. Allow replacement and turning
   it off. Keep both controls consistent and outside server-authored content.
   A choice changes the next launch without disrupting the current session.
3. On cold launch, resolve the preference once after local state loads.
   Reuse the saved-server connection path and cancellation rules. Show the
   target and Cancel while pending. Manual navigation or an invitation takes
   precedence. Ignore late success after cancellation, switching or disconnect.
4. Stop on unavailable network, changed trust, inaccessible keys, lost access,
   missing membership or missing profile. Offer appropriate retry, verification
   or manual recovery. Never silently choose a different identity, accept a
   changed fingerprint, loop or create a profile. Clear a removed target.
5. Share the Welcome destination with [T-192](T-192-invitation-first.md).
   Coordinate the Welcome component and startup tests while developing in
   parallel. Update the approved design guide, help and installed checklist.

## Acceptance criteria

- [ ] Empty and upgraded installations without an explicit choice make no
      automatic sign-in attempt. Saving a profile default alone changes nothing.
      Enabling from either control is reflected in the other. Switching servers,
      paired-device changes and restarting on another device cannot change it.
- [ ] Persist a choice, visit another server and relaunch. Connect once as the
      selected profile and focus Welcome. No conversation selection, automatic
      read, voice join, microphone access or resumed share. Replacing the
      choice works on next launch. Turning it off restores manual startup.
- [x] Cancel, disconnect, switch and open an invite during startup with delayed
      replies. No late connection displaces the chosen destination. Bringing a
      running window forward does not start another attempt.
- [x] Simulate offline, changed certificate, locked keyring, removed profile,
      unavailable membership and lost permissions. Verify safe stops and manual
      recovery. An explicit retry can reach Welcome after recovery.
- [x] Check keyboard order and compact and wide layouts against approved
      FigCraft frames. Verify real quit and relaunch on an installed build,
      recording the platform and any outstanding checks.

## Progress

16 December 2026 · The maintainer approved both designs and interaction plans.
Implementation started in parallel with T-192.

16 December 2026 · Welcome and Personal settings now share one local
preference. Startup checks the saved membership ID as well as the server and
profile to catch reuse of a local slot. Native tests cover slot reuse
and cancellation of an individual sign-in.

16 December 2026 · The packaged macOS QA app showed the opt-in unchecked for a
new membership. After enabling on Welcome and fully quitting from #general,
relaunch connected as the same member. Welcome had focus and the voice room
still offered Join. The browser suite passed simulated replacement,
cancellation, late replies and explicit trust recovery.

## Verification

The [shared checks](T-192-invitation-first.md#verification) passed on 16
December. The startup tests cover delayed replies after navigation or a
second choice, removal and reassignment of a profile, a locked keyring,
a changed certificate and access refusal. A loopback session test checks
that a late cancellation leaves a newer manual session connected. Chromium
checked Settings by keyboard, the selected membership, a single request
on relaunch and no chat, read, audio or share request at both sizes.

On macOS 27.0.1 the isolated debug bundle returned to Welcome at 1440 × 900.
At 760 × 600, Cancel stopped the connection. Escape worked during a focused
retry. On the initial launch the macOS automation reported focus on the
window and the first Escape did not cancel. Recheck Escape with a foreground
launch during START3. The timeout offered Try again. After rotating the test certificate, retry stopped
at Review fingerprint. Trust and connect stayed disabled until comparison.
The fingerprint matched the local server. Confirmation focused Welcome.
Selecting **Choose manually** kept room chat open. A full quit and
relaunch stayed disconnected, including after remembering the profile.

Remaining [START1–START4 checks](../../alpha-test-checklist.md#preferred-server-on-launch)
include replacement across real communities, an upgrade and a second paired
device, removed memberships, locked credentials, and Windows and Linux.
