# Backlog (not scheduled)

Ideas and deferred items. Promote to a `T-xxx` task when scheduled.

## Voice
- Time-stretching (WSOLA) in the jitter buffer for smoother adaptation.
- Opus HD / 96 kHz "studio" channel profile (experimental extension).
- Whisper/private talk to one user while in a channel (TeamSpeak-style).
- Positional/3D audio for games (per-user pan).
- Per-channel "voice recording" with consent indicator.
- Audio from the shared screen/app during streams.
- Windows `uiAccess` manifest for PTT visibility into elevated games.
- Bluetooth LE Audio / LC3 headset quality detection improvements.
- macOS: `kAudioDevicePropertyVoiceActivityDetectionState` as a
  "muted but talking" hint (macOS 14 and newer). Not a T-052 gate source.

## Text
- Pins, threads, message forwarding. (Reactions are built: T-123 for the
  server and protocol, T-127 for the desktop app.)
- Image thumbnails and a privacy-preserving image proxy for link previews.
- Stickers. (Custom emoji are built: T-120 to T-129.)
- Slowmode and timeouts (moderation).
- Blocking users; hiding DMs from specific users.
- Rich embeds for webhooks (full Discord embed compatibility).

## Platform
- Flatpak packaging; Winget/Homebrew casks.
- Mobile clients (iOS/Android) on the shared Rust core.
- Web client via WebTransport (requires browser support matrix review).
- E2EE for DMs (MLS) and optionally voice (per-channel keys; server already
  never decodes).
- Server federation / multi-server identity (explicitly not a goal now).
- Outgoing webhooks and interaction components for bots.
- HEVC/AV1 where hardware exists. (T-074 added a second, low H.264
  rendition; more than two renditions and SVC are still open.)
- Screen-share viewer cap per stream (Discord caps one at 50). T-074 records
  the per-viewer server upload in `docs/self-hosting.md`; choosing a cap is the
  maintainer's call.
- Count video tracks in the `Welcome` size bound (`tests/welcome_bound.rs`):
  one per connection with a codec description up to 64 KiB, plus T-074's
  per-rendition descriptions up to 4 KiB, are not in it today.
- Session tokens in the OS keychain (macOS Keychain, Windows Credential
  Manager, Secret Service) instead of the owner-only desktop JSON file. The
  `Storage` trait already allows it (T-093 left it out of scope).
- Desktop "Devices" settings page over `ListSessions`/`RevokeSession`, and a
  "Sign out" that keeps the saved server (T-093 added the protocol and
  client-core calls; only "Remove server" signs out today).

## Ops
- Automated SQLite backups to S3-compatible storage.
- Prometheus alert rules.
