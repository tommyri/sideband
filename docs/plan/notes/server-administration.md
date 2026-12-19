# Server setup after the first alpha trial

The maintainer approved the [FigCraft designs and five interaction plans](../../design/replay/server-setup.md). All six GitHub issues below are implemented locally. The administration window now hosts ten tools. Chromium checks at 1440 × 900 and 760 × 600 cover both entry points, section changes, independent saves, concurrent edits, closing and focus restoration. Permission checks cover restricted access and revocation. Losing the connection clears editors. Installed Windows and macOS checks remain.

## Parallel work

| Track | Work after design approval | Integration order |
| --- | --- | --- |
| [One administration window #162](https://github.com/tommyri/sideband/issues/162) | Replace the two separate launch paths with one host. Preserve section drafts, focus and permissions. | Define the section interface first. Move the existing tools into it while the other tracks work on their sections. |
| [Cover drops #163](https://github.com/tommyri/sideband/issues/163) and [optional descriptions #166](https://github.com/tommyri/sideband/issues/166) | [Share image selection and validation](welcome-cover.md). Keep the existing image and description together through preview, merge and publish. | Relax the required description on both ends. Add drag and drop through the same chooser handler. Integrate once into Welcome. |
| [Default roles #178](https://github.com/tommyri/sideband/issues/178) | [Seed Admin, Mod and User](default-role-levels.md) on new servers. Preview the existing-server opt-in without changing grants. | Independent of registration. Check both invite and Open enrollment against the automatic baseline before release. |
| [Open registration #188](https://github.com/tommyri/sideband/issues/188) and [server passwords #189](https://github.com/tommyri/sideband/issues/189) | [Enforce registration and connection policy](server-access.md) at the server, then connect the editor and guest flows. | Implement Open before adding password protection. Test the server, native client and desktop at the same revision. |

## One window for the current server

1. Route the [server menu](../../../apps/desktop/src/features/channels/ChannelWorkspace.tsx) and [Settings](../../../apps/desktop/src/features/settings/SettingsWindow.tsx) to the same administration window. Bind the visit to the selected server and account. Keep Create channel and Invite a friend as shortcuts when permitted. Returning to Settings restores its prior location.
2. Use [adminTools](../../../apps/desktop/src/features/settings/adminPermissions.ts) at both entry points and for navigation. Prioritize Server settings, Welcome page and Roles and permissions. Keep Manage channels, Members, Invites, Emoji, Storage, Webhooks and Audit log reachable. Open the first permitted section if the requested one is unavailable. Keep action permissions separate, including access to channel overrides without role editing.
3. Extract the content of [the individual dialogs](../../../apps/desktop/src/features/settings/AdminTools.tsx) into sections hosted by a single focus boundary. Keep existing standalone callers for direct actions. Load a section on first use. Preserve in-memory edits and scroll positions while switching. Suspend inactive data reads and refresh stale sections before writing. Keep passwords, invitation codes and webhook secrets out of general draft storage.
4. Save server settings, reaction limits, assignments and Welcome independently. Retain conflict review and per-field authors. Closing a dirty window offers cancel or discard. A cancelled close restores the last focused control. Do not send incidental writes on navigation.
5. On permission loss remove the affected section and its data immediately. Move focus to a permitted heading or close if none remain. Disable writes on disconnect, revalidate on return and never transfer a draft to a different server or profile.

## Verification

- [Permission tests](../../../apps/desktop/src/features/settings/adminPermissions.test.ts) cover the ten existing tools, the two Invites permissions, creation-only access, combined grants and revocation. Test the mounted window from both origins with a role-only account, a channel manager, an admin and an ordinary member.
- Edit the name, visit Roles, preview Welcome and return. Save the name and verify that the greeting is still unpublished. Repeat with a remote edit and with permission revoked. Close and cancel, then discard and reopen. Verify restoration of focus and no stale data.
- Check mouse and keyboard navigation at 1440 × 900, 760 × 600 and 125% scale. Check the compact picker with Escape and long server names. Compare the running UI with the approved frames, update [the user guide](../../user-guide.md) and record installed Windows and macOS results on the issues.
