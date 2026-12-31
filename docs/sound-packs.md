# Make a sound pack

A sound pack changes the sounds that Sideband plays for you, such as when
someone joins your room or when you're kicked from a server. Anyone can make
one, right in Sideband. You need some audio files, and no code.

You need a version of the desktop app later than 0.1.4-alpha.10. To use a pack that someone
else made, see [Change the sounds](user-guide.md#change-the-sounds).

- [Make it in Sideband](#make-it-in-sideband)
- [Start from the example](#start-from-the-example)
- [Make one from scratch](#make-one-from-scratch)
- [All sounds](#all-sounds)
- [Get your sounds ready](#get-your-sounds-ready)
- [Try it and share it](#try-it-and-share-it)
- [When something doesn't work](#when-something-doesnt-work)
- [TeamSpeak 3 packs](#teamspeak-3-packs)
- [The file, for tools](#the-file-for-tools)

## Make it in Sideband

1. Open **Settings → Notifications**. Under **Sounds**, choose **Make your own**.
2. Give the pack a name.
3. Drop your audio files on the page, or choose **Choose files**. Sideband places a
   file by its name: `kicked.mp3` goes to **Kicked from a server**. For the
   others, pick a sound under **Use for…**. You can also drop a file straight on a
   sound, or choose **Choose file** beside it.
4. Choose **Preview** to hear a sound and **Stop** to end it, or **Edit** to pick the part to play.
   Drag the box or its edges, or type the times. A sound can be up to 5 seconds.
5. Choose **Save and use**. To give the pack to others, choose **Share as file**
   and send them the file.

You need only one sound. Sideband plays its own sound, called Wood, for the rest.

**Files that work:** MP3, WAV, M4A, Ogg (Vorbis or Opus) and FLAC, up to 6 hours
long. For a file longer than a minute, first choose a spot in the whole file, and
then the part in the close-up below it. A file of hours takes a while to
read. You can already use the part that's read. The pack holds only the parts
that you chose, and your files stay as they are.

**Come back later:** Sideband keeps your draft as you work, also when you close
the app. To change a pack that you made here, choose the pencil beside it
under **Sounds**. A file is only needed again to choose another part of it.

You can also make a pack by hand, as a zip file of WAV files. That's handy when a
script makes your sounds. The rest of this page is about that.

## Start from the example

The example has all 13 sounds with the right names.

1. Download **[radio-operator.zip](https://github.com/tommyri/sideband/raw/main/examples/sound-packs/radio-operator.zip)**.
2. Unpack it. Safari on a Mac already did that for you.
3. Replace the WAV files with yours. Keep the file names. Delete the ones you don't want to change.
4. Open `pack.json` in a text editor. Put in your own name for the pack, and yours as the author.
5. [Zip the files](#zip-it) and [install the pack](#try-it-and-share-it).

## Make one from scratch

### 1. Collect the sounds

Make a folder. Put in a WAV file for each sound that you want to change, named
as in [All sounds](#all-sounds). One is enough. Sideband plays its own sound,
called Wood, for the rest.

### 2. Describe the pack

In the same folder, make a text file named `pack.json` with this in it:

```json
{
  "name": "Night Shift",
  "author": "Mina"
}
```

| Part | What it is |
| --- | --- |
| `name` | Shown in Settings. Required, up to 50 characters. |
| `author` | Shown beside the name. You can leave it out. Up to 50 characters. |

Keep the quotation marks and the comma. Notepad on Windows adds `.txt` to the
name unless you choose **All files** under **Save as type**.

The folder now looks like this:

```text
Night Shift
├── pack.json
├── join.wav
├── leave.wav
└── banned.wav
```

### Zip it

- **Windows:** right-click the folder and choose **Compress to… → ZIP File**, or **Send to → Compressed (zipped) folder**.
- **Mac:** Control-click the folder and choose **Compress**.
- **Linux:** run `zip -r night-shift.zip "Night Shift"`.

It works whether you zip the folder or the files in it. The `.zip` is your
finished sound pack, and you can install and share it as it is.

If your friends use Safari, end the name with `.sideband-sounds` instead of
`.zip`. Safari unpacks zip files that it downloads.

## All sounds

| File | In Settings | When it plays |
| --- | --- | --- |
| `direct-message.wav` | Direct messages | A direct message arrives. |
| `mention.wav` | Mentions | Someone mentions you. |
| `channel-message.wav` | Channel messages | An ordinary message arrives in a channel that you set to **All messages**. |
| `join.wav` | Joined voice | You or someone else joins your room. |
| `leave.wav` | Left voice | You or someone else leaves your room. |
| `mute.wav` | Mute | You mute yourself. |
| `unmute.wav` | Unmute | You unmute or undeafen yourself. |
| `deafen.wav` | Deafen | You deafen yourself. |
| `moved.wav` | Moved by a moderator | A moderator moves you to another room. |
| `lost.wav` | Connection lost | The connection drops while you're in voice. |
| `restored.wav` | Connection restored | The connection is back while you're in voice. |
| `kicked.wav` | Kicked from a server | You are kicked from a server. |
| `banned.wav` | Banned from a server | You are banned from a server. |

`join.wav` and `leave.wav` play for you as well as for others. If you record a
voice, “Joined” fits better than “Someone joined”.

## Get your sounds ready

Sideband reads WAV files. Convert MP3, Ogg and M4A files first:

- In [Audacity](https://www.audacityteam.org), which is free: open the file, select the part you want and choose **Edit → Remove Special → Trim Audio**. Then choose **File → Export Audio**, with **WAV** as the format.
- With [FFmpeg](https://ffmpeg.org): `ffmpeg -i sound.mp3 -c:a pcm_s16le join.wav`

Renaming an MP3 to `.wav` doesn't convert it.

**Length.** Keep sounds that play often, such as `join.wav` and `mute.wav`, under half
a second. A voice can take a second or two. Sideband stops every sound after
5 seconds. Cut off silence at the start, or the sound seems late.

**Volume.** You don't need to adjust it. Sideband makes every sound about as
loud as its own. The person who uses the pack sets **Cue volume** under
**Settings → Audio**.

**Quality.** The usual WAV settings work: 16-bit, 44.1 or 48 kHz. Sideband
turns stereo into mono.

**Rights.** Only share sounds that you made or are allowed to pass on. Sounds
from games, films and music usually belong to someone else.

## Try it and share it

1. In Sideband, open **Settings → Notifications**. Under **Sounds**, choose **Install a sound pack** and select your file.
2. Choose **Preview** beside each sound. Where it says **Plays the Wood sound**, the pack has no sound that Sideband can use.
3. Save your changes to start using the pack.

To change something, edit your files, zip them again and install the new file.
It replaces the old one as long as the name and author are the same. With
another name you get a second pack.

To share the pack, send people the file. They install it the same way. It can't
run anything on their computer, and only they hear it.

## When something doesn't work

| What you see | What to do |
| --- | --- |
| **It isn't a Sideband or TeamSpeak 3 sound pack.** | The zip has no `pack.json`. Check that it isn't called `pack.json.txt`; Windows can hide the last part. RAR and 7z files don't work. |
| **Its pack.json has a mistake.** | Check the quotation marks and the comma against [the example](#2-describe-the-pack), and that there is a name. |
| **It has no sounds that Sideband can play.** | Check the file names against [All sounds](#all-sounds), and that the files are really WAV. |
| **Plays the Wood sound** on one that you made | The same, for that one file. Export it again as 16-bit WAV. |
| **It's larger than 50 MB.** | Shorten the sounds. Only the first 5 seconds of each are used. |
| **You have 20 sound packs.** | Remove one that you don't use. |
| A preview works, but the sound doesn't play later | Save your changes. Then check the switch for that sound, **Do not disturb** and **Mute this server**. |
| A long leave sound is missing | A leave sound over 0.3 seconds plays when you leave voice, but not when you change rooms, disconnect or quit. You'd have to wait for it. |

If it still doesn't work, [report it](https://github.com/tommyri/sideband/issues) and attach the pack.

## TeamSpeak 3 packs

Sideband also installs `.ts3_soundpack` files as they are. TeamSpeak has far more
events, so most of a pack isn't used. Sideband takes the first of these that
has a sound:

| Sideband | TeamSpeak event |
| --- | --- |
| Direct messages | `CHAT_RECEIVED_MESSAGE_CLIENT` |
| Mentions | `CHAT_RECEIVED_MESSAGE_CHANNEL` |
| Channel messages | `CHAT_RECEIVED_MESSAGE_CHANNEL` |
| Joined voice | `CLIENT_SWITCHED_TO_CURRENT_CHANNEL_STAYS`, `CLIENT_SWITCHED_TO_CURRENT_CHANNEL_APPEARS`, `CLIENT_CONNECTION_CONNECTED_CURRENT_CHANNEL` |
| Left voice | `CLIENT_SWITCHED_FROM_CURRENT_CHANNEL_STAYS`, `CLIENT_SWITCHED_FROM_CURRENT_CHANNEL_DISAPPEARS`, `CLIENT_CONNECTION_DISCONNECTED_CURRENT_CHANNEL` |
| Mute | `SOUND_CAPTURE_MUTED` |
| Unmute | `SOUND_CAPTURE_UNMUTED` |
| Deafen | `SOUND_PLAYBACK_MUTED` |
| Moved by a moderator | `YOU_WERE_MOVED_TO_DIFFERENT_CHANNEL` |
| Connection lost | `CONNECTION_LOST_CONNECTION` |
| Connection restored | `CONNECTION_CONNECTED` |
| Kicked from a server | `YOU_WERE_KICKED_FROM_SERVER` |
| Banned from a server | `YOU_WERE_BANNED` |

These play Wood instead:

- Events that use a computer voice (`say`).
- Sounds that are silent or only a tiny click, under 30 ms. Some packs use these to fill in an event. To keep an event quiet, turn it off under **Notifications**.
- Sounds that the pack borrows from TeamSpeak's own packs, because they aren't in the file.

To choose other sounds from a TeamSpeak pack, change its ending to `.zip`,
unpack it and [make a Sideband pack](#make-one-from-scratch) from its WAV files.

## The file, for tools

| | |
| --- | --- |
| Container | Zip, stored or deflated, without a password. At most 50 MB and 2,000 entries. |
| Place | `pack.json` at the top or in a folder. The sounds are beside it. |
| Names | Upper and lower case are the same. Other files are ignored. |
| `pack.json` | UTF-8 JSON with `name` and, if you like, `author`. Other keys are ignored. |
| Sounds | WAV with integer PCM of 8, 16, 24 or 32 bits, or float of 32 or 64 bits. 1 to 32 channels, 4 to 192 kHz, at most 12 MB each unpacked. |

[make.py](../examples/sound-packs/make.py) writes the example pack from plain
tones, with nothing but Python. The reader is
[`sound_pack`](../crates/ss-client-core/src/sound_pack/mod.rs).
