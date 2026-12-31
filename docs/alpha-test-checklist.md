# Desktop alpha test checklist

## First session with 0.1.4-alpha.10

Start on a Windows gaming PC with a friend on a second computer. Repeat on
Apple silicon. Read the [alpha.10 release notes](releases/0.1.4-alpha.10.md)
and record the exact build and results below.

1. **Before upgrading**, check that the owner can sign in. Save a
   [server backup](../deploy/README.md#backup-and-restore), configuration
   and TLS identity. Keep the previous image and installers. If upgrading
   from alpha.2, link password-only accounts while both sides still run alpha.2.
2. **Check the match.** Update from alpha.9 on the Alpha channel. Compare
   both desktop revisions with the image revision for
   `ghcr.io/tommyri/sideband-server:0.1.4-alpha.10`. Check existing
   memberships, roles, history and uploads.
3. **Check Welcome.** Compare Recent chat and In voice with the other
   computer. Check that restricted channels and private messages stay out.
   On a new server, open a suggested channel. On a customized server, check
   that the published content and shortcuts appear in order above the overview.
4. **Keep a draft.** Open a room chat without joining. Type a reply, choose
   Join voice and then Resume draft. Switch rooms and confirm who can hear you.
5. **Recover voice.** Interrupt the connection while talking. Have your
   friend send several messages. When voice reconnects, speak in both
   directions while chat catches up. Check for clipped words or a burst
   of delayed audio. Repeat while muted and keep typing.
   As soon as chat returns, send a message. Check that voice rejoins muted
   or offers Rejoin voice. Repeat and leave during recovery.
6. **Try the small layouts.** Shrink the window to 760 × 600: Channels stays
   beside the conversation. Collapse and reopen it. Shrink the window as far as
   it goes: only Channels shows. Open a channel, then choose **Channels** to
   return. Repeat at 125% text size, where the window stops wider.
   Then, at 760 × 600 and 125% scaling, tab from a
   channel heading to Jump to message box. Check that Send and Leave voice
   stay accessible. Share a window and confirm Welcome hides chat previews.
7. **Review settings.** Change a notification switch and try closing Settings.
   Keep editing, save, then reopen to confirm the choice. Change Startup
   and restart. Check that voice stays off.
8. **Try an invitation.** Verify the server name and address. Join with a
   new profile or link an existing one. Send a reply and follow its author
   back to the original message. Check Release history offline on alpha.10.
9. **Try what is new.** [Install Krillion](../examples/apps/krillion/README.md),
   choose where it posts, and add a dive from both computers. Reply to an answer
   in its chat. Send links to a game, a song and a map, and open a picture from
   a card. Join voice with AirPods on the Mac. Resize a window while sharing it.

## Before testing

- Record the desktop alpha tag, commit, macOS and Windows versions, and VPS image tag in the run record below. The release includes a `build-info.json` for each desktop platform. Use the matching versioned Docker image with your existing data volume and port mappings. [Release instructions](release.md#publish-a-matched-alpha)
- Use a test membership that can send a text message and join a voice room on the VPS. For sync and pairing, enable **Offer profile sync to members** on that test server. On the Mac, select it as your sync server and use **Add another computer** to pair a fresh Windows installation if needed. Keep the Mac signed in, outside voice, and note the server username and role you expect on Windows. [Hosting sync](self-hosting.md#offer-encrypted-profile-sync-to-members) · [Pairing guide](user-guide.md#profiles-and-devices)
- For a fresh-profile check, use a separate OS user or a spare test installation. Keep your everyday profile and its Keychain entries intact.

## Connection help and problem reports

Use the same revision on both sides. Start on Windows x64, then repeat
the report checks on Apple silicon. Use disposable data. Keep reports,
addresses, invitation codes, notes and fingerprints out of test records.

| Step | Check |
|---|---|
| Connection help | Pause a disposable test server. Ask a guest to open its invitation, choose **Join server** and explain what happened without coaching. Have them preview **Summary for host**. Compare the copied text in a local editor. Only the build, OS, step and reason should appear. |
| Retry | Restore service. Return to the failure and retry through Welcome. Repeat during Join, from the saved membership and with automatic startup. Keep the same profile, username and invitation. Verify a changed identity still stops sign-in. |
| Capture while gaming | While in voice with a screen share, open **Help → Report a problem**. Try the same action from Diagnostics. Verify voice stays connected and a pending note and snapshot survive a connection change. Check the first reading and an offline launch separately. |
| Review and save | Type a harmless marker. Review and copy with the checkbox off. Check the clipboard and extract the saved ZIP locally. The marker must be absent everywhere. Opt in and repeat with a new filename. Only the copied note and `notes.txt` should contain it. Compare the other three files to their previews. |
| Earlier problem · [#288](https://github.com/tommyri/sideband/issues/288) | Keep Diagnostics closed. In voice on **System default**, turn off or unplug the default output, wait for sound to return, then open **Help → Report a problem** at least 15 minutes later. With **Everything**, the text names the failure and the recovery. **15 minutes** leaves them out. |
| Restart and crash · [#288](https://github.com/tommyri/sideband/issues/288) | Quit and start Sideband, then end it from Task Manager or Activity Monitor and start it again. A new report still covers the time before. `diagnostics.log` has **App closed** before the first start and not before the second. |
| Voice with history · [#288](https://github.com/tommyri/sideband/issues/288) | On Windows, stay in voice for 30 minutes on this build and on the previous one. Compare CPU use and underruns. There should be no difference. |
| Cancel and recover | Try Escape, cancel the file chooser and retry a failed save. Confirm no partial ZIP and no replacement of an earlier file. Check that closing and reopening the window clears an unfinished draft. |

## Pair a Mac and Windows PC

| Case | Steps | Expected result |
|---|---|---|
| GP1 · First launch | On Windows choose **I already use Sideband**. On the Mac choose **Settings → Profile and devices → Manage → Add another computer**. Try one eligible server and two. | Confirm the host before saving the first copy. A previously configured host skips the choice. |
| GP2 · Hosting | With hosting disabled, try as a member and as a manager. Cancel the manager confirmation, then try again and enable hosting. | Only a manager sees the server controls. Cancel changes nothing. Hosting and the personal copy require separate confirmations. Backup remains available. |
| GP3 · Verify | Paste a private link. Repeat with the address and code. Let one code expire, deny one request, then confirm three matching words. | The old details clear. Approval stays disabled until the match is checked. Only **Finish setup** installs the profile. |
| GP4 · Connect | Check the imported usernames. Choose **Connect as** for the VPS, including a run with a server password. | The intended account connects without joining voice. Local profiles and device preferences remain intact. |

## Windows · connect a saved server after pairing

[Issue #52](https://github.com/tommyri/sideband/issues/52)

| Check | What to do | Expected result |
| --- | --- | --- |
| W1 · First connection | On a newly linked Windows installation, select the VPS that appeared after pairing with the Mac. Choose **Connect**. In the picker, check **Remember for this server** and select your server username. If the Mac already synced a default, choose **Connect as** followed by that username. | Windows opens the server’s channels using the saved address and ports. The username and role match the Mac. There is no registration form or request for a new invite. |
| W2 · Chat and voice | At 760 × 600, send a text message. Select a voice room once, type a draft, then choose **Join voice**. Browse a text channel and return. Choose **Show people in voice**, then point at the room in Channels and select its chat icon. Leave and repeat with a desktop double-click. | The Mac receives the text and sees the Windows user join only after the explicit action. Each join shows the room’s chat with the draft. The people open without the chat, and the icon returns to the chat without touching voice. The view and draft return after browsing. |
| W3 · Return to the server | Disconnect Windows from the server, quit Sideband, reopen it and select the saved server. Reconnect. | The linked profile still offers **Connect as** and opens the same membership. |
| W4 · Saved session | On a saved server, choose **Connect to server**. If you have an expired test session, repeat with that session. | A valid session reconnects with the same member. An expired session opens the profile choice for that server. Record which case you exercised. |
| W5 · Identity change | Change the certificate on a disposable test server after saving its original identity. Try manual and preferred sign-in. | Both stop. Review the change and choose **Stay disconnected**. The original identity remains trusted. |

## macOS · browse sync servers without unlocking a key

[Issue #53](https://github.com/tommyri/sideband/issues/53)

Count **Sideband profile Keychain prompts** separately for browsing and for saving or verifying. Start counting after any profile creation or server sign-in has finished. Close and reopen **Settings → Profile sync** in each browsing case.

| Check | What to do | Expected result |
| --- | --- | --- |
| M1 · No profile | In a fresh macOS user account, dismiss first-run onboarding and open Profile sync. Choose **Use an existing profile**, return to Profile sync, then choose **Create a profile**. | **0 prompts while browsing.** The first action opens the pairing instructions. The second opens the profile name field. |
| M2 · No available relay | Create a test profile but do not join a server. Open Profile sync, choose **Check again**, then open **Manage recovery backup**. | **0 prompts while browsing.** The empty state explains how to get a sync server. The backup screen opens. |
| M3 · Eligible and offline | With the Mac connected to a sync-enabled VPS using its linked membership, open Profile sync twice. Check the listed server name and address. Disconnect the Mac from the server and revisit the page. | **0 prompts in either state.** The connected server is offered for sync. Once disconnected, it is unavailable. A previously chosen relay remains identifiable. |
| M4 · Save, cancel and retry | Reconnect. Choose the relay and confirm the save, or use **View sync activity → Save current profile** if already chosen. In sync activity, choose **Verify saved copy**. If macOS prompts, deny once, then retry and allow access. | Saving and verifying succeed with permission. A denied operation shows a recoverable error and does not claim success. Record the prompt count for each operation. A previously authorized Keychain may allow these actions without a prompt. |

## Mac and Windows · unified settings

[Issue #54](https://github.com/tommyri/sideband/issues/54)

| Check | What to do | Expected result |
| --- | --- | --- |
| S1 · Navigate and return | On each desktop, leave an unsent draft in chat. At 760 × 600 open **Personal settings**. Use Tab, Shift+Tab and Enter to visit Profile and devices, Profile sync, Audio, Global shortcuts, Notifications and Updates and build. Press Escape. Repeat at your regular window size. | The section list and current selection stay visible. The heading matches the selected section. Closing returns keyboard focus to the opener. Your channel and draft are still there. |
| S2 · Audio entry points | From a disconnected saved server, follow the microphone and talking-mode setup links in turn. Then connect, join voice and open **Audio** from the dock. Close settings after each visit. | The setup links focus their respective controls. Dock Audio opens the Audio section. Closing returns to the control you used, and you stay in voice. **Leave voice** is still in the dock and **Disconnect from server** is in the server menu. |
| S3 · Profile and server access | From **Profile and devices**, open device linking, sync servers and backup. Then use accounts with different permissions to inspect **Server administration** on the VPS. | All three profile flows are reachable. Administration identifies the selected server. Invites, Members, Roles and permissions, and Audit log each open their own tool when permitted. Compare a moderator with a role manager and check that each sees only their permitted rows. An account with no administrative or invite permissions has no administration entry. |

## Mac and Windows · identify the installed build

[Issue #58](https://github.com/tommyri/sideband/issues/58)

| Check | What to do | Expected result |
| --- | --- | --- |
| B1 · Compare the installer | For each machine, open **Settings → Updates and build**. Compare the displayed version, platform, build channel, revision and Origin with the matching platform’s release `build-info.json`. | The revision matches the start of the file’s commit. macOS and Windows each identify the installed OS and architecture. |
| B2 · Copy a bug report | Choose **Copy build info** and paste into a plain-text editor. Switch between Stable and Alpha, copy again, then restore your original choice. | Sideband confirms the copy. The report includes the full commit, exact target, build origin and profile. Only the selected update channel changes. The report contains no server addresses, usernames, credentials or file paths. |
| B3 · Clipboard unavailable | If your test environment blocks clipboard writes, choose **Copy build info** and try selecting the details manually. | Settings explains how to copy manually. One focused read-only field contains the same complete report as a successful copy. Copy it with ⌘C or Ctrl+C and compare it in a text editor. Record **Not run** if the clipboard works normally. |

## Mac and Windows · settings rows and dialog actions

[Issue #55](https://github.com/tommyri/sideband/issues/55)

| Check | What to do | Expected result |
| --- | --- | --- |
| A1 · Highlight a row | At 760 × 600, open **Settings → Profile and devices**. Choose **Manage** and hover **Add another computer**, move the pointer away, then use Tab and Shift+Tab to return to it. Press Enter. Repeat at your regular window size. | Both ends of the highlighted row have breathing room. The text and chevron stay inside it. Keyboard focus shows a visible ring and Enter opens device linking. |
| A2 · Compare footers | In the installed Windows alpha, open **Settings → Global shortcuts** and scroll through the bindings while watching **Cancel** and **Apply**. Make a pending shortcut change, tab between the actions and activate Cancel. Repeat in **Notifications** with **Close** and **Save settings**, at both sizes. Also check the Mac build. | Each pair sits on the same baseline with equal-sized buttons, matching type and an 8 px gap. Focus is visible on both buttons. The footer stays in view while the settings scroll. Closing returns you to the app. |
| A3 · Confirm or go back | In a fresh test installation, paste an invitation, verify the server and choose **I already have a profile → Restore from backup**. Inspect **Restore profile** and **Back** before choosing a file. Use **Back** to leave. With a test membership, also open the confirmation for linking an existing account or choosing a sync server, then cancel. | Each confirmation has two equally sized controls. Disabling Restore keeps its label and its place. Back or Cancel returns to the previous screen. |

The desktop browser suite checks light and dark at 760 × 600 and 1440 × 900. For A1–A3, record the theme you saw in the installed alpha and the Windows display scale with your result.

## Mac and Windows · display settings

[Issue #155](https://github.com/tommyri/sideband/issues/155)

Use a test profile. Record the original settings and restore them after these checks.

| Check | What to do | Expected result |
| --- | --- | --- |
| DSP1 · Theme and restart | In **Personal settings → Display**, choose **Light**. Quit and relaunch. Try **Match system** and change the OS appearance. Then choose **Dark** and change the OS appearance again. | The window and its contents open together in Light. Only Match system follows later OS changes. |
| DSP2 · Size and keyboard | At 760 × 600, try 90%, 100%, 110% and 125% using Tab and the arrow keys. With a screen reader, listen for group names and the selected options. Open a voice room and return to Display. | Focus stays visible. Each choice is announced. The composer, voice controls, settings and dialog actions remain reachable at every size. |
| DSP3 · Messages and time | In a long conversation, find a reply with reactions. Switch between **Compact** and **Comfortable**. Try **12-hour**, **24-hour** and **Match system**. Compare a message with its search result and check a Welcome event. | The conversation keeps its place. Message actions still work. Times follow the selected format and the event stays at the same local instant. |
| DSP4 · Light dialogs | In Light, reach a reaction limit, open **Who reacted**, then open **Remove emoji** from the picker and from **Manage emoji**. Cancel each removal. | The toast and all three dialogs use the light palette. Text, focus rings and buttons are easy to see. The emoji is still available. |

## Mac and Windows · choose an update channel

[Issue #57](https://github.com/tommyri/sideband/issues/57)

Use installers that include the channel picker. In **Settings → Updates and build**, **Stable** follows the Testing feed. **Build channel** identifies the installed binary. Record the installed version, the version offered by each feed and the Windows installer type (EXE/NSIS or MSI). [Testing feed](https://github.com/tommyri/sideband/releases/tag/desktop-updates) · [Alpha feed](https://github.com/tommyri/sideband/releases/tag/desktop-alpha-updates)

| Check | What to do | Expected result |
| --- | --- | --- |
| U1 · Default and restart | On a fresh OS user account, open Updates and build. Select Stable on one computer and Alpha on the other. Quit both apps fully and reopen them. | The initial selection matches the packaged channel. Each computer remembers its own choice, including when both use the same linked profile. Build channel and installed version still describe the original installer. |
| U2 · Switch during a check | On a slow connection, start a check. While it is checking, focus the selected channel and use the arrow keys to choose the other one. Try at 760 × 600. | The selection moves immediately after it is saved. Keyboard focus stays on the chosen radio. The result and any install button belong to the newly selected feed, even if the original check finishes later. |
| U3 · Newer alpha, older Stable | On an alpha newer than the current Testing release, select Stable. Choose **Check for updates**. If Alpha has offered an update, also switch from that offer to Stable. | The app reports **You’re up to date.** The Alpha offer disappears from Settings and the sidebar. There is no install action or restart. |
| U4 · Install an offered update | Use an older installation and a channel with a newer signed release. Outside voice stop any audio test and choose **Install and restart**. For builds that can update during voice, try **Download update** in voice, close Settings, keep talking, reopen Settings and choose **Later**. Then use **Leave voice and restart**. After relaunch try **Rejoin muted** or **Dismiss**. Run on Apple Silicon and Windows with EXE and MSI tested separately. | Downloading and verification, including failures, keep voice connected. Only an explicit install ends voice and sharing. The new version matches the offer and the selected channel survives. Rejoin uses the previous membership and room with the mic muted. Dismiss leaves voice off. Neither resumes a share. Another check reports up to date if the feed has no newer release. |
| U5 · Offline or manual | Go offline, check, reconnect and retry. If you also have a local build configured for manual updates, check each channel on it. | The failed check offers no install. Retrying online gives the result for the selected channel. A manual build explains that a newer installer must be downloaded and installed manually. |

Mark U4 **Not run** for any platform or installer type without a newer signed payload. Record which cases you exercised for U5.

## Mac and Windows · portable profile name and photo

[Issue #56](https://github.com/tommyri/sideband/issues/56)

For P1–P3, connect using the device profile and choose a test membership whose server username differs from the profile name. Repeat P1–P3 at 760 × 600 and your regular window size. For P4, use freshly paired or restored test installations.

| Check | What to do | Expected result |
| --- | --- | --- |
| P1 · Open the card | Open the bottom-left avatar by click, Enter and Space. If the list is hidden, open **Channels** to reach the rail. Try Escape, clicking outside and opening the device profile editor. | On builds containing #70, the card shows the community, profile name, server username and a named device profile link. On alpha.2 the editor opens through **Profile settings**. A profile without a photo shows its first initial. Dismissing the card or closing its settings returns focus to the avatar. |
| P2 · Save and replace | Change the profile name, choose a local JPG, PNG or WebP and select **Save profile**. Close Settings and inspect the rail and card. Replace the photo and save again. Quit fully and reopen. | The editor confirms **Profile saved.** The rail, card and editor show the latest saved photo after restart. Your existing messages, server username and role still belong to the same server membership. |
| P3 · Invalid file and removal | With a saved photo, choose a damaged PNG or an image larger than 8 MB. Then choose **Remove photo**, check the preview, confirm **Remove photo** and restart. | The invalid file shows an error and the previous photo stays visible. After removal, the rail, card and editor show the current name’s initial, including after restart. |
| P4 · Carry the profile to another computer | On the Mac, save a name and photo. Create a new recovery backup and pair a fresh Windows installation. Separately restore the new backup in a spare OS account. If you have a backup created before photos were supported, restore it on another fresh installation. | Both the paired and restored profiles show the saved name and photo alongside the original server memberships. The older backup opens with its original name and an initial. Record which direction and backup versions you tested. |

### Windows · choose files as administrator

Right-click Sideband and choose **Run as administrator**. Record the WebView2 version, since version 159 stopped opening file dialogs for apps that run this way.

| Check | What to do | Expected result |
| --- | --- | --- |
| ADM1 · Every file field | Choose a profile photo, a server icon, a welcome cover and a custom emoji. Attach two files to a message. In the guided tests, attach a WAV. | A Windows file dialog opens over Sideband each time, and the field shows what you chose. |
| ADM2 · Cancel and refuse | Cancel the dialog and open it again. Then attach a file over 25 MiB. | Cancel changes nothing. The large file is refused with the usual message. |
| ADM3 · Run normally | Restart Sideband without administrator rights and repeat ADM1. | The same fields work. |
| ADM4 · Start it again | With Sideband running as administrator, close its window to the tray. Start Sideband normally. Close the window again and open an invitation link. | The window comes back both times, without a second copy or tray icon. The link opens its invitation. |

### Profile photos seen by friends ([#203](https://github.com/tommyri/sideband/issues/203))

Use matched desktop and server builds, two installed clients with different members and two test servers. Repeat with two profiles on one computer that both belong to the first server.

| Check | What to do | Expected result |
| --- | --- | --- |
| PH1 · Previously private | Start with a test profile whose photo was private. Open **Edit profile**, dismiss the one-time question, change only the name, then link or restore the profile. | The second member sees initials throughout. The question stays dismissed. The editor offers **Share photo…**. |
| PH2 · Publish and replace | With one server disconnected, publish a photo and then replace it. On the other client inspect chat, Members, a member card and the voice room. Join the second server, then a new server. | Connected views update without restarting. The other servers receive the latest saved photo on connection. The other profile stays independent. |
| PH3 · Failure and removal | Interrupt HTTPS during replacement. Restore access and use **Try again**. Remove the photo, switch profiles, then reconnect the original profile from an older linked computer. | Failed replacements leave the published photo intact and identify the affected server. Removal restores initials. A late image response or stale device cannot undo a newer removal. |

### Keep profile edits across settings pages

Run P5–P8 on builds containing [#75](https://github.com/tommyri/sideband/issues/75). Use a test profile and a recognizable photo. Repeat at **760 × 600** and **1440 × 900** on Mac and Windows.

| Check | What to do | Expected result |
| --- | --- | --- |
| P5 · Take a detour | Edit the name and choose a photo. Visit Audio and return to Profile and devices. | The editor reopens for the same profile with both the name and photo draft intact. |
| P6 · Return by keyboard | With both edits pending, visit Notifications and press Escape. Press Escape again. Repeat with the close button and activate **Keep editing**. | Closing shows **Discard profile changes?** with focus on **Keep editing**. Either return path focuses the profile name and keeps the photo. **Save profile** applies both changes. Settings then closes directly. |
| P7 · Discard deliberately | Reopen Settings, remove the saved photo, switch sections and return. Close Settings, choose **Discard changes**, and reopen. Then change the name, type the original name back, and close. | The pending removal survives the detour. Discard closes Settings. The saved name and photo reappear when you reopen. Reverting the name closes directly. |
| P8 · Two pending changes | While in a test voice room, edit the profile name, go to Audio, select a different talking mode, and close Settings. Choose **Discard change** in the microphone dialog, then **Keep editing** in the profile dialog. | The microphone choice is resolved first. The active mode stays the same. You return to the profile with the edited name ready to save. |

## Mac and Windows · join a server and sign back in

Use a disposable community and a profile whose name differs from its server username. On both platforms, try the flow at 760 × 600 with a mouse and again using Tab, Shift+Tab, Enter and Escape. [Issue #59](https://github.com/tommyri/sideband/issues/59)

| Check | What to do | Expected result |
| --- | --- | --- |
| J1 · First join | Use **Add server** with one local profile. Test Invite only, Closed, then Open with **Require a server password** unchecked. Join Open by address and link. Enable a password, connect two members and rotate it while chatting in voice. Disconnect and give just one the replacement. Remove protection and retry. | Only Invite only consumes an invitation. Closed prevents new accounts. Plain Open needs neither secret. The protected server asks after verification, Remember starts off and changing the password leaves both members in voice. Saved passwords fail once and pause. Only the member with the replacement returns until protection is removed. Forget keeps the profile. Each successful join opens Welcome. |
| J2 · Review trust | For a new self-signed address, expand **Security details**, cancel and retry. After joining, change the test certificate and try **Connect as** and **Sign-in options**. | Only the first visit offers **Trust and continue**. Both saved paths stop without offering replacement. Details show the saved and received values. Restore the original test identity and retry. |
| J3 · Return as the same member | With a default remembered for this community, disconnect, select it again and choose **Connect as** followed by the remembered profile name. | One action opens Welcome. Check your role and an earlier message to confirm the original membership. |
| J4 · Declined sign-in | On the disposable server, have an administrator temporarily ban the test member. Try **Connect as**, then check the member list from the administrator’s session and lift the ban. | Sideband reports the failed sign-in and offers sign-in options. The member count stays the same. After the ban is lifted the original membership can reconnect with its history and roles. |
| J5 · No password path | On a saved server, select **Sign-in options**. Then add a server on a fresh installation. | **Sign-in options** identifies the server and lets you confirm or choose a profile. No screen offers a password field, **Create an account** or **Link existing accounts**. A fresh installation takes the invitation first. A profile is required before joining. |
| J6 · Go back or dismiss | While adding a server, enter an address and a custom HTTPS port. Go forward, then back. Separately, open sign-in options on a saved server and dismiss with Escape or the close button. | Back preserves both address and port. Dismissing returns to the same selected server and restores keyboard focus. At 760 × 600 you can reach every required field and the primary action. |

## Mac and Windows · customize Welcome

Use a disposable server, two managers and a member. Check the [Welcome editor](user-guide.md#customize-welcome) at 760 × 600 and the published layout at 1440 × 900. Compare the latter with **Chat and voice → Night Shift Welcome · T-152 → Night Shift · desktop** in the [FigCraft workspace](design/Sideband%20workspace.figcraft).

| Check | What to do | Expected result |
| --- | --- | --- |
| WP1 · Preview | Format `{{username}}` in the greeting. Add a cover with alt text, a room shortcut, a resource and an event before Introduction. Preview and return. | The greeting uses the viewer’s username. Preview leaves links and shortcuts inactive. Returning preserves the draft and keyboard focus. |
| WP2 · Publish | Publish while a member is in voice with a chat draft. Have the member open Welcome, then select the room shortcut. | Publishing preserves the voice connection and draft. The member sees the event in local time and only permitted destinations. The shortcut opens messages and leaves audio alone. |
| WP3 · Review and reset | Edit the same section on both computers. Publish one draft. Review on the second, keep one version and apply. Publish separately. Cancel a reset, then confirm it. | The section identifies the editor. Applying the choice leaves the published page unchanged. Only confirmed reset restores the default for everyone. |

## Mac and Windows · create channels from the channel list

Run C1–C8 when the alpha includes [issue #62](https://github.com/tommyri/sideband/issues/62). Use a disposable category, one account with **Manage channels**, and one ordinary member on a second computer. Try the list at 760 × 600 and 1440 × 900, using both the mouse and keyboard.

| Check | What to do | Expected result |
| --- | --- | --- |
| C1 · Find and cancel | As the manager, select the server name above Channels and choose **Create channel**. Check the server name above the form, then press Escape. Separately, activate the add button beside **Direct messages**. | Channel creation asks for a name and a choice of Text or Voice. Cancelling creates nothing and restores focus to the opener. The DM button still starts a private conversation. |
| C2 · Open a text channel | Create a top-level text channel. Send a message. From the other computer, open that channel and reply. Disconnect and reconnect. | The new conversation opens immediately and appears at the top level on both computers. Eligible members can read and reply. The channel and its history survive reconnecting. |
| C3 · Create in a category | Collapse the disposable category, select its **+**, check the category name in the form and create a voice channel. Check the list and the voice state on both computers before choosing **Join voice**. | The category expands and the room appears beneath it. Its chat opens. Creating the room leaves your microphone and voice connection unchanged. Joining starts only when you choose **Join voice**. |
| C4 · Handle an error and repeat submission | Leave the name blank and try Create. Then open creation for a disposable category and have another manager remove that empty category before you submit. In a valid category, submit a new name with a quick double-click or two presses of Enter. | An invalid or rejected create explains what happened and retains the entered name and type. No channel appears under the wrong parent. Repeated submission creates one channel. |
| C5 · Check permissions and administration | Inspect the list as the ordinary member. As the manager, reopen the existing **Manage channels** screen and find the new channels. | The ordinary member has no channel-creation action. The manager can still edit, move and remove channels through the existing administration tools. |
| C6 · Place channels | From the server menu, open **Manage channels → New category**. Move a text channel with the handle into that empty category. Add a voice room and a text channel. Reorder them, move the category and drag a child back to the top level. | The insertion line or highlighted category predicts the result. The other computer sees the mixed order live and after reconnect. No automatic headings appear. |
| C7 · Cancel or use the keyboard | Start dragging on a long list, scroll near the edge and press Escape. Then use **Move** and specify the destination and position. | Escape keeps the dialog open and leaves the list unchanged. Move applies once. The everyday list still accepts participant moves without reordering channels. |
| C8 · Read while in voice | Leave a draft in chat while connected to voice. Manage another room via Shift+F10. Hover and focus adjacent participants and the last visible row at 100% and 125%, including light mode. | The draft, selected conversation and voice room stay put. The card clears the dock, names remain readable, and Escape closes the card before Channels. |

## Mac and Windows · chat Members panel

Run R1–R4 when the alpha includes [issue #61](https://github.com/tommyri/sideband/issues/61). Use a text channel on a one-member test server and one on a server with enough members to scroll. Repeat at 760 × 600 and 1440 × 900. On macOS, set **System Settings → Appearance → Show scroll bars → Always** for the clipping check.

| Check | What to do | Expected result |
| --- | --- | --- |
| R1 · One member | Open **Members**, hover the only row, then focus it with Tab. | The whole row fits. Hover and keyboard focus leave the list height stable, with no scrollbar or clipped card. |
| R2 · Names and presence | Compare a member whose display name matches their username with one who has a different display name. Include a long name and an offline member. Repeat in light and dark themes. | Members are grouped by role. A matching name appears once. A distinct handle is legible, presence is next to the avatar, and initials remain visible when the row is highlighted. |
| R3 · End of a long roster | Scroll to the last person. Open their member-actions dialog. Check the full handle, role, presence and any current activity, then choose **Close member actions**. | The roster heading and close control stay reachable. The last person’s details and actions fit or can be scrolled into view. Returning keeps the same member focused and the roster at the same scroll position. |
| R4 · Keyboard return | From **Members**, open the panel with Enter. Tab to a person and open member actions with Enter. Repeat using Space. Press Escape to return to the row, then Escape again. | Focus returns first to that row, then to **Members** in the conversation header. The selected conversation and any unsent draft are preserved. |

## Mac and Windows · delegate channel creation and room administration

Run D1–D7 when the desktop alpha and the VPS image both include [issue #63](https://github.com/tommyri/sideband/issues/63). Use a disposable server with two existing rooms, a server administrator, a creator, an appointed room admin and an ordinary member. Give the last three separate memberships. Keep the administrator on one computer while testing each of the other memberships on the second.

| Check | What to do | Expected result |
| --- | --- | --- |
| D1 · Upgrade and defaults | Before upgrading, record the rooms a member with **Manage channels** can administer and which channels an ordinary member can see. Upgrade with the same data volume, then sign in again. | The administrator and existing channel manager keep their previous capabilities. Existing channels, role grants and visibility survive. An ordinary member starts without channel creation or administration. |
| D2 · Grant creation | Give only the creator’s role permission to create channels. With the creator signed in, create a top-level text channel and a voice room inside a visible category. Right-click one room, then use Shift+F10 on the other. Choose **Room settings**. Open the voice chat with one click and use the sliders beside Members. | Both rooms appear in the chosen location. Each route opens the correct settings. Escape restores focus. A single click opens the room’s messages. Neither action joins or switches voice rooms. |
| D3 · Keep authority within one room | As the creator, change a setting and a permitted access rule in a room they created. Check the result as the ordinary member. Compare an unrelated preexisting room from both computers. | The setting and access change apply only to the intended room. The creator has no administrative controls for the unrelated room, server roles or server bans. The ordinary member receives no room-management rights. |
| D4 · Appoint on a preexisting room | As the administrator, appoint the designated room admin to just one preexisting room. On the second computer, use that account to edit that room. Check the other preexisting room. | The app identifies the room being administered, the change is visible on both computers, and the appointment grants no control over the other room. |
| D5 · Revoke while connected | With that room’s settings open on the second computer and an edit pending, revoke the appointment from the first computer. Check the pending edit, then close room settings with Escape. Reconnect and check again. | The edit cannot change the room after revocation. The open panel explains the loss of access and removes Save. Escape returns focus to the channel row. Signing back in keeps the revocation in effect. The administrator can still edit the room. |
| D6 · Recover an absent creator’s room | Sign the creator out. As the server administrator, open one of the creator’s rooms, appoint a replacement and verify a change from that account. Restart the test server and reconnect. | Recovery works without the creator. The replacement’s rights persist only for the assigned room, and previous revocations still hold. |
| D7 · Confirm deletion | Leave the disposable room empty on both computers, then reopen it from the channel list. As its creator, open **Delete room…**, enter a different name, then cancel. Repeat with the exact room name and confirm. Repeat as an appointed admin on a disposable second room. | The empty room stays available. An incorrect name keeps **Delete room** disabled. Cancel returns to room settings. Confirmation removes only the named room on both computers. Other rooms and their appointments survive. |

## Mac and Windows · invite-only text and voice rooms

Run I1–I6 once the desktop alpha and VPS image both include [issue #64](https://github.com/tommyri/sideband/issues/64). Use a disposable community with a room creator, an ordinary member and a server administrator. Keep the ordinary member connected on the second computer. Give each test room a distinct name and use a unique phrase for its test message.

| Check | What to do | Expected result |
| --- | --- | --- |
| I1 · Private from creation | Create an invite-only text room and an invite-only voice room while the ordinary member watches the channel list. Post the test phrase in the text room. As the ordinary member, reconnect and search for the phrase. | The creator can open both rooms. The ordinary member sees neither room at creation or after reconnecting. Search reveals no private message or room name. |
| I2 · Invite to one room | Open **Room settings → Access**, choose the ordinary member by name and select **Invite to room**. Check the room’s access list, then open the room and reply from the other computer. | The locked room appears immediately on the second computer. The member can open it and reply. The private voice room stays hidden. The member uses their existing server membership. |
| I3 · Enter voice | Invite the same member to the voice room. Select it once on the other computer, then choose **Join voice**. | A single click opens room chat. Joining starts only after the member chooses **Join voice**, and the creator can see them in the room. |
| I4 · Remove text access | Leave the private conversation open on the member’s computer. Remove their text-room access from the creator’s computer, post a new message, then reconnect the member and repeat the search. | The private conversation clears and its entry disappears. The member cannot send into it or see new messages or search results from it. Access to the separately invited voice room still works. |
| I5 · Remove voice access | With the member in the private voice room, choose **Remove** beside their name in **Invited members**. Restart the test server and reconnect both computers. | The member disconnects from voice and loses the room entry. Reconnecting does not restore access to either revoked room. The creator retains both rooms. |
| I6 · Check authority and open rooms | Appoint a room admin to one private room and have them invite an ordinary member. Compare the other private room from each account. Create an open room and revisit a room that existed before the upgrade. | The appointed admin can manage invitations for their assigned room. Being invited grants no room administration. The server administrator can recover both private rooms. Open rooms and existing role restrictions keep working. |

## Mac and Windows · set up a Moderator role

Run MR1–MR8 for [roles and permissions #208](https://github.com/tommyri/sideband/issues/208), [default roles #178](https://github.com/tommyri/sideband/issues/178) and the [custom Moderator template #66](https://github.com/tommyri/sideband/issues/66). Use disposable servers and separate accounts for Admin, a prospective Mod, a peer and a lower-ranked member.

| Check | What to do | Expected result |
| --- | --- | --- |
| MR1 · Review defaults | Claim a new server and open **Roles and permissions → Roles → Mod**. Also inspect **Create role → Moderator**, then cancel. | Admin belongs to the first account. Mod is unassigned. User is automatic. The separate Moderator template still starts with Kick alone. |
| MR2 · Assign | Give the prospective Mod a lower-ranked custom role. Find them under **Members** and check **Mod**. Use **Check access** before and after **Save changes**. Include a private room and an override denying Manage messages. | The review changes no grants. After saving, the member has both roles and the automatic baseline. The private room stays hidden and the denied permission is absent. |
| MR3 · Verify powers | From the second computer try kick, time out, voice mute, deleting another person’s message and sending twice during slow mode. Try a ban and self-promotion. | The five grants work for eligible targets and rooms. A kicked member can rejoin. Ban and self-promotion fail. |
| MR4 · Check hierarchy | Give another member Mod. Move that peer to a visible full room, then try a hidden destination. Try to kick or mute the peer and move an Admin. | Only the visible peer move succeeds. The peer must also see the destination. |
| MR5 · Revoke | Inspect the member’s group online and offline. Reconnect, remove Mod while connected and recheck after another reconnect. | The highest role determines the group. Moderation rights disappear. The other grant and automatic User remain. |
| MR6 · Existing server | Upgrade a server with custom grants and overrides. Cancel **Create Mod**, then confirm it from two admins. Repeat on a server with an existing custom Mod and User. | Upgrade leaves all existing settings unchanged. Only one unassigned Mod is created on confirmation. A custom Mod blocks duplicate creation and retains its permissions. |
| MR7 · Preview one channel | In **Channels**, choose a visible text channel and Mod, then allow Send messages. Check a member’s access before and after saving. Try Inherit and Deny. | The explanation identifies the decisive role. Only Save changes affects the connected member. Other channels keep their previous rules. |
| MR8 · Concurrent edits | Change the same assignment or rule from two admin accounts. Save one, then try the other. Repeat with different targets. | The stale edit stays visible and cannot overwrite the newer change. Reload asks before discarding. Independent edits can save. |

## Mac and Windows · remove a device and an account

Use a test server where you are an administrator, and a test member on two computers.

| Step | Do | Expect |
|---|---|---|
| MA1 · Remove a device | Open **Server administration → Members → ⋯ → Devices…** for the member. Close Sideband on one of the member’s computers and wait 10 seconds. Remove that device, then open Sideband there again. | The list shows which computer is connected. The removed computer can’t sign in to that account. The other one stays connected. |
| MA2 · Remove a connected device | Pair the computer again and remove it while it’s connected. | It’s signed out at once and says that an administrator removed it. |
| MA3 · The only device | Choose **Remove** for the last device. | Nothing is removed. The dialog explains how to use a backup and offers to delete the account. |
| MA4 · Delete the account | Delete the member’s account while they’re connected and have written messages. | They’re told that an administrator deleted it. Everyone sees **Deleted member** on the old messages at once. A new invite lets them join with the same username. |

## Mac and Windows · adjust a friend’s voice

For [live voice volume #193](https://github.com/tommyri/sideband/issues/193), have two friends talk while one shares sound. Repeat from a voice tile and from **Members** at 760 × 600 and desktop size.

| Check | What to do | Expected result |
| --- | --- | --- |
| V1 · Live mix | Drag one voice rapidly from 100% to 65%. Use arrow keys, then Escape and reopen. | Only that voice changes locally. The other voice, shared sound and friends’ mixes stay unchanged. The final value survives closing. |
| V2 · Mute and reset | Set 0%, then 65%. Mute for me, reset to 100%, then unmute. | Zero does not toggle mute. Reset leaves mute on. Unmuting restores 100%. |
| V3 · Isolation | Set 65%. Switch rooms, reconnect and restart. Compare another listener profile and server. | The original mix returns only for that profile, server and friend on this computer. |
| V4 · Recovery | Interrupt the connection while adjusting. In a disposable profile simulate a failed write and close the menu before the failure. | No delayed edit reaches the next voice session. A failed save restores the last level and reports the problem. |
| V5 · Moderation | Compare an authorized moderator with a regular member. Drag a participant between rooms in Channels. | Server mute, Kick and Ban respect permission and rank. The member dialog has no move controls. Only permitted moves succeed. |

## Local profile recovery on an occupied Windows PC

Use two disposable accounts on the same server and keep a verified backup for each. Test at 760 × 600 and 1440 × 900, including 125% scaling.

| Check | What to do | Expected result |
| --- | --- | --- |
| LP1 · Link a second profile | Start on Windows with a chat draft while in voice. On the Mac choose **Manage → Add another computer**. On Windows choose **Use an existing profile → I have a link or code**, paste the private link, compare all three words and finish setup. Repeat with an expired code and a duplicate backup. | Both profiles remain available. Cancelling, expiry and a duplicate leave the list intact. Voice and the draft survive. |
| LP2 · Next membership | Give both profiles the same display name. Choose by username, restart and connect. | The saved account has the expected permissions and history. The other membership is still available. |
| LP3 · Remove locally | Try while connected, then disconnect. Test **Back up first**, cancel, then confirm the exact name. Reopen the app. | No deletion while connected. The backup requires its own confirmation. Startup no longer connects that account. The other account and the Mac still work. |
| LP4 · Last profile | Remove the last disposable profile with a verified recovery copy. | Link, restore and create have equal sizes and 8 px gaps in a row or stack. Restore from that copy. |

## Windows · watch and adjust sound

Use a matching build on two PCs and share a moving clock with sound. Leave the viewer undeafened.

| Check | What to do | Expected result |
| --- | --- | --- |
| VW1 · First picture | Watch a delayed stream. End one attempt before the first picture. Interrupt and restore playback after a successful start. | Connecting appears until the first picture. Only interrupted playback says Reconnecting. Ending returns to the room. |
| VW2 · Keep watching | Open the speaker, change volume, mute, unmute and press Escape. Repeat in Cinema, fullscreen, mini player and pop-out. | The clock advances continuously. Escape returns focus to the speaker. The viewing session and mix survive layout changes. |
| VW3 · Privacy | While mixing, open an unrelated dialog. Pause sharing, change source, then revoke access. | Menus remain protected. Pause and lost access immediately hide stale pictures and silence shared audio. |

## Mac and Windows · choose a profile for each server

[Issue #60](https://github.com/tommyri/sideband/issues/60) covers the FigCraft profile picker and per-server defaults. Run SP1–SP9 on Mac and Windows with the matched alpha. For SP3–SP6, use two test profiles with different usernames and visibly different roles on the same disposable community. Give a second community the same display name and a different address or QUIC port to check the scope of each choice.

| Check | What to do | Expected result |
| --- | --- | --- |
| SP1 · No profile | Start on a fresh installation. Paste an invitation and verify the destination. Create a profile and join. On a second installation choose **I already have a profile** after verification. | The first screen takes the invitation. Both names appear on the same screen. The supplied code stays behind **Edit**. **Link this computer** and **Restore from backup** both keep the server in view. The new profile gets its backup offer after the first successful message. |
| SP2 · Existing installation | Upgrade a single-profile installation with one profile membership. Reopen it. | The profile retains its server username, roles and history. The visit does not create a duplicate member. |
| SP3 · Use once | With two profiles and no default, open the first community. Compare each profile name and photo or initial with its server username. Choose one without remembering it. Disconnect and repeat with the other, using the keyboard. | Each choice opens its existing membership directly. The identity and roles in chat match the row selected. Both visits leave the next choice open. |
| SP4 · Remember, change and clear | Remember a profile for the first community, restart the app and choose Connect. Change that community’s default to the other profile, reconnect, then clear it. Check the second community after each change. | Connect uses the remembered membership in one action. Changing it takes effect on the next connection. Clearing it brings back the picker. The second community keeps its own behavior. |
| SP5 · Missing or declined profile | Try a remembered profile that is unavailable on this device, then a membership the test server declines. Dismiss each recovery screen once before choosing how to proceed. | The screen identifies the affected community and explains the failure. Dismissing it leaves the user disconnected. The app waits for an explicit choice before trying a different identity or password login. |
| SP6 · Credentials and saved sessions | Establish a session with each profile in turn. Quit, restart, then reconnect as the profile used first. Repeat after signing out the other profile. | Each profile opens its own membership and history. A previous session for the same address cannot sign the user in as the wrong person. |
| SP7 · Pair and recover one profile | Pair one test profile with a second computer. Separately restore only that profile’s backup on a fresh installation. Connect to the test community on each. | The paired and restored devices show that profile’s memberships and remembered choices. Neither receives the other identity, password credentials or a reusable session token. An older backup without defaults still restores the memberships. |
| SP8 · Sync a default across devices | Pair both profiles on both computers. On each computer, sign in once to each profile’s chosen sync server, then disconnect chat. Remember Studio on the Mac. Allow a sync cycle (normally 15 seconds while Sideband is running), then click Connect on Windows. Change or clear the default for that server on Windows, sync, and reconnect on the Mac. | Windows uses Studio in one click. The change or clear reaches the Mac. An already-connected session keeps its identity until the next connection. Other communities keep their own choices. |
| SP9 · Resolve an offline disagreement | With profile sync temporarily unavailable on both computers but the test community reachable, remember different profiles on the two machines. Restore sync. Connect, choose once, disconnect and reconnect. Then remember a choice and sync both computers. | After sync, Connect asks which profile to use. Choosing once leaves the disagreement open. Remembering a successful choice resolves it. Both machines then connect as the selected server username. |

### Discover the remember choice before connecting

Run SP10–SP13 on builds containing [#72](https://github.com/tommyri/sideband/issues/72). Use two profiles with known usernames on the same server. Clear the server’s default first. Repeat at **760 × 600** and **1440 × 900** on Mac and Windows.

| Check | What to do | Expected result |
| --- | --- | --- |
| SP10 · Read and choose once | Open the picker. Read it from the heading down, then Tab through the controls. Leave **Remember for this server** unchecked, Tab to a membership and press Enter. Disconnect and reopen the picker. | The remember choice and its paired-device explanation come before either membership in reading order. Tab reaches the checkbox before the rows. Enter connects as the selected username in one action. The next connection offers the picker again. |
| SP11 · Remember by keyboard | Open the picker, Tab to **Remember for this server** and press Space. Tab to the second membership and press Enter. Disconnect and reconnect. | Space changes only the checkbox. The membership row connects in one action. After successful sign-in, the server offers **Connect as** with that username on the next visit. |
| SP12 · Dismiss or choose by pointer | Clear the default, open the picker, check **Remember for this server** and close it before selecting a profile. Reopen it and click a known membership once with the checkbox clear. | Reopening shows an unchecked choice. Closing saved no default. One click connects with the chosen membership for this visit. |
| SP13 · Invitation and conflicting defaults | At the profile picker in INV2, Tab from the heading and then choose a profile new to the community. Repeat the keyboard path in the conflicting-default picker from SP9 using a known membership. | A new membership offers Remember once at confirmation, then waits for **Join with profile**. A known membership offers Remember before the rows. In the conflict case, a one-time connection leaves the choice open for next time. |

## Mac and Windows · keep the recovery words when leaving backup

Use a disposable profile on a build containing [#67](https://github.com/tommyri/sideband/issues/67). Run at **760 × 600** and **1440 × 900** on each desktop. Record the outcome and filename only. Keep the recovery words out of screenshots and bug reports.

| Check | What to do | Expected result |
| --- | --- | --- |
| BK1 · Interrupt before copying | Open **Settings → Profile and devices → Manage → Manage backup**. Save the file. Try Back, the Settings close button, Escape and a different settings section in turn. Choose **Return to recovery words** or press Escape in each confirmation. | The confirmation names the saved file, explains why the words matter, and initially focuses the safe return action. Returning shows the same 12 words for the same file. Keyboard focus returns to the words screen. |
| BK2 · Copy and return | Choose **Copy words**. Try switching to Audio and return to the words with the keyboard. | Copying alone still triggers the safeguard. The same words, filename and copy confirmation are present. There is no second save-file dialog. |
| BK3 · Leave deliberately | Request Audio again and choose **Leave backup**. Find the file you saved. Reopen Manage backup and create a second backup with a different filename. Repeat an explicit exit using Back or Close. | Sideband goes to the requested section, previous page or app. The first file remains on disk. Reopening starts a fresh backup, and the second file has its own words. |
| BK4 · Finish the handoff | Keep a test file and its words separately. Choose **I saved my key**, then **Done**. Navigate between sections and close Settings. On a spare installation, restore the test file using the saved words. | The words disappear after acknowledgment. Done opens Profile and devices. Navigation proceeds normally, and the matching words open the file on the spare installation. |

## Install from an invitation

For [resuming an invitation](plan/tasks/T-207-download-to-join.md), start
with a clean Windows x64 computer and repeat on Apple silicon. Use a private
test conversation, disposable single-use invitations and a reviewed
[matching alpha](desktop-releases.md#guest-installation-checks). Record the
browser, chat client, OS, processor, installer format and public build revision.
Keep the server address, invitation and raw logs out of reports. Use a new
invitation for each successful join.

| Check | What to try | Expected result |
|---|---|---|
| Install | Start with the host’s message and no app. Try both a verified domain and a private server. Install, then return to the same invitation. | No retyping. Confirm the address and both ports against the host’s message. **Join server** checks the destination and **Join with profile** confirms membership. Welcome opens without audio. |
| Retry | Cancel a download, decline the browser launch prompt, then retry. Separately reload or close the invitation tab and reopen the original message. Block clipboard access and try a manual paste from chat. | No automatic launch, trust change or use of the invitation. Only a deliberate action resumes setup. The first successful join uses the invitation once. |
| Unavailable | Try a phone, an unsupported processor, a missing or withdrawn release and a different revision with the same version. Let a disposable code expire during setup. | No substitute installer. A guest can find out how to continue on a supported computer or contact the host. An expired code can be replaced without creating a second profile. |
| Privacy | Allow a chat preview, then inspect the browser’s network and storage views, server access logs and installation command locally. | Previewing cannot spend an invitation. The server sees the invitation page path without the code. No private link, code, identity or server address reaches the download site or installer. No invitation is retained in website storage. |

Measure **installation** from opening the message to the desktop app being
ready and **joining** from there to the first message a friend sees. Note
retries, interruptions and any help separately. For guests with the app
already installed, skip the installation measurement. Continue with the
[first profile check](#first-profile-and-username).

## First profile and username

Use [the same start and finish](plan/tasks/T-205-first-profile.md#progress)
at 760 × 600 with the keyboard and 1440 × 900 with a pointer. Give an
unaided guest a private test invitation. Count each field entry as one
action. Record actions to Welcome and through the first delivered message.
Ask which name a friend sees, and how the guest would sign in on a new
computer. Repeat with a non-Latin profile name. Enter `👨‍💻🔥` and check that
Join stays disabled. Add `🎮` and check that Join becomes available. On a
separate account, register `Åse🌸`, reconnect and verify the spelling. Try
`åse🌸` on the same server with a fresh profile and check that it is taken.
Use INV5 for error recovery.
Keep codes, profile keys and recovery words out of the report.

## First headset check

Checks for [first voice setup](plan/tasks/T-206-first-voice.md). Start
on a Windows gaming PC with a USB headset and a different system default.
Repeat on macOS and supported Linux packages. Record the build, OS, window
size, input, output and talking mode. Try the keyboard at 760 × 600 and a
pointer at 1440 × 900. Use an isolated test account for permission changes.

| Check | Action | Expected |
|---|---|---|
| HS1 · Chat first | Open a private invitation, reach Welcome, send a message and start another draft. Skip the headset check. | No permission request, microphone capture, voice connection or change to the draft. |
| HS2 · Routing | Play the local cue on the system default, then the USB headset. Explicitly start the input test and talk into the selected microphone. | Report which device actually played the cue and whether the meter responded. No room participant receives the test. |
| HS3 · Interruption | Try a silent input, denied access and unplugging the active headset. Exit during startup and while the test runs. Reconnect the device and retry from Audio. | Closing a queued test cannot start capture later. Losing a device ends the test. A new test requires a deliberate action. Chat remains usable. |
| HS4 · Already in voice | While muted in a room, visit Audio and return to chat. Also try first setup without a push-to-talk key while disconnected. | Testing cannot take over voice or change mute. Missing key guidance leaves transmission off. |
| HS5 · Two-way voice | After the local check, explicitly join a room with a friend. Have each person say a short phrase and the other repeat it. | Record both directions separately from the local results. A moving meter or a completed cue alone cannot pass this check. |

## Mac and Windows · change the microphone while in voice

Join a test room with a second listener or device. Use a fresh installation
for the first join check, then apply **Voice activation** and unmute
before MIC1. Run at **760 × 600** and **1440 × 900** on each desktop.

| Check | Action | Expected |
|---|---|---|
| MIC0 · First join | On an installation without a saved shortcut, read the room chat, then join voice. Dismiss **You joined with your mic off** with **Later** or Escape. Use **Set up key** in the dock, record a key or supported mouse button and apply. | Reading chat leaves audio off. Joining prompts once and you can listen. Dismissal keeps the microphone off. After setup only the assigned shortcut can transmit. |
| MIC1 · Compare active and selected | Open dock **Audio**. Choose **Push-to-talk** and speak before applying. If prompted, choose a key. Use the keyboard to reach **Apply**. | Talking shows **Active now · Voice activation** and the pending Push-to-talk choice. Apply stays visible while scrolling. The other device can still hear you speak. |
| MIC2 · Interrupt a change | With Push-to-talk pending, open **Advanced audio** and return. Check the selection persists. Then try Close, Escape or another section. Use **Keep editing** or Escape to return, then repeat and choose **Discard change**. Reopen Audio. | The safe action has initial focus. Returning keeps the selection and focuses Talking mode. Discard takes you to the requested destination. Voice activation stays active and you stay in voice. |
| MIC3 · Apply and verify | Select Push-to-talk again and apply. Hold the assigned shortcut with Sideband focused, then in a game. Release inside the game. Repeat with Voice activation. | The same shortcut works in both apps. The voice bar’s icon is mint while you talk and clears after release and the configured delay. Voice activation follows its threshold. Reopening shows the applied mode. |
| MIC4 · Muted or reconnecting | Mute from the dock, open Audio and select another mode. Repeat while deafened and during a test reconnection if available. | Guidance explains the mute, deafen or connection state. Selecting a mode does not unmute you or resume transmission. Record which states you exercised. |
| MIC5 · Failed apply and retry | If a test audio device becomes unavailable and Apply fails, read the panel, restore the device or select an available one, and choose **Retry** or **Apply**. | The previous active mode remains visible alongside the pending selection and a recoverable error. A successful retry updates the mode. Record **Not run** if the device accepts the change normally. |
| MIC6 · Existing installation | On a test installation previously using Open microphone, launch and open Audio. Choose **Got it**, quit and reopen. | Voice activation is active. The notice appears once. Device choices, levels and saved shortcuts are unchanged. |
| MIC7 · Upgrade | Try an installation with both an old local key and a global binding, then one with only a local key. Check Cancel and Apply in Audio. Open Audio from Global shortcuts. | An existing global wins. The old local key alone never opens the mic before confirmation and Apply. Both routes show the same setting. |
| MIC8 · Delay | Try 0, 150, 350 and 2000 ms. Release mid-word, press again during the delay, then mute, deafen or leave during the delay. Reopen Audio after restarting. | Ask the listener which endings they hear. A new press keeps speech going. Mute, deafen and leave cut transmission immediately. Only an applied delay persists. |
| MIC9 · Access and conflicts | On Windows 11, try a key and Mouse 4 with a fullscreen game focused. Try a shortcut already assigned to mute. Test denied access where supported. | A conflict keeps the previous binding. An unavailable listener leaves push-to-talk silent and shows how to recover. Check the listening status after restoring access. |
| MIC10 · Sensitivity | Select **Voice activation**. Move **Sensitivity** right, then cancel. Apply −45 dBFS and compare a quiet phrase with −35 dBFS. Try the arrow keys at 125% and reopen Audio. | Right lowers the threshold by 1 dB per keypress. Cancel restores the saved value. The listener hears quieter speech at the more sensitive setting. Only the applied threshold persists. Mute and the connected room stay unchanged. |
| MIC11 · Live level | Before joining, use **Test mic** and stop it from Devices. In voice, speak, pause, then move the dot past the background level without applying. Mute and unmute. | The local test ends on Stop or after 10 seconds. The bar grows left and turns mint above the selected threshold. **Transmitting** follows the saved setting and quiet hangover until Apply. Muting clears the reading. Unmuting restores it. |

## Mac and Windows · identify the profile in the avatar card

Run these checks on a build containing [#70](https://github.com/tommyri/sideband/issues/70). Use a device profile and a second profile with distinct names and distinct usernames on one test server. Repeat at **760 × 600** and **1440 × 900**. If the list is hidden, open **Channels** to reach the rail.

| Check | What to do | Expected result |
| --- | --- | --- |
| AV1 · Connected as a second profile | Connect as the second profile. Open the account avatar using Enter or Space. Read the card from top to bottom. | The card shows the signed-in profile’s photo or initial, name, username and server. The device profile is named separately above **Manage profile** and **Linked devices**. |
| AV2 · Change the next connection | While still connected, use the server menu to set the device profile as the default. Reopen the avatar. Then disconnect and use the new default to reconnect. | The first card still shows the original signed-in identity and username. After reconnecting, the card shows the device profile first with its own server username. The **Device profile** row still names the device profile. |
| AV3 · Edit the selected profile | While the second profile is connected, choose **Manage profile → Edit profile** and change its name. Close Settings and reopen the card. | The edited profile has its new name. The other profile, current membership, server username and open chat remain unchanged. |
| AV4 · Switch servers or disconnect | Switch to another connected community with a different username. Check its card. Then select a disconnected server or disconnect the current one and reopen the card. | Each connected card identifies its selected community and account. The disconnected card shows **Device profile**, its name and **Profile settings**. The old community and username disappear. |
| AV5 · Keyboard and focus | In connected and disconnected states, open the avatar, press Escape, click outside, and then reopen and follow the link with Enter. Close Settings. | The card and its action fit at both window sizes. The action has focus when the card opens. Each dismissal returns focus to the account avatar. |

## Mac and Windows · GIF search and playback

Use two accounts and a [server configured for Gifbox](self-hosting.md#optional-gif-search).
Keep provider keys and sensitive search terms out of test artifacts.

| Check | Action | Expected result |
| --- | --- | --- |
| GIF1 · Browse | Try English, Norwegian and gaming searches. Record result relevance, response time and filtering. Try an empty search and an unavailable provider. | Featured or matching results credit Gifbox. A failed search can be retried or closed without affecting the draft. Only the server contacts Gifbox. |
| GIF2 · Send | Reply in text, room chat and DMs. Preview with the keyboard, back out, stage, remove and reselect. Send with and without text. Reload on the other computer. | Only Send posts. The other account sees the same GIF and reply in history. Loss of attachment permission blocks a new send. |
| GIF3 · Motion | Scroll out of view. Pause manually, scroll back, then turn autoplay off in Display and restart. Try reduced motion with autoplay on. | Hidden clips stop. A deliberate pause holds. The still has a working Play control. Ordinary videos stay paused. |
| GIF4 · Uploads | Attach GIF files below and above 5 MiB. Disable automatic loading. | The large upload waits for Load image. With automatic loading off, both wait. A manually loaded GIF still respects reduced motion. |

## Mac and Windows · Shared links

Use two accounts on the same server. Check a text channel, voice-room chat
and a DM. Choose public test links without invitation codes or private tokens.

| Check | Action | Expected result |
|---|---|---|
| LP1 · Public metadata | Send a public Open Graph article, a YouTube watch URL, a short youtu.be link and public x.com and twitter.com posts in separate messages. Reload history. | Live and reloaded cards agree. Useful titles and available descriptions appear. A login wall or missing public metadata leaves the link alone. Selecting a title opens the shared URL. No embedded player starts. |
| LP2 · Privacy | On one computer disable **Show link previews** in **Settings → Privacy** and restart. On the other, scroll a card into view and retry an unavailable thumbnail. | The first device displays plain links and makes no thumbnail requests. The second only requests images from Sideband. Check native network activity as well as the webview. |
| LP3 · Changes | Repeat the same URL twice. Edit it into angle brackets or delete the message while a card loads. Reload history. | A repeated URL has one card. Suppressed or deleted links never regain a card from a delayed response. |
| LP4 · Server policy | On an isolated test server, disable previews and restart. Send a new public link with both devices set to display previews. | Both keep the plain link. No metadata or image fetch reaches the site. |
| LP5 · Redirected picture | Share `https://www.bbcgoodfood.com/recipes/easy-pancakes` in a new message. Reload history. | The card shows the pancakes without choosing **Try again**, live and after reloading. |
| LP6 · Sharp thumbnails | On a high-density screen, share an article with a large photo and a link whose picture is a transparent logo. Move the window to an ordinary screen and back. | The photo is as sharp as the text around it on both screens. The logo has no black or white box and no fringe around its edges. |
| LP7 · Post pictures | Share a Bluesky post with one photo, one with several, a text post, a profile and a post that quotes a photo. Share an X post with a photo. Share Nostr notes with a photo and with a quote. | Photos appear below the text of their own post. Author portraits stay in the round frame. A quoted post's photo and a profile's banner never appear as the post's picture. X shows text only. |
| LP8 · Maps pictures | In Google Maps on a computer, share a place and a route with the map in view. Also share a place name without a map position, and a place from a phone. Compare desktop and compact widths. | Each card keeps the place or route name and opens the shared address. A picture shows the area of that place or route. Without a map position the card has text only, never a map of somewhere else. |
| LP9 · Open an image | In one message, share an article with a photo, a public album or post with several images, and a YouTube video. Scroll up a little. Select the second image, use the arrow keys, zoom with **+** and **−**, then press Escape. Open it again with Enter and choose **Open link**. Repeat after reloading history, in room chat and in a window of 760 × 600. | The viewer opens at the image that was selected and becomes sharper without moving. Previous and Next pass the images of the message and skip the video, which still plays from its card. Escape returns to the same place in chat, with focus on the image that was opened. **Open link** opens the shared URL in the browser. |
| LP10 · Removed while open | Keep an image open. From the other account, send several messages, then delete the message with the image. In another try, turn off the network for the server before opening an image. | New messages do not move the reader. Deleting the message closes the viewer and puts the cursor in the message box. Without the larger copy, the viewer keeps the card's image. An image that never loaded says **Image unavailable** and offers **Try again**. |
| LP11 · Details | Share a news article, a recipe, an event and a product, each on its own and then three in one message. Compare desktop and compact widths, live and after reloading. | Full cards show the site's icon, and the author and date when the site gives them. Facts are below the title on a full card and in place of the description on a small one. A site without a usable icon has a globe. |
| LP12 · Files and short links | Share links to a PDF, an MP3 and a ZIP file, and a short link to an article. Open each. | Files show name, type and size, and open in the browser. The short link's card names the site it leads to and “via” the short one. |
| LP13 · Music, podcasts and channels | Share an album and a song from Bandcamp, Tidal or Deezer, a Mixcloud mix, an Apple Podcasts show and one of its episodes, a Kick channel and one of its recordings, a PeerTube video with a start time and a podcast's feed address. Send some alone and three in one message. Compare desktop with 760 × 600, live and after reloading. | Each card says what the link is, with the creator, and the length or number of tracks when the site gives it. A show is not an episode, and a channel is not a recording. No card says that a channel is live. Selecting a card opens the shared address with its start time. |
| LP14 · Hidden links and Copy link | Send only a link, a link on a line below some words, a link inside a sentence, and four links. Hover over a card, then reach it with Tab. Choose **Copy link** and paste. Choose **Hide link preview**, then **Show link preview**. Repeat with a post and an invitation. | A link on its own line is not written out while its card shows. The link in a sentence and the fourth link stay. **Copy link** copies the shared address, with its start time, and shows **Copied**. Hiding the card writes the link out. The buttons cover no other text or button. |
| LP15 · Places, documents and code | In separate messages, share an Apple Maps place, an OpenStreetMap place, a public Google document, a public GitLab issue and a Gist. Then share the first three in one message. Compare desktop and a window of 760 × 600. Reload history. | Each card names the place, document or issue and says what it is. Both maps have a pin and **Open in Maps**, and the Apple map shows that place. The Gist shows its first lines in a block, one below the other. Three links give one full and two small cards on desktop, and three small ones in the small window. Live and reloaded cards agree. |
| LP16 · Papers and events | Share an arXiv PDF link, a DOI of a publisher that needs an account, and a public Google Calendar event. | The papers have title, authors and journal or date. The event has its start with a time zone, and its place. |
| LP17 · Private and expired | Share a Google document that only you can open, a deleted Gist and a link to a calendar feed that ends in `.ics`. Use throwaway content. | The links stay plain. No card shows a sign-in page, and the document's owner gets no access request. |
| LP18 · Games | Share a Steam game that is on sale, on its own, and then games from Steam, GOG and Nintendo in one message. Share a removed Steam game. Compare desktop and compact widths. | A single game has a large card with name, maker, systems and artwork, and no price or sale. Several games have a large card first and small ones below; on a compact screen all three are small. The removed game stays a plain link. Every card opens the shared address. |
| LP19 · Workshop, players and mods | Share a Steam Workshop item, a guide, a screenshot, a public profile and a missing profile, and a mod from Modrinth and one from CurseForge. | Small cards name the maker, what it is and the game. The screenshot is a large picture. The profile has its portrait. The missing profile and the CurseForge link stay plain. Nothing is downloaded or installed, and no game client starts. |

For a wider check of what public sites return, run the opt-in report on the
198 links in `crates/ss-server/src/previews/public-links.txt`. It contacts
those sites from your computer. It counts cards, pages it couldn't reach,
pages without usable metadata, thumbnails from the main image or an
alternative, failed downloads and cards without an image. Set
`SIDEBAND_PREVIEW_CASES` to use other links.

```bash
cargo test -p ss-server --lib -- live_preview_providers --ignored --nocapture
```

On 29 December 2026 it gave 146 cards from 170 links. 86 had a thumbnail, all
from the main image, and 56 offered none. Four downloads failed. 18 pages
couldn't be reached and six had no usable metadata. Some links are private or
gone on purpose. Three Codeberg and three PeerTube links were too slow in that
run and got their card when they were tried again. The report asks for all links
at once, and the server sends one request to a host at a time, so slow sites
with several links can run out of time.

For the providers with their own rules:

| Provider | Links | Thumbnail | Text card, no image offered | Failed |
|---|---|---|---|---|
| X | 2 | 0 | 2, one of them with a photo | 0 |
| Bluesky | 8 | 4: a photo, several photos, a video still, a photo with a quote | 4: a profile, a text post, a shared link, a quoted photo | 0 |
| Nostr | 7 | 3 | 2: a text note and a quote | 2 downloads: photos of 12 and 24 megapixels are over the image size limit |
| Google Maps | 9 | 4: a place and a route with a map position, each also as a short link | 4: a place, a pin, directions and a short link without one | 1 page: `maps.google.com` stops at Google's consent page |
| Apple Maps | 5 | 4: places, a pin and a route | 1: a search without a position | 0 |
| OpenStreetMap | 5 | 0 | 5 | 0 |
| Google documents and Drive | 6 | 2 | 2: a file and a folder | 1 download: a cover Google no longer has. 1 page: a document that doesn't exist |
| Dropbox, Notion, Figma | 6 | 2: a PDF and a design | 0 | 4 pages: a Dropbox link without its key, both Notion pages and a Figma Community file |
| GitLab, Codeberg | 10 | 1: a project's logo | 8 | 1 page: a project that doesn't exist |
| Gist, Pastebin | 6 | 0 | 4 | 2 pages that don't exist |
| arXiv, DOI | 14 | 1: PLOS | 12 | 1 page: a DOI that doesn't exist |
| Google Calendar | 3 | 0 | 3 | 0 |

## Mac and Windows · Return to a reply draft

Run on each desktop at **760 × 600** and **1440 × 900**. Keep the second computer signed into the same test channel so you can inspect the posted message and delete an original while the first computer is browsing. In the [FigCraft workspace](design/Sideband%20workspace.figcraft), compare **Chat and voice → Preserve a reply draft · #69 → Original message unavailable · compact** and its wide counterpart.

| Check | What to do | Expected result |
|---|---|---|
| RP1 · Return from voice | Reply to a message and type two lines. Select an unjoined voice room once, then reopen the text channel and send. On the second computer, follow the reply reference. | The same author, excerpt and two lines return. Reading leaves voice unjoined. Exactly one reply arrives and its reference opens the original message. |
| RP2 · Keep drafts separate | Start another reply. Visit a different conversation, then sign into the same server with another membership. Return to the original membership and channel within the same app session. | Only the original conversation and membership show the draft and its reply target. Cancel reply keeps the typed text. |
| RP3 · Handle a deleted original | Start a reply, open room chat, then delete the original from the other computer. Return to chat. Press Enter in the draft, then activate **Continue as new message** with the keyboard. | The inline notice explains that the original is unavailable. Send is disabled. Enter posts nothing. Continuing returns focus to the editor with the same text. A separate Send or Enter posts it once as a standalone message. |
| RP4 · Reply to an older message | Reply to a message several history pages back. Open room chat, reopen chat at the newest page, then send. Inspect the reference on the other computer. | The composer keeps the reply to the older message. The recipient can follow its reference. |

## Mac and Windows · Join from a copied server invitation

Use a matching server and desktop build. Start with a Windows guest, then repeat on macOS and supported Linux packages. Use disposable one-use invitations, both a self-signed server and a verified public domain, and a separate HTTPS port. Record OS, build, chat client and outcome. Keep private links, codes and identifying details out of reports.

| Check | What to do | Expected result |
| --- | --- | --- |
| INV1 · Open or paste | On the host, use **Copy link** and **Copy invitation**. Try opening and pasting in Discord and Steam separately. Test with Sideband closed and already running. Also deny clipboard access and use manual copy. | For HTTPS, only **Open Sideband** hands off. Direct links and the complete message also work as paste. The address and both ports are visible. **Join server** has focus and the same accessible name. The instructions explain that profile choice comes before joining. A browser preview and desktop review leave the invite unused. Record which chats allow clicking. |
| INV1a · [Windows and Brave](https://github.com/tommyri/sideband/issues/186) | With Sideband fully quit, open a fresh web invitation in Brave and choose **Open Sideband**. Compare the review with pasting the same invitation. Cancel, leave Sideband running and repeat. Check default and split ports. | Both routes show the same host, voice and HTTPS ports and included code. Cancel leaves the invitation usable. Confirm **Verified domain** and join once through INV2. Record the Windows, Brave and Sideband versions, launch state and outcome only. |
| INV2 · Check the destination | Choose **Join server** and cancel before **Join with profile**. Retry, name or select a profile, then join. Repeat with a verified domain. | **Matches your invitation** or **Verified domain** appears without a manual comparison. Cancelling saves no new trust. Only **Join with profile** uses the code and creates the new membership. Verify a message on the host. |
| INV3 · Another invitation | With a split-port invitation open, deliver a duplicate, a malformed link and a different invitation. Try Escape, then **Replace invitation**. | The first two cannot replace the current request. **Keep current** has focus and Escape keeps the first one. Replacement clears the old code, ports and comparison. |
| INV4 · Address only | Enter the address and any separate HTTPS port by hand. Choose **Find server**. Expand and hide **Security details**. Try Cancel and Escape, then **Trust and continue** on the known test server. | First-use trust is explicit, details are optional and cancellation saves nothing. The invite code can be supplied on the join screen. The next visit skips the question. |
| INV5 · Creation and restore | With a fresh installation, paste a complete invitation. After trust, cancel restore, then restore a test backup. Separately create a profile named Åse Lund, enter a valid username and go Back and forward. Retry a rejected code. | No repeated setup or paste. The destination, username and current code survive correction. A new username starts blank. A taken username or rejected code creates no duplicate key or new saved trust. A locked keyring never creates a replacement. |
| INV6 · Arrival | With keyboard and pointer, try a default page, a custom page with a #general shortcut, a hidden or removed #general and a voice-only server. | Welcome has focus. No channel opens or becomes read. At most one **Open #general** appears, only with access. A single click reads messages. **Join voice** starts voice. |
| INV7 · First message | Quit before sending. Relaunch, send a rejected message, then send successfully while starting another draft. Try Later and Save a backup on separate profiles. | Only a delivered message triggers the inline reminder. The next draft and caret stay intact. Check the file and separate words, then return to chat. No repeat after Later, completion or restore. |
| INV8 · Interruptions | Open an invitation during preferred startup, a pairing request and while in voice with an unsent reply. Cancel the review. | No automatic sign-in for that launch. The preference survives. Pairing can finish. Voice and draft stay intact. |
| INV9 · Stop on conflict | Change the invite identity, the HTTPS peer, the server identity after preview and a public certificate on separate disposable setups. Retry with a new link against saved trust. | No sign-in, trust replacement, code use or override. The guest knows to contact the host. Record time to Welcome separately from joining voice. |

## Preferred server on launch

Run on an installed build at 760 × 600 and 1440 × 900. Record the OS, build,
server and profile aliases, and any differences from the [approved walkthrough](plan/notes/invitation-trial.md#figcraft-walkthroughs).
Use disposable profiles. Keep codes, keys and backup contents out of the results.

| Check | What to do | Expected result |
|---|---|---|
| START1 · Off by default | Start with no preference. Set a server’s default profile, quit fully and reopen. Repeat on a paired computer. | Neither device connects automatically. |
| START2 · Opt in | Enable on Welcome, visit another community, quit and reopen. Change the selection under Personal settings → Startup, then repeat. | One connection to the chosen membership. Focus is on Welcome. No open channel, read receipt, voice, microphone prompt or share. The paired device is unchanged. |
| START3 · Manual control | During a delayed connection, try Cancel, Escape on a foreground launch, switching servers and Add server in separate launches. Disconnect or bring the window forward. Then choose **Choose manually** in Startup and relaunch. | The later action wins. A late reply never reopens the server or interrupts an invitation. No automatic retry or connection after disabling. |
| START4 · Recovery | Try an offline server, locked profile, changed test certificate and removed membership. Restore access and explicitly retry. | No loops, silent fallback, trust approval or new profile. **Review change** explains the stop. **Stay disconnected** leaves saved trust alone. A removed preference stays cleared. A retry after recovery reaches Welcome. |

## Mac and Windows · Find Help in Settings

Run on a build containing [#74](https://github.com/tommyri/sideband/issues/74), on each desktop at **760 × 600** and **1440 × 900**. If the list is hidden, open **Channels** to reach the rail. Run each check once with the mouse and once with the keyboard. Open **Settings → Help**, Tab to an action and press Enter on the item.

| Check | What to do | Expected result |
| --- | --- | --- |
| HLP1 · Find Help | Open the gear, then **Help**. | Join a server, microphone help, linking, the user guide, problem reports and guided tests are reachable with the keyboard at both sizes. |
| HLP2 · Join a server | Choose **Join a server**. Close the dialog with Escape. | **Add server** opens with **Server address or invitation** focused. Closing it returns focus to **Join a server** in Help without changing the open conversation. |
| HLP3 · Fix the microphone | Choose **Fix my microphone**, use **Check your headset**, then close Settings. | Settings opens on **Audio** with **Microphone** focused and the permission state visible. Closing returns focus to the **Settings** gear. |
| HLP4 · Link another computer | Choose **Link another computer** on a computer with a profile, then on one without a profile. Close each screen with Escape. | With a profile, **Add another computer** checks sync or displays a private link. Without one, **Use your profile on this computer** explains how to start. Escape cancels any pending request. |
| HLP5 · Open the guide and guided tests | Choose **User guide**. Then choose **Guided voice tests**, start a run, close the panel and reopen **Help**. Finish or discard the run. | The browser opens the user guide at the installed alpha’s revision. A local build opens the current guide on `main`. The test panel opens unchanged. While the run is active, the item reads **Guided voice tests · running**. |

## Mac and Windows · bundled Inter font

Run on builds containing [#76](https://github.com/tommyri/sideband/issues/76), with both computers on the same server so they show the same channels and messages. Check at **760 × 600** and at **1440 × 900**. If the display can't fit 1440 × 900, use the closest size and record it. Record the Windows version and display scale. The browser suite only checks that Chromium renders the bundled font. These checks cover WKWebView on the Mac and WebView2 on Windows. Use a voice room with a long name, such as **Field recording and late-night listening with the whole production crew**.

| Check | What to do | Expected result |
| --- | --- | --- |
| FT1 · Compare headings | On each computer, open the long-named room’s chat and then the **general** channel. Place the two windows side by side, at the same size, and compare them with the FigCraft frames. Look at the room heading, **Join voice** and the channel heading. | Both computers use the same typeface as FigCraft. Long names truncate in the header and the full name appears on hover. Room names are bold and section headings semibold, with matching weight on both computers. Neither window falls back to San Francisco or Segoe UI. |
| FT2 · Compare labels | Use the sidebar at both sizes. Compare the server name, the channel and room labels, the voice dock buttons and a Settings footer such as **Cancel** and **Save shortcuts**. | Labels wrap or shorten with an ellipsis at the same point on both computers. No button label wraps, clips or overflows its control. |
| FT3 · Wrap a message | Send: `Bring the field recorder, two spare batteries and the long XLR cable. We meet by the north entrance at seven, walk to the reeds, and record until the light goes.` Then send ``*soft* **loud** `code` Привет 你好 👋``. | The long message breaks at the same words on both computers at each size. *soft* is a true italic and **loud** is bold. `code` uses a monospace font. The Cyrillic matches the surrounding text. The Chinese and the emoji come from system fonts and show no empty boxes. |
| FT4 · Ignore an installed Inter | Repeat FT1 on a computer or spare OS account with a different Inter installed, such as the Google Fonts version. Record **Not run** if you have none. | The headings break at the same words as on a computer without Inter installed. |

## Mac and Windows · Keep syncing through a sync server outage

Run on a build containing [#49](https://github.com/tommyri/sideband/issues/49), on each desktop at **760 × 600** and **1440 × 900**. You need two test servers that offer profile sync (Friday Games and North Studio below) and a third community that offers sync (Soundcheck). Link the Mac and Windows, and sign in with the profile on every server from both computers. To take a server offline, stop it or block its HTTPS port.

| Check | What to do | Expected result |
| --- | --- | --- |
| OUT1 · Add a second server | On the Mac, open **Profile sync**, choose **Add a second server**, then **Use North Studio for sync**. Wait 15 seconds and open **Profile sync** on Windows. | Both computers list Friday Games and North Studio. **View sync activity** reads **Synced to 2 of 2 servers**. |
| OUT2 · One server offline | Stop Friday Games. On Windows, join a new community. Open **View sync activity**. Close Sideband on Windows, open the Mac and wait for one sync. | Windows reads **Synced to 1 of 2 servers**: Friday Games is Offline and North Studio is Up to date. The Mac lists the new community and enters it as the same member. Neither computer shows 1 of 2 before North Studio has the change. |
| OUT3 · Both offline, then back | Stop both servers. Join or leave a community on Windows, quit and reopen Sideband. Start North Studio, then Friday Games. | The page reads **Saved on this device** before and after the restart. It moves to **Synced to 1 of 2 servers**, then **Synced to 2 of 2 servers** without any action. **Check again** speeds this up. Screen readers announce each change. |
| OUT4 · Replace an offline server | Keep Friday Games stopped. On the Mac choose **Replace a sync server → Friday Games → Use Soundcheck**. Then sign in to Soundcheck on Windows. | The button reads **Saving a copy to Soundcheck…** until the switch completes. Friday Games is never contacted. Both computers then list Soundcheck and North Studio. |
| OUT5 · Lose the connection while replacing | Block Soundcheck’s HTTPS port just after choosing **Use Soundcheck**, or quit Sideband during the save. Then unblock it and try again. | An interrupted attempt says Soundcheck didn’t confirm a current copy, and Friday Games is still listed. After a restart the old pair is still listed. Trying again completes. |

## Mac and Windows · Stop sync or remove a stored copy

Use two disposable profiles, two test servers and separate backups. Pair Alex on both computers and choose both servers for Alex. Sign in as Jules separately on one computer.

| Check | What to do | Expected result |
| --- | --- | --- |
| SY1 · Keep one | Stop Friday Games. In Alex’s sync settings, open **Manage** for North Studio. Go back and remove Friday Games instead. | Removing North Studio is blocked. Friday Games can be removed after North Studio confirms Alex’s changes. The second computer adopts this when it syncs through North Studio. Both memberships remain. |
| SY2 · Last server offline | Stop North Studio too. Open **Manage**, check **Back up first**, then cancel. Return and choose **Turn off sync**. Restart and reconnect. | Cancel kept the choice. Turning sync off acts only here and stays off after restart. Changes remain local. Jules is unaffected. |
| SY3 · Delete separately | Select **Details** while offline. Reconnect as Alex and review **Delete stored copy…**. Press Escape. Review again and change the copy from the other device before confirming. | A failed check never claims deletion. Escape sends nothing. A newer copy requires a fresh review. |
| SY4 · Confirm one copy | Stop sync on the other computer too. Sign in as Alex and confirm **Delete copy** for Friday Games only. Restart. | Friday Games confirms absence. North Studio still appears in Stored copies. Neither membership, profile nor backup changes. No pending deletion retries. |

## Mac and Windows · Remove a lost computer

Run on a build containing [#51](https://github.com/tommyri/sideband/issues/51) at **760 × 600** and **1440 × 900**. Prepare a Mac and a Windows PC that share a profile and its sync server (Friday Games), plus a second community (North Studio). Save a backup on the Mac first.

| Check | What to do | Expected result |
| --- | --- | --- |
| LD1 · Recover onto Windows | Treat the Mac as lost. On a fresh Windows installation, choose **Restore from backup**, open the Mac's file with its words, then choose **Review devices**. Connect to Friday Games. | Windows lists itself as **This device** and the Mac by its computer name. Friday Games opens as the same member with the same role. |
| LD2 · Confirm the removal | Stop North Studio. Choose **Remove** beside the Mac. Read the confirmation, press Escape, then choose **Remove** again and confirm. | The confirmation names the computer that stays linked, says **North Studio is offline** and describes downloaded data and older backups. Focus starts on **Keep device**, and Escape returns it to **Remove**. |
| LD3 · Immediate rejection | With the Mac still running and connected to Friday Games, confirm the removal on Windows. | The Mac leaves Friday Games at once and can't sign in again there. Its sync status can no longer reach the sync server. |
| LD4 · Pending until reconnect | Restart Windows Sideband. Start North Studio again. If Windows has signed in to North Studio before, wait about 15 seconds or choose **Check again**. Otherwise open North Studio in Sideband first. | The row reads **Removal pending on 1 offline server** with **North Studio · waiting to reconnect** until North Studio is reachable. Then the page announces **MacBook removed from all servers**, and the Mac can't sign in to North Studio. |
| LD5 · Old grants and backups | On a third computer, restore the Mac's old backup and connect to Friday Games. Then save a new backup on Windows and restore it on that computer. | The old backup can't add the computer. The new backup can. **Save a new backup** disappears after the new backup has been saved. |

## Mac and Windows · Name a server

Test local server names at **760 × 600** and **1440 × 900**. Use a Mac and a Windows PC that share a profile and its sync server (Friday Games), plus a second server (Night Shift) saved under a separate, unsynced profile. See **Chat and voice → Name a server · local names** in FigCraft.

| Check | What to do | Expected result |
| --- | --- | --- |
| SN1 · Rename by keyboard | On the Mac, Tab to the **⋯** server menu on Friday Games, open it with Enter, choose **Rename…**, type `Tuesday crew` and press Enter. | The Name field opens focused, shows **Friday Games** as its placeholder and says the name syncs to paired devices. The rail initials, tooltip, heading and voice dock show **Tuesday crew**. The heading's subtitle reads **Friday Games · fridaygames.example:443**. Focus returns to the menu button. |
| SN2 · Rail menu | Right-click the Night Shift icon, then press Escape. Focus the icon and press Shift+F10, then choose **Rename…**. Click the icon afterwards. | The menu opens at the icon and Escape returns focus to it. The dialog says the name stays on this computer. A plain click still switches to the server. |
| SN3 · Sync and reconnect | Wait one sync cycle (about 15 seconds), then look at the Windows rail. Disconnect and reconnect Friday Games on both computers. | Windows shows **Tuesday crew** without reconnecting. Reconnecting keeps the name on both. |
| SN4 · Clear and conflicts | With sync paused on both computers, rename Friday Games differently on each. Restore sync and wait two cycles. Then choose **Use server name** on Windows. | Both computers settle on the same name. After the clear, both show **Friday Games**. |
| SN5 · Invitations and backup | Create an invitation for Friday Games while it has a local name. Then save a backup on the Mac and restore it on a fresh installation. | The invitation text uses **Friday Games**. The restored profile shows **Tuesday crew**. An older build reports a different backup format for this file. |

## Windows · Activity and games

Use a Windows PC with one Steam game, one Epic game and Minecraft: Java Edition, and a friend on the same server. Matching client and server revisions are required.

| Check | What to do | Expected result |
| --- | --- | --- |
| ACT1 · Off by default | On a fresh installation, start a game before opening **Settings → Activity**. | The friend sees no activity. **Share the game I’m playing** is off. |
| ACT2 · Share a game | Turn on the server and **Share the game I’m playing**. Start the Steam game, then close it. Repeat with the Epic game and with Minecraft, started from its own launcher. | Settings previews the exact name. The friend sees it with a game icon and the time played. It goes away within about 20 seconds of closing. |
| ACT3 · Nothing else | Close the games. Open a browser, the Minecraft launcher without starting the game, and a game that no store installed. | The friend sees no activity. |
| ACT4 · Hide and stop | With a game running, choose **Hide this game**, then show it again. Then turn sharing off. | The name disappears and returns, then stops at once. |
| ACT5 · Own words | With a game running, set `Up for a game` for 30 minutes. Clear it. Set it again and wait. | Your words replace the game. Clearing them, or their time running out, brings the game back. |
| ACT6 · Connection | With an activity set, disconnect the network, reconnect, then quit Sideband. | The activity returns after reconnecting without a restart of its time. It’s gone for the friend once you’re offline. |
| ACT7 · More stores | Start and close one installed game each from GOG, Ubisoft Connect, Battle.net and the Xbox app. Leave the store apps open. | Each game shows its exact name. The store apps show nothing. |
| ACT8 · Add a game | Start a game that no store installed. Choose **Add a game…**, pick it and give it a name. Restart Sideband with the game open. Then choose **Remove**. | The friend sees only the name you typed, with the time since the game started, also after the restart. It’s gone after **Remove**. |

## Workspace redesign on an installed build

Start on a Windows gaming PC. Use two accounts on separate computers with matching client and server revisions. Share only test content. Repeat on macOS and Linux, and add a third person for simultaneous shares. Record the build, OS, display scale, interface size and any failures on [the workspace ticket](https://github.com/tommyri/sideband/issues/181).

| Check | What to do | Expected result |
| --- | --- | --- |
| WS1 · Join | Mute before joining. Open a room once, then choose **Join voice**. Repeat using a desktop double-click. Test deafen separately. | One click opens chat without switching audio. A fresh join keeps the chat in the main area, and **Show people in voice** shows everyone in its place. In a wide window, **Room chat** then opens it beside them. Confirm mute and deafen with the other person. |
| WS2 · Return | Scroll up in room chat and start a reply. Open Members and Search, read a result, then reopen chat. Browse a different channel and click the connected room. | Voice stays connected. The draft, reading position and last panel survive. Repeat with **Show people in voice** and the panel closed. |
| WS3 · Share | Share a window, then a display. Open and dismiss the local preview. Have a friend send test messages just before starting, during capture, while paused and while changing sources. Stop and try again with previews disabled. | No self-subscription or extra audio. The viewer sees no automatic Sideband message text during capture. Unread counts work. Pausing clears the picture and sound. Stopping restores the prior preference without replaying alerts. |
| WS4 · Watch | Move the pointer over live video after three idle seconds. Try keyboard focus and an open menu. Collapse the people strip, switch between streams, enter and exit Cinema and fullscreen, then browse away and return. | Controls reappear over native video and stay while in use. Check picture bounds, audio sync, mini player, stream choice and panel restoration. |
| WS5 · Resize | Repeat at 760 × 600 and 1440 × 900, with 125% interface size and reduced motion. Move between monitors with different scales if available. | Channels stays beside the chat at 760 × 600. **Join voice**, Send, mute, pause and stop remain reachable. Video stays within its bounds as panels and alerts change. |
| WS6 · Scrollbars and panel edges | On Windows and Mac, in dark and light, scroll a long chat, channel list and settings page. Hover and drag each scrollbar. Then hover the edge of Channels and Members, drag it, and reach it with Tab. | Scrollbars are slim pills without a track and grow a little under the pointer. Panel handles stay hidden until hover or focus. Dragging the channel list's scrollbar never resizes the panel. |
| WS8 · Sound packs | Under **Settings → Notifications → Sounds**, install a TeamSpeak 3 pack and a Sideband pack. Preview, save and restart. In voice, mute, leave and have a moderator move, kick and ban a test account. Repeat a kick while in voice on another server. Remove the pack in use. | The file window shows both kinds of file. Every sound plays at about the volume of Wood, also after the restart. Kicked and banned play once each, and joining a room never waits for a sound. Removing goes back to Wood. |
| WS9 · Sound pack maker | On Windows and Mac, choose **Make your own** under **Sounds**. Drop in an MP3, an M4A and a file that isn't audio. Drag the part to play and type its times. Add a recording of several hours while in voice, and use the part that is read. Close the app, open the draft again, share it as a file and install that on another computer. Save and use the pack, then change it. | Files land on the sound they're named after, and the wrong file says why it can't be used. The part you hear is the part in the box. Voice and the app stay smooth while the long file is read. The draft is still there. The shared file sounds the same on the other computer. |
| WS7 · Pinned messages | On the Mac, pin a message in a text channel and one in a voice room’s chat, without joining voice. Keep the list open on Windows as a member without Manage messages. Edit one pinned message, delete the other, and restart the server. Jump to an old pinned message with an unsent draft. | Windows shows each change at once and offers no way to unpin. The edit shows, and the deleted message is gone. Pins are still there after the restart. The draft and voice stay as they were. |

## Run record

Copy this row for each alpha tested. Use **Pass**, **Fail** or **Not run** for each check. For failures, include the check ID, the action taken and the exact message. For M1–M4, record the prompt counts even when zero.

| Date / tester | Desktop tag and commit | macOS / Windows versions | VPS image tag | Windows W1–W5 | Mac M1–M4 and prompt counts | Settings S1–S3 (Mac / Windows) | Build B1–B3 (Mac / Windows) | Alignment A1–A3 (Mac / Windows, theme and scale) | Display DSP1–DSP4 (Mac / Windows) | Updates U1–U5 (Mac / Windows EXE or MSI, feed versions) | Profile P1–P8 (when available, Mac / Windows) | Join J1–J6 (Mac / Windows) | Channels C1–C5 (Mac / Windows) | Members R1–R4 (Mac / Windows) | Channel delegation D1–D7 (Mac / Windows) | Private rooms I1–I6 (Mac / Windows) | Moderator roles MR1–MR6 (Mac / Windows) | Server profiles SP1–SP13 (when available) | Backup BK1–BK4 (Mac / Windows) | Microphone MIC0–MIC7 (Mac / Windows) | Avatar AV1–AV5 (Mac / Windows) | Reply drafts RP1–RP4 (Mac / Windows) | Invitations INV1–INV7 and startup START1–START4 (Mac / Windows) | Help HLP1–HLP5 (Mac / Windows) | Fonts FT1–FT4 (Mac / Windows) | Failures or follow-up |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Pending | `v0.1.4-alpha.10` (commit pending) | Pending | `0.1.4-alpha.10` | Not run | Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | |
| Pending | `v0.1.4-alpha.9` (`aa0f5f5`) | Pending | `0.1.4-alpha.9` | Not run | Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | |
| Pending | `v0.1.4-alpha.8` (`469fc4f`) | Pending | `0.1.4-alpha.8` | Not run | Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | |
| Pending | `v0.1.4-alpha.7` (`a50f494`) | Pending | `0.1.4-alpha.7` | Not run | Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | |
| Pending | `v0.1.4-alpha.6` (`acddcbc`) | Pending | `0.1.4-alpha.6` | Not run | Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | |
| Pending | `v0.1.4-alpha.5` (`50afd91`) | Pending | `0.1.4-alpha.5` | Not run | Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | |
| Pending | `v0.1.4-alpha.3` (`0dcca8d`) | Pending | `0.1.4-alpha.3` | Not run | Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | |
| 2026-11-29 / user report | `v0.1.4-alpha.2` (`930e7de`) | Pending | Pending | Not run | Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | **Mac U4 Pass** — updated in-app from `0.1.4-alpha.1` to `0.1.4-alpha.2`. Mac U1–U3, U5 and Windows EXE/MSI tests pending. | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | Not run / Not run | |
