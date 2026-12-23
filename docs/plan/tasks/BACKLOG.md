# Backlog (not scheduled)

Ideas and deferred items. Promote to a `T-xxx` task when scheduled.

## Voice
- Time-stretching (WSOLA) in the jitter buffer for smoother adaptation.
- Opus HD / 96 kHz "studio" channel profile (experimental extension).
- Whisper/private talk to one user while in a channel (TeamSpeak-style).
- Positional/3D audio for games (per-user pan).
- Per-channel "voice recording" with consent indicator.
- Selected app audio moved to [T-196](T-196-screen-share-audio.md) and
  [T-198](T-198-stream-playback.md).
- Windows `uiAccess` manifest for PTT visibility into elevated games.
- Bluetooth LE Audio / LC3 headset quality detection improvements.
- macOS: `kAudioDevicePropertyVoiceActivityDetectionState` as a
  "muted but talking" hint (macOS 14 and newer). Not a T-052 gate source.

## Text
- Pins, threads, message forwarding. (Reactions are built: T-123 for the
  server and protocol, T-127 for the desktop app.)
- Image thumbnails and a privacy-preserving image proxy for link previews.
- Stickers. (Custom emoji are built: T-120 to T-129.)
- Slow mode and text timeouts moved to [T-165](T-165-text-moderation.md).
- Blocking users; hiding DMs from specific users.
- Native webhook cards moved to [T-173](T-173-app-cards.md).

## Sideband Apps

Use the [issue map](../07-sideband-apps.md#github-issue-map) for current
work. Promote these only after a concrete need.

- Listening bots (#90), server-managed bot processes (#92) and
  external moderation verdicts (#95) each need a separate decision.
- Minecraft status and controls: a bot that fetches the status and an app that
  shows it. The notes are in [T-184](T-184-minecraft-status.md) and
  [T-185](T-185-minecraft-actions.md).
- Controls for your own device, such as a Stream Deck button
  ([T-190](T-190-personal-tools.md)).
- A helper that uploads posters from a private Jellyfin server.
- More general parts for apps, such as trusted code on the server, camera clips, a pixel
  surface and sound in step for everyone. The
  [list](../notes/app-platform-ideas.md#what-to-add-next) shows what each opens.
- A public list of apps, at around 20 good ones: links with automatic checks, and
  a signed block list for harmful apps. A server fetches the whole list and
  never says what it has installed.
- Apps that let members choose roles by themselves, limited to roles a manager picked.
- Hosted bots and visual automation editing can follow evidence from real
  authors.

Web pages as a way to draw an app's room were first rejected, then
[put off until they can be made safe on every system](../07-sideband-apps.md#web-pages-later).

## Moderation

- Keep member reports (#84), join controls (#85), built-in rules (#93)
  and their editor (#94) on the first-party moderation track.

## Platform
- Flatpak packaging; Winget/Homebrew casks.
- Mobile clients (iOS/Android) on the shared Rust core.
- Web client via WebTransport (requires browser support matrix review).
- E2EE for DMs (MLS) and optionally voice (per-channel keys; server already
  never decodes).
- Server federation / multi-server identity (explicitly not a goal now).
- App interaction controls moved to [T-179](T-179-app-controls.md).
- HEVC/AV1 where hardware exists. (T-074 added a second, low H.264
  rendition; more than two renditions and SVC are still open.)
- Screen-share viewer cap per stream (Discord caps one at 50). T-074 records
  the per-viewer server upload in `docs/self-hosting.md`; choosing a cap is the
  maintainer's call.
- Session tokens in the OS keychain (macOS Keychain, Windows Credential
  Manager, Secret Service) instead of the owner-only desktop JSON file. The
  `Storage` trait already allows it (T-093 left it out of scope).
- Desktop "Devices" settings page over `ListSessions`/`RevokeSession`, and a
  "Sign out" that keeps the saved server (T-093 added the protocol and
  client-core calls; only "Remove server" signs out today).

## Ops
- Automated SQLite backups to S3-compatible storage.
- Prometheus alert rules.
