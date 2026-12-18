# T-205 — Simplify first profile and username setup

Status: awaiting-acceptance
Phase: 3
Priority: P1
Size: M
Depends on: T-192
Paths: `apps/desktop/src/features/onboarding/`, `apps/desktop/src-tauri/src/commands.rs`, `apps/desktop/src-tauri/src/onboarding.rs`, `apps/desktop/e2e/`, `docs/design/`, `docs/user-guide.md`, `docs/security.md`, `docs/alpha-test-checklist.md`

## Goal

A first-time guest chooses a profile name and a server username on one
screen and understands which one friends will see. Keep the profile
recoverable and let the guest choose a different username on each server.

## Work

1. Compare the [existing first join](../notes/invitation-trial.md#implemented-path-on-16-december)
   with a single form and a blank username field. Confirm
   name visibility, edit and error states in FigCraft before implementation.
2. Reuse username validation and the verified destination. Show how to fix
   unavailable or invalid names before retrying. Preserve the typed name,
   invitation and profile across edits, Back, cancellation and network errors.
3. Retain linking, restore, multiple profiles and explicit membership
   confirmation. Keep backup after the first acknowledged message.

## Acceptance criteria

- [x] After Find server, enter each name once and use one explicit Join.
      Never derive, prefill or overwrite a new username from a profile name.
      Editing the username leaves the profile name intact.
- [x] Cover non-Latin names, punctuation, length limits, collisions, missing
      key access and a rejected invite. Retrying creates no duplicate keys or
      memberships. Restoring and returning members skip new-profile creation.
- [x] Compare keyboard and pointer flows at both sizes and count actions to
      Welcome and the first delivered message against the same starting point.
- [ ] Ask an unaided guest which name friends see and how to recover access.

## Progress

**18 December · Implemented.** After **Find server**, the guest chooses a
profile name for devices and backups, and a separate username friends see
on this server. The username starts empty. **Edit** reveals a supplied code.
**Join with profile** creates the key once and signs in. A rejected username
or invitation leaves the profile ready to retry. Linking, restoring and
selecting an existing profile remain available. Closed registration only
offers recovery for a first visit.

The app checks an invitation’s identity before sending credentials. It saves
a new identity only after successful sign-in, provided the saved trust policy
has not changed in the meantime. A local server test rejected a bad code
without saving trust or a session, then accepted a retry. Cancelling the
invitation clears the provisional identity and code.

### From an open invitation to a message

Count each field entry as one action. The starting invitation includes a
valid code and the guest has access to #general. Pasting the invitation
adds one action. The baseline is the two screens in `4b88676`.

| Profile name | Previous actions to Welcome / message | Now |
|---|---|---|
| Tommy, previously offered a usable username | 4 / 7 | 4 / 7 |
| Åse Lund, previously needed a separate username | 5 / 8 | 4 / 7 |

**Find server** → enter profile name → enter username → **Join with profile**
reaches Welcome. **Open #general** → type a message → **Send** completes the
path. The [browser check](../../../apps/desktop/e2e/invitation.mjs) covers
compact keyboard and desktop pointer input. A simulated acknowledgement
shows the backup offer. No audio starts. The
[16 December trial](../notes/invitation-trial.md) had a separate fingerprint
step and used different starting conditions.

The combined changes passed 765 desktop unit tests, 116 browser tests and
285 native desktop tests. Two native tests that create operating-system
credentials stayed skipped. The final 36 focused browser checks passed.
The [unaided guest check](../../alpha-test-checklist.md#first-profile-and-username)
still needs an installed client and a friend to confirm delivery.

## FigCraft review

Approved on 18 December. The sections moved to their named pages in
the [Sideband workspace](../../design/Sideband%20workspace.figcraft).
The [replay script](../../design/replay/first-setup.py) checks both paths
at **· compact** (760 × 600) and **· desktop** (1440 × 900).

| Section | Frames |
|---|---|
| Join a server · First profile · #205 | Each starts with **Profile ·** and ends with the size. Invitation, Choose names, Profile named, Ready, Remember, Invalid username, Username taken, Retry, Keyring locked, Invite rejected, Existing profile, Link, Restore, Cancelled, Saved profile, Edit before naming, Edit after naming, Edit code, Edit and remember, Edit on retry. |
| Join a server · Profile after verification · #205 | **Domain ·** and **Address ·** Choose names, Profile named, Ready and Remember at both sizes. **Domain ·** also has Edit before naming, Edit after naming, Edit code and Edit and remember. |
| Interaction plan · First profile · #205 | **Choose two names on one screen** and **Retry without starting over**. |

Start with **Profile · Invitation · compact**. Choose **Find server** and
select **Profile name** to enter Tommy. The username stays empty until
you select that field to simulate typing nightowl. Try **Edit** → **Done**
and **Join with profile**. On **Username taken**, select the username to
replace it and retry. The prototype simulates user input, joining and the
result of completing linking or restore. No keys are created.
