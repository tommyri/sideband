# User guide

How to use the Sideband desktop app: joining a server, talking, setting up
audio and push-to-talk, and, for administrators, roles and moderation.

To install the app, see [testing builds](testing-app.md#install-and-identify).
If you’re stuck joining, see [Connection help](#connection-help). For a
frozen stream, audio problem or other fault, [report a problem](#report-a-problem).

**Settings → Help** leads to common tasks. **Join a server** opens
[Add server](#add-a-server). **Fix my microphone** opens the
[audio devices](#devices) settings. **Link another computer** opens
**Add another computer** if this computer has a profile, otherwise **Use an existing profile**
([profiles](#use-a-sideband-profile-on-mac-or-windows)). **User guide** opens this
guide for your installed version. **Report a problem** lets you review a
local snapshot. **Guided voice tests**, under **Testing**, records test
evidence. If the channel list is hidden, open **Channels** for the Settings gear.

> **What has been checked.** Every feature here is implemented and covered by
> automated tests. The hands-on checks on real machines are still open for
> most of them, on every operating system; the
> [acceptance matrix](plan/tasks/ACCEPTANCE.md) lists each one. Steps marked
> **(unverified)** below describe what the code does on that platform, but
> nobody has yet confirmed them on a real Windows or Linux machine.

## Add a server

**Testing on Linux?** Unlock your [Secret Service keyring](testing-app.md#test-linux-profiles)
before starting. Experimental builds with Linux profile support can create a
profile or link this computer to an existing one. Builds with Linux backup
support use the system file chooser. Test recovery with a temporary profile
until both Linux packages have passed the installed checks.

**Need to install Sideband first?** On your computer, open the invitation
page and choose **Get Sideband**. Leave that tab open. If your host sent
installation instructions in a private message, keep the message handy
instead. Choose the build for your computer and confirm the version and
revision with your host. If there’s no matching download, ask your host for
the installer. Keep your invitation private. The download site never needs it.

After installation, return to the original tab or message. If you closed
or refreshed the invitation page, reopen the original link from your host.

1. Open the invitation your host sent privately. If it opens a web page,
   choose **Open Sideband**. If nothing opens, choose **Copy invitation**
   or copy the link or whole message from chat. Choose **Join a server** on the
   welcome screen or **Add server** on Home and paste it into **Server address or invitation**.
2. Check the address and ports. Only continue if you trust the person who
   sent the invitation. Choose **Join server** to check the server’s identity.
   You’ll choose a profile before using the invitation. Opening a link
   pauses automatic connection for this launch.
   **Cancel** returns to what you were doing. If a second invitation arrives,
   **Keep current** or Escape keeps the first one.
3. **Matches your invitation** means Sideband checked the server against the
   invitation. It can’t tell you who sent it. **Verified domain** means the
   address passed public certificate checks. In either case, continue to your
   profile. If these checks fail, stop and ask the host in a chat you trust.
4. On the join screen, enter your **Profile name** for your devices and backups.
   Choose your **Username** for this server. Friends see this name when you
   join. Use 3–32 letters, numbers, emoji, underscores or dots. Letters from
   any language are welcome. Each emoji counts once, including combinations
   like 👩🏾‍💻. A profile named Åse Lund could use `Åse🌸` on one server and
   `NightOwl` on another. Sideband keeps your capitalization. On the same
   server, `NightOwl` and `nightowl` count as the same username.
   If you already use Sideband, choose **I already have a profile** to link
   another computer or [restore a backup](#use-a-sideband-profile-on-mac-or-windows).
   With several profiles, choose the one you want to use here.
5. If the invitation included a code, Sideband has it ready. Use **Edit**
   to check or replace it. Choose **Join with profile** to send the code
   and join. On **Welcome**, you can open a conversation,
   [check your headset](#check-your-headset) or join voice whenever you’re
   ready. Nothing starts automatically.

If that username is taken or looks too similar to another one, try a different
name. If the code expires or the server rejects it, ask the host for a fresh
invitation.
You can retry with the profile you just created. If the system keyring
is locked, unlock it and retry.

**Only have an address?** Enter `host`, `host:port`, `ss://host:port` or
`[IPv6 address]:port`. The default port is 443. Set a separate HTTPS port
under **Advanced connection options** if needed. Choose **Find server**.
For a first visit to a self-signed server, **Trust this server?** means
Sideband has no invitation to check against. Someone intercepting this
first visit could impersonate the server. Ask for a private link if unsure.
You can check the fingerprint with your host under **Security details**.
**Trust and continue** remembers this server on this computer. Cancel or
Escape leaves it untrusted.

If the server declines sign-in, check with the host before removing anything.
Only if the host confirms the account was deleted should you choose **Remove
server**, add it again and join with a new invitation as a new member.

### Manage servers on Home

Select the Sideband mark above the server icons to return to **Your servers**.
Your connections stay open and you stay in voice. Sideband starts with **Server cards**
and remembers your choice of cards or **Compact list** on this computer.

- **Open** returns to a connected server. **Connect** uses your default
  profile, or the only account you have there. Choose **Ask each time**
  if you want to pick between accounts for each visit.
- Change **Default profile** on a server to set the account for future
  manual connections on paired devices. You stay signed in as the current
  account. To change it now, select **Switch…** and confirm the username.
  Switching ends voice and any screen share on that server. Your drafts stay
  with the original account. Other servers stay connected.
- Use **⋯** to disconnect, rename or remove a server on this computer.
  **Remove from this computer** keeps your accounts and paired devices.
  To bring the server back, add it again and sign in.

If a saved session expires, use **Sign-in options** to sign in with your
profile. While adding a server, **Back** lets you correct the address or HTTPS
port. Sideband reconnects after a network drop while the app is open.

### Connection help

If Sideband can’t find your server or sign you in, read the message beside
**Try again**. You can retry without making another profile. When a saved
connection fails, Sideband keeps the same server and profile selected.

| What happened | What to try |
|---|---|
| Sideband couldn’t find the address | If you typed it, check the spelling. Check your connection and confirm the address with the host. |
| The connection took too long | Try again. If it keeps happening, ask the host whether the server is available. |
| The server answered but its details didn’t load | Ask the host to check the server’s web service. |
| You need a matching build | Ask the host which desktop build matches the server. Reopen the original invitation after installing. |
| The identity changed or verification failed | Stay disconnected. Check with your host through a conversation you trust. |

Choose **Summary for host** to see what you can share. **Copy summary**
copies only the text in the box. It includes your app version, short build
revision, operating system, the step that failed and a brief explanation.
It leaves out the invitation, address, names and fingerprints. If copying
is blocked, copy the selected text manually. Paste it into a private
message to your host. **Back** or Escape returns to the failed step.

### Report a problem

Choose **Settings → Help → Report a problem** or open **Diagnostics** and choose
**Report a problem**. You can do this offline. Keep playing or talking
while you write. The report keeps what Sideband had recorded when you opened
it, even if you disconnect.

1. Under **How far back**, keep **Everything** or choose 15 minutes, 1 hour or
   6 hours. The times above show what the report covers, up to the last 12
   hours. Choose a time from before the problem started.
2. Describe the problem if you like. Your words stay private unless you
   check **Include my note when copying or saving**. Editing the note
   clears that choice. Remove any names or private details yourself.
3. Choose **Review report**. **Text to copy** shows the message you can
   paste. Under **ZIP contents**, choose **View** beside a file to read it.
   An included note goes at the end of the message and in `notes.txt`.
4. Choose **Copy text** for a short message or **Save ZIP** to choose a
   filename and location. Use a new filename. Share it yourself with
   someone you trust. Sideband sends nothing automatically.

Sideband keeps connection and sound measurements from the last 12 hours in a
file on your computer. You don’t need to keep Diagnostics open. The file holds
no names, addresses or messages, and leaves your computer only when you share
a report. See [what it holds and where it is](testing-app.md#diagnostics-history).

**Discard** clears the draft. It leaves previously saved files and
clipboard contents alone. See [testing instructions](testing-app.md#live-diagnostics)
for the measurements and guided tests.

### Choose what opens on launch

By default, Sideband opens Home. Use **On startup → Change…** on Home to
choose a server and account, or select **Show Home** to stop connecting
automatically. On a connected server’s **Welcome**
page, check **Connect to … when Sideband starts** to open that server’s
Welcome page as the current profile the next time you launch Sideband.

In **Settings → Startup and closing**, choose another saved server and profile,
or select **Choose manually** to turn this off. The choice applies only on
this device. It’s separate from which profile you remember for a server.
Changing it leaves your current conversation and voice connection alone.

Choose **Cancel** during automatic connection to stay disconnected this time.
If the server is offline or your profile is locked, resolve the issue and
select **Try again**. If the server’s identity changes, choose **Review change**
or **Stay disconnected** and contact the host. Sideband won’t switch profiles
or accept a replacement identity at sign-in.

### Use a Sideband profile on Mac or Windows

Sideband keeps the sign-in keys in your Mac or Windows credential store. You can use the
same profile on this computer to join several communities without creating a
password for each one.

When you choose **Join with profile**, check the username others will see on
this server. You can pick a different username for each community. For an invite-only server, use the included code or enter one from the host. Your roles
and messages belong to your membership on that server.

Click your avatar in the account bar to see who you are on the selected server, including your server username. Choose **Manage profile → Edit profile**. When disconnected, choose **Profile settings**. Each community keeps its own username for you.

**One photo per profile.** Choose a JPG, PNG or WebP image, check the preview and select **Save profile**. Members of every server you connect to with this profile can see it, including servers you join later. Other profiles on this computer keep their own photos. New recovery backups and newly linked computers carry the saved name, photo and sharing choice.

- If your photo predates sharing, Sideband will ask once in **Edit profile**. Choose **Use everywhere** to share, **Choose another…** to preview a replacement, or **Keep initials**. Closing the prompt or editing only your name keeps the old photo private. You can choose **Share photo…** later.
- To see someone’s photo larger, open their profile from the member list and select the photo. Sideband keeps new photos at up to 512 × 512 pixels. A photo you chose in an earlier version is smaller, so choose it again to make it sharp.
- To return to initials, select **Remove photo**, review the preview and confirm **Remove photo**.
- Connected servers update when you save. Offline servers can still show the previous photo until your next connection. If a connected server couldn’t update, select **Try again** or reconnect.

Open **Settings → Profile and devices** to see the profiles on this computer. Choose **Manage** beside a profile to see its servers and usernames, edit it, link a device or save a backup.

### Use the same profile on another computer

1. **On Windows**, choose **I already use Sideband** on the welcome screen. If you already use a different profile here, choose **Settings → Profile and devices → Use an existing profile**. Your other profiles stay on this computer.
2. **On your Mac**, open **Settings → Profile and devices**, choose **Manage** beside the profile you want and select **Add another computer**.
3. If Sideband asks where to sync, review the server name and address and choose **Use this server**. Sideband saves and verifies an encrypted copy. If no server offers sync, reconnect and choose **Check again** or use a backup file and its 12 recovery words. A server manager can also enable hosting for everyone. Saving a personal copy is a separate choice.
4. Keep the Mac window open. Choose **Copy private link** and send it privately to your Windows computer. On Windows choose **I have a link or code** and paste the link. To type the details instead, choose **Enter an address and code instead** and copy both values from the Mac. The link and code expire after five minutes.
5. Check the address, name the Windows computer and choose **Continue**. Compare all three words on both screens. If they differ or you don’t recognize the computer, choose **Deny request**. Otherwise confirm the match on the Mac and choose **Allow**.
6. On Windows choose **Finish setup**, then **Connect as** beside the account you want or **Go to Home** to connect later. You keep your usernames and roles. Connecting leaves voice off. Microphone, push-to-talk and notification settings stay local to each computer.

If you started from a verified server invitation, choose **I already have a profile → Link this computer**. Sideband keeps the invitation ready while you pair.

### Manage profiles on this computer

To create a separate profile, choose **Your profiles → Create profile** on Home or **Create profile** in **Profile and devices**. Give it a name and save its own backup. On Home, open the server’s **⋯ → Join with another profile…** and choose a username. An invitation-only server needs a fresh code. Joining adds the account without changing your live connection. Choose **Switch…** when you are ready to use it.

**Remove from this computer** removes only the selected local profile. Disconnect its active servers first. Save a backup and keep the recovery words separately, especially if this is your last copy. Review the name and memberships, then type the exact profile name and choose **Remove locally**. Changes saved only here will be lost. Other computers, server accounts and stored sync copies are separate. To block a lost device, follow [Remove a lost computer](#remove-a-lost-computer).

- Open **Profile sync** in settings to see which connected communities offer
  encrypted profile storage. Browsing and refreshing the list use public server
  information and local membership details. Confirm the server name and address
  before saving. Saving or verifying a copy may ask you to unlock your profile
  key. If no server offers sync, you can still make a recovery backup.
- After linking, joining a server or removing it from a synced profile updates your
  other computers through the sync server, even if they are never online at
  the same time. **Profile sync** shows **Waiting to sync** while this
  computer holds a change the sync server has not received. Keep the computer
  available until the line changes. A server stays in your list while it is
  offline. Its connection status is separate from sync.
- Choose **Add a second server** so one outage doesn’t stop sync. Your linked
  computers pick up the second server on their next sync and use it once you
  have signed in there with your profile. **View sync activity** shows
  **Synced to 1 of 2 servers** after one server receives a change, or
  **Saved on this device** while neither has it. Sideband retries until both
  servers hold it. If a server is gone for good, choose **Replace a sync
  server**. Sideband saves a copy to the replacement and checks it before
  the switch completes. It doesn’t need to reach the server you replace,
  which keeps its old encrypted copy.
- Under **Profile sync**, check the profile name and choose **Manage** beside
  a server. **Remove server** stops syncing with it once the other server
  confirms a current copy. The one you remove can be offline. Keep the other
  one connected with this profile. Other computers learn the change when
  they sync through the remaining server. You stay a member of both.
- For the last server, choose **Back up first** to save any changes still on
  this computer. **Turn off sync** works offline and takes effect only here.
  Your profile, pending changes, memberships and backups stay in place.
  Turn sync off separately on any other computers. To link another computer,
  choose a sync server again. **View sync activity** also offers **Save current
  profile** and **Verify saved copy** when connected.
- To erase a stored copy separately, sign in to that server with this profile.
  Under **Stored copies**, open **Details** or **Check stored copy**, then
  **Delete stored copy…**. Confirm the profile and address before **Delete copy**.
  Until the server confirms, assume the encrypted copy may still be there.
  **Try again** asks for fresh confirmation. There is no automatic deletion
  retry. Another computer still syncing there can upload a new copy. Other
  servers and backups are unchanged.
- **Manage backup** saves a file and shows you 12 words that open it. A private
  iCloud Drive or Google Drive folder is an option for the file. Keep the
  words separately in a password manager or on paper. A USB drive also works.
  If you store the file as a password-manager attachment, keep the words on
  paper. **Copy words** and **I saved my key** are separate steps.

On a fresh Mac or Windows installation, choose **Restore from backup** on the welcome screen. If you already verified a server, choose
**I already have a profile → Restore from backup**. Select the file and
enter its words. Your pending invitation stays ready. To restore while
every server is offline, close **Join a server** and open **Settings
→ Profile and devices → Restore from backup**. Choose a restored server
when it is reachable and confirm your profile. Its current roles, bans and device
permissions still apply. If that server revoked the device that made your
backup before you recovered access, contact its host. A file restores the memberships it contained when
you saved it. Make a new backup after important changes.

### Remove a lost computer

Open **Settings → Profile and devices → Manage → Devices** on a computer that still
uses your profile. After a restore, **Review devices** opens the same page.
The list shows each computer by the name it saved, with **This device**
first. **Unrecognized device** marks a key that a server lists but no
computer names, for example a computer that hasn't run a recent version.

Choose **Remove** beside the lost computer and confirm. Each server ends
the computer's sessions and refuses it from then on. A server Sideband can't
reach shows **waiting to reconnect**. Sideband retries in the background,
including after a restart, using this computer's saved sign-in for that
server. A server this computer has never signed in to waits until you open
it. **Check again** retries now. The lost computer keeps messages and files
it already downloaded.

A removal also cancels every older backup for that server, including
backups made on your other computers. Save a new backup once the removal
has reached every server.

### After joining

Each new connection takes you to **Welcome**, even if you were reading a
conversation when you disconnected. You choose what to open. Connecting
leaves unread messages alone and keeps your microphone off.

Choose **Open #general** to say hello when that channel is available. After
your first successful message with a new profile, choose **Save a backup**.
Keep the recovery words separate from the backup file. **Later** returns you
to the conversation. You can also back up from **Settings → Profile
and devices**, including before sending your first message.

A server can show a greeting, an announcement, resources and events on
Welcome. Event times use your device’s time zone. A room shortcut opens
the chat without changing your microphone or voice connection. Resource
buttons and web links open in your browser when you select them.

Channels stays open beside the conversation, also in a small window. Collapse it
if you want more room. Make the window narrower still, down to about 380 pixels, and
Channels fills it. Select a conversation to open it, and **Channels** to
return to the list. Select a
text channel to read it. To read a voice room’s messages
without joining audio, select the room once. You can
return to **Welcome** from the top of Channels at any time.

If you see **This server’s identity changed**, stay disconnected. A reinstall
or an intercepted connection could explain it. Contact the host through a
conversation you already trust. Removing the server or opening a different
invitation for that address won’t replace its saved identity.
[How Sideband checks a server](security.md#3-tofu-what-it-protects-and-what-it-does-not)

For a name just on this computer, choose **⋯ → Rename on this computer…** on Home. Clear it to show the previous name. For a synced name, choose **Rename…** from the **⋯** menu on the server’s
home page, or right-click its icon in the server rail (Shift+F10 or the Menu
key also opens that menu). Only you see the name. It follows your profile to
your paired computers and backups. For a saved server without a linked
membership, it stays on this computer. Save an empty name, or choose **Use server name**, to
go back to the server's own name. The home page keeps the server's own name
under yours, and invitations you share always use the server's name.

**Remove server** (on the server's home page, under **Manage saved server**) signs
the session out on the server and forgets it on this computer. It does not
delete your account. **Move earlier** and **Move later** reorder the server
rail.

## Display settings

Open **Settings → Display**. Changes take effect immediately and
stay on this computer across profiles and restarts. Tab moves between
groups. Arrow keys select an option. Escape closes Settings and keeps
your choices.

- **Theme** starts on Dark. Light uses lighter surfaces throughout Sideband.
  Match system follows your computer’s appearance as it changes.
- **Text size** scales the whole interface. Choose 90%, 100% (the default),
  110% or 125%. At larger sizes in a small window, use **Settings section**
  above the page to switch sections.
- **Time format** starts on 24-hour with day before month. Choose 12-hour
  for AM and PM with month before day, or Match system for your local
  format. Welcome events still show the time in your own time zone.
- **Message spacing** starts on Comfortable. Compact shows more messages
  by reducing the gaps without shrinking the text.
- **Automatically load media** starts on. Sideband loads visible images
  up to 5 MiB and videos up to 10 MiB in conversations. Turn it off to
  choose each file yourself. Videos stay paused either way.
- **Autoplay GIFs** starts on. Visible GIFs play in chat and search results.
  Turn this off or enable reduced motion on your computer to start with
  still pictures. Choose **Play** to animate a GIF or **Pause** to stop it.
  Uploaded GIFs still follow the automatic image download limit.

Emoji motion follows your computer’s reduced motion setting. Choose a
skin tone for each server in the emoji picker.

## Show what you’re doing

Select your name at the bottom of Channels and type under **What are you
doing?**. Choose when it clears: **30 minutes**, **1 hour**, **4 hours**,
**Today** or **Until I clear it**. **Today** ends at 04:00, so an evening that
runs past midnight keeps it. Your last three activities appear below the box to
use again.

Members see it under your name in the member list and on your card. It doesn’t
change whether you show as online, idle or Do not disturb, or your voice
connection. To end it early, open the same menu and choose **Clear**.

Your activity goes only to servers you turn on. Choose them the first time you
set one, or in **Settings → Activity**. Everyone on such a server can see it.
Turn a server off and its members stop seeing it at once.

### Share the game you’re playing **(unverified)**

On Windows, Sideband can show the game you’re playing from Steam or Epic Games,
and Minecraft: Java Edition.
This is off until you turn on **Share the game I’m playing** in
**Settings → Activity**. Sideband looks for the game on your computer and sends
only its name, exactly as the settings page shows it. Members also see how long
you’ve been playing. Other programs, folders and window titles never leave your
computer, and a program Sideband doesn’t recognise shows nothing.

An activity you typed is shown instead of the game. **Hide this game**
hides one title, and **Hidden games** brings it back. The game disappears for
others within about ten seconds after you close it.

These choices stay on this computer, separately for each server and profile.
If two of your computers are connected, what you typed goes before a game.
Members stop seeing an activity when the computer that set it disconnects.

To play along, open a member’s menu and choose **Join** with the name of the
voice room they’re in.

## Your stats

Sideband counts your time in voice rooms, who you spent it with, how much you
talked, the screens you shared or watched, and your messages and reactions. It
never keeps what anyone says, writes or shows. Nobody else can see your stats.

Choose **Your stats** on Home, or **Open your stats** in **Settings → Privacy**.
The page shows one month or one year across all your servers. Use the arrows
beside the month, or the Left and Right keys, to go back and forth. In the night
sky, each tower is a day or a month: point at one for its numbers. Time alone in
a room is shown apart and never counts as time with friends.

A day runs from 06:00 to 06:00, so a late night belongs to the day it began.
Parts without anything in them are left out. **Open** beside your most loved
message goes to it, if you are connected to that server and it is still there.

From 1 July 2027 at 06:00, Home has **Your first half of 2027**: January to June as
a short story. Choose **Watch**, then **Next**, or use the Left and Right keys.
Escape closes it. **Not now** removes it from Home. In August it leaves Home by
itself. You always find it under **Your stats → Year** for 2027. Parts without enough in
them are left out, and with very little there is no story.

From 15 December 2027 at 06:00, Home has **Your 2027**: the whole year as one
train ride. It works the same way, counts until New Year is over, and leaves Home
in February. Under **Your stats → Year** you find it beside **First half**.

On its last page, **Make a picture** gives a square picture of your year to save,
or to copy and paste in a chat. Sideband makes it on your computer and never posts
it. Your own name and photo are on it unless you turn them off. Names of friends
and rooms are off until you turn them on, every time. Ask your friends first.

Your servers count your messages and reactions when Sideband asks, so they go
back to when you joined. The server needs a version that can do this.

A message says so the first time you connect with a profile on a computer.
Recording starts when that message is on screen. Open **Settings → Privacy →
Your stats** to turn it off for that profile on that computer, or to delete
what is there.

With a sync server, your computers share your stats and the server keeps an
encrypted copy. **Delete my stats** then also deletes them there and on your
other computers, once they are online. Your messages stay, and only new ones
are counted. Profile backups include your stats, and
a backup file you have saved keeps its copy.

## Talk

Select a voice room once to read its chat. To talk, choose **Join voice**
in the header. When Channels stays open beside the conversation, you can
also double-click the room. In a very narrow window, use the header after
opening the room. Joining another room moves your voice there.
Point at a voice room in Channels and select the chat icon to open its
chat at any time. Your voice connection stays as it is.

If the server is slow to answer, the voice bar shows the room and
**Cancel**. When you switch rooms, or a moderator moves you, **Leave voice**
stays in its place and stops the join too. You can also choose another room
while a join waits. The last room you choose is the one you join. If a join
fails, the voice bar says why and offers **Try again**.

Other voice messages have their own line in the voice bar, below the message
box. An error stays until you close it or use voice again. A note about a
microphone or speaker closes by itself when the device works again. A long
message scrolls inside its line.

When you join, you’ll see the room’s chat, with any draft you left there.
Channels lists who is in the room. Choose **Show people in voice** in the
header to see everyone as tiles, with a mint outline around who’s
speaking and the preview of your own share. They take the place of the chat.
Choose **Room chat** to open it in a panel beside them. There you can switch
between **Room chat**, **Members** and **Search**, or close the panel. **Hide people in voice** returns to the chat.
Drag the edge of Channels or the right panel to resize it. With the
divider focused, use the arrow keys. Sideband remembers each width on
this computer. In a small window Channels keeps a fixed width, and the people in
voice take the place of the chat.

Read any conversation while talking. Select your connected room or its
name in the voice bar to return to the chat, people or screen share as
you left it. Leaving and joining again starts with the chat.
**Leave voice** ends voice and keeps your current conversation open.

Move the pointer, tap in the room or Tab to its controls for microphone,
deafen, sharing, more actions and leaving. The toolbar fades after three
idle seconds. The account bar and the voice bar stay available. You can set
mute or deafen before joining from the account bar in Channels.

You can also drag your own name in the channel list onto another voice room to
switch to it. While you drag, rooms you can enter are outlined; the room you
are in and rooms you can’t join are dimmed, with the reason under the room.

Use the gear beside your account to open **Settings → Audio**. From the room
toolbar, choose **More voice actions → Audio settings**.

- **Push-to-talk** is the default. Hold your assigned key to speak.
  If you join without a key, you can listen straight away. Choose
  **Set up key**, press a key or a supported mouse button, then choose
  **Apply**. **Later** or Escape keeps your microphone off.
  Choose **Set up key** in the dock whenever you’re ready.
- **Voice activation** transmits when your microphone detects speech.
  [Adjust sensitivity](#transmission) if quiet words get cut off or
  background noise opens your mic.
  If you previously used Open microphone, Sideband moves you to Voice
  activation. Audio explains this change once.

The icon beside the room name turns solid mint, with moving sound waves, when
your microphone sends audio. The line under the name shows the server, or what
stops others from hearing you, such as **Muted**. **Slow connection** appears
there when your connection to the server is slow.
The same shortcut works in Sideband and in games when the global
listener is running. Choose a key you rarely type. Pressing it in another
app can open your microphone while you’re in voice. See
[Push-to-talk outside the app](#push-to-talk-outside-the-app).

Mute and deafen apply in every mode. **Leave voice** in the dock stops
audio and keeps you connected to the server. To disconnect, select the
server name above the channel list and choose **Disconnect from server**.
The latency in **Voice details** measures the network round trip.
It excludes the time spent capturing and playing audio.

To adjust one person’s voice, select their tile or name in **Members**
and choose **View profile**, or right-click to open their controls.
Drag **Playback volume** or use the arrow keys to hear the change as you
adjust it. Sideband saves the last level when you release the slider,
pause between key presses or close the dialog, even with Escape. If saving fails,
the previous level returns.

**Reset to 100%** changes only that person’s level. **Mute for me** stays
separate, so you can adjust the level while muted. Neither control changes
shared sound or what anyone else hears. Sideband remembers the volume for
your profile, server and friend on this computer. If an older setting could
belong to several profiles, each starts at 100%.

Closing the window keeps Sideband running in the tray, or in the menu bar on a
Mac, and you stay in voice. Choose **Quit** in the tray menu to stop it. To quit
when you close the window instead, open **Settings → Startup and closing** and
select **Quit Sideband**. You then leave voice and disconnect without being asked
first. The tray menu also has **Mute microphone** and **Deafen**.

### Share a screen or window

Join voice and choose **Share screen** in the dock. You need permission
to stream in that room. Under **Screens**, select an entire display.
Under **Windows**, choose one window by its app and title. A screen
includes everything visible on it, so choose a window to keep other
apps out of view.

Previews stay on your device. Choose **Refresh** to update them after
opening or moving a window. Refreshing or changing tabs clears your
selection. If a preview is unavailable, check the title before sharing.
On macOS, if access is missing, allow Sideband under **System Settings →
Privacy & Security → Screen & System Audio Recording**. Reopen the app
if prompted. On Wayland, select **System picker** and then **Share** to
choose and approve a source in the system dialog.

Check **Share sound** before you share. It starts on for supported
sources. A window can include other windows of that app. A screen can
include calls, alerts and apps on other displays. Sideband excludes
itself. Turn sound off for video only. Your microphone is separate.

Use **Quality** and **Show cursor**, then choose **Share**. The first
share uses the recommended quality with the cursor visible. Sideband
remembers those two settings on this device for each server after a
successful start. You always choose the source again.

With a keyboard, use Left and Right on the tabs. Tab past **Refresh**
to the sources. Use the arrow keys or Space to select one, then Enter
to share. Escape closes the picker. Choose **Stop sharing** in the
dock to end the stream. Sharing video leaves microphone settings alone.

### Pause or change what you share

Closing a window you’re sharing, or quitting its app, ends the share.
The picture and shared sound disappear for everyone. You stay
connected to voice.

Minimizing a live window pauses the picture and shared sound. Viewers
stay connected and see **Sharing paused**. Sharing resumes automatically
when you restore that window. To change the quality before restoring it,
open **PAUSED** and choose **Quality on resume**. Closing the minimized
window ends the share.

Select **Pause** in the voice dock to hide your picture and silence
shared audio together. Everyone watching sees **Sharing paused**. You
stay connected to voice. Choose **Resume** to return to the same source.
If you chose **Pause** or **Change source**, restoring the window keeps
the share paused until you select **Resume**. You also need to select
**Resume** after granting screen recording access again.

Open **LIVE** or **PAUSED** → **Change source**. Sharing pauses before
you see local previews. Choose a source, check sound and select
**Resume**. Enabled sound carries over only to a window of the same
running app. A different app or a screen starts silent. Cancel and
Escape keep the original share paused. If switching fails, the picture
and shared sound stay paused. Choose **Resume** for the original source,
**Choose another source** or **Stop sharing**. If the original source is
gone after you chose **Pause** or **Change source**, the share stays
paused so you can replace it or stop. On Wayland, confirm the source
in the system picker again.

To set a key for both actions, open **Settings → Audio → Keyboard
shortcuts → Set shortcut**, press your combination and choose **Save
shortcut**. Check whether it works while another app has focus. Release
the keys before pressing again. The shortcut cannot start a new share
or confirm a choice in the picker.

### Watch a screen share

Look for **LIVE** on a person’s avatar in **Channels** or **Members**.
If you see **Join to watch**, open their room and choose **Join voice**
first. Reading the room’s chat leaves your audio connection unchanged.

Select **LIVE** or **Watch** to see the picture in the room. **Connecting** means you’re waiting for the first picture. **Reconnecting** means playback began and was interrupted. If the first attempt fails while the share is still live, choose **Try again**.
**Room chat** can stay open alongside it. In a small window it closes when
the picture opens, and **Room chat** brings it back. The people strip below the picture can be
hidden separately from the thumbnails of other shares.
With a keyboard, focus **Watch** and press Enter or Space. Your own
share shows **LIVE** without a Watch button. **PAUSED** means the
sender has hidden the picture and silenced the share. You can stay
in the player. When they resume, your volume and mute choices remain.

- Watch a second share to see a grid. Double-click a picture to switch
  between **Focus** and **Grid**. You can also Tab to either button and
  press Enter or Space. Choose **Cinema** to use the whole app window
  while keeping your desktop taskbar available. **Fullscreen** shows
  just the chosen share. Escape returns one step at a time.
- In Focus, choose another thumbnail to enlarge it. **Hide thumbnails**
  switches to names and pauses the hidden shares. Small windows use
  names automatically. Select a name to switch pictures.
- Open another conversation to keep watching in a mini player. Drag its
  grip to a corner or focus the grip and use the arrow keys. Select a
  name to switch shares. Other shares in the mini player pause until
  you select them or return to the room.
- **Pop out** moves that share to a separate window. **Watching** takes
  you to the existing player or brings its window forward.
  **Return to room** moves the picture back to the room.
- **Stop watching** or close a pop-out to stop just that share and stay
  in voice. Leaving voice ends all shares you were watching.

#### Choose what you hear

The first share with sound starts at 50%. Sound follows the picture you
focus. Grid keeps that choice. If the person pauses or stops sharing,
Sideband won’t turn on someone else’s sound.

The speaker opens a strip below the picture. Press Escape to close just the strip. Use it to change the volume, mute that share or
turn on **Lower sound during conversation**. Unmute a second visible
share to hear both. Sideband remembers your choices when you switch
pictures. Hidden shares go silent. Pop-outs keep playing independently.
**Deafen** silences every share and everyone in voice.

#### Choose picture quality

**Auto** uses a smaller version for thumbnails and small grid pictures
when the sender offers one. Focus gives the large picture priority.
Open **Playback quality** to see why a smaller version is playing.
**Prefer full quality** tries the larger version even in small tiles.
**Data saver** keeps the smaller one even in Focus. Each choice affects
only your view of that share. With just one version, there’s no menu.

## Audio settings

Choose your microphone, output device and talking mode in **Settings**.
**Apply** saves changes and applies them even while you’re in voice.
**Cancel** discards unapplied changes. **Advanced audio** and **Back to
Audio** keep the same draft. Close or press Escape to return to your conversation.

### Check your headset

Choose **Check your headset** on Welcome or in **Settings → Audio**.
You can skip the check and go straight to chat. **Dismiss** hides the offer
on this device, as does finishing the check or joining voice for the first
time. You can still open the check from Audio when you’re out of voice.

1. Choose an **Output device** and select **Play test sound**. Listen for the
   cue. On a Windows gaming PC, try **System default** first. If you hear
   it on the monitor, select your USB headset by name and play it again.
2. Choose the headset’s **Microphone** and select **Test microphone**.
   Allow access if asked. Speak and watch the input level. Only this step
   starts the microphone in the check. It runs locally for up to ten seconds.
   Nothing is recorded or sent to a room. Select **Stop test** to end it early.
3. **Set up key** takes your device choices to **Audio → Talking**.
   Choose your shortcut and select **Apply** to save the devices and key
   together. You can reopen **Check your headset** to verify them.
4. **Apply** saves your changes. **Done** finishes if nothing changed.
   **Cancel** or Escape closes the check without saving. Joining voice
   still takes a separate action.

If the meter stays still, check the physical mute switch and the selected
input. If a headset disconnects, plug it back in, select the device and
start a new test. To check that voice works both ways, join a voice room with a friend and
check that each of you can hear the other.

### Devices

- **Microphone** and **Output device**: **System default** follows the
  operating system's choice. Open **Advanced audio → Microphone processing** and choose **Refresh devices** after plugging something in.
- **Microphone input**: for audio interfaces with several inputs, pick the one
  your microphone is plugged into. **Average of all inputs** lowers a single
  microphone's level and adds the noise of the unused inputs.
- **Test microphone** shows your input level. **Play test sound** checks
  the selected output. Leave voice before running these local tests.
  Nothing is recorded or sent to the server.

The microphone permission state is shown. If it is denied, allow Sideband in
your system's privacy settings: on macOS **System Settings → Privacy &
Security → Microphone**; on Windows **Settings → Privacy & security →
Microphone** **(unverified)**.

### Transmission

Use **Settings → Audio → Talking** to choose your talking mode and set up
your push-to-talk shortcut and release delay.

Select **Voice activation** to show the **Sensitivity** slider. The threshold
shows how loud a sound must be to start transmitting.

- If quiet speech gets cut off, move right for more sensitivity. For example,
  try −45 dBFS from the default of −40 dBFS.
- If background noise opens your mic, move left for less sensitivity. Try −35 dBFS.

While you’re in voice, the bar grows left as you get louder. It turns mint when
your mic level passes the white dot. Aim for a setting where speech crosses
the dot and background noise stays below it. The bar previews your edits.
**Listening** and **Transmitting** show what your mic is doing with the saved
threshold. **Transmitting** can stay on briefly after you stop speaking.

Outside voice, choose **Test mic** to compare your input with the threshold
for 10 seconds. The test stays on your device and sends or saves no audio.
Choose **Stop mic test** to end it early.

The arrow keys adjust the threshold by 1 dB. Choose **Apply** to use the
new setting or **Cancel** to keep the previous value. **Advanced audio →
Microphone processing → Talking controls** has quiet hangover and
auto-calibration. Calibration updates the same slider.

| Setting | Mode | What it does | Default |
|---|---|---|---|
| **Release delay (ms)** | Push-to-talk | Keeps the mic open for 0–2000 ms after key release to catch the ends of words. Set 0 for immediate release | 150 |
| **Set up key** | Push-to-talk | Choose a key or supported mouse button in Audio. The label shows your choice after you apply. | none |
| **Sensitivity** | Voice activation | Sets the activation threshold from 0 to −96 dBFS | −40 dBFS |
| **Quiet hangover (ms)** | Voice activation | How long transmission stays open after you go quiet | 300 |
| **Auto-calibrate** | Voice activation | Listens to 2 seconds of background noise and sets the threshold 12 dB above it; leave voice first | |

### Processing

Expand **Advanced audio → Microphone processing** to configure these options.

All processing is **off by default**, because each stage adds delay or CPU
work and none of it is needed with a good headset. The software stages share
a budget of 3 ms of processing per 10 ms audio frame.

| Option | What it does | What it costs |
|---|---|---|
| **Echo cancellation** | Removes your speakers' sound from your microphone. Use it when you are not on headphones | CPU work, up to 1.5 ms per frame |
| **Noise suppression: WebRTC** | Reduces steady background noise (fans, hum) | About 7 ms added latency |
| **Noise suppression: RNNoise** | A neural network suppressor, better on irregular noise such as keyboards | 10 ms added latency |
| **Automatic gain** | Evens out your microphone volume | CPU work, up to 1.5 ms per frame |
| **Use Apple voice processing** (macOS only) | The system's own echo cancellation, noise suppression and gain. Uses the system default devices and turns the software stages off | Device latency varies |

How the processing chain is built and why it is opt-in:
[voice design](design/voice.md#processing-chain).

### Output and advanced

Open **Advanced audio → Network and playback**.

- **Master volume** (0 to 200 %), **Cue volume** for join/leave and other
  sounds, and **Reduce other voices while speaking** (0 to 50 %).
- While in voice, use **People in this server** to adjust a friend’s
  volume. These sliders take effect and save automatically, just like the
  slider in a member’s profile. **Reset all per-user volumes** returns
  everyone on this server to 100% for the current profile on this computer.
- **Minimum** and **Maximum jitter buffer** (20 to 200 ms): more buffering
  rides out an unsteady network at the cost of delay. Changes take effect at
  the next pause in speech. The channel's profile and current bitrate are
  shown here while you’re in voice.
- **Diagnostics** opens a separate window that you can leave beside chat.
  Press **Ctrl+Shift+D** or choose **Build → Diagnostics** to bring it back.
  Check Connection, Voice and Screen sharing while a problem is happening.
  **Preview report** lets you review what **Copy diagnostics** or **Save log
  bundle** will include. Nothing is sent automatically.
  See [live diagnostics](testing-app.md#live-diagnostics).

## Push-to-talk outside the app

1. Open **Settings → Audio → Talking** and choose **Push-to-talk**.
2. Choose **Set up key** or **Change key**, then press your key or a supported
   mouse button. Escape cancels capture. If you used a global shortcut before,
   Sideband keeps it. If you only used a key inside Sideband, review the
   warning and choose whether to use it everywhere or pick another key.
3. Set **Release delay** in 10 ms steps and choose **Apply**. Look for
   **Listening** before trying it in a game. If the dock shows **Key unavailable**, check input
   access. You can listen while your microphone stays off or select
   **Voice activation**.

**Settings → Global shortcuts** shows the same key. **Open Audio** takes you
back to its only editor. Set mute and deafen in Global shortcuts and select
**Apply**. Each action needs its own trigger. Entering a password in Sideband
or capturing a shortcut suspends listening and releases push-to-talk.

If Sideband says at startup that your audio settings or shortcuts were reset,
their file was damaged and the defaults are in use. Choose **Open Audio** or
**Set shortcuts** to set them up again.

**Recent input events** shows the last ten shortcut actions on this
computer only, never typed text. After fixing a permission, choose **Retry
saved bindings**.

The shortcuts listen to the keyboard and mouse; they do not take the key away
from the focused application, so the game still sees it
([decision D8](design/decisions.md#d8--push-to-talk-listens-it-does-not-register-a-hotkey)).

### Windows **(unverified)**

No permission is needed. Keys and Mouse4/Mouse5 work while another
application is in front, and left and right modifiers are told apart. Sideband
cannot see input while a game running as administrator is in front, unless
Sideband runs as administrator too. The status panel says so when it
detects this. Not yet checked in a fullscreen game
([T-048](plan/tasks/T-048-input-windows.md)).

### macOS

Global shortcuts need **Input Monitoring**. The app asks when you capture or
first start listening; you can also grant it in **System Settings → Privacy &
Security → Input Monitoring**, or with **Open system shortcut
permissions/settings**. Grant it only if you want global shortcuts. Test
builds are ad-hoc signed, so a new build can need the permission granted
again. If you revoke the permission, push-to-talk is released and stops until
you grant it again and return to Sideband.

macOS hides the keyboard from other apps while you type in a password field,
and while a terminal with **Secure Keyboard Entry** is in front. Push-to-talk
is then released at once, without the release delay, and all global shortcuts
pause, including those on mouse buttons. They resume by themselves when you
leave the field or the terminal. You don’t need to focus Sideband. If you held
your key the whole time, release it and press it again to speak. You can’t set
a new key during the pause.

The game, permission and password field checks are still open
([T-049](plan/tasks/T-049-input-macos.md)).

### Linux **(unverified)**

What works depends on the session:

- **X11**: keys and mouse buttons are captured like on the other platforms;
  no permission is needed.
- **Wayland** (KDE, GNOME 48 and later, Hyprland): the desktop's global
  shortcuts portal owns the keys. Tick **Enable system-managed PTT, mute and
  deafen**, save, and then choose the keys in your desktop's settings; the
  app cannot capture them and mouse buttons are not available. KDE and GNOME
  may keep the key from reaching the game. Hyprland passes it through only
  with a `bindn` binding.
- **Wayland without the portal** (Sway, for example): global shortcuts are
  unavailable. Use voice activation, or opt in to **Allow evdev fallback**.
  evdev reads every key in every application and needs access to your input
  devices (usually membership of the `input` group), which you must set up
  yourself; the app never changes system permissions.

The desktop-by-desktop details are in
[Linux input](../crates/ss-input/linux.md); the checks are open in
[T-050](plan/tasks/T-050-input-linux.md).

## Keyboard shortcuts

See **Settings → Audio → Keyboard shortcuts** for the built-in mute, deafen and channel controls. Previous and next channel open messages without joining audio.

`Ctrl/Cmd` means Ctrl on Windows and Linux, Cmd on macOS.

| Keys | Where | Action |
|---|---|---|
| Ctrl/Cmd+Shift+M | In voice, outside text fields and dialogs | Toggle mute |
| Ctrl/Cmd+Shift+Alt+D | In voice, outside text fields and dialogs | Toggle deafen |
| Ctrl/Cmd+Shift+Up / Down | Outside text fields and dialogs | Previous or next channel |
| Ctrl+Shift+D | Main window (Ctrl on macOS too) | Open or refocus Diagnostics |
| Hold your assigned key or mouse button | In voice while the global listener is active, including in games | Push-to-talk |
| Enter / Shift+Enter | Message box | Send / new line |
| Ctrl/Cmd+B, I, E | Message box | Bold, italic, code |
| Up | Empty message box | Edit your last message |
| Escape | Message box | Cancel the reply or edit, or close suggestions |
| Up / Down, then Enter or Tab | Mention and emoji suggestions | Choose a suggestion |
| Arrow keys, Home / End, Page Up / Page Down | Emoji picker | Move between emoji |
| Enter or Space / Shift+Enter | Emoji picker | Choose / choose with another skin tone |
| Shift+F10 or the menu key | A server emoji in the picker | Copy or remove it |
| Escape | Emoji picker | Close the skin tone menu, then the picker |
| Left / Right, Home / End | Reactions under a message | Move between reactions and **Add reaction** |
| Enter or Space | A reaction | Add yours or take it back |
| Tab, then Enter | A reaction showing who reacted | Open everyone who reacted |
| Escape | A reaction showing who reacted | Hide who reacted |
| Up / Down, Page Up / Page Down, Home / End | Message history | Move between messages |
| Enter | A message in the history | Focus its actions |
| Up / Down, Home / End | Server or message menu | Move between available actions |
| Escape | Server or message menu | Return to the server menu button or the originating message |
| Escape | Message history | Back to the message box |

Global shortcuts (previous section) are yours to choose; the app sets none.

## Chat, messages and notifications

Text channels, voice room chats and direct messages support Markdown,
mentions, replies, edits, attachments and link previews. **Search messages**
in the channel header searches conversations you can read. See
[message search](message-search.md).

Select a voice room once, or its chat icon in Channels, to read or post without changing your voice connection. Message links and search results also open just the conversation.
Messages stay available when the room empties. Anyone who can see the
room can read the chat, including members who have never joined its audio.

**Pinned messages.** Choose the pin in the channel header to see what is pinned
in a text channel or voice room, newest pin first. **Jump to message** opens
the original. To pin, open a message's menu (**More actions**) and choose **Pin
message**. Unpin it there, or with the × in the list. Pinning needs **Manage
messages** in that channel, and a channel holds up to 50 pins. An edited message
is shown as it is now, and a deleted one leaves the list. Direct messages have
no pins.

**Pictures and video.** Open a picture to see it full size. Use Left and
Right to browse pictures from that message, + and − to zoom, and the
percentage button to fit the picture again. Choose **Save** to download
it or **Close** or Escape to return. Select Play on a video to watch it
inline. The player also offers fullscreen.

Files you attach stay with your unsent message until you send or remove them
or close Sideband. If you disconnect from the server, an upload stops and
starts again when you connect with the same profile. Connecting with another
profile, removing the server or losing access to the conversation removes the
files.

Larger attachments wait for **Load image** or **Load video**. See
[Display settings](#display-settings) to switch off automatic loading.
Audio attachments wait for you to choose **Load audio**.
If this device can’t play a file, download it to use another player.

**GIFs.** Choose **GIF** beside Emoji, search and select a result to preview it.
Choose **Add to message**, then **Send** when ready. **Remove** keeps your text
and reply. Escape goes back to the results, then closes the picker. Your
server sends search terms to Gifbox and delivers the clips. This requires
permission to attach files and a [configured server](self-hosting.md#optional-gif-search).
If a GIF disappears from Gifbox, the rest of the message stays readable.

**Links.** Paste a link to see its source in the composer. Sideband waits
until you send the message to look up public information. Choose **Remove
preview** before sending to keep the link and skip its card for everyone.
**Undo** restores it. You can also wrap the URL in angle brackets.

Up to three different links can have previews. A link on a line of its own is
not written out when it has a card. A link stays in the text when it is part
of a sentence or has no card. Select a card to open the shared address. To
copy the address, hover over the card or focus it with Tab and choose **Copy
link**. **View invite** opens the invitation for review. For YouTube,
the play button loads the player where supported or opens the video in your
browser. The player can contact YouTube when you choose to load it.
Private pages or sites that share little information may show only the link.

Select the image on a preview to open it larger. **Previous**, **Next** and
the arrow keys go through the images of all links in the message. Zoom with
**+** and **−**, and press Escape to return to the same place in chat. **Open
link** opens the shared address. Your server fetches the images, so opening one
does not contact the website from your computer. Videos and maps keep their
own buttons.

**Nostr.** Paste a full `nostr:` link to a public profile (`npub` or
`nprofile`), note (`note` or `nevent`) or article (`naddr`). A card appears
when your server finds the signed event on a relay. The note, author
profile and quoted post can come from different relays. By default the
server can also ask relays listed by the author. Choose **Remove preview**
before sending to skip the lookup. Opening a `nostr:` link requires a
Nostr app registered on your computer. Shared web links still open their original website. Never
paste a secret key (`nsec`) into chat.

A card shows the website's icon, the author and the date when the website
gives them, and short facts: how long a recipe takes, the price of a product,
or when and where an event is. Prices are from when the link was shared. A
smaller card, such as the second link in a message, has the facts in place of
the description.

For music, podcasts and video channels, the card says what the link is: a
song, an album, a playlist, a podcast, an episode, a channel, a stream or a
recording. It adds the length or the number of tracks when the website gives
them. This works for Spotify, Apple Music, SoundCloud, Bandcamp, YouTube Music,
Tidal, Deezer, Mixcloud, Apple Podcasts, Twitch, Kick, Dailymotion and PeerTube
sites, and for public podcast and news feeds. A card never says that a channel
is live now, because that can change after the link was shared. Nothing plays
in Sideband from these cards.

Links to places, shared documents, code, research papers and events say what
they lead to:

- **Maps.** Google Maps, Apple Maps and OpenStreetMap links show the place or
  route. A map appears when the link itself points at the place.
- **Documents.** Google Docs, Sheets, Slides and Drive, Dropbox and Figma links
  show the title, the type and a cover when the document is open to everyone
  with the link. One that needs an account has no card, and nobody is asked
  for access. OneDrive and Notion don't describe their pages to a server, so
  those stay plain links.
- **Code.** Issues, merge requests, Gists and pastes from GitLab, Codeberg,
  GitHub and Pastebin show a short part of the text. Whether an issue is open
  isn't shown, because a card isn't updated later. A Gist or paste keeps its
  lines, up to eight of them.
- **Papers.** arXiv and DOI links show the title, authors and journal, and an
  abstract when it is public.
- **Events.** A public event shows its start and place. The time is the one at
  the venue, with its zone when the site gives it, such as **20:00 UTC+2**. An
  online event is shown in your own time. Sideband never answers an
  invitation, and a link to a calendar feed gets no card.

Links to games show the name, who made it, the systems it runs on and its
artwork. This works for Steam, GOG, itch.io, Xbox, PlayStation and Nintendo. A
card has no price, because prices and sales change after the link was shared.
Steam Workshop items, guides, screenshots, profiles and groups, and mods and
packs on Modrinth, say what they are and which game they are for. Epic Games,
CurseForge and Nexus Mods don't describe their pages to a server, so those stay
plain links. A card never installs anything or starts a game.

Everyone who can read a message can use a share link in it. Don't post one that
only you should have.

A link to a PDF, a sound file, an archive or another file shows its name, type
and size. Nothing is downloaded until you open the link in your browser. A
short link shows where it leads, such as **visitbergen.com · via tinyurl.com**.

Hover over a preview or focus it with Tab and choose **Hide link preview**
to hide that card for this session. Its link is written out again. Choose
**Show link preview** to bring the card back. To see plain links on this computer, turn off **Settings → Privacy →
Show link previews**. The server may still fetch previews for other readers.

**Files.** Choose **Download** to save a file in **Downloads → Sideband
downloads**. Cancel stops a transfer in progress. After saving, choose
**Show in folder** to find it. **Open** is available for recognized
documents and media. Only open files you trust. If a file has expired or
been removed, ask the sender to share it again.

**How long files stay available.** New servers keep uploaded files for
seven days by default. Upgraded servers keep them indefinitely until an
administrator chooses a period. The same period applies to channels,
voice-room chat, DMs and group DMs. When a time limit applies, look for
the period beside your file before sending. Save a copy if you need to
keep it.

When the time is up, the file shows **Expired**. If an admin removes it
manually, it shows **Removed by an admin**. The message and filename stay
in the conversation. Previews close and earlier download links stop
working. Copies you've already saved on your device are unaffected.
Admins can review
[upload storage and retention](self-hosting.md#upload-storage-and-retention).

Type `:` and the start of a name for emoji suggestions. Tab accepts the first
one. Enter does too once you have typed two or more characters of the name;
before that, Enter sends the message, so emoticons such as `:D` and `:P` stay
as typed. You can also choose with Up / Down and then press Enter or Tab.
A small label on a row shows the key that picks it.

Sideband knows the standard emoji up to Emoji 16.0 by Slack's names, such as
`:thumbsup:` or `:+1:`, and the names it used before, such as `:check:` and
`:gaming:`, still work. Emoji are drawn with your operating system's font, so
the newest ones can show as empty boxes on an older operating system, in the
suggestions, the emoji picker and other people's messages.

Choose **Emoji** (the smiley beside **Format** in the message box) to open
the emoji picker. The server's own emoji come first, then **Recently used**
on that server, then the standard emoji by category. Type to search by name
or keyword; Down moves into the grid and Enter chooses the first match. In
the grid, the arrow keys, Home / End and Page Up / Page Down move, Enter or
Space chooses, and typing a letter returns to Search. The choice goes where
the cursor was. Server emoji appear inline and keep their `:name:` text when copied.
Escape closes the picker.

The hand beside Search sets your **default skin tone**, kept on this computer
for each server; it applies to every emoji that has skin tones. For one
emoji, press Shift+Enter or right-click it to pick another tone just this
once.

With the **Create emoji** permission, **Add emoji** in the picker adds one to
the server: choose a PNG, JPEG or GIF, crop it (**Keep square** starts on;
turn it off to keep another shape, centred in a square), check the preview
and give it a name. Images larger than 128 × 128 are scaled to fit; the
longer side must be at least 32 px. Animated GIFs are added as they are, so
they must already be at most 128 × 128. When the server has as many emoji as
it allows, the picker says so and someone with **Manage emoji** must make
room.

Right-click a server emoji, or press Shift+F10 or the menu key on it, for
**Copy :name:**. On emoji you added, while you have Create emoji, the menu
also has **Remove**. Messages that used a removed emoji show its name as
text, and for 30 days only members with Manage emoji can reuse the name.
Reusing a name leaves old messages and reactions unchanged. The new image
gets its own reaction counter. You can still see who used the old one and
remove your own reaction. Some older messages and counters stay as text
when the server cannot tell which image they originally used.

A server can also have its own **custom emoji**. Type its name between colons,
such as `:tapeloop:`, or pick it from the `:` suggestions. There an emoji whose
name matches exactly what you typed comes first; then come the server's emoji,
with the server's name beside them, and then the standard ones. Custom emoji
show as small images in messages; hover over one to see its name and who added
it; if an image cannot load, its `:name:` shows as text until it can. Custom
emoji belong to the server: the same name shows as plain text on another
server, and an emoji that was removed shows as its `:name:`. Copying a message
or a selection gives `:name:`, and reply previews, notifications and search
results show the name as text. With your operating system's reduced-motion
setting on, animated emoji show as still images.

While writing, replying or editing, you can also paste a server emoji's
`:name:` or type the closing colon to see its image. Move past it with one
arrow press, or remove it with Backspace or Delete. Selection, cut, copy
and undo work across text and emoji. Names inside code stay as typed.

**Reactions** sit under a message, one per emoji with its count; yours are
highlighted in mint. Click one to add yours or take it back. To add another,
choose **Add reaction** (the smiley with a plus) when you hover over or focus
a message, or the same item first in **More actions**, and pick an emoji,
standard or one of the server's. Hover over a reaction, or focus it, to see
who reacted; with more than 10 people, choose **and N others** for everyone,
grouped by emoji. Adding a reaction needs the **Add reactions** permission in
that channel; you can always take back your own. A server limits how many
different emoji a message can have and how many one member can add to it.
When it refuses a reaction, the reaction goes back and a note in the
bottom-right corner says why. On a server without reactions none of this
shows.

**Direct messages** is just below **Welcome**. Open it to see recent
conversations on this server without marking them read. Search by name,
username or group participant, or choose **New message** to start one.
Select a conversation to read and reply. On a compact screen, **Back**
returns you to the same place in the list. You stay in voice and your draft stays in place.

The red badge beside **Direct messages** counts unread messages across your
conversations, up to **99+**. A dot means there’s unread activity and the
count is still unknown. Your own messages don’t count. When you read to the
end of a conversation, its badge clears across your devices.

The number on a server’s icon counts messages for you: mentions and unread
direct messages. A red dot means there are other new messages. The dot at the
bottom of the icon shows the connection. In Channels, a dot marks new
messages and a number counts your mentions. A folded category shows the same
for the channels inside it.

Hover over a message or focus it in the history to reveal **Reply**. Open **More actions** (the
three dots beside **Reply**) to copy its text, link, or ID. **Edit** and
**Delete** appear there when available.

An unfinished edit stays when you switch channels, separate from your draft
of a new message, until you save or cancel it or close Sideband. If you choose
**Reply** or edit another message first, choose **Edit** on the original message
to get your text back. If the message changed on another device in the meantime,
Sideband refuses to save. Choose **Edit** on it again to keep your text and
replace the newer version. Files you were uploading for a new message keep
uploading while you edit. Saving an edit keeps your place in the conversation;
sending a new message takes you to the newest one.

A **New messages** line shows where the messages you missed begin. It goes
away about three seconds after you’ve seen both the line and the newest
message, or as soon as you send one. It waits while Sideband is in the
background or you’re reading further up. Messages you watch arrive get no line.

Choose **Members** in the conversation header to see the server roster or
the participants in a direct message. In a text channel, members are grouped by role. Click a person or focus their row and press Enter. Choose **View profile** for their handle, status and member controls. Closing those actions returns you to the same row. Press Escape or choose **Close members**
to return to the Members button. Your draft and reply stay in place. In a
very narrow window, **Channels** returns to the channel list and server rail.

Open **Settings → Notifications**. **Room message previews** briefly
shows new messages when you’re looking at the room with chat closed.
Turning this off keeps the unread badge. Selecting a preview opens chat.

While you share a screen or window, Sideband hides these previews and
suppresses automatic desktop message alerts, even when paused. You can
choose **Preview** on your own tile to check the picture. Anyone watching
a full display can still see windows you open, the local preview itself,
notifications already on screen and alerts from other apps. Pause before
opening anything private.

Turn on **Desktop notifications** to get alerts while Sideband is in the
background. **Show message text** is off by default. **Save and send test
notification** saves your changes and checks desktop delivery. Your
operating system can still block notifications.

Under **Sounds**, choose what you want to hear on this device. Each sound
starts on. Turn off **Direct messages** to silence the sound while keeping
desktop alerts. **Preview** plays a sound locally, even with its switch
off. It uses the output, master volume and cue volume in **Audio**. It
doesn’t open your microphone, send an alert or save any changes.

- **Messages** separates DMs, mentions and ordinary channel messages. A
  mention in a DM plays only the DM sound. The quieter channel sound plays
  for ordinary messages in channels set to **All messages**.
- **Voice** covers joining, leaving, muting, unmuting and deafening.
- **Connection** covers losing and restoring the connection during voice.

Below Sounds, use **Mute this server** or choose **All messages**,
**Mentions only** or **None** for a conversation. Channels default to
mentions. A server mute silences automatic alerts for that server.
A muted server and a channel set to **None** show no dot for ordinary
messages. Mentions still show their number.
**Do not disturb** silences Sideband sounds, previews and desktop
notifications and shows your presence as Do not disturb.

Choose **Save settings** to apply changes. **Close** discards unsaved edits.

Open **Settings → Updates and build → Release history** to see what changed
in each desktop release, newest first. Choose a version to read its notes.
You can open several versions at once, even offline. **Installed** marks
the version you’re running when it appears in the list.

To check for a newer version, choose **Check for updates** in **Updates and build**.
If an update is available, open **Release notes** to see what’s coming. If you’re
in voice, choose **Download update**. You can close Settings and keep talking
while Sideband downloads and verifies the update. A failed download leaves
you connected to voice.

When the update is ready, save your work and choose **Leave voice and restart**.
This ends any screen share. **Later** keeps the update ready while Sideband
stays open. If you’re already out of voice, choose **Install and restart**.

When Sideband reopens, choose **Rejoin muted** to return to the previous
room with the same profile, or **Dismiss** to stay out of voice. You may need
to sign in again. Screen sharing stays off.

For builds without signed updates, install a newer download. On Linux only
the AppImage updates itself.

### Use an app

Apps are below the channels. A dot beside one means that it waits for something
from you.

When you add something, the form says who can see it, and when. In some apps it
stays hidden from others until they have added theirs, also from administrators.
If the server doesn’t answer, choose **Try again**: it is never added twice. If
the day ends while you type, you can copy what you typed.

In some apps you can paste screenshots instead of typing, drop them on the form or
choose them as files. Your own computer reads the text and fills in the form.
The pictures aren’t sent to anyone. Look over what it found before you share it.
Removing a picture keeps what was filled in.

The arrows beside a day or a round show earlier ones.

## For administrators

Choose **Server administration** from the menu above Channels or from Settings.
Both open the same window for the selected server. On a small screen use
the section name at the top to switch tools. Your permissions determine which
tools appear. Switch sections to keep working on a draft. Each section saves
independently. Saving settings or granting a role leaves Welcome unpublished.
Closing the window with unsaved edits asks before discarding them.

If the connection drops, the sections you have open stay open with your edits,
read-only. Sideband reconnects and reads them again before you can save, and
nothing is saved until you choose to. If someone else changed the same section,
you see that first. If the connection drops while you save, Sideband checks
whether your changes arrived and tells you. Edits stay only in this window:
closing it, disconnecting, quitting, switching server or account, or losing the
permission discards them. New webhook URLs and invites are hidden as soon as the
connection drops. If you didn’t save or share one, revoke it and create another.

| Menu action | Needs | What you do there |
|---|---|---|
| **Invites** | Create invites; Manage server to see and revoke everyone's | Create invites with a use limit and expiry; revoke them |
| **Members** | Kick members or Ban members | Search members, kick, ban for a time or permanently, unban. Administrators can also [remove a lost device or delete an account](#remove-a-members-device-or-account) |
| **Roles and permissions** | Manage roles or Manage channels | Create, edit, reorder and delete roles; assign roles to members; set per-channel overrides |
| **Emoji** | Manage emoji | See every custom emoji on the server, remove any of them and change the emoji limits |
| **Manage channels** | Manage channels | Create, edit, move and delete channels and categories |
| **Server settings** | Manage server | Name, description, icon, **Show logo before people join**, [registration](#who-can-join) and, on servers with reactions, the **Reactions** limits: different emoji per message and reactions per member, each up to the maximum the operator sets |
| **Welcome page** | Manage server | Customize the [page members see when they connect](#customize-welcome) |
| **Storage** | Manage server | Review uploads and configure cleanup and retention |
| **Apps** | Manage apps | [Install, set up, update and remove apps](#install-an-app) |
| **Webhooks** | Manage server | Incoming webhooks that let another service post into a channel. See [posting from a script or Jellyfin](apps/README.md) |
| **Audit log** | View audit log | Filtered history of administrative actions |

Open a member’s profile for **Server mute**, **Kick** or **Ban**.
To [move a member between voice rooms](#move-members-between-voice-rooms),
drag them in Channels.

### Remove a member’s device or account

Only administrators can do this, and never to themselves. Open **Server
administration → Members** and choose **⋯** beside the member.

**Devices…** lists the computers that can sign in as that member, with the day
each was added and when it was last used. Use it when someone has lost a
computer. Sideband doesn’t give the server the names of computers, so ask the
member to connect with one they still have: it shows **Connected now**. Choose
**Remove** beside the lost one. It’s signed out straight away and can’t sign in
to that account again. The member’s other computers stay signed in.

You can’t remove a member’s only device, because no backup could open the
account after that. If they have a backup, ask them to restore it on another
computer and connect. Then remove the lost one. If they don’t, delete the
account and invite them again.

**Delete account…** can’t be undone. The member is signed out everywhere and
loses their roles. Their messages and files stay and show **Deleted member**.
Type the username to confirm. The person can join again as a new member, and
the username is free. To keep someone out, ban them and keep the account:
deleting it also ends the ban. To delete an administrator’s account, first take
away the role in **Roles and permissions**.

The person sees that an administrator did this, and it’s in the audit log.

### Who can join

Open **Server administration → Server settings → Registration**.

- **Invite only** is the default. A new member needs a valid invitation.
- **Open** lets anyone with the address join. Leave **Require a server password**
  unchecked for password-free access. Select **Save settings** and confirm.
  An invitation link still helps a friend find and verify the server. Joining
  this way doesn’t use up an invitation or bypass a password.
- **Closed** prevents new memberships, even with a valid invitation.

To restrict Open access, check **Require a server password**, set a shared
password and save. Share it privately with members. Everyone still signs in
with their own profile. People already connected stay connected when you
change the password. They’ll need the current password next time they connect.
Removing the password or switching away from protected Open lets existing
members reconnect with their profiles alone. Review the confirmation carefully.

When joining, verify the destination before entering a server password.
**Remember password** starts off. If selected, the system credential store
keeps it for this profile and server on this computer. If it stops working,
automatic retries pause. Ask the host for the new password and choose **Update
and reconnect**, or **Forget password**. You can also forget it from **Manage
saved server**. Forgetting keeps your membership and profile. Removing the
server from this computer also forgets the password, and so does removing it on
a linked computer unless another profile here still uses the server. If the
credential store is locked, Sideband deletes the password later.

### Customize Welcome

Open **Settings → Server administration → Welcome page**.
You can leave any section empty.

- **Greeting and cover** sets the introduction. Add a PNG, JPEG or WebP
  up to 2 MiB and 4096 × 4096 pixels. Drop one file onto the cover area or
  use the file picker. Replacing a cover clears its previous description.
  Use **Alt text (optional)** to describe meaningful details. Leave it blank
  for a decorative image that screen readers should skip. Preview the draft
  before choosing **Publish**.
- **Announcement** features one update, credited to the last person who
  edited it. Clear both title and message to remove it.
- **Shortcuts** links to chats. Members see only chats they can open.
  Editing the page preserves shortcuts you cannot see.
- **Layout** lets you choose Mint, Lilac, Sky or Sand and move any section,
  including the introduction. Choose **Add section** for formatted text,
  resource buttons or an event. Enter its date, time and time zone. If a
  clock change skips that time or repeats it, choose an unambiguous time
  or use UTC. **Apply to draft** returns to Layout.

In a greeting, announcement message or text section, type Markdown or
select text and use the toolbar. Try **Ctrl+B**, **Ctrl+I** or **Ctrl+E**
for bold, italic or inline code. On Mac use **Command**. **Personalize**
inserts `{{username}}` or `{{server_name}}`. Each reader sees their own
username and the server’s name. Code and addresses keep the literal text.
Web links must use HTTP or HTTPS. Use the cover for images.

**Preview** shows how the page will look. Links and shortcuts stay
inactive. Choose **Back to editor** to keep working. **Publish** updates
Welcome for connected members without moving anyone out of a chat or voice room.
If another admin publishes while you edit, choose **Review changes**.
Compare each section and its editor, select **Mine** or **Server** for
conflicts and choose **Apply choices**. Publish the combined draft separately.

To clear the whole page, including shortcuts you cannot see, choose
**Reset to default** and confirm. Cancel leaves your draft intact.

### Edit settings with another administrator

On a server with live settings, the open **Server settings** page follows
changes as other administrators save them. The server name and icon update
on connected devices. A name you gave the server on your device stays in place.

If you have unsaved edits, Sideband keeps them and shows who changed the
settings and when, if available. Choose **Review changes** to compare the
original values with **Mine** and **Server**. Each changed server value
shows its last editor, their @username and the time of the edit. Use that
username to ask about a change. **Editor unknown** means there is no
attribution for that field. When just one person changed
a field, their edit is selected for you. When you both changed it differently,
choose which value to keep. **Cancel** leaves your draft alone.

**Apply choices** puts the combined draft back in the form. Check it and
save when ready. If someone else saves in the meantime, review the latest
changes again. Reaction limits and the rest of the page update independently.

### Manage custom emoji

With **Manage emoji**, open **Settings → Server administration → Emoji**.
The page lists every custom emoji on the server with who added it and when,
and how many the server holds out of its limit. Members with **Create emoji**
add emoji from the emoji picker, not here. When the server is at its limit,
the page says so; members can't add more until you remove some or raise the
limit.

**Remove** asks first. Messages that use a removed emoji show `:name:` as
text, and for 30 days only members with Manage emoji can add a new emoji
with that name.

**Limits** opens **Emoji limits**: the largest image in KiB, the most frames
in an animated GIF, the most emoji on the server and how many emoji one
member can add in 10 minutes. Each takes a whole number from 1 up to the
maximum the server operator set, shown under the field. The limits apply to
new emoji; lowering one keeps the emoji the server already has. Changes are
recorded in the audit log. If someone else changes a limit you are editing,
choose **Review changes** to compare the two before saving.

### Install an app

An app is a small program that someone made for Sideband. It gets a room of its
own below the channels, and everyone in it sees the same. An app comes as one
file that ends in `.sideband`. [Krillion](../examples/apps/krillion/README.md)
is one you can download.

With **Manage apps**, open **Server administration → Apps**. Choose the file, or
drop it on the page. You then see what the app can and can’t do, before anything
in the file has run:

- **Try it first** runs it with pretend friends. Nothing is saved, and only you
  see it.
- **Who can use it** is everyone, or the roles you choose.
- **Where it posts** is the channel that gets the app’s messages, if it has any.
  Choose **Nowhere** to go without.
- **Install** makes it show for them at once. **Tell** then writes a message in
  your first text channel, and you decide whether to send it.

Only install apps from people you trust. Sideband checks that nobody changed the
file after its author signed it, but not whether the app is any good.

**Manage** changes who can use an app and where it posts. Members who lose it keep what they added.
**Update from a file** takes a new version from the same author, and keeps
everything. If the new version asks for more, that is marked **New**.

**Remove** takes the app away from everyone. For 7 days, **Bring it back** returns
it with everything in it. After that, or with **Delete now**, it is gone for good.

### Chat in an app

Some apps have a chat of their own beside them, such as Krillion’s **Answers**. It
is sealed until you have added yours, so nobody spoils it for you. You don’t see
what is written there, get a notification or find it in search before that. When
the round closes, it opens for everyone who can use the app.

Each round has its own chat, and earlier ones stay with their round. Point at an
answer in the app and choose **Reply** to write about it. In a narrow window the
chat covers the app; use the button at the top to go back and forth.

### Posts from an app

An app can post one message in a channel when a round is done. Krillion does it
when everyone is in, or the next morning when the dive has closed. It makes no
sound and shows no notification. The card in it shows how that dive is now, and
follows the seal: until you have added yours, you only see who is in. **Open
dive** takes you to it.

### Move members between voice rooms

With **Move members**, drag a person’s name in the channel list onto another
voice room. Only names you may move can be dragged: people whose highest role
is at your level or below, and never an administrator unless you are one.
Rooms that take the drop are outlined, and the one under the pointer is
highlighted; the room they are already in is dimmed. A move skips the room’s
**Connect** permission and user limit, but the person must be able to see the
room. If the server refuses, the reason appears at the bottom of the window.

### Create a channel from the list

With **Create channels** or **Manage channels**, open **Channels** if the list is hidden. Select the server name above Channels and choose **Create channel** for a top-level channel, including the first channel on an empty server. Use the **+** beside a category to create one inside it. Enter a name and choose **Text** or **Voice**. On servers with private rooms, **Access** defaults to **Open**. Choose **Invite only** to create a private room, then select **Create**.

For an invite-only room, open **Room settings → Access**, choose an existing
server member, then select **Invite to room**. The locked room appears
immediately in their channel list. The invitation gives them access to
earlier messages, including those in a voice room’s chat. **Remove**
withdraws their invitation, closes that room’s chat and disconnects them
from voice if they are in that room. Room admins and server administrators already have access.

Creating either kind of channel opens its chat. Creating a voice room leaves your voice connection unchanged. Select **Join voice** to enter the new room. These channels stay on the server and are available to members with access. Ordinary members start without either permission. A server admin can enable **Create channels** for a role under **Roles and permissions**.

### Organize channels and categories

With **Manage channels**, select the server name above Channels and choose **Manage channels → New category**. Give it a name and choose **Create category**. You can mix text and voice channels in any order. Select a category in Channels to collapse or expand it.

You can drag a channel or category by its name directly in **Channels**.
Drop between rows to reorder them or on a highlighted category to put a channel
first inside it, even when collapsed. Drop near the top or bottom edge of a
category heading to put a channel outside it. Press **Escape** to cancel.
Moving a channel changes its position for everyone and keeps you in voice.

In **Manage channels**, drag the six-dot handle beside a channel. A line shows where it will land. Drop on a highlighted category to put the channel inside, or drag to a top-level line to move it out. Dragging a category moves all its channels together. Release to save or press **Escape** to cancel.

For keyboard access or an exact position, choose **Move**. Select a category or **Root (no category)** and enter the position, starting at 1. Hidden channels count toward positions.

### Manage a room

Open a channel you manage and select the sliders next to **Members**. To keep reading your current conversation, right-click another channel or focus its row and press **Shift+F10**, then choose **Room settings**. Both paths leave voice connected. You can rename it, change its topic and adjust voice settings. In **Access**, select a role and choose **Inherit**, **Allow** or **Deny** for that room. To delete the room, select **Delete room…** and type its name.

Creating a room makes you one of its admins. Server-wide channel managers can open **Room admins** to appoint or remove a member, even when the creator is offline. They also manage categories and move rooms. After upgrading an existing server, managers can appoint admins to existing rooms. Existing roles keep their permissions.

### Give someone a Moderator role

Open **Settings → Server administration → Roles and permissions**. Use **Members** to find a person, **Roles** to review what a role grants or **Channels** to make an exception for one channel. On a narrow screen, use the back button above the details to return to the list.

On a new server, choose **Roles → Mod** to review the permissions. Nobody gets Mod automatically. On an existing server without Mod, an administrator can select **Create Mod**, review its powers and confirm. This leaves existing roles and assignments alone. For a narrower role, **Create role → Moderator** starts with only **Kick members**.

1. In **Members**, search for the person and select their name.
2. Check **Mod**. Choose **Check access** and select a channel to see what would change and why. Only channels you can see appear here.
3. Return to the member and select **Save changes**. Connected members receive the change without reconnecting. You can check access again to see the saved result.
4. To revoke the role, clear **Mod** and save again. The person keeps their other roles, including the automatic role.

If another admin changes the same assignment, Sideband keeps your edits visible. Review them before reloading the saved roles. Reloading discards your draft after confirmation.

The standard Mod can kick, time out and mute lower-ranked members. Someone who was kicked can return. A Mod can move peers and lower-ranked members between visible voice rooms, even past Connect and capacity limits. The person being moved must be able to see the destination. In channels where **Manage messages** applies, a Mod can delete other people’s messages, pin messages and skip slow mode.

Mod adds no ban, private room bypass or server management powers. To let someone look after just one room, appoint them in that room’s settings.

### Change access to one channel

In **Channels**, choose the channel and a role. **Inherit** removes that role’s exception. **Allow** or **Deny** sets a rule here. When roles disagree, the highest applicable rule wins. Choose **Check access** and select a member to preview the result before **Save changes**. For an invite-only room, use **Room settings → Access** to invite the person separately.

### Time out a member

Enable **Time out members** in the moderator's role. In chat, open
**Members**, choose a lower-ranked member and select **Time out…**.
Pick one minute, ten minutes, one hour or one day. The member and authorized
moderators can read the optional reason. Confirm with **Time out**.
To end it early, open that person's details again and select **Lift timeout…**.

The member can still read, use voice and continue existing direct messages.
Until the time shown above their draft, they cannot post or edit in channels,
add reactions, start new DMs or add people to a group DM. They can take
back their own reactions. The timeout ends automatically, even if the server restarts.

### Set slow mode

Open **Room settings** for a text channel or voice room. Choose **Slow
mode**, set the wait between a member’s posts and select **Save changes**.
Choose **Off** to remove it. Members with **Manage messages** are exempt.

The countdown applies to this room's chat. While waiting you can continue
drafting. When the wait ends, select **Send** or press Enter to post.

### How roles work

- Every member gets the automatic role, named **User** on new servers.
  Existing servers may call it **@everyone** or another name. The **@everyone**
  mention remains separate. By default, members can view channels,
  send messages, attach files, join voice, speak, share video, create invites,
  change their own nickname, add custom emoji and react to messages.
- The first account on a server gets the seeded **Admin** role, which holds
  **Administrator**: it bypasses every permission, channel override and role
  order. Admin cannot be deleted. Administrators are peers; there is no owner
  above them.
- Roles are ordered. You can act on, and assign, only members and roles below
  your highest role, and you can grant only permissions you hold yourself.
  Moving is the exception: you can move members whose highest role is at your
  own level, too.
- **Channel overrides** allow or deny a permission for a role in one channel,
  for example a channel hidden from the automatic role.
- Several permissions depend on others: speaking needs Connect and View
  channel; attaching files needs Send messages. The role editor explains each
  permission.

The exact resolution rules are in the
[data model](plan/03-data-model.md), and how the server enforces them is in
[security §5](security.md#5-authorization). A server operator can grant Admin
from the command line; see
[self-hosting](self-hosting.md#running-server-commands).
