# Decisions

Each decision is binding for later tasks. A task that needs to break one
updates this file in the same change and says so in the task notes.

## D1 — Rust for the server and the client core, Tauri 2 for the shell

The server, the protocol, the audio graph, and the headless client are Rust
crates in one workspace. The desktop UI is React and TypeScript inside a
Tauri 2 webview. Capture, encode, the network connection, and push-to-talk
run in the Rust process. The webview never sees the microphone samples.

Tauri is the shell because one codebase has to ship macOS, Windows, and
Linux installers, and the audio path has to stay out of a browser engine.
Chromium's audio processing is part of why Discord sounds worse than
TeamSpeak, and a web client would inherit it.

## D2 — Our own QUIC transport

One QUIC connection per client, ALPN `socialspeak/1`, default port UDP 443.

- Control messages ride one bidirectional stream for the life of the
  connection. Framing is a big-endian `u32` length plus a protobuf envelope,
  capped at 1 MiB. See `docs/plan/02-protocol.md` §2–§3.
- Audio rides QUIC datagrams. The server forwards the datagram bytes. It
  does not decode them. The 1–3 byte track id is canonical unsigned LEB128,
  not a QUIC varint; see the exact encoding in protocol §4. Datagrams are
  unreliable and unordered; sequence numbers let the client reorder them.
- Screen video, when it exists, rides one unidirectional QUIC stream per
  group of pictures. See §5 of the protocol and the screen-share rules below.

QUIC is enough because every client connects to a server with a public
address. There is no peer-to-peer mesh, so there is no ICE, STUN, or TURN.
TLS 1.3, multiplexing, and a single UDP port come with the connection.

`quinn` is the QUIC implementation. `rustls` stays on 0.23 because 0.24 is
still a pre-release and `quinn` 0.11 uses 0.23.

Endpoints advertise an 8192-byte UDP receive ceiling and probe the path from
1200 to 4096 bytes, growing only after acknowledged probes. Larger probes nearly
fill the congestion window of a new connection, and held its first audio back
for about 36 ms on loopback. Peer limits and QUIC
black-hole recovery remain active. This lets capable LAN/loopback paths
coalesce ready frames without an application timer; it does not increase the
1150-byte audio payload limit. macOS uses Quinn's batched UDP socket path.
The T-016 CPU measurement uses a loopback path that supports the larger MTU;
it is not a CPU guarantee for smaller-MTU or differently paced traffic.


## D3 — moq.dev is a library, not the transport

The voice and control transport is written in this repo. The moq.dev crates
(`moq-lite`, `hang`, `moq-relay`) are not a dependency of the server or of
the voice path.

`moq-video` is the capture and codec library for screen sharing, pinned
exactly in the workspace `Cargo.toml` (`=0.1.21` today; a bump is a reviewed
change, since 0.x minors break). Its capture, resize, conversion, encoder and
decoder APIs work independently of MoQ, so `ss-video` uses those APIs directly
and hands Annex-B H.264 access units to Sideband's own GOP transport.
`moq-video` is linked from the client, not from the server, `ss-net` or the
voice path.

Those APIs take a few value types from the MoQ crates, so `ss-video` also
depends on `moq-net` and `hang`, pinned exactly. Only these are allowed, and
only inside `ss-video` (plus `moq_net::Timestamp` in the desktop
`viewer_smoke` example, which builds frames for the viewer):

- `moq_net::Timestamp` and `moq_net::bandwidth::Rate`, the frame time and
  encoder bitrate that `moq-video` frames and encoder configs carry;
- `hang::catalog::VideoConfig` and `hang::catalog::VideoCodec`, the decoder
  configuration `moq-video`'s decoder is built from. `ss-video` fills them
  from `TrackAdded.codec`; a hang catalog is never sent or received.

No MoQ session, relay, broadcast, track, subscription or catalog transport
type is linked into the application protocol, and none of these types
appears in `ss-proto`, `ss-net` or `ss-client-core`'s public API. Any other
MoQ type is a change to this decision.

The relay and publish/subscribe model in that project buys nothing for a
single server, and the crates were at 0.12.x with breaking changes between
minor versions when this was decided. Voice has to stay on a small surface
we control: `quinn` plus libopus.

