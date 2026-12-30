# Architecture

## System view

```mermaid
flowchart LR
    subgraph Client["Desktop client (Tauri 2)"]
        UI["React UI<br/>(webview)"]
        Shell["Tauri shell (Rust)<br/>profile files, pins, sessions, saved servers"]
        Vault["System credential store<br/>membership and device roots"]
        Core["ss-client-core<br/>profile rules, connection, state, voice session"]
        Audio["ss-audio<br/>cpal → opus → datagrams<br/>jitter buffer → decode → mix"]
        Input["ss-input<br/>raw PTT listener"]
        Video["ss-video<br/>native capture → H.264"]
        UI <-->|Tauri commands + events| Shell
        Shell <-->|native credential access| Vault
        Shell <-->|commands and state projections| Core
        Core --> Audio
        Input --> Shell
        Core --> Video
    end
    subgraph Server["ss-server (one binary on the VPS)"]
        QUIC["QUIC endpoint (quinn)<br/>control streams + media datagrams"]
        HTTP["HTTPS (axum)<br/>REST, uploads, webhooks"]
        Dom["Domain services<br/>auth, roles, channels, messages,<br/>presence, moderation, previews"]
        Media["Media router<br/>per-channel datagram fan-out"]
        DB[("SQLite (sqlx)")]
        FS[("data dir<br/>attachments, certs, config")]
        QUIC --> Dom
        QUIC --> Media
        HTTP --> Dom
        Dom --> DB
        Dom --> FS
    end
    Core <-->|"UDP/443 QUIC (ALPN socialspeak/1)"| QUIC
    Core <-->|"TCP/443 HTTPS (history, attachments)"| HTTP
    Shell <-->|"TCP/443 HTTPS (discovery, profile sync)"| HTTP
```

## Cargo workspace

```
sideband/                      # repository root (crates keep the ss- prefix)
├── Cargo.toml                 # workspace, shared lints, shared deps
├── rust-toolchain.toml
├── justfile                   # just check | test | run-server | run-cli | dev-desktop
├── crates/
│   ├── ss-core/               # ids, permissions bitflags, errors, config types, time
│   ├── ss-proto/              # .proto files + prost codegen, framing, version negotiation
│   ├── ss-net/                # quinn setup, TLS/TOFU, control stream codec, datagram header, track model
│   ├── ss-audio/              # device I/O, resampling, opus wrapper, jitter buffer, mixer, processing chain
│   ├── ss-input/              # global raw input listener (PTT) per OS
│   ├── ss-video/              # native screen/window capture, scale, H.264 encode
│   ├── ss-reader/             # reads the text in a picture, for forms in apps
│   ├── ss-client-core/        # profile rules, connection manager, state store, voice session, events
│   ├── ss-cli/                # headless test client (spike, load tests, diagnostics)
│   └── ss-server/             # the server binary
├── apps/
│   └── desktop/               # Tauri 2 app
│       ├── src-tauri/         # Rust shell: commands/events bridging ss-client-core
│       └── src/               # React + TypeScript + Vite + Tailwind
├── deploy/                    # Dockerfile, docker-compose.yml, systemd unit, example config
├── fuzz/                      # cargo-fuzz targets (separate workspace)
├── scripts/                   # build, release, dependency and plan checks
└── docs/plan/                 # this plan
```

Dependency direction (no cycles): `ss-core` ← `ss-proto` ← `ss-net` ←
`ss-client-core` ← (`ss-cli`, `apps/desktop`); `ss-audio` and `ss-input` depend
only on `ss-core`; `ss-video` is transport-independent and optionally feeds
`ss-client-core`; `ss-reader` stands alone and only `apps/desktop` uses it;
`ss-server` depends on `ss-core`, `ss-proto`, `ss-net`.

## Server runtime model

- `tokio` multi-threaded runtime. The endpoint accept loop dispatches pending
  handshakes into bounded per-peer tasks; it never waits for one peer's
  handshake before accepting the next. One task per established QUIC
  connection owns its control stream; a shared `ServerState` is behind `Arc`.
- **Connection registry**: `user_id → ConnectionHandle` (a `quinn::Connection`
  clone plus an mpsc sender for outbound control messages). A user may have
  several connections (desktop + laptop); voice is per connection.
