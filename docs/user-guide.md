# User guide

How to use the Sideband desktop app. In the app, **Settings → Help → User guide** opens this guide for the version you have.

- **Get started:** [Join a server](#join-a-server) · [Profiles and devices](#profiles-and-devices)
- **Talk and share:** [Talk](#talk) · [Screen sharing](#screen-sharing) · [Audio settings](#audio-settings) · [Push-to-talk in games](#push-to-talk-in-games)
- **Chat:** [Messages](#messages) · [Links and previews](#links-and-previews) · [Emoji and reactions](#emoji-and-reactions) · [Notifications and sounds](#notifications-and-sounds) · [Apps](#apps) · [Show what you’re doing](#show-what-youre-doing)
- **The app:** [Display settings](#display-settings) · [Your stats](#your-stats) · [Keyboard shortcuts](#keyboard-shortcuts) · [Updates](#updates) · [Fix a problem](#fix-a-problem)
- **For administrators:** [Server administration](#server-administration) · [Channels and rooms](#channels-and-rooms) · [Roles and moderation](#roles-and-moderation)

To install the app, see [testing builds](testing-app.md#install-and-identify).

Automated tests cover the features here. Most still need a check by hand on real computers, and the [acceptance matrix](plan/tasks/ACCEPTANCE.md) lists each one. The guide says so where nobody has confirmed a step on your system yet.

## Join a server

You need an invitation from the person who runs the server, and the Sideband app.

### Add a server

1. Open the invitation and choose **Open Sideband**. If nothing opens, copy the invitation, choose **Join a server** or **Add server** in the app, and paste it.
2. Check the address, choose **Check server**, and continue if you trust the person who invited you.
3. Choose a **Profile name**, which is for you and your devices, and a **Username**, which your friends see. If you have used Sideband before, pick your profile or choose **I already have a profile**.
4. Choose **Join** with the name of the server.

You land on **Welcome**. Nothing starts by itself, and your microphone stays off. This is a good time to [check your headset](#check-your-headset).

After your first message, Sideband offers to save a backup of your profile. Do it: there is no password to reset if you lose your computer. See [Back up your profile](#back-up-your-profile).

**If you don’t have the app yet**, choose **Get Sideband** on the invitation page and keep that page open. Come back to it when the app is installed. Your host can tell you which version fits the server.

**If your username is taken** or looks too much like another one, choose a different name. A username has 3–32 letters, numbers, emoji, underscores or dots, and capital letters don’t make it a different name.

**If the server asks for a password**, get it from your host. **Remember password** keeps it on this computer.

**If the invitation has expired**, ask your host for a new one.

### Is it the right server?

Sideband checks who it is talking to before you join.

| What you see | What it means |
|---|---|
| **Matches your invitation** | This is the server the invitation was made for. Sideband can’t tell who sent it to you. |
| **Verified domain** | The address passed the same kind of check as a secure website. |
| **Trust this server?** | You typed an address, so there is nothing to check against. Ask for an invitation, or compare the fingerprint under **Security details** with your host. |
| **This server’s identity changed** | Stay disconnected and ask your host, in a chat you already trust. The server may be reinstalled, or someone may be in between. |

Read more in [How Sideband checks a server](security.md#3-tofu-what-it-protects-and-what-it-does-not).

<details>
<summary>Join with an address instead of an invitation</summary>

Enter `host`, `host:port`, `ss://host:port` or `[IPv6 address]:port`, and choose **Find server**. The port is 443 unless your host says otherwise. A separate HTTPS port goes under **Advanced connection options**.

**Trust and continue** remembers the server on this computer.

</details>

### Your servers

Select the Sideband mark above the server icons to see **Your servers**. You stay connected, also in voice.

- **Open** goes to a server you’re connected to, and **Connect** connects to one.
- **⋯** lets you rename, disconnect or remove a server. Only you see the new name.
- **Default profile** decides which of your accounts connects. **Switch…** changes to another one now, and ends voice and screen sharing on that server.
- **Remove from this computer** keeps your account. Add the server again to come back.

### Choose what opens on launch

Sideband opens Home. To go straight to a server, open **Settings → Startup and closing** and choose a server and profile. **Show Home** goes back to choosing each time. You can also check **Connect to … when Sideband starts** on a server’s Welcome page.

This applies to this computer only.

### Find your way around

- **Welcome** shows what the server wants to tell you, such as news and events, in your own time zone.
- **Channels** lists the chats and voice rooms. Select one to read it. Selecting a voice room doesn’t join voice.
- In a small window, Channels fills the window. Choose a chat to open it, and **Channels** to go back.

## Profiles and devices

Your profile is how you sign in, instead of a password. Its keys are kept in your computer’s own credential store. One profile works on every server, with a username of its own on each.

Open **Settings → Profile and devices** and choose **Manage** beside a profile for everything on this page.

### Change your name or photo

Choose **Edit profile**, make your changes and choose **Save profile**. **Remove photo** brings back your initials.

Everyone on the servers you connect to with this profile sees the photo. If you want different photos, use separate profiles. A server that is offline shows the old one until you connect to it again.

### Back up your profile

Choose **Manage backup**. You get a file and 12 words that open it. **Keep them in different places**, such as the file in a private cloud folder and the words in a password manager or on paper. Anyone with both can sign in as you.

Make a new backup when you join more servers or remove a device.

To restore, choose **Restore from backup** on the welcome screen or in **Profile and devices**, select the file and enter the words.

### Use the same profile on another computer

Have both computers in front of you.

1. **On the new computer**, choose **I already use Sideband** on the welcome screen. If it already has another profile, choose **Settings → Profile and devices → Use an existing profile**.
2. **On the computer you use now**, choose **Add another computer**. If it asks where to sync, choose one of your servers. It gets an encrypted copy of your profile.
3. Choose **Copy private link** and send it to yourself. On the new computer, choose **I have a link or code** and paste it. The link works for five minutes. You can also type the address and code.
4. Compare the three words on both screens. If they are the same, choose **Allow**. If not, choose **Deny request**.
5. Choose **Finish setup** on the new computer.

You keep your usernames and roles. Microphone, push-to-talk and notification settings are separate on each computer.

If no server offers sync, use a backup file instead.

### Keep your computers in sync

**Profile sync** keeps your list of servers the same on all your computers, through a server that you choose. They don’t need to be on at the same time.

- **Waiting to sync** means the server doesn’t have your latest change yet. Keep this computer on until it changes.
- **Add a second server** keeps sync going when the first one is down.
- **Replace a sync server** moves to another one if the first is gone for good.

<details>
<summary>Stop syncing, or delete the stored copy</summary>

**Remove server** stops using one of two sync servers. **Turn off sync** stops it on this computer only, so choose **Back up first** and turn it off on your other computers too. Your profile, servers and backups stay.

To delete the encrypted copy from a server, sign in there and open **Stored copies → Details → Delete stored copy…**. Another computer that still syncs there can upload a new one.

</details>

### Remove a lost computer

1. On another computer with your profile, open **Manage → Devices**.
2. Choose **Remove** beside the lost one and confirm.
3. Save a new backup. Removing a device makes your older backups useless on those servers.

The lost computer is signed out and can’t sign in again. It keeps messages and files it already downloaded. **Waiting to reconnect** means a server couldn’t be reached. Sideband keeps trying.

If you have no other computer, restore a backup first.

### Use more than one profile

Choose **Create profile** on Home or in **Profile and devices**. To use it on a server you’re already on, open the server’s **⋯ → Join with another profile…**. You need an invitation there too, unless the server is open.

**Remove from this computer** deletes a profile here only. If this is the last copy and you have no backup, it is gone for good.

## Talk

### Join a voice room

Select a voice room and choose **Join voice**, or double-click the room in Channels. Joining another room moves you there. You can also drag your own name to it.

When you join, you see the room’s chat. **Show people in voice** shows everyone as tiles, with a mint outline around the person who is speaking. You can read other chats while you talk.

**Leave voice** ends voice and keeps you connected to the server. If a join fails, the voice bar at the bottom says why and offers **Try again**.

### Choose how you talk

Open **Settings → Audio → Talking**.

- **Push-to-talk** is the default. Choose **Set up key**, press a key or mouse button, and choose **Apply**. Hold the key to speak. It [works in games](#push-to-talk-in-games) too, so pick one you rarely type.
- **Voice activation** opens your microphone when you speak. If it cuts you off or picks up noise, [adjust the sensitivity](#adjust-the-sensitivity).

Without a key you can still join and listen.

### Can they hear me?

The icon beside the room name in the voice bar turns solid mint, with moving waves, while your microphone is sending. The line below says what stops it, such as **Muted**, or **Slow connection**.

**Mute** turns off your microphone. **Deafen** also silences everyone else. You can set both before you join.

### Change someone’s volume

Right-click a person, or select them in **Members** and choose **View profile**. Drag **Playback volume**. **Mute for me** silences them for you only. Nobody else notices, and Sideband remembers it.

### Close or quit Sideband

Closing the window keeps Sideband running in the tray, or in the menu bar on a Mac, and you stay in voice. Choose **Quit** in that menu to stop it.

To quit when you close the window, open **Settings → Startup and closing** and select **Quit Sideband**.

## Screen sharing

### Share your screen or a window

1. Join voice and choose **Share screen**.
2. Pick one under **Screens** or **Windows**. A screen shows everything on it, so pick a window to keep the rest private.
3. Check **Share sound**, **Quality** and **Show cursor**, and choose **Share**.

Choose **Stop sharing** when you’re done. Closing the window you share also ends it.

**Shared sound** can include more than you expect. A window includes other windows of the same app. A screen includes alerts and other apps, but never Sideband itself. Your microphone is separate.

**On a Mac**, allow Sideband under **System Settings → Privacy & Security → Screen & System Audio Recording** if asked, and reopen the app. **On Linux with Wayland**, choose **System picker** and approve the source there.

### Pause or switch

- **Pause** hides the picture and silences the sound for everyone. **Resume** continues. Minimizing the window you share also pauses it, until you bring it back.
- **LIVE → Change source** pauses while you pick something else. Check the sound before you choose **Resume**: it starts off when you pick a screen or another app.
- To pause and resume with a key, choose **Set shortcut** under **Settings → Audio → Keyboard shortcuts**.

### Watch a share

**LIVE** beside a name means that they’re sharing. Join the room and select **LIVE** or **Watch**.

- Watch several shares to see them in a grid. Double-click one to make it large.
- **Cinema** fills the app, and **Fullscreen** fills your display. Escape goes back.
- **Pop out** moves the picture to its own window.
- Open another chat to keep watching in a small player.
- **Stop watching** closes one share. You stay in voice.

If the first try fails, choose **Try again**. **Reconnecting** means that a picture you had was interrupted.

### Sound and quality

While sharing, select **LIVE** to see how many people are watching and how the video is performing. **Idle** means nobody is watching. Your share stays live. When someone joins, **Measuring…** changes to the current frame rate and bitrate once a fresh sample is available.

Choose the speaker on a picture to change how loud the share is. It starts at 50%. **Lower sound during conversation** turns it down when people talk. You hear one share at a time unless you unmute another.

If a picture is blurry, open **Playback quality** and choose **Prefer full quality**. **Data saver** does the opposite. You only see this menu when the sender offers two versions.

## Audio settings

Open **Settings → Audio**. Choose **Apply** to save, also while you’re in voice.

### Check your headset

Do this before you join voice. Choose **Check your headset** in **Settings → Audio** or on Welcome.

1. Choose your **Output device** and select **Play test sound**. If you hear it in the wrong place, choose your headset by name.
2. Choose your **Microphone**, select **Test microphone** and speak. The meter should move. Nothing is recorded or sent.
3. Choose **Set up key** for push-to-talk, and then **Apply**.

**If the meter doesn’t move**, check the mute switch on the headset and that you chose the right microphone. Then check that your computer lets Sideband use it:

- **Mac:** System Settings → Privacy & Security → Microphone
- **Windows:** Settings → Privacy & security → Microphone

**If you plugged something in** and don’t see it, choose **Refresh devices** under **Advanced audio → Microphone processing**.

**If you use an audio interface** with several inputs, choose the one your microphone is plugged into under **Microphone input**.

### Adjust the sensitivity

This is for **Voice activation**. In **Audio → Talking**, speak normally and watch the bar. It should pass the white dot when you speak and stay below it when you don’t.

- **Words get cut off:** move the slider right, for example from −40 to −45 dBFS.
- **Noise opens your microphone:** move it left, for example to −35 dBFS.

Outside voice, choose **Test mic** to see the bar. **Auto-calibrate**, under **Advanced audio → Microphone processing → Talking controls**, listens to your room for two seconds and sets it for you.

### Remove noise and echo

These are off, because each adds a little delay or work for your computer, and a good headset doesn’t need them. Find them under **Advanced audio → Microphone processing**.

| If others hear | Turn on | Cost |
|---|---|---|
| Themselves, because you use speakers | **Echo cancellation** | Some processor work |
| A fan or hum | **Noise suppression: WebRTC** | About 7 ms delay |
| Your keyboard | **Noise suppression: RNNoise** | 10 ms delay |
| You too quietly or too loudly | **Automatic gain** | Some processor work |

On a Mac, **Use Apple voice processing** replaces all of them with the system’s own, and uses the system’s default devices.

### More settings

| Setting | What it does | Default |
|---|---|---|
| **Release delay** | Keeps the microphone open after you let go of the key, so the last word isn’t cut off | 150 ms |
| **Quiet hangover** | The same for voice activation | 300 ms |
| **Master volume** | Everything you hear, 0 to 200% | |
| **Cue volume** | Sounds such as someone joining | |
| **Reduce other voices while speaking** | Turns others down while you talk, up to 50% | |
| **Minimum** and **Maximum jitter buffer** | Raise them if voices break up on a poor connection. Voices then arrive a little later | |

The last four are under **Advanced audio → Network and playback**. How the processing works is in [voice design](design/voice.md#processing-chain).

## Push-to-talk in games

Your push-to-talk key works while a game or another app is in front. The game still gets the key too.

1. Open **Settings → Audio → Talking** and choose **Push-to-talk**.
2. Choose **Set up key** and press a key or mouse button.
3. Choose **Apply** and check that it says **Listening**.

Keys for mute and deafen are under **Settings → Global shortcuts**. Deafen also turns off your microphone, so one key for deafen is enough to turn off both. You can also choose the same key for mute and deafen; it then works as deafen. If you were already muted, you stay muted when you undeafen.

### If the key doesn’t work

- **Key unavailable** means that Sideband isn’t allowed to listen. Fix the permission for your system below and choose **Retry saved bindings**.
- **Recent input events** in Global shortcuts shows whether Sideband saw the key. It never shows what you type.
- Shortcuts pause while you type a password in Sideband.

### Mac

Allow Sideband under **System Settings → Privacy & Security → Input Monitoring**. After an update you may have to allow it again.

macOS hides the keyboard from other apps while you type in a password field, or use a terminal with **Secure Keyboard Entry**. Your key stops working until you leave it. If you were holding the key, press it again.

### Windows

You don’t need to allow anything. If the game runs as administrator, Sideband must too, or it can’t see the key. Nobody has confirmed this in a fullscreen game yet.

### Linux

Nobody has confirmed these steps on a real computer yet. It depends on your desktop:

- **X11:** it works like on Windows.
- **Wayland with KDE, GNOME 48 or newer, or Hyprland:** turn on **Enable system-managed PTT, mute and deafen**, save, and choose the keys in your desktop’s settings. Mouse buttons don’t work. KDE and GNOME may keep the key from the game. Hyprland needs a `bindn` binding to pass it on.
- **Other Wayland desktops, such as Sway:** use voice activation. **Allow evdev fallback** also works, but it can read every key in every app, and you must give your user access to input devices yourself.

More in [Linux input](../crates/ss-input/linux.md).

## Messages

Channels, voice rooms and direct messages all work the same way. Write in the box at the bottom, and press Enter to send or Shift+Enter for a new line. Markdown works, and so do mentions with `@`.

### Reply, edit and delete

Point at a message to see **Reply** and **Add reaction**. The three dots, **More actions**, have the rest: edit, delete, pin, and copy its text or link.

Press Up in an empty message box to edit your last message. If you switch chats before you save, your edit waits for you.

### Find a message

Choose **Search messages** in the header. It searches every chat you can read. See [message search](message-search.md).

### Pin a message

Choose **More actions → Pin message**. You need the **Manage messages** permission, and direct messages have no pins. The pin in the header lists them, newest first, and **Jump to message** opens the original. A channel can have 50.

### Message someone privately

Open **Direct messages**, just below **Welcome**, and choose **New message**. Add more people for a group. Direct messages belong to the server you’re on, so whoever runs it can read them.

### Send pictures and files

Attach a file, or choose **GIF** to search for one. Files wait in the message box until you send, but closing Sideband removes them.

Files usually expire. New servers keep them for seven days, and the message box shows the period beside your file. When it’s over, the file shows **Expired** and the message stays. Save a copy of anything you want to keep.

### Open pictures, videos and files

- **Pictures:** select one to see it large. Left and Right browse the rest, + and − zoom, and **Save** downloads it.
- **Videos and sound:** press Play. If it doesn’t play, download it and open it in another app.
- **Files:** choose **Download**. They end up in **Downloads → Sideband downloads**, and **Show in folder** takes you there. Only open files from people you trust.

Large pictures and videos wait for you to choose **Load image** or **Load video**. You can change that in [Display settings](#display-settings).

### See who is here

Choose **Members** in the header. Select a person to see their profile, message them or change their volume.

## Links and previews

Paste a link and send it. If the page shares information about itself, a card with a title and picture appears below your message. A message can have three.

### Hide a preview

- **Before you send:** choose **Remove preview**, or put the link in `<` and `>`. Nobody gets the card.
- **On a message you read:** point at the card and choose **Hide link preview**.
- **Always, for you:** turn off **Settings → Privacy → Show link previews**.

### What you can do with a card

Select the card to open the page. Select its picture to see it large. **Copy link** appears when you point at it. YouTube videos play in the chat, and contact YouTube only when you press Play.

### Good to know

- The server looks up the link, not your computer, and only after you send the message.
- A card shows the page as it was when it was shared. Prices, dates and whether an issue is open may have changed since.
- Private pages have no card. Neither do OneDrive, Notion, Epic Games, CurseForge and Nexus Mods.
- Everyone who can read the message can use the link. Don’t post one that only you should have.
- An event’s time is local to the place where it happens. An online event is shown in your time.

<details>
<summary>What gets a card</summary>

- **Music and video:** Spotify, Apple Music, SoundCloud, Bandcamp, YouTube, Tidal, Deezer, Mixcloud, Twitch, Kick, Dailymotion, PeerTube and podcasts
- **Games:** Steam, GOG, itch.io, Xbox, PlayStation, Nintendo, and mods on Steam Workshop and Modrinth
- **Places:** Google Maps, Apple Maps and OpenStreetMap
- **Documents that anyone with the link can open:** Google Docs, Sheets, Slides and Drive, Dropbox and Figma
- **Code:** GitHub, GitLab, Codeberg, Gists and Pastebin
- **Papers:** arXiv and DOI links
- **Files:** the name, type and size of a PDF, archive or other file
- **Nostr:** public `nostr:` profiles, notes and articles. Never paste a secret key (`nsec`) in a chat.
- **Most other public pages,** such as news, recipes, products and events

A short link shows where it leads, such as **visitbergen.com · via tinyurl.com**.

</details>

## Emoji and reactions

### Add an emoji

Type `:` and the start of a name, such as `:thumb`, and press Tab. Or choose the smiley in the message box to browse and search.

The hand beside Search sets your skin tone. To use another one just once, right-click an emoji.

If an emoji shows as an empty box, your operating system is too old to have it.

### React to a message

Point at a message and choose the smiley with a plus. Select a reaction to add yours or take it back. Point at one to see who reacted.

If a reaction disappears again, the server said no. A note in the corner says why, for example that the message has too many already.

### Add your own emoji

With the **Create emoji** permission, open the emoji picker and choose **Add emoji**. Pick a PNG, JPEG or GIF, crop it and give it a name.

- The longer side must be at least 32 pixels. Animated GIFs can be at most 128 × 128.
- Your emoji works on this server only. Elsewhere it shows as `:name:`.
- To remove one you added, right-click it in the picker and choose **Remove**. Old messages then show its name. For 30 days, only members with **Manage emoji** can use that name again.

## Notifications and sounds

Open **Settings → Notifications**, and choose **Save settings** when you’re done.

### What the dots and numbers mean

| Where | What it means |
|---|---|
| Number on a server | Mentions and unread direct messages for you |
| Red dot on a server | Other new messages |
| Dot at the bottom of a server | Your connection to it |
| Dot on a channel | New messages |
| Number on a channel | Mentions of you |

In a chat, the **New messages** line shows where you left off. It goes away a few seconds after you’ve caught up.

### Choose what you hear about

For each chat, choose **All messages**, **Mentions only** or **None**. Channels start with mentions only. **Mute this server** silences all of it.

**Do not disturb** silences everything, and shows the others that you don’t want to be disturbed.

### Alerts on your desktop

Turn on **Desktop notifications** to get alerts while you do something else. They don’t show what the message says unless you turn on **Show message text**. If nothing appears after **Save and send test notification**, check your system’s notification settings.

While you share your screen, Sideband holds back its own alerts and message previews. Other apps may still show theirs.

### Sounds

Under **Sounds**, turn each sound on or off and choose **Preview** to hear it. **Stop** ends it early. Their volume is **Cue volume** in **Audio**.

### Change the sounds

Sideband comes with sounds called **Wood**. To hear others, install a sound pack. Only you hear it, and only on this computer.

1. Under **Sounds**, choose **Install a sound pack** and select the file. TeamSpeak 3 packs (`.ts3_soundpack`) work too.
2. Choose **Preview** to listen.
3. Save your changes.

Where a pack has no sound, you hear Wood. To go back, choose **Wood** and save. The bin beside a pack removes it.

No pack yet? Try [Radio Operator](https://github.com/tommyri/sideband/raw/main/examples/sound-packs/radio-operator.sideband-sounds), or choose **Make your own** and drop in some audio files. See [Make a sound pack](sound-packs.md).

## Apps

Some servers have small apps, below the channels. A dot beside one means that it’s waiting for you.

### Add your answer

The form says who can see what you add, and when. In some apps it’s hidden from everyone, also administrators, until they have added theirs.

Some apps can read screenshots. Paste them, drop them on the form or choose files. Your own computer reads the text and nobody gets the pictures. Look over the result before you share it.

If the server doesn’t answer, choose **Try again**. Your answer is never added twice.

### Chat about it

Some apps have a chat beside them, such as **Answers** in Krillion. You can’t see it, or get notifications from it, until you’ve added yours. That way nobody spoils it. Point at an answer and choose **Reply** to write about it.

Use the arrows beside a day or round to see earlier ones, with their chats.

## Show what you’re doing

Select your name at the bottom of Channels, type under **What are you doing?** and choose when it clears. **Today** lasts until 04:00. Choose **Clear** in the same menu to end it early.

Others see it under your name in the member list and on your card. It goes only to the servers you turn on in **Settings → Activity**, and everyone on those can see it.

### Share the game you’re playing

This works on Windows, for Minecraft: Java Edition and games from Steam, Epic Games, GOG, Ubisoft Connect, Battle.net and Xbox. Steam and Minecraft are confirmed on a real computer. The others aren’t yet.

Turn on **Share the game I’m playing** in **Settings → Activity**. Others see the name of the game and how long you’ve played, and nothing else about your computer. **Hide this game** keeps one title private.

Something you typed yourself is shown instead of the game.

### Add a game Sideband doesn’t find

1. Start the game.
2. In **Settings → Activity**, choose **Add a game…** and pick it from the open programs.
3. Type the name others should see, and choose **Add game**.

The list of programs and the file names stay on your computer. An emulator shows the one name you typed, whatever you play in it. **Remove** stops showing the game.

### Join a friend

Open a member’s menu and choose **Join** with the name of the voice room they’re in.

## Display settings

Open **Settings → Display**. Changes apply at once, on this computer only.

| Setting | Choices | Default |
|---|---|---|
| **Theme** | Dark, Light or Match system | Dark |
| **Text size** | 90%, 100%, 110% or 125%, for the whole app | 100% |
| **Time format** | 24-hour, 12-hour or Match system | 24-hour |
| **Message spacing** | Comfortable, or Compact to fit more | Comfortable |
| **Automatically load media** | On loads pictures up to 5 MiB and videos up to 10 MiB | On |
| **Autoplay GIFs** | Off waits until you choose **Play** | On |

If your computer is set to reduce motion, GIFs and emoji stand still.

## Your stats

Sideband counts your time in voice and who you spent it with, how much you talked, the screens you shared or watched, and your messages and reactions. **Nobody else can see it**, and Sideband never keeps what anyone says, writes or shows.

Choose **Your stats** on Home. Use the arrows to change month or year. A day runs from 06:00 to 06:00, so a late night counts for the day it began.

### Your year

Twice a year, Home has a short story about you: **Your first half** from 1 July, and the whole year from 15 December. Afterwards you find them under **Your stats → Year**. With very little to show, there is none.

At the end of the year, **Make a picture** gives you one to share. Sideband never posts it for you. Names of friends and rooms are left out unless you turn them on. Ask your friends first.

### Turn it off or delete it

Open **Settings → Privacy → Your stats**. Turning it off applies to this profile on this computer. **Delete my stats** also deletes them on your sync server and other computers. Your messages stay, and a backup file you saved earlier keeps its copy.

## Keyboard shortcuts

`Ctrl/Cmd` is Ctrl on Windows and Linux, and Cmd on a Mac. You choose the keys for [push-to-talk](#push-to-talk-in-games) yourself.

### Anywhere

| Keys | What they do |
|---|---|
| Ctrl/Cmd+Shift+M | Mute or unmute, in voice |
| Ctrl/Cmd+Shift+Alt+D | Deafen or undeafen, in voice |
| Ctrl/Cmd+Shift+Up or Down | Previous or next channel |
| Ctrl+Shift+D (also on a Mac) | Open Diagnostics |

These don’t work while you’re typing or a dialog is open, except for Diagnostics.

### In the message box

| Keys | What they do |
|---|---|
| Enter | Send |
| Shift+Enter | New line |
| Ctrl/Cmd+B, I or E | Bold, italic or code |
| Up, in an empty box | Edit your last message |
| Tab | Choose the suggested emoji or mention |
| Escape | Cancel a reply or edit, or close suggestions |

### Without a mouse

| Where | Keys |
|---|---|
| Messages | Up and Down move, Enter goes to the message’s actions, Escape goes back to the message box |
| Reactions | Left and Right move, Enter adds or removes yours, Tab and Enter shows who reacted |
| Emoji picker | Arrow keys move, Enter chooses, Shift+Enter chooses another skin tone |
| Menus | Shift+F10 or the menu key opens one, Up and Down move, Escape closes it |

## Updates

1. Open **Settings → Updates and build** and choose **Check for updates**.
2. Choose **Download update**. You can keep talking while it downloads.
3. Choose **Install and restart**, or **Leave voice and restart** if you’re in voice.
4. When Sideband is back, choose **Rejoin muted** to return to the room.

**Release history** shows what changed in each version.

Some builds can’t update themselves, and on Linux only the AppImage can. Download the new version and install it instead. Your server may need the same version, so check with your host first.

## Fix a problem

### You can’t connect

Read the message beside **Try again**. You never need to make a new profile to fix a connection.

| What happened | What to try |
|---|---|
| The address wasn’t found | Check the spelling and your own internet connection. |
| It took too long | Try again. If it keeps happening, ask your host if the server is running. |
| The server’s details didn’t load | Ask your host to check the server’s web service. |
| You need a matching build | Ask your host which version the server uses, install it, and open the invitation again. |
| Your session expired | Choose **Sign-in options** and sign in with your profile. |
| Your keyring or credential store is locked | Unlock it and try again. On Linux, see [the keyring](testing-app.md#test-linux-profiles). |
| The identity changed | Stay disconnected and ask your host. See [Is it the right server?](#is-it-the-right-server) |

**Summary for host** makes a text you can send to the person who runs the server. It leaves out the address, your invitation and names.

If the server turns you away, ask your host before you remove anything. Only if your account was deleted should you remove the server and join again.

### Something else is wrong

- **Sound or microphone:** [check your headset](#check-your-headset).
- **Push-to-talk:** see [If the key doesn’t work](#if-the-key-doesnt-work).
- **Your audio settings or shortcuts were reset:** their file was damaged. Set them up again.

### Report a problem

1. Choose **Settings → Help → Report a problem**.
2. Choose how far back it should go, to before the problem began, and describe what happened.
3. Choose **Review report** to see exactly what is in it. Your description is left out unless you check **Include my note when copying or saving**.
4. Choose **Copy text** or **Save ZIP**, and send it to someone you trust.

Sideband never sends anything by itself. The report has measurements of connection and sound from the last 12 hours, without names, addresses or messages. See [what it holds](testing-app.md#diagnostics-history).

## Server administration

Select the server’s name above Channels and choose **Server administration**. You see only the tools your role gives you. Each section saves by itself.

| Section | What you do there | Permission |
|---|---|---|
| **Server settings** | Name, icon, [who can join](#who-can-join) and limits on reactions | Manage server |
| **Welcome page** | [What members see when they connect](#customize-welcome) | Manage server |
| **Invites** | Make invitations and revoke them | Create invites |
| **Members** | Kick, ban and unban, [remove a lost computer or delete an account](#remove-someones-computer-or-account) | Kick members or Ban members |
| **Roles and permissions** | [Who can do what](#roles-and-moderation) | Manage roles or Manage channels |
| **Manage channels** | [Create and arrange channels](#channels-and-rooms) | Manage channels |
| **Emoji** | [Remove emoji and set limits](#manage-emoji) | Manage emoji |
| **Apps** | [Install and update apps](#install-an-app) | Manage apps |
| **Webhooks** | Let [a script or Jellyfin](apps/README.md) post in a channel | Manage server |
| **Storage** | [How long files are kept](self-hosting.md#upload-storage-and-retention) | Manage server |
| **Audit log** | See what administrators have done | View audit log |

Closing the window discards unsaved changes, but asks first. If someone else changes the same thing, choose **Review changes** and pick **Mine** or **Server** for each.

### Who can join

Open **Server settings → Registration**.

- **Invite only** is the default. New members need an invitation.
- **Open** lets in anyone with the address. Check **Require a server password** to limit it to people who have the password.
- **Closed** lets nobody new in, even with an invitation.

When you change the password, people who are connected stay. They need the new one the next time. Without a password, members sign in with their profiles as before.

### Customize Welcome

Open **Welcome page**. Everything is optional.

- **Greeting and cover:** a text and a picture, up to 2 MiB. Describe the picture under **Alt text** if it shows something important.
- **Announcement:** one piece of news.
- **Shortcuts:** links to chats. Members see only the ones they can open.
- **Layout:** colors, order, and more sections with text, buttons or an event.

**Personalize** puts in the reader’s name or the server’s. Choose **Preview** to look at it and **Publish** when it’s ready. **Reset to default** clears the page.

### Manage emoji

Open **Emoji** to see who added each one, and to remove them. Members add emoji [from the emoji picker](#add-your-own-emoji), not here.

**Limits** sets the largest file, the number of frames in a GIF, how many emoji the server can have and how many one member can add in 10 minutes. The person who runs the server sets the highest values you can choose.

### Install an app

An app is a file that ends in `.sideband`. [Krillion](../examples/apps/krillion/README.md) is one you can download. Only install apps from people you trust. Sideband checks that the file is unchanged since its author signed it, not that the app is good.

1. Open **Apps** and choose the file. You see what the app can and can’t do before it runs.
2. Choose **Try it first** to test it with pretend friends. Only you see that.
3. Choose who can use it, and where it posts. **Nowhere** means that it doesn’t post.
4. Choose **Install**. **Tell** then writes a message about it, for you to send if you like.

An app can post one message when a round is done, without a sound or notification.

Choose **Manage** to change who can use it, or **Update from a file** for a new version. Updating keeps everything. **Remove** takes it away from everyone, and **Bring it back** works for 7 days.

## Channels and rooms

### Create a channel

1. Select the server’s name and choose **Create channel**, or choose **+** beside a category.
2. Enter a name and choose **Text** or **Voice**.
3. Choose **Open** or **Invite only**, and then **Create**.

You need **Create channels** or **Manage channels**. Members don’t have either until you give it to a role. Whoever creates a room is one of its admins.

### Invite people to a private room

Open **Room settings → Access**, choose a member and select **Invite to room**. They can also read what was written before. **Remove** closes the room for them, and disconnects them from its voice.

Room admins and server administrators always have access.

### Change a room

Select the sliders beside **Members**, or right-click the channel and choose **Room settings**. There you change the name, topic, voice settings and access.

- **Slow mode** makes members wait between messages. People with **Manage messages** don’t have to.
- **Room admins** lets someone look after just this room.
- **Delete room…** asks you to type the name first.

### Arrange channels

Drag a channel or category in **Channels**. Drop it between two others, or on a category to put it inside. Everyone sees the new order. Escape cancels.

To make a category, select the server’s name and choose **Manage channels → New category**. To move things without a mouse, choose **Move** in **Manage channels**.

## Roles and moderation

### How roles work

- **Everyone has the automatic role,** called **User** on new servers. With it they can read, write, share files, talk, share their screen, invite people, react and add emoji.
- **The first member is an administrator.** The **Admin** role can do everything, and all administrators are equal.
- **Roles have an order.** You can change only people and roles below your highest one, and give only permissions that you have.
- **A channel can make exceptions,** for example to hide it from the automatic role.

The person who runs the server can also [make someone an administrator](self-hosting.md#running-server-commands).

### Make someone a moderator

1. Open **Server administration → Roles and permissions → Members** and select the person.
2. Check **Mod**. If your server doesn’t have it, an administrator can choose **Create Mod** first.
3. Choose **Check access** to see what would change, and then **Save changes**.

To undo it, clear **Mod** and save.

A Mod can kick, time out and mute people below them, and move people between voice rooms. In chats, they can delete and pin messages, and slow mode doesn’t apply to them. They can’t ban, open private rooms or change the server.

### Change access to one channel

In **Roles and permissions → Channels**, choose the channel and a role. Set each permission to **Allow**, **Deny** or **Inherit**, which means no exception. If two roles disagree, the higher one decides. **Check access** shows the result for one member before you save.

### Kick or ban someone

Open the person’s profile and choose **Kick** or **Ban**. Someone who was kicked can come back. A ban lasts for a time you choose, or for good. **Server mute** turns off their microphone for everyone.

### Remove someone’s computer or account

Only administrators can do this, and never to themselves. Open **Server administration → Members** and choose **⋯** beside the person.

**They lost a computer:** choose **Devices…** and **Remove** beside the lost one. It’s signed out straight away and can’t sign in to that account again. The server doesn’t know what the computers are called, so ask the person to connect with one they still have. That one shows **Connected now**.

**It was their only computer:** you can’t remove it, because then not even a backup could open the account. If they have a backup, ask them to restore it on another computer and connect, and then remove the lost one. If they don’t, delete the account and invite them again.

**Delete account…** can’t be undone. The person is signed out everywhere. Their messages and files stay, shown as from **Deleted member**. They can join again as a new member with the same username. To keep someone out, ban them instead, because deleting an account also ends its ban. Before you can delete an administrator’s account, take away their role.

### Time out someone

Open the person’s profile, choose **Time out…** and pick how long, from one minute to one day. They can’t write in channels, react or start new conversations, but they can still read, talk in voice and continue the direct messages they have. They can see the reason you write.

**Lift timeout…** ends it early.

### Move someone to another voice room

Drag their name in Channels onto the room. You need **Move members**. It works for people at your level or below, and only an administrator can move an administrator. They must be able to see the room, but it can be full.

The exact rules are in the [data model](plan/03-data-model.md) and [security §5](security.md#5-authorization).