LiveKit was measured against this path for screen sharing (T-100,
2026-11-16) and not adopted; see the screen-sharing rules below.

## D4 — The server forwards opaque media

The server looks at the datagram header (version, kind, flags, track id,
sequence, timestamp) and at membership. The payload is copied through
unchanged.

Consequences that later tasks must preserve:

- Adding a video codec does not require a server release that understands
  that codec. Codec identity travels in `TrackAdded.codec`.
- Opus extensions inside the payload, including Deep REDundancy (DRED),
  survive forwarding. A selective forwarding server that drops silent
  packets must still forward a packet that carries DRED for the last talker.
- There is no server-side mix. Each listener decodes every speaker and mixes
  locally. That is what keeps per-user volume and mute local, and it is what
  avoids a second encode.

## D5 — Opus, libopus 1.6, three profiles

The codec is Opus through `opusic-c`, built against libopus 1.6.x. Opus is
what TeamSpeak 3 and Discord both use. The quality gap is configuration:
Discord sends 64 kb/s mono and applies noise suppression, automatic gain,
and echo cancellation that the user cannot fully disable. TeamSpeak exposes
the Opus rate and leaves processing off unless the user asks for it.

We take the TeamSpeak side of that split. Profiles, bitrates, and the
encoder contract are specified in [voice.md](voice.md). Deep packet-loss
concealment is on. DRED is a build flag, off unless the user opts in.
Neural codecs (Lyra, EnCodec, DAC, ZipCodec) are not used for voice. The
measurements behind that are in `voice.md`.

`VoiceProfile::encoder_params` in `ss-core` is the code form of the profile
table. The protocol document is the wire form. Change them together.

## D6 — Processing is opt-in and off by default

Echo cancellation, noise suppression, and automatic gain control ship as a
chain the user turns on. The default capture path is samples in, Opus out.

The cross-platform chain is `sonora` (a pure-Rust port of the WebRTC audio
processing module: AEC3, noise suppression, AGC2). Noise suppression can
also be RNNoise or DeepFilterNet, selected in settings. On macOS, an
alternative mode uses Apple's `AUVoiceIO` and then the rest of the chain
stays off, because that unit already includes Apple's canceller and
suppressor.

This is a product decision, not a quality ceiling. Headphones do not need
the chain. Speakers do. Forcing it on everyone is the Discord sound.

## D7 — Device I/O

`cpal` 0.18 or newer, with its native PipeWire backend on Linux.

| OS | Path | Why this one |
|---|---|---|
| Windows | WASAPI shared mode | `IAudioClient3` low-period shared streams match exclusive-mode latency and still mix with the game. Exclusive mode silences every other application. Set the communications category so Windows treats the stream as a call. |
| macOS | CoreAudio through `cpal` | `AUVoiceIO` is a separate, opt-in mode (D6), not the default device path. |
| Linux | PipeWire, then PulseAudio, then ALSA | `cpal` selects that order at runtime. Request a quantum aligned to the Opus frame (`480/48000` is 10 ms). |

Bluetooth headsets that switch the microphone to the hands-free profile
(8 or 16 kHz) are an operating-system limit. Detect that rate and surface
it. Do not hide it inside the encoder.

Capture and playback clocks differ when the microphone and the headphones
are different devices. Shared-mode mixing resamples to the engine rate.
`rubato` covers a device that is not already at 48 kHz. The jitter buffer
absorbs the residual drift.

## D8 — Push-to-talk listens; it does not register a hotkey

The Tauri global-shortcut plugin, Win32 `RegisterHotKey`, and Carbon
`RegisterEventHotKey` consume the key. A game then never sees it, and mouse
side buttons cannot be bound. Those APIs are the wrong tool for
push-to-talk while gaming.

`ss-input` owns a binding and the press/release state machine. A binding is
a USB HID key code or a mouse button (`Left`, `Right`, `Middle`, `Mouse4`,
`Mouse5`) plus optional modifiers. Either side of a modifier counts.
`Backend::detect` selects Windows Raw Input (T-048), a listen-only macOS
event tap (T-049), or Linux XInput2/GlobalShortcuts (T-050). Linux evdev
requires explicit opt-in through `Backend::detect_linux`; unsupported
sessions report unavailable. These backends are not cargo features. Raw
listeners never consume input; portal shortcuts follow compositor policy.

