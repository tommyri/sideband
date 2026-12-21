# Use Sideband on another computer

Open [Sideband workspace](../Sideband%20workspace.figcraft) and choose **Walkthrough index**. In **Set up another computer · #47**, select **Start here · A second computer** and present **Review guided pairing**.

Windows is on the left and the trusted Mac on the right. The mint label marks the next computer to use. Each window is 760 × 600. Select a field to simulate entering the sample details. **All paths** above the windows returns to the index. The examples simulate clipboard, file and network actions. No real account or server changes take place.

## Walk through the handoff

1. Choose **Start on Windows → I already use Sideband**. Read the instructions on Windows. On the Mac, choose **Manage** next to Tommy, then **Add another computer**.
2. Review Night Shift’s address and choose **Use this server**. If sync is configured already, start at **Sync already set up** to skip this decision.
3. On the Mac, choose **Copy private link**. On Windows, choose **I have a link or code** and select the link field. Alternatively, choose **Enter an address and code instead** and select a field to fill both. Check the server and computer name, then choose **Continue**.
4. Compare both phrases. Tick the matching words checkbox on the Mac and choose **Allow Gaming PC**. On Windows, choose **Finish setup → Connect as @tommy → Open #general**. The server menu returns to the saved servers example. Voice stays off.
5. Try **Words differ → Deny request** and **Code expired → Create new link and code**. Verify the old details clear and that you can retry.

## Other paths to review

- **Choose a server** shows two eligible hosts. Choose Friday Games and check its address on Windows. The sync host need not be the server you connect to.
- **Server administrator → Review settings** separates permission for all members from consent to save one profile. **No eligible server** offers a backup without requiring a server change. **Couldn’t save the copy** offers retry or backup.
- **Use a backup file** simulates saving a file and recording recovery words on the Mac. On Windows, select the file field to fill in sample details, then restore and connect.
- **Windows has another profile** starts in Settings. **Profile already here** shows duplicate handling. The examples follow Tommy. Other profiles, unrelated Settings controls, the new-user invitation form and chat are provided for context.
- **View desktop welcome** shows first launch at 1280 × 800. **Interaction plan** describes focus, consent, timing and recovery.

To replay on a workspace revision that predates this design, run `python3 -B docs/design/replay/guided-pairing.py` from the repository root and then `python3 -B docs/design/replay/approve-guided-pairing.py`. The second script moves the reviewed sections to the pages below, retains the original desktop pairing states as an archive and updates both first-launch walkthroughs. Each heading below lists the page followed by its section.

## Frame index

### Walkthrough index · Set up another computer · #47

- Start here · A second computer

### Device pairing · Add a computer · #47, #52

- 01 · First launch
- 02 · Find your profile
- 03 · Add another computer
- 04 · One eligible server
- 05 · Link ready on Mac
- 05 · Mac copied the link
- 05 · Share a private link
- 05 · Link copied
- 05 · Check the server and device
- 05 · Type both details
- 05 · Details entered
- 06 · Compare the three words
- 07 · Confirm the match
- 08 · Finish on Windows
- 09 · Mac closed the approval
- 10 · Choose a server

### Settings · Set up profile sync · #47

- Choose between two servers
- Confirm Night Shift
- Confirm Friday Games
- No eligible server
- No sync · Manage server permission
- Confirm server-wide change
- Friday Games · Link ready on Mac
- Friday Games · Mac copied the link
- Friday Games · Share a private link
- Friday Games · Link copied
- Friday Games · Check the server and device
- Friday Games · Type both details
- Friday Games · Details entered
- Couldn’t save the profile
- Check again · Still unavailable

### Device pairing · Check and retry · #47, #206

- Different words
- Request denied or canceled
- Five minutes elapsed
- New code · Share a private link
- New code · Link copied
- New code · Check the server and device
- New code · Type both details
- New code · Details entered
- Windows already has a profile
- Keep existing accounts
- Check the selected profile
- Tommy already on this computer

### Profiles, sync and recovery · Backup transfer · #47

- Transfer without sync
- Keep the recovery words
- Ready to restore
- Choose a file
- Enter recovery words
- Restored memberships

### Join a server · First launch and connection · #52

- Welcome · 1280 × 800
- New user · Join a server
- Connected · Night Shift
- Connected · Friday Games
- Chat · Night Shift
- Chat · Friday Games
- Home · Both servers saved

### Interaction plan · Guided pairing · #47, #52, #206

- How the computers connect
