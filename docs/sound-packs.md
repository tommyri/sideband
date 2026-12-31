# Sound packs

A sound pack changes the sounds that Sideband plays for you, such as when
someone joins your room. It changes nothing for anyone else.
[Install one](user-guide.md#change-the-sounds)

## Make a pack

1. Make a folder with a WAV file for each sound that you want to change. Use the names below.
2. Add a text file named `pack.json`:

   ```json
   { "name": "Radio Operator", "author": "Mina" }
   ```

3. Zip the folder. You can change `.zip` to `.sideband-sounds`, so that people see what it is.

Leave out any sound that you don't want to change. Sideband plays its own sound, Wood, for that one.

| File | When it plays |
| --- | --- |
| `direct-message.wav` | A direct message arrives |
| `mention.wav` | Someone mentions you |
| `channel-message.wav` | A message arrives in a channel that alerts you for every message |
| `join.wav` | You or someone else joins your room |
| `leave.wav` | You or someone else leaves your room |
| `mute.wav`, `unmute.wav` | You mute or unmute yourself |
| `deafen.wav` | You deafen yourself |
| `moved.wav` | A moderator moves you to another room |
| `lost.wav`, `restored.wav` | The connection drops during voice, or comes back |
| `kicked.wav`, `banned.wav` | You are kicked or banned from a server |

Undeafening plays `unmute.wav`.

### Limits

- WAV with plain samples (PCM or float), at any common sample rate. Stereo becomes mono. MP3 and Ogg files don't work.
- Sideband stops a sound after 5 seconds. Shorter is better: one second at most for sounds that play often.
- Sideband makes every sound about as loud as its own, so you don't need to adjust the volume.
- The zip can be 50 MB. You can have 20 packs.
- A pack with the same name and author replaces the one that is installed.
- When you change rooms, a leave sound longer than 0.3 seconds is skipped, so that you don't have to wait for it.

## TeamSpeak 3 packs

Sideband also installs `.ts3_soundpack` files. TeamSpeak has far more events, so most of a pack isn't used.

| Sideband | TeamSpeak event |
| --- | --- |
| Direct messages | `CHAT_RECEIVED_MESSAGE_CLIENT` |
| Mentions, Channel messages | `CHAT_RECEIVED_MESSAGE_CHANNEL` |
| Joined voice | `CLIENT_SWITCHED_TO_CURRENT_CHANNEL_…`, `CLIENT_CONNECTION_CONNECTED_CURRENT_CHANNEL` |
| Left voice | `CLIENT_SWITCHED_FROM_CURRENT_CHANNEL_…`, `CLIENT_CONNECTION_DISCONNECTED_CURRENT_CHANNEL` |
| Mute, Unmute, Deafen | `SOUND_CAPTURE_MUTED`, `SOUND_CAPTURE_UNMUTED`, `SOUND_PLAYBACK_MUTED` |
| Moved by a moderator | `YOU_WERE_MOVED_TO_DIFFERENT_CHANNEL` |
| Connection lost, Connection restored | `CONNECTION_LOST_CONNECTION`, `CONNECTION_CONNECTED` |
| Kicked from a server, Banned from a server | `YOU_WERE_KICKED_FROM_SERVER`, `YOU_WERE_BANNED` |

Events that read a text aloud (`say`) play Wood. So do sounds that a pack borrows from TeamSpeak's own packs, because they aren't in the file.