The machine, merged into `main` with T-047:

- Debounce is 30 ms (`DEBOUNCE`). A release followed by a press at or before
  that gap stays transmitting and does not emit `Released`. The wait before
  a release is `max(release_delay, 30 ms)`, so a configured delay of zero
  still swallows chatter.
- The default release delay is 150 ms (`DEFAULT_RELEASE_DELAY`), the same
  default T-041 uses for the voice session. It is configurable.
- `force_release` closes the gate on focus loss, sleep, or a disabled event
  tap, and ignores further downs of keys that were held until the matching
  up. A backend that already sees the key up must inject that up.
- `capture_next` returns `CapturedBinding`. When the compositor owns the
  shortcut it returns `SetBySystem` and does not watch a key.

Each operating system gets a backend that reports edges and lets the event
continue:

| OS | Backend | Pass-through | Permission |
|---|---|---|---|
| Windows | Raw Input with `RIDEV_INPUTSINK`, low-level hooks as fallback | Yes | A game running as administrator is invisible to a non-elevated listener. Accept that. An `uiAccess` manifest needs a signed install and is deferred. |
| macOS | Listen-only `CGEventTap` | Yes | Input Monitoring, not Accessibility. Re-enable the tap if the system disables it, and release a stuck bind. |
| Linux X11 | XInput2 raw events | Yes | None |
| Linux Wayland | XDG GlobalShortcuts portal | Compositor-dependent | One consent dialog. KDE Plasma 5.27+, GNOME 48+, Hyprland. The compositor chooses the key. |
| Linux, portal missing | evdev on `/dev/input`, off unless the user opts in | Yes | Membership of the `input` group. Say plainly that this can read every key. |
| Sway, wlroots, COSMIC without a portal | No global bind | — | Voice activation is the default there. Say why in settings. |

If a backend's experience is bad enough that people miss the key, ship
voice activation on that OS and leave the bind unimplemented. Do not ship a
bind that swallows keys inside a game.

## D9 — SQLite

One database file in the server data directory, `sqlx` 0.9, WAL mode,
embedded migrations. `sqlx` 0.9 requires Rust 1.94; the toolchain is pinned
to 1.99.1 in `rust-toolchain.toml`. The `sqlx` workspace dependency enables
only `sqlite`, `runtime-tokio`, and `migrate`.

A friend group does not need Postgres. Backup is a copy of the data
directory.

## D10 — Trust on first use, ACME when there is a domain

The server generates a self-signed certificate on first start and prints its
SHA-256 fingerprint. The client stores that fingerprint and refuses a later
connection whose certificate does not match, until the user accepts the new
one.

A server whose certificate chains to a public CA (ACME, or operator PEM
files from a public CA) gets a different saved policy: public-certificate
trust (`ss_net::pins::TrustPolicy::PublicCertificate`). Each handshake checks
hostname, validity and chain with WebPKI and Mozilla roots, so renewals and
key rotation are accepted without a prompt; a failed check never falls back
to trust on first use. An explicit pin stays stricter than public trust and
is never silently replaced: legacy pin files migrate to strict pins, and
moving a pinned server to public trust is an explicit action that validates
both transports first. The full policy is in `docs/security.md` section 3.

ACME is an option in the server config for a host that has a domain name.
The same certificate serves QUIC and HTTPS.

T-004 stores the generated DER certificate and PKCS#8 private key together
in `tls/identity.json`, installed atomically with owner-only permissions on
Unix. A corrupt identity fails startup rather than silently changing the pin.
Pins identify the exact leaf certificate DER by SHA-256 and are scoped to
the original host and port. A matching explicit pin overrides CA/name checks,
but TLS handshake signatures are always verified. Unpinned certificates use
WebPKI with Mozilla roots; an accepted public certificate is recorded as a
public-certificate policy before returning the connection. Any later pin
change needs explicit approval.

T-040 reuses that verifier for HTTPS history. The trust policy of the
authenticated QUIC session (pin or public certificate) covers HTTPS on the
same host, including a separately configured TCP port. History
never performs a second trust-on-first-use decision, follows redirects, or
uses environment proxies. The host owns session-token persistence separately
from `PinStore`, so it can use an OS keychain without imposing one on the core.

## D11 — Protobuf is the control API