- **Voice registry** (`voice::rooms::Rooms`): seats by connection (channel,
  track, mute/deaf/speak flags), the member set of each channel, server mutes,
  and the video track table, all behind one `parking_lot::RwLock` shared by
  `voice::Voice`, the media router and the video relay. The datagram path and
  the `Welcome` voice snapshot take it for reading; joins, leaves, flag
  changes, video commands and seat rechecks take it for writing. The lock is
  never held across an `.await`. Seats are rechecked against permissions
  (`refresh_seats`) only after a command that changed roles, grants,
  overrides or guild channels, not after every command.
- **Media router**: on datagram receive, parse the 8–10 byte header, look up
  the sender's voice channel under the read lock, and call `send_datagram` on
  every other member's connection that isn't deafened, still under that read
  lock. Fan-outs from different senders run in parallel on a multi-threaded
  runtime; a membership change waits only for the fan-outs already running.
  No decode, no copy beyond the slice. Drops on a full send buffer are
  counted, never awaited.
- **Domain services** are plain structs with `async fn`s over a `sqlx::SqlitePool`
  (WAL mode, `synchronous=NORMAL`, single writer via a connection pool of
  size 1 for writes plus a read pool).
- **Event fan-out**: domain mutations produce `ServerEvent`s published to a
  `tokio::sync::broadcast` channel; each connection task filters by
  permission/visibility and forwards to its control stream, waiting for room
  in its own bounded queue. Each command runs on its own task so the session
  keeps draining the bus meanwhile; the task publishes the command's events
  and runs to the end even if its connection closes, so a commit is never
  left without its permission reload or its event. A new message is
  committed and published under the bus's exclusive hold, and a session
  signing in fixes its snapshot read point and subscribes under the shared
  side, so each message is either counted in the `Welcome` or delivered
  after it, never both (T-113). A session that falls behind the bus, or
  whose queue for frames addressed to it by other tasks fills, is closed and
  resyncs from `Welcome`; no frame is dropped on an open connection. DM
  channel events are applied from the event by that DM's members only; role,
  override and guild channel changes trigger a debounced diff of the guild
  channel view, and one command publishes one such trigger however many
  channels it changed.
- **HTTP** (`axum`) shares `ServerState`; used only for things that are
  awkward over the control stream: history pagination, uploads/downloads,
  webhooks, server info, search, and avatars and the server icon (both
  served by the attachment download route).
- **Single data dir** (`--data-dir`): `config.toml`, `socialspeak.db`,
  `attachments/`, `tls/`, `logs/`.

## Client runtime model

- Tauri and the CLI share the Rust client. Its `Client` manages authentication,
  connections, reconnect backoff and session resume. `StateStore` holds the
  channel tree, members, seats, messages and read cursors. `VoiceSession`
  owns the audio graph during a call.
- Each live QUIC connection has two tasks. The **media pump** owns datagram
  send and receive and the transport stats. It stamps each inbound datagram
  as it is read and is never blocked by the control stream. It starts once
  the connection may carry voice (at connect, and on resume right after the
  voice seat is restored) and ends with the connection. The **connection
  loop** selects over events, the heartbeat, one application command,
  one sign-in page and the message resync. Application commands run in
  order. An outstanding page leaves the other branches free to make progress.
