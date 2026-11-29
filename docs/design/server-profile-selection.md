# Per-server profile selection

[Issue #60](https://github.com/tommyri/sideband/issues/60) defines the desktop picker, the server’s default profile menu and the encrypted preferences exchanged by paired profiles. A second profile can be added to an installation by opening its device-pairing invitation.

## Walk through the design

Open **Join a server** in the [editable workspace](Sideband%20workspace.figcraft). In Layers, expand **Server profile selection · #60**. Under **Choose a server profile · #60**, select **Two profiles · choose once** and press **Shift+2** to inspect the picker directly. In Present, these flows exercise the choices.

| Flow | What to try |
| --- | --- |
| Join with no local profile | Create a profile and choose a username on Friday Games, or sign in to an existing password membership. |
| Choose a single membership | Select Tommy. The profile label differs from the server username, **@riska**. The row connects in one action. |
| Choose between two profiles | Connect as Tommy or Studio (**@desk.mix**). From the picker heading, press Tab to reach **Remember for this server** before the rows. Leave it clear for a single visit, or press Space to remember. Tab to the membership and press Enter to connect. |
| Join with a profile new to this community | Select Studio, marked **New to Friday Games**. Review the server username before joining. Server invitation and registration rules still apply. |
| Reconnect or change a default | Use **Connect as riska**. In the Friday Games menu, open **Default profile…**, choose Studio, then disconnect. The next Connect uses **@desk.mix**. **Ask each time** clears the preference. |
| Remember on Mac and connect on Windows | Both computers have the test profiles. Check **Remember for this server** on the Mac and select Studio. After simulated sync, choose **Connect as desk.mix** on Windows. Repeat without checking Remember to see Windows still offer the picker. |
| Resolve different choices after sync | Select Connect. Choose once, disconnect, and reconnect to see the conflict again. Remember a choice and connect successfully to resolve it. |
| Recover an unavailable default / Recover a declined sign-in | Select Connect. Inspect the failure, then explicitly choose another available membership, link the missing profile, or use password sign-in as offered. Closing returns to the disconnected community. |

## Identity and storage decisions

**A default chooses a membership for the next connection.** Selecting a known profile connects immediately. The unchecked remember option and its paired-device explanation appear above the membership rows in visual, reading and keyboard order. The picker writes a default only after successful sign-in. A change made explicitly in the server menu applies to the next connection and preserves the current session. A password sign-in is a separate, explicit path.

**Use the existing canonical server address.** The key is the normalized hostname and QUIC port used by native profile sign-in. A display-name change, new logo or change of HTTPS port preserves the choice. Another hostname or QUIC port gets its own choice. Verify the server certificate and any stored pin before authentication on each device. Replacing a certificate uses the existing trust flow. [Profile identity protocol](../protocol/profile-identity.md)

**Give each portable profile its own records.** A local profile references its own OS credential-store entry, membership catalog, per-device keys and sync configuration. Within it, look up a membership by canonical server and verify its server member ID. Renaming a profile or changing its photo has no effect on the association. Duplicate display names are valid. The picker includes each known server username.

**Isolate sessions at the native boundary.** Associate each saved session with the canonical server, sign-in method and verified membership. For profile sign-in, include the local profile reference. A reconnect, cached session or outstanding request can only complete for its original identity. Revocation and logout invalidate that identity’s session. Keep existing password sessions and passwords local. Do not use another profile’s keys or silently start a new membership after a rejection.

**Sync an encrypted preference with the profile it belongs to.** Each profile can remember or release its own membership for a community. Selecting another profile publishes a claim for the new one and releases prior choices the device has observed for that community. Clearing publishes releases. These updates survive an offline restart and retry when a relay is available. The relay stores ciphertext. Pairing or restoring one profile does not publish a list of a person’s other profiles or transfer their memberships. A device can act on claims it has received for its paired profiles.

**Ask when choices conflict.** Track which preference revisions a change supersedes. Preserve concurrent choices across devices and relays, including a concurrent remember and clear. Wall-clock time and relay arrival order cannot decide which identity signs in. On Connect, an unresolved choice opens the picker. Choosing once leaves the conflict open. Remembering a successful choice supersedes all competing choices observed on that device. A newly discovered concurrent choice requires another explicit decision. Applying the same update twice has no effect. Sync never switches an active session.

**Keep recovery profile-scoped.** Pairing transfers the selected profile and its remembered choices, and enrolls a separate device key. A new backup format carries one profile’s memberships and preference revisions, including clears. It excludes other profiles, device secrets, passwords and bearer tokens. Reading an older backup with no preference data restores its memberships without inventing a default. On the next sync, reconcile the restored revisions before treating that snapshot as a new choice. If a known default is unavailable locally, offer recovery and wait for the user’s choice.

**Preserve current installations.** Migrate the existing profile in place, retaining its protected key reference, confirmed memberships and server trust. Publish the migrated catalog atomically so a retry cannot create a second identity. A known single membership remains one click away. An existing server session whose binding cannot be verified stays in its legacy sign-in context until the user authenticates or explicitly links it. Migration alone does not create a shared preference.

After pairing or restoring, connect each profile to its chosen sync server once on that computer. This authorizes the device and creates a local session for background HTTPS sync. Subsequent changes can travel while chat is disconnected. [Alpha test checklist](../alpha-test-checklist.md#mac-and-windows--choose-a-profile-for-each-server)