Control messages are protobuf, generated with `prost` at build time.
`protoc` is vendored through `protoc-bin-vendored`. Fields are only added.
Tags are never reused. The same schema is what a later bot API exposes as
JSON.

Wire enum numbers are not the SQL integer codes in `03-data-model.md`.
Proto3 uses 0 as unspecified.

## D12 — Roles, moderation, DMs, previews, and incoming webhooks are in the MVP

Permissions are a `u64` bitset in `ss-core`, resolved with role overrides
and a hierarchy check. The algorithm is in `docs/plan/03-data-model.md`.
Kick, ban, server mute, and move are server commands with an audit row.
Direct messages are channels with a membership list and the same message
pipeline as text channels. Link previews are fetched by the server, with
SSRF checks, so a link target sees the VPS and not a member's home address.
Incoming webhooks are a POST that creates a message. The full bot API is
later. It should be a client with a bot token, not a second protocol.

## Review decisions of 2026-11-12

Answers to the questions the review waves left open (T-106):

- A ban keeps the member in every member list, and their messages keep
  their name. `MemberLeft` stays reserved for a future account removal.
- Administrators are peers. There is no owner above them.
- On Linux the voice thread asks rtkit over D-Bus for real-time priority,
  as macOS and Windows already get (T-117).
- The capture input picker shows only the inputs a device has, and a
  choice other than Input 1 opens the device's full channel count (T-118).
- Push-to-talk arms only from a release: a key already held when a call
  starts does not transmit until it is pressed again.
- Windows push-to-talk uses Raw Input only. The low-level hook fallback is
  waived: such hooks are often flagged by anti-cheat and antivirus.
- Bot tokens do not expire. Resetting or revoking is the only way to end
  one (T-080).
- Screen sharing: the LiveKit experiment in T-100 runs before the backend
  is chosen. Until then the rules below stand. Decided on 2026-11-16: see
  rule 7 below.

## Screen sharing must fit the transport we have

These rules exist so phase 5 does not require a new voice protocol:

1. Media is a track with a kind (`audio`, `video`, `screen`), a server-assigned
   track id, and a codec description. Voice is not a special packet type
   beyond `kind = audio`.