- Member clients offer [paged sign-in](02-protocol.md#paged-sign-in).
  When selected, `Connected` means the client can use the authenticated
  session. Other members and video tracks may still be arriving. The
  connection worker requests video first. It retains partial presence and
  grant changes and remembers removals until the roster finishes.
  `StateStore` checks account and generation, merges new rows and publishes
  the affected call or member view under one write lock. Dropping the
  connection cancels outstanding pages. A stale cursor starts a fresh
  sign-in through the normal reconnect path.
- The heartbeat compares `Instant` with the wall clock once a second. On
  macOS `Instant` stops while the machine sleeps, so a wall-clock jump of more
  than 3 s reconnects with the resume token.
- On resume the client installs the authenticated snapshot and reports
  `Restoring`. It accepts nonce-bearing chat sends while it restores the voice
  seat or releases it if the user left during the outage. A new reply can be
  acknowledged during a pending rejoin. An older send awaiting replay keeps
  its place in message order. It reports `Connected`
  when the media transport starts and replays pending sends. The cached history is then re-read
  over HTTPS, newest page first (one pinned client for the whole run), on a
  separate task, so messages, edits and deletes from while it was offline all
  show (`02-protocol.md` §1.2). The connection loop merges each page between
  live events, and a live edit or delete wins over the older copy in a page.
- Datagram send buffers are small because quinn drops the oldest queued
  datagram only when the buffer is full: 3 KiB on the client (about
  100–250 ms of one sender's audio, depending on profile) and 16 KiB on the
  server, which carries every speaker to each member. Receive buffers stay
  at 4 MiB.
- With its optional `screen-share` feature, `ss-client-core` owns a pull-driven
  `ScreenShareSession`: `ss-video` captures/scales/encodes and the session maps
  each IDR-led GOP onto the T-070 QUIC stream transport.
- A server's custom emoji set lives in `State::emoji` with its revision
  marker. The client never fetches it on its own: the host gives back a
  saved copy (`seed_emoji`) and calls `sync_emoji` while the set is stale,
  so `ss-cli` pays nothing for emoji. The desktop shell saves each set,
  caches images on disk and serves them to the webview through the
  `sideband-emoji:` scheme (T-121).
- [Client core](../../crates/ss-client-core/src/profile.rs) owns the
  [T-142](tasks/T-142-portable-profile-policy.md) profile rules. `policy`
  tracks each server's confirmed member and grant generation. `roster`
  merges membership history and `selection` resolves defaults, conflicts
  and personal server names. A remembered choice requires a successful
  sign-in and a second check of the observed revision. Sync can change
  the next sign-in choice without changing a running session.
- The Tauri shell reads profile slots, persists changes, accesses the
  credential store and coordinates pairing, backup, relay transport,
  certificate approval, the saved directory and active sessions. It
  projects core state into typed replies and emits both legacy
  `ss://event` notifications and scoped `ss://view-change` updates. The desktop uses
  [scoped reads](tasks/T-138-scoped-desktop-refresh.md) for live updates.
  Startup, resync and sequence gaps read the current Rust snapshot.
  Later sign-in pages reach the same views through scoped notifications.
- The React UI holds a mirror of `StateStore` (Zustand) fed by events, and
  calls commands. It never talks to the network: history, attachments,
  previews and emoji images are Rust commands or the `sideband-emoji:`
  scheme, so the pinned certificate and bearer token stay in Rust.

## Audio graph (client, per voice session)

```
capture device (cpal, 48k preferred)
  → resample to 48k mono/stereo (rubato, only if device rate ≠ 48k)
  → optional processing chain [AEC → NS → AGC] (off by default)
  → gate (PTT state | VAD)
  → Opus encoder (profile from channel settings)
  → datagram header + send

datagram receive
  → demux by track_id → per-track JitterBuffer (adaptive, NetEQ-style)
  → per-track Opus decoder (Deep PLC on loss)
  → per-user gain → mixer (f32, soft limiter)
  → local UI sounds mixed in (join/leave/mention)
  → resample to device rate if needed → playback device (cpal)
```

The real-time callbacks never allocate, lock, or log. Communication with the
rest of the app is through lock-free SPSC ring buffers (`rtrb`) and atomics.
Profile numbers, the processing chain, and the jitter target are in
[`docs/design/voice.md`](../design/voice.md).

## Security model (summary)

- Transport: TLS 1.3 via QUIC and HTTPS. Public-certificate servers use hostname/CA
  validation with automatic renewal; self-signed servers require explicit leaf
  pin approval. Legacy pins remain strict until explicitly migrated. See
  `docs/security.md` for the trust policy and reverse-proxy boundary.
- [Profile sign-in](../protocol/profile-identity.md) uses membership and
  device keys derived for a particular host and QUIC port. After certificate
  verification the device signs a proof bound to the TLS connection. First
  enrollment also supplies a membership signature, username and any required
  invitation. The server retains public keys. The two random roots stay in
  the system credential store. Rust holds the certificate pins and opaque
  session tokens separately in native app data. Session expiry does not
  remove a profile or give permission to create another membership.
- Authorization: every mutating command runs through `Permissions::check`
  (see `03-data-model.md`), tested by table-driven unit tests.
- Media is only forwarded to members of the same voice channel with
  `connect`; speaking requires `speak`; server mute blocks forwarding at the
  router.
- Uploads: size limits, content sniffing, served with `Content-Disposition:
  attachment` for non-image types, never executed.
- The server fetches link metadata under a five-second deadline and a 1 MiB
  cap per document. It checks host policy and public DNS answers at every
  hop. Readers request static thumbnails through the authenticated server
  with a message ID and page URL. The server keeps the thumbnails it made
  for 24 hours, in memory and within a size limit in `thumbnails/` in the data
  directory. See [preview limits](../security.md#9-link-previews-ssrf).
