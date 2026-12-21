# Profiles and viewing

Open [Sideband workspace](../Sideband%20workspace.figcraft) on **Settings**, **Chat and voice** or **Interaction plan**. Each section below names the frames exactly as shown in Layers. The interaction plans link to the relevant desktop and compact examples.

## Review paths

- **Link your Mac profile on Windows (#206)**. Start in **Profiles · Gaming PC**. Select **Link this computer → Continue**, then the waiting message to simulate approval on the Mac. Select **Finish linking → Choose → Choose beside Alex → Use Alex**. The next connection uses that account. Try **Manage** beside Gaming PC to review local removal. Click the empty confirmation field to simulate typing the name. **Back up first** simulates the file dialog and recovery words.
- **Choose sync servers (#207)**. Start in **Two sync servers**. Choose **Manage** beside Friday Games, then **Remove server**. Review the stored copy under **Details**. To turn off the last server, choose **Manage** beside Night Shift. Compare **Friday Games · Unconfirmed** with **Friday Games · Deleted**. No real data is deleted.
- **Use one photo everywhere (#203)**. Start at **Manage Alex → Edit profile → Change photo… → Save profile**. Check the offline example, then try **Done → Edit profile → Remove photo**. For a previously private picture, start at **Existing private photo**. Try **Keep initials** or **Use everywhere**. In **Jules sees initials**, select Alex to compare what another member sees. **Photo update delayed** and **Removal delayed** demonstrate retry.
- **Check equal actions (#206)**. Compare **No profiles left** at both sizes. Link, restore and create share the same width and height. They form one row when all three fit or a single column when space is tight.
- **See the first picture (#197)**. Start in **Watch Mina**, select Mina’s LIVE badge, then the waiting picture to simulate reception. Click the playing room picture at its initial 50% setting to simulate an interruption. Click again for recovery. The separate ending and failed-start examples start from the interaction plan or the flow list.
- **Adjust volume (#210)**. Start in **Room · Playing**. Select the speaker, then the slider, Mute, Unmute and Close. Compare Cinema, fullscreen and pop-out. On desktop, select **#general** for the mini player. On compact screens start in **Mini player · Playing**. Escape closes the mix strip.

The prototype simulates device approval, typed input, saving, deletion, audio and playback. The controls demonstrate preset steps. Existing settings outside these review paths provide context. Replay with `python3 docs/design/replay/profiles-viewer.py` from the repository root. Start from the base workspace or its review draft. The script checks navigation and promotes the approved sections, keeping links across pages.

## Frames by section

### Settings · Local profiles · #206

- Profiles · Gaming PC · desktop
- Profiles · Gaming PC · compact
- Link this computer · desktop
- Link this computer · compact
- Check the words · desktop
- Check the words · compact
- Mac approved · desktop
- Mac approved · compact
- Profiles · Both accounts · desktop
- Profiles · Both accounts · compact
- Account for Night Shift · desktop
- Account for Night Shift · compact
- Alex selected · desktop
- Alex selected · compact
- Alex remembered · desktop
- Alex remembered · compact
- Gaming PC selected · desktop
- Gaming PC selected · compact
- Gaming PC remembered · desktop
- Gaming PC remembered · compact
- Manage Alex · desktop
- Manage Alex · compact
- Manage Alex · New photo · desktop
- Manage Alex · New photo · compact
- Manage Alex · Private photo · desktop
- Manage Alex · Private photo · compact
- Manage Alex · Initials · desktop
- Manage Alex · Initials · compact
- Manage Gaming PC · Photo · desktop
- Manage Gaming PC · Photo · compact
- Manage Gaming PC · desktop
- Manage Gaming PC · compact
- Already linked · desktop
- Already linked · compact
- Expired code · desktop
- Expired code · compact
- Restore another profile · desktop
- Restore another profile · compact

### Settings · Remove a profile · #206

- Remove Gaming PC · desktop
- Remove Gaming PC · compact
- Gaming PC · Name confirmed · desktop
- Gaming PC · Name confirmed · compact
- Gaming PC removed · desktop
- Gaming PC removed · compact
- Remove Alex · desktop
- Remove Alex · compact
- Alex · Name confirmed · desktop
- Alex · Name confirmed · compact
- Still connected · desktop
- Still connected · compact
- Remove last profile · desktop
- Remove last profile · compact
- Manage only Gaming PC · desktop
- Manage only Gaming PC · compact
- Manage only Alex · desktop
- Manage only Alex · compact
- Remove last profile · Alex · desktop
- Remove last profile · Alex · compact
- Last profile · Alex confirmed · desktop
- Last profile · Alex confirmed · compact
- Backup · Last profile Alex · desktop
- Backup · Last profile Alex · compact
- Last profile · Name confirmed · desktop
- Last profile · Name confirmed · compact
- No profiles left · desktop
- No profiles left · compact
- Backup · Gaming PC · desktop
- Backup · Gaming PC · compact
- Backup · Alex · desktop
- Backup · Alex · compact
- Backup · Before turning off sync · desktop
- Backup · Before turning off sync · compact
- Backup · Last profile · desktop
- Backup · Last profile · compact
- Keep recovery words · desktop
- Keep recovery words · compact
- Backup confirmed · desktop
- Backup confirmed · compact

### Settings · Sync and stored copies · #207

- Two sync servers · desktop
- Two sync servers · compact
- Remove Friday Games · desktop
- Remove Friday Games · compact
- Remaining server offline · desktop
- Remaining server offline · compact
- One sync server · desktop
- One sync server · compact
- Friday Games · Stored copy · desktop
- Friday Games · Stored copy · compact
- Friday Games · Confirm deletion · desktop
- Friday Games · Confirm deletion · compact
- Friday Games · Unconfirmed · desktop
- Friday Games · Unconfirmed · compact
- Friday Games · Deleted · desktop
- Friday Games · Deleted · compact
- Turn off sync · desktop
- Turn off sync · compact
- Sync off here · desktop
- Sync off here · compact
- Night Shift · Stored copy · desktop
- Night Shift · Stored copy · compact
- Night Shift · Confirm deletion · desktop
- Night Shift · Confirm deletion · compact
- Night Shift · Unconfirmed · desktop
- Night Shift · Unconfirmed · compact
- Night Shift · Deleted · desktop
- Night Shift · Deleted · compact
- Sync off · Friday Games · desktop
- Sync off · Friday Games · compact
- Sync off · Delete Friday Games copy · desktop
- Sync off · Delete Friday Games copy · compact
- Sync off · Friday Games offline · desktop
- Sync off · Friday Games offline · compact

### Settings · Profile photo · #203

- Existing private photo · desktop
- Existing private photo · compact
- Keep initials · desktop
- Keep initials · compact
- Share existing photo · desktop
- Share existing photo · compact
- Choose a different photo · desktop
- Choose a different photo · compact
- Edit Alex · desktop
- Edit Alex · compact
- New photo · All servers · desktop
- New photo · All servers · compact
- Shared photo · One server offline · desktop
- Shared photo · One server offline · compact
- Photo changed · One server offline · desktop
- Photo changed · One server offline · compact
- Edit updated photo · desktop
- Edit updated photo · compact
- Photo update delayed · desktop
- Photo update delayed · compact
- Remove photo everywhere · desktop
- Remove photo everywhere · compact
- Remove updated photo · desktop
- Remove updated photo · compact
- Initials · One server offline · desktop
- Initials · One server offline · compact
- Removal delayed · desktop
- Removal delayed · compact
- Alex · Initials · desktop
- Alex · Initials · compact
- Alex · Add a photo · desktop
- Alex · Add a photo · compact
- Gaming PC · Initials · desktop
- Gaming PC · Initials · compact
- Gaming PC · Add a photo · desktop
- Gaming PC · Add a photo · compact
- Gaming PC · Photo saved · desktop
- Gaming PC · Photo saved · compact
- Gaming PC · Edit photo · desktop
- Gaming PC · Edit photo · compact
- Gaming PC · Remove photo · desktop
- Gaming PC · Remove photo · compact

### Chat and voice · Published photos · #203

- Jules sees initials · desktop
- Jules sees the new photo · desktop
- Jules sees initials · compact
- Jules sees the new photo · compact

### Chat and voice · First picture · #197

- Watch Mina · desktop
- Watch Mina · compact
- Connecting · desktop
- Connecting · compact
- Reconnecting · desktop
- Reconnecting · compact
- Sharing paused · desktop
- Sharing paused · compact
- Ended before first picture · desktop
- Ended before first picture · compact
- Couldn’t connect · desktop
- Couldn’t connect · compact

### Chat and voice · Room sound · #210

- Room · Playing · desktop
- Room · Playing · compact
- Room · Sound at 50% · desktop
- Room · Sound at 50% · compact
- Room · Playing at 25% · desktop
- Room · Playing at 25% · compact
- Room · Sound at 25% · desktop
- Room · Sound at 25% · compact
- Room · Playing at 50% · Muted · desktop
- Room · Playing at 50% · Muted · compact
- Room · Sound at 50% · Muted · desktop
- Room · Sound at 50% · Muted · compact
- Room · Playing at 25% · Muted · desktop
- Room · Playing at 25% · Muted · compact
- Room · Sound at 25% · Muted · desktop
- Room · Sound at 25% · Muted · compact
- Room · Playing at 50% · Conversation · desktop
- Room · Playing at 50% · Conversation · compact
- Room · Sound at 50% · Conversation · desktop
- Room · Sound at 50% · Conversation · compact
- Room · Playing at 25% · Conversation · desktop
- Room · Playing at 25% · Conversation · compact
- Room · Sound at 25% · Conversation · desktop
- Room · Sound at 25% · Conversation · compact
- Room · Playing at 50% · Muted · Conversation · desktop
- Room · Playing at 50% · Muted · Conversation · compact
- Room · Sound at 50% · Muted · Conversation · desktop
- Room · Sound at 50% · Muted · Conversation · compact
- Room · Playing at 25% · Muted · Conversation · desktop
- Room · Playing at 25% · Muted · Conversation · compact
- Room · Sound at 25% · Muted · Conversation · desktop
- Room · Sound at 25% · Muted · Conversation · compact

### Chat and voice · Cinema sound · #210

- Cinema · Playing · desktop
- Cinema · Playing · compact
- Cinema · Sound at 50% · desktop
- Cinema · Sound at 50% · compact
- Cinema · Playing at 25% · desktop
- Cinema · Playing at 25% · compact
- Cinema · Sound at 25% · desktop
- Cinema · Sound at 25% · compact
- Cinema · Playing at 50% · Muted · desktop
- Cinema · Playing at 50% · Muted · compact
- Cinema · Sound at 50% · Muted · desktop
- Cinema · Sound at 50% · Muted · compact
- Cinema · Playing at 25% · Muted · desktop
- Cinema · Playing at 25% · Muted · compact
- Cinema · Sound at 25% · Muted · desktop
- Cinema · Sound at 25% · Muted · compact
- Cinema · Playing at 50% · Conversation · desktop
- Cinema · Playing at 50% · Conversation · compact
- Cinema · Sound at 50% · Conversation · desktop
- Cinema · Sound at 50% · Conversation · compact
- Cinema · Playing at 25% · Conversation · desktop
- Cinema · Playing at 25% · Conversation · compact
- Cinema · Sound at 25% · Conversation · desktop
- Cinema · Sound at 25% · Conversation · compact
- Cinema · Playing at 50% · Muted · Conversation · desktop
- Cinema · Playing at 50% · Muted · Conversation · compact
- Cinema · Sound at 50% · Muted · Conversation · desktop
- Cinema · Sound at 50% · Muted · Conversation · compact
- Cinema · Playing at 25% · Muted · Conversation · desktop
- Cinema · Playing at 25% · Muted · Conversation · compact
- Cinema · Sound at 25% · Muted · Conversation · desktop
- Cinema · Sound at 25% · Muted · Conversation · compact

### Chat and voice · Mini player sound · #210

- Mini player · Playing · desktop
- Mini player · Playing · compact
- Mini player · Sound at 50% · desktop
- Mini player · Sound at 50% · compact
- Mini player · Playing at 25% · desktop
- Mini player · Playing at 25% · compact
- Mini player · Sound at 25% · desktop
- Mini player · Sound at 25% · compact
- Mini player · Playing at 50% · Muted · desktop
- Mini player · Playing at 50% · Muted · compact
- Mini player · Sound at 50% · Muted · desktop
- Mini player · Sound at 50% · Muted · compact
- Mini player · Playing at 25% · Muted · desktop
- Mini player · Playing at 25% · Muted · compact
- Mini player · Sound at 25% · Muted · desktop
- Mini player · Sound at 25% · Muted · compact
- Mini player · Playing at 50% · Conversation · desktop
- Mini player · Playing at 50% · Conversation · compact
- Mini player · Sound at 50% · Conversation · desktop
- Mini player · Sound at 50% · Conversation · compact
- Mini player · Playing at 25% · Conversation · desktop
- Mini player · Playing at 25% · Conversation · compact
- Mini player · Sound at 25% · Conversation · desktop
- Mini player · Sound at 25% · Conversation · compact
- Mini player · Playing at 50% · Muted · Conversation · desktop
- Mini player · Playing at 50% · Muted · Conversation · compact
- Mini player · Sound at 50% · Muted · Conversation · desktop
- Mini player · Sound at 50% · Muted · Conversation · compact
- Mini player · Playing at 25% · Muted · Conversation · desktop
- Mini player · Playing at 25% · Muted · Conversation · compact
- Mini player · Sound at 25% · Muted · Conversation · desktop
- Mini player · Sound at 25% · Muted · Conversation · compact

### Chat and voice · Fullscreen sound · #210

- Fullscreen · Playing · desktop
- Fullscreen · Playing · compact
- Fullscreen · Sound at 50% · desktop
- Fullscreen · Sound at 50% · compact
- Fullscreen · Playing at 25% · desktop
- Fullscreen · Playing at 25% · compact
- Fullscreen · Sound at 25% · desktop
- Fullscreen · Sound at 25% · compact
- Fullscreen · Playing at 50% · Muted · desktop
- Fullscreen · Playing at 50% · Muted · compact
- Fullscreen · Sound at 50% · Muted · desktop
- Fullscreen · Sound at 50% · Muted · compact
- Fullscreen · Playing at 25% · Muted · desktop
- Fullscreen · Playing at 25% · Muted · compact
- Fullscreen · Sound at 25% · Muted · desktop
- Fullscreen · Sound at 25% · Muted · compact
- Fullscreen · Playing at 50% · Conversation · desktop
- Fullscreen · Playing at 50% · Conversation · compact
- Fullscreen · Sound at 50% · Conversation · desktop
- Fullscreen · Sound at 50% · Conversation · compact
- Fullscreen · Playing at 25% · Conversation · desktop
- Fullscreen · Playing at 25% · Conversation · compact
- Fullscreen · Sound at 25% · Conversation · desktop
- Fullscreen · Sound at 25% · Conversation · compact
- Fullscreen · Playing at 50% · Muted · Conversation · desktop
- Fullscreen · Playing at 50% · Muted · Conversation · compact
- Fullscreen · Sound at 50% · Muted · Conversation · desktop
- Fullscreen · Sound at 50% · Muted · Conversation · compact
- Fullscreen · Playing at 25% · Muted · Conversation · desktop
- Fullscreen · Playing at 25% · Muted · Conversation · compact
- Fullscreen · Sound at 25% · Muted · Conversation · desktop
- Fullscreen · Sound at 25% · Muted · Conversation · compact

### Chat and voice · Pop out sound · #210

- Pop out · Playing · desktop
- Pop out · Sound at 50% · desktop
- Pop out · Playing at 25% · desktop
- Pop out · Sound at 25% · desktop
- Pop out · Playing at 50% · Muted · desktop
- Pop out · Sound at 50% · Muted · desktop
- Pop out · Playing at 25% · Muted · desktop
- Pop out · Sound at 25% · Muted · desktop
- Pop out · Playing at 50% · Conversation · desktop
- Pop out · Sound at 50% · Conversation · desktop
- Pop out · Playing at 25% · Conversation · desktop
- Pop out · Sound at 25% · Conversation · desktop
- Pop out · Playing at 50% · Muted · Conversation · desktop
- Pop out · Sound at 50% · Muted · Conversation · desktop
- Pop out · Playing at 25% · Muted · Conversation · desktop
- Pop out · Sound at 25% · Muted · Conversation · desktop

### Interaction plan · Profiles · #206

- Keep both accounts
- Remove only a local profile

### Interaction plan · Sync servers · #207

- Choose where to sync
- Delete a stored copy

### Interaction plan · Profile photo · #203

- One photo per profile
- What other people see

### Interaction plan · Watching · #197, #210

- First picture and recovery
- Mix sound without hiding video