2. Voice is delivered to every member of the channel who is not deafened.
   Video and its optional [app audio](voice.md#screen-share-sound) go only
   to current subscribers. App sound uses the screen ID, a distinct datagram
   kind and an independent bitrate budget. Deafened viewers receive video only.
3. The server keeps a per-subscriber send queue for video and drops the
   oldest group when the queue is over budget. A slow viewer must not stall
   anyone's audio.
4. A viewer can ask the sender for a keyframe and for a maximum height and
   frame rate. The control messages exist before any encoder does.
5. Timestamps share the 48 kHz clock used by audio, so a viewer can align
   a stream with the speaker's voice.
6. Decode and draw watched video natively with wgpu. In
   [#104](https://github.com/tommyri/sideband/issues/104), Watch shows
   video above room chat by default. The room page reserves
   space and provides accessible controls. A native child view draws the
   picture there. Only **Pop out** opens the separate viewer. Keep the
   subscription and clock when changing targets. Clip or hide video before
   overlapping menus, dialogs or toasts appear.
   - While reading another conversation, keep the focused or most recently
     watched share in a movable mini player. Pause other hidden deliveries
     and keep their slots reserved. Pop-outs keep playing independently.
     Returning, switching and stopping never join a voice room.
   - Approved 2026-12-15 in [#100](https://github.com/tommyri/sideband/issues/100).
     This keeps decoded pixels off the webview bridge and avoids relying
     on H.264 support across installed webview engines. A docked window
     cannot follow room geometry reliably on Wayland.
   - The [macOS comparison](../plan/notes/embedded-viewer.md) sustained
     60 FPS with both targets. Check live latency, GPU tail times, overlay
     ordering and teardown on each window system before shipping #104.
7. Screen sharing stays on this transport. LiveKit was measured and not
   adopted (T-100, 2026-11-16).
   - On macOS it added 30–90 ms of latency and lost two thirds of the frame
     rate on full-motion content with simulcast. It took over 30 s to bring
     a recovered viewer back to full quality.
   - Its costs: a second service with TURN, libwebrtc with statically linked
     LGPL ffmpeg, tokens that self-hosted LiveKit does not revoke, and no
     shared clock with voice (rule 5).
   - A sharer may publish a second, lower rendition. The server picks one
     rendition per subscriber, switching only at a keyframe group, and
     never transcodes (D4). T-074 built it: the low rendition is 640×360 at
     15 fps and 300 kb/s from a second hardware encoder session, encoded
     only while a viewer is on it. Without a second session the sharer
     publishes one rendition.
   - Reopen the question if Windows game capture fails 1080p60 through
     moq-video while libwebrtc holds it.

The first video codec is H.264, hardware-encoded, no B-frames, low-latency
rate control. AV1 and HEVC can be added later as other `Codec.name` values
without a server change. The full rendition's bitrate is an average target
that the sharer retunes live (T-074): additive increase, multiplicative
decrease, between an eighth of the preset bitrate and the preset. It is
lowered when the sharer's own uplink is short, or when a congested viewer
has no low rendition to move to. A rate change never forces a keyframe.

## Emoji and reactions as built (2026-12-11)

The maintainer approved the draft page “Drafts · Emoji and reactions as built (#78 #99 #79)” as drawn on
2026-12-11. It drew what T-124 to T-128 built beyond the frames approved on 2026-12-07, and the places where the
app differs from them. The app's form wins in every case, and the frames that showed the earlier form were replaced
so that no page shows two versions. [`replay/emoji-reactions-as-built-approved.py`](replay/emoji-reactions-as-built-approved.py)
made the change and is its record. The replaced frames were:

- **Picker tab order** (Chat and voice, all 18 picker frames in Custom emoji · #78, Emoji picker · #99 and
  Reactions · #79). They showed Activities before Travel and places. They now follow the emoji catalog, Travel and
  places before Activities (T-125 decision 2). Changed in place; the frame names are the same.
- **`:` suggestions** (Chat and voice → Custom emoji · #78). “Custom emoji · : suggestions · compact” and
  “· desktop” showed 5 rows: :tapeloop:, :tada:, :taco:, :taxi:, :takeout_box:. They now show up to 8 rows in the
  built order: the emoji named exactly as typed, then the server's custom emoji by name, then standard emoji in
  catalog order. The compact frame was replaced by the drawing from the app; the desktop list was redrawn in place.
- **Add emoji · name held after removal** (Chat and voice → Custom emoji · #78). The dated message “:old_logo: was
  removed on 1 Dec. Until 31 Dec only members with Manage emoji can use this name.” became “:old_logo: was removed
  less than 30 days ago. Only members with Manage emoji can use this name.”, because the server sends no dates. The
  same row of **Add emoji · validation messages** changed with it.
- **Add emoji · added too many recently** (Chat and voice → Custom emoji · #78). Add emoji was drawn unavailable
  after the rate limit. It stays available, as after every footer error; changed in place.
- **Message menu · Add reaction** and **Message menu · no Add reaction** (Chat and voice → Reactions · #79). The
  266 × 167 menu with Add reaction, Copy message link and Copy text is superseded by the app's existing message menu
  with Add reaction first: **Message menu · Add reaction · compact**, **· your own message · compact** (Edit and
  Delete too) and **Message menu · no Add reaction · compact**.
- **Reactions · counters and hover · desktop** (Chat and voice → Reactions · #79). Another member's removed
  `:old_logo:` counter had a hover fill. It is not a button, so it has none; changed in place.
- **Server settings · reaction limits · compact**, **· reaction limit above the maximum · compact** and
  **· reaction limits · wide** (Server administration → Reactions · #79). They drew a nested Server settings page
  with Save settings. Reaction limits are a Reactions section of the existing Server settings dialog with its own
  **Save reaction limits**, drawn in eight states, **Server settings · Reactions · nothing changed · compact** to
  **· could not load · compact**. The dialog has one size, so there is no wide frame. The note beside them and the
  Interaction plan's Reaction limits entry now name Save reaction limits.

Text on approved frames changed to match: the Interaction plan's `:` suggestions example now reads “1 of 8”, its
picker screen-reader names come from the shortcode (“thumbsup, medium skin tone”), Escape on who reacted returns
focus to the counter from the link, and its Reaction limits entry names Save reaction limits. The introduction of
**Add emoji · validation messages** now says Add emoji is unavailable during an upload. **Note · Who sees this**
(Server administration → Reactions · #79) describes the dialog section. On Design system, the size labels of
**Emoji and reactions · components** say the `:` suggestions use the 22 px wrappers, as the frames and the app do,
and DESIGN.md says the same.

Made while moving the frames, not drawn on the draft page: **Message menu · no Add reaction · compact** is the built
menu without Add reaction and with the plain toolbar (Chat.tsx hides the item without Add reactions); the desktop
`:` list was redrawn with the 8 built rows; the text changes in the paragraph above; and the notes beside the frames
were reworded without review language. No component was added.

Not chosen and deleted: **Who reacted · and 14 others · underline always**. “and 14 others” stays as approved and
built, Mint and underlined only while the pointer is over it. Known limitation: Mint (#86DAC3) against the
sentence's Ink (#F2F5F6) has a contrast of 1.49:1, so colour alone barely marks it as a link; WCAG 1.4.1 asks for
3:1 or another cue. The hover underline and the keyboard path (Tab from the counter) are the other cues.

Approved with them: the reaction limits' load error is in Secondary, not Alert; a full reaction row grows by one
line when the add chip appears on hover; direct messages say “this conversation”. Every string on the three “Copy
to approve” boards moved into **Copy used** in [emoji-and-reactions.md](emoji-and-reactions.md#copy-used), and the
boards were not kept.

## Emoji rate-limit wording (2026-12-11)

The maintainer approved on 2026-12-11 the copy T-129 changed in the app. The Add emoji footer line for the emoji
rate limit said “You’ve added 30 emoji in the last 10 minutes. …”, but the number was the limit, not a count: the
server sends no count. It now reads “You’ve reached the limit for emoji added in the last 10 minutes. Try again at
18:52.”, without the second sentence when the retry time is unknown.
[`replay/emoji-rate-limit-wording.py`](replay/emoji-rate-limit-wording.py) changed the text in place, on Chat and
voice → Custom emoji · #78, and is its record. The frames keep their names and sizes:

- **Add emoji · added too many recently**: the footer line, still two lines.
- **Add emoji · validation messages**: the Add rate limit reached row, still one line.
- **Add emoji · footer errors**: **Footer · Add rate limit, retry time known** and **· retry time unknown**. The
  second now wraps to two lines and stays centred in its footer.

The four “Couldn’t load messages. …” sentences of the chat alert were approved at the same time. No frame draws that
alert, so none changed; the sentences are in [emoji-and-reactions.md](emoji-and-reactions.md#copy-used) and
[T-129](../plan/tasks/T-129-real-app-pass-fixes.md).

## 2026-12-13 · Custom emoji identity in messages and reactions

The name-reuse behavior for #78 and #79 changes. A message occurrence
and a reaction group belong to an upload for their lifetime. Reusing
the spelling leaves old occurrences in the existing removed-emoji state.
An unresolved pre-upgrade group uses that same presentation and remains
inspectable and removable. The original spelling is still copied. The
30-day hold, image deletion and existing frames stay unchanged. See the
[protocol](../plan/02-protocol.md#custom-emoji).

## 2026-12-16 · Custom emoji in drafts and text moderation

The [composer](../plan/tasks/T-164-inline-composer-emoji.md) displays the
current server's custom emoji as single units in drafts, replies and edits.
Clipboard and message content remain plain text. Code stays literal.

[Text timeouts](../plan/tasks/T-165-text-moderation.md) have their own
permission. A timeout preserves voice, reading and existing DM conversations.
Slow mode applies to new posts in text channels and voice-room chat. Manage
messages exempts its holder from slow mode. Both waits leave drafts editable.
Expiry enables the action again without sending anything.

## 2026-12-28 · A click outside closes a dialog

This goes for every dialog in Sideband. It does exactly what Escape does, so a dialog that is busy stays, and
one that asks about unsaved changes still asks. Three things don't close it:

- a press that began inside, such as selecting text;
- a click that only closes an open menu;
- text someone typed and hasn't sent or saved. Escape and Cancel still work. Text in a search field doesn't count.

The rule is in one place, `apps/desktop/src/lib/outsideClick.ts`. A new dialog needs `onCancel` and nothing else.

A disabled button has the ordinary pointer, never the one for loading.
