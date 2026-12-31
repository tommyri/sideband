# Wire protocol v2

Everything on one QUIC connection per client. ALPN `sideband/1`. Default
port 443 (`ss_net::DEFAULT_PORT`): QUIC on UDP and REST over HTTPS on TCP.
Both are configurable. A client uses one port number for both: 443 when the
address has none, otherwise the port given, unless it is told a separate
HTTPS port. The server does not announce its HTTPS port, because a client
probes the QUIC certificate and reads `GET /api/v1/server` before sending credentials.

## 1. Connection lifecycle

1. Client opens QUIC connection and verifies the server certificate by the
   trust policy saved for that server (`ss_net::pins::TrustPolicy`, details in
   [`docs/security.md`](../security.md) section 3). A server with a publicly
   trusted certificate is checked by hostname and CA chain on every handshake,
   so renewals are accepted (`PublicCertificate`). A self-signed server is
   pinned on explicit Join after an [invitation match](#server-invitation-links)
   or on explicit first-use trust by address. Later connections must match
   (`PinnedCertificate`). A failed public check never falls back to TOFU. `ss-net` exposes `PinStore` and a `rustls`
   verifier.
2. Client opens **one bidirectional stream**: the *control stream*. All control
   messages flow here, both directions, for the life of the connection.
3. The client sends `Hello` first, always without a server password.
   When required, the server sends `Error` `SERVER_PASSWORD_REQUIRED` (12)
   before authenticating a human. On that same verified connection the client
   can answer once with a fresh request ID and a second `Hello` containing
   only `protocol_version` and `server_password`. The first credential stays
   fixed. Missing or wrong passwords stop sign-in. A wrong password returns
   `SERVER_PASSWORD_INVALID` (13). This challenge also applies to recovery,
   session login and resume. Bots keep their own authentication.
   On success the server sends `Welcome`.
   On failure it sends `Error` and closes. The reply comes first. Events
   received during sign-in follow the `Welcome`. A kick, ban
   or revoked session that lands before the `Welcome` is written refuses
   the `Hello` instead, and no snapshot is sent: `Error` `FORBIDDEN`
   (kicked), `BANNED` or `UNAUTHENTICATED` (signed out), then the
   `Kicked`, `Banned` or `SessionRevoked` notice and close code 3, 4 or 6.
   The server checks the ban and the session again after building the
   snapshot, so one committed before the connection was registered, or by
   another process, is refused the same way.
4. Media: QUIC **datagrams** (audio) and **unidirectional streams** (video,
   phase 5). Clients must negotiate `max_datagram_frame_size`; server rejects
   connections without datagram support.
5. Keepalive: client sends `Ping` every 15 s when idle; connection idle timeout
   30 s on both sides. On loss, client reconnects with `Hello{resume_token}`;
   server restores voice membership if the previous connection is gone.

### 1.1 Session tokens

`Welcome.resume_token` is the session token itself: 32 random bytes,
base64url. It is the credential for `Hello.session_token` and
`Hello.resume_token` (the server treats both the same).
A connected member uses `<token>.<grant>` as the HTTPS bearer (section 6).
The grant is 32 bytes from the live QUIC TLS exporter with label
`EXPORTER-Sideband-HTTP-grant-v1` and empty context, encoded as unpadded
base64url. Never persist it. When protection is enabled, the server checks
the grant against this exact session and a still-connected QUIC transport.
Enabling or rotating a password keeps live grants valid. Without protection
a saved session token alone also works, including for background requests.
There is no separate short-lived resume token. The short-lived
part of a resume is the 60-second voice-seat lease the server keys by this
token after a dropped connection (T-060). Only the voice seat survives.
Immediately remove published video, its app audio and all subscriptions.
A resumed client must opt in again to publish or watch.

Lifetimes: a token unused for **90 days** expires (idle lifetime), and every
token expires **180 days** after the login or registration that issued it,
however often it is used (absolute lifetime). Each successful `Hello` or
HTTPS request moves expiry to the earlier of now + 90 days and login + 180
days. An expired token returns `UNAUTHENTICATED`. The user signs in again
with their enrolled profile device.

A token stops working on both transports as soon as its session is ended:
`Logout`, `RevokeSession`, a removed profile device, or the operator's
`ss-server user sessions revoke` or `ss-server user delete`. Connections that used it receive
`SessionRevoked` and are closed with code 6, at once for commands and within
30 s for changes the CLI makes. A client must then stop reconnecting with that
token and offer sign-in. Expired sessions are deleted at startup and
every hour. A kick (`Kicked`) only disconnects; the token keeps working.

QUIC application close codes (`ss_server::registry` and
`ss_server::auth::CLOSE_SIGNED_OUT`):

| Code | Sent by | Meaning |
|---|---|---|
| 0 | either | normal close |
| 1 | server | shutting down; `ServerNotice` first |
| 2 | server | control consumer too slow |
| 3 | server | kicked; `Kicked` first |
| 4 | server | banned; `Banned` first |
| 5 | server | media rate limit; `Error RATE_LIMITED` first |
| 6 | server | signed out: the `Ack` of `Logout` (or of `RevokeSession` for the current session) is the last frame, or `SessionRevoked` came first. The token is dead |
| 73 | client | reconnecting |

A close can overtake the event queued in front of it, so a client decides
by the code as well: after 3, 4 or 6 it does not reconnect, whether or not
`Kicked`, `Banned` or `SessionRevoked` arrived. After any other code, or a
lost connection, it reconnects.

### 1.2 Reconnecting

A client resumes with `Hello{resume_token}`. The server's answer to that
`Hello` decides what happens next:

| `Error` code | Client |
|---|---|
| `UNAUTHENTICATED`, `BANNED`, `FORBIDDEN`, `PROTOCOL_VERSION` | Final: stop and ask the user (log in again, banned, upgrade) |
| `SERVER_PASSWORD_REQUIRED`, `SERVER_PASSWORD_INVALID` | Stop if the challenge cannot be answered or the password was rejected. Ask the member to try again. |
| `RATE_LIMITED` | Wait `retry_after_ms`, plus up to a quarter more, then try again |
| anything else (`INTERNAL`, …) | Try again after the backoff |

The server allows 30 `Hello`s per address before it refuses with
`RATE_LIMITED` (section 3, Limits), so after a restart clients behind one
NAT are told to wait, not to give up.

Backoff (the Sideband client): 2, 4, 8, 16, then 24 s, each plus up to a
quarter more, so never over 30 s and still spread at the cap. It starts
over after a session that lasted 30 s, or one the server closed with code
1 (shutdown); a session that dies sooner, or with code 5, keeps climbing.
Each resolved address gets 3 s for its QUIC handshake when another address
follows, so an address family that drops packets falls back to the next.
Message sends wait in a queue of at most 100 while reconnecting.

A `SendMessage` whose `Ack` never came is replayed with the same `nonce`.
The server deduplicates a nonce for 5 minutes after storing it, so a client
replays a send only within 4 minutes of first sending it; after that the
send fails as timed out (its outcome is unknown) instead of risking a
duplicate. A send that never left the client is sent whenever the
connection is back.

The server saves a message, its mentions, its nonce and the links to its
files in one transaction, and publishes `MessageCreated` after the commit. A
send that fails part way saves nothing, so a retry with the same nonce sends
it in full, files included.

After `Welcome`, the client re-reads the history it had cached (section 6):
for each channel the newest page, then `before=` pages until one reaches
the oldest cached message, at most 4 pages. Each page replaces the cached
messages in its id range, so edits and deletes made while the client was
away show; if the 4 pages do not reach the old cache, the older messages
are dropped and load again on scroll. The channel displayed last goes first.
Until a channel's first page has loaded, its cached messages do not count as
reaching the newest one: live messages start a run of their own, and what
was missed is a gap the user can see and load. A message a page
brought in before its own `MessageCreated` still counts as new when that
event arrives. A page refused with `429` is asked again after its
`Retry-After` (one second if absent), plus up to a quarter more; a fourth
refusal is a failure. After any failure the channel keeps its cache and its
gap, the client says once that the resync was deferred, and it tries again
after the same growing pause as a reconnect (or the stated wait if longer),
starting with the channel displayed last. Two failed channels end a round.
Retries stop when the connection ends or the user loses access to the
channel. Bots have no HTTPS session, so their gaps stay.

## 2. Control stream framing

```
u32 length (big-endian, max 1 MiB) | protobuf-encoded Envelope
```

`ss-proto` provides generic `encode`, `decode`, `read_frame`, and
`write_frame` helpers. `ss-net::control::ControlStream` wraps the QUIC
streams, retaining partial frames across cancellation. Its client router
allocates nonzero request ids monotonically, separates events, and sends
`Ping` after 15 seconds without an outbound control frame, once the application
has sent its first Hello. A fresh router never sends Ping before Hello. `Hello`/`Welcome`
and `Ping`/`Pong` use the router's `request` method; commands expecting
`Ack`/`Error` use `call`. Authentication and server-side responses are owned
by the application. The router buffers 256 events for the application; when
they are unread it stops reading and waits, so a burst slows the stream (and,
through QUIC flow control, the server) instead of closing it. A reply waits
behind the events in front of it, so the application keeps reading events
while it awaits one; a client that stops reading is closed by the server as a
slow consumer (code 2).

## 3. Message schema (protobuf, `crates/ss-proto/proto/sideband/v1/*.proto`)

Conventions: ids are `bytes` ULIDs (16 bytes); timestamps are `int64` Unix
milliseconds; every request carries `request_id` (u32, client-chosen,
monotonic) and gets exactly one `Ack` or `Error` with the same id; server
events have `request_id = 0`.

```proto
message ClientEnvelope { uint32 request_id = 1; oneof msg { /* below */ } }
message ServerEnvelope { uint32 request_id = 1; oneof msg { /* below */ } }
```

### Client → Server

| Message | Fields | Purpose |
|---|---|---|
| `Hello` | `protocol_version`, `client_name`, `client_version`, `os`, `oneof auth { session_token, resume_token, bot_token, ProfileAuth, RecoverProfile }`, `paged_welcome`, `server_password` | Must be first. Tag 14 only answers a password challenge. Tags 7 and 8 (password login and registration) are reserved. `bot_token` (tag 9) signs in a bot. `profile` (tag 10) carries a [profile device proof](../protocol/profile-identity.md). `recover_profile` (tag 12) authorizes a replacement device with an offline backup grant. `paged_welcome` (tag 13) offers [paged sign-in](#paged-sign-in). |
| `Ping` | `sent_at` | Keepalive / RTT |
| `JoinVoice` | `channel_id`, `self_mute`, `self_deaf` | Join or switch voice channel |
| `LeaveVoice` | — | |
| `SetVoiceState` | `self_mute`, `self_deaf` | |
| `SendMessage` | `channel_id`, `content`, `reply_to`, `attachment_ids[]`, `nonce`, `emoji_bindings?`, `card[]` | `nonce` lets client dedupe its own echo. `card` (tag 8) is for bots only, see [Cards](#cards) |
| `EditMessage` | `message_id`, `content`, `emoji_bindings?`, `card[]` | Explicit bindings include the base edit timestamp. An empty `card` (tag 4) removes the one the message had |
| `DeleteMessage` | `message_id` | |
| `Typing` | `channel_id` | Rate-limited client side (1 per 5 s) |
| `MarkRead` | `channel_id`, `message_id` | Only advances the read cursor. A cursor already past `message_id` stays, and `ReadStateUpdated` reports it |
| `SetTopicFollowed` | `topic_id`, `followed` | Follow or stop following a [topic](#groups-and-topics) (tag 66). Repeating it is fine. At most 500 topics. Bots get `FORBIDDEN` |
| `ListFollowedTopics` | | The topics this member follows in channels they can see (tag 67). Acked with `FollowedTopics` |
| `WatchApp` | `app_id`, `watch_id`, `round?` | Follow what an app keeps, in one round (tag 68). `AppUpdate` brings it. See [App data](#app-data) |
| `UnwatchApp` | `watch_id` | Stop following (tag 69) |
| `ChangeApp` | `app_id`, `round?`, `changes[]` | 1 to 50 changes, all or none (tag 70). `CONFLICT` when the round has closed |
| `WatchApps` | | Follow which apps there are (tag 71). `AppsUpdated` brings them. See [Installing apps](#installing-apps) |
| `SetAppAccess` | `app_id`, `revision`, `everyone`, `role_ids[]` | Who can use an app: everyone, or at least one role (tag 72). `MANAGE_APPS`. `CONFLICT` when `revision` is old |
| `RemoveApp` / `RestoreApp` / `DeleteApp` | `app_id` | Take an app away, bring it back within 7 days, or delete a removed one now (tags 73 to 75). `MANAGE_APPS` |
| `CreateDm` | `user_ids[]` | One other user reuses that pair's DM. Only your own id reuses your own DM, whose one member is you. Two to nine others open a new group DM |
| `LeaveDm` | `channel_id` | Leave a group DM. The last member to leave deletes it with its messages and files, and their sessions get `ChannelDeleted`. Deleted accounts do not count as members here |
| `AddDmMembers` | `channel_id`, `user_ids[]` | Group-DM creator adds members, up to nine others in total |
| `ListDms` | `cursor?`, `limit` | Older conversations than `Welcome` carried (tag 45). Acked with `DmPage` |
| `ListWelcomePage` | `generation`, `cursor` | Continue a roster or video page sequence (tag 61). Requires `Welcome.paging`. |
| `CreateWebhook` | `channel_id`, `name` | Token is returned once on the ack |
| `DeleteWebhook` | `webhook_id` | Later posts with that token are rejected |
| `CreateChannel` | `kind`, `name`, `parent_id`, `position`, `topic`, `VoiceSettings` | |
| `UpdateChannel` | `channel_id`, optional fields | Room managers can set `slow_mode_seconds` to 0 (off), 5, 10, 30, 60 or 300 in text and voice rooms. Omission preserves the existing value. Any group-DM member may change the name. |
| `DeleteChannel` | `channel_id` | |
| `CreatePrivateChannel` | `room: CreateChannel` | Authenticated `invite-only-rooms` capability. Creates a private text or voice channel and its creator grant in one transaction. An older server receives an unknown command. |
| `SetRoomInvitation` | `channel_id`, `user_id`, `invited` | Room managers grant or withdraw admission for one server member. Existing channel role permissions still apply. |
| `SetChannelAdmin` | `channel_id`, `user_id`, `appointed` | Server-wide channel managers grant or revoke administration of one visible text or voice room. |
| `MoveChannel` | `channel_id`, `parent_id`, `position` | |
| `CreateInvite` | `max_uses`, `expires_at` | |
| `RevokeInvite` | `invite_id` | |
| `SetMemberTimeout` | `user_id`, `duration_seconds`, `reason` | Requires `TIMEOUT_MEMBERS` and a lower-ranked target. Choose 60, 600, 3600 or 86400 seconds, or zero to lift. The optional reason accepts up to 500 characters. Returns an empty Ack. |
| `GetPostingStatus` | `user_id?`, `channel_id?` | Defaults to self. Only authorized moderators may inspect another member. Only the caller can request their own slow-mode wait in a visible room. |
| `KickUser` | `user_id`, `reason` | |
| `BanUser` | `user_id`, `reason`, `expires_at` | |
| `UnbanUser` | `user_id` | |
| `RemoveMemberDevice` | `user_id`, `device_id` | Requires `ADMINISTRATOR`, never on the caller's own account. Revokes the device for good and ends its sessions. The account's only device is refused, because without it no backup could sign in either |
| `DeleteMember` | `user_id` | Requires `ADMINISTRATOR`, never on the caller's own account. An administrator's account is refused until the role is taken away. The member stays in the roster as deleted, and everyone gets `MemberUpdated` |
| `MoveUser` | `user_id`, `channel_id` | Moving to a different voice channel sets self-mute and preserves self-deafen. Requires `MOVE_MEMBERS` and a highest role at or above the target's. Only an administrator can move another administrator. Members cannot move themselves. |
| `ServerMuteUser` | `user_id`, `muted` | |
| `CreateRole` / `UpdateRole` / `DeleteRole` | `Role{name,color,permissions(u64),position}` | `UpdateRole.clear_color` explicitly removes color; omitted color otherwise retains it. An edit can include the original name, color and permissions in `expected` |
| `MoveRole` | `role_id`, optional `before_role_id` | Atomic highest-first reorder; absent target means bottom; requires MANAGE_ROLES and editable source/target |
| `SetUserRoles` | `user_id`, `role_ids[]` | `expected.role_ids` compares assignments as a set, ignoring the automatic role |
| `SetChannelOverride` | `channel_id`, `role_id`, `allow(u64)`, `deny(u64)` | `expected` compares the original masks, both zero for an absent exception |
| `UpdateProfile` | `display_name`, `avatar_attachment_id`, `avatar_revision` | Omit the avatar ID to keep the photo. Empty bytes remove it. A new photo must come from the caller’s dedicated photo upload. Both changes require a newer positive millisecond revision. Publish `MemberUpdated` only after commit. |
| `SetPresence` | `status`, `activity`, `game_seconds?` | Online, idle, or do-not-disturb. Offline is the last disconnect. `status` belongs to the user, `activity` to this connection: it ends with the connection and never comes back by itself. Members see the newest activity in the user's own words, else the newest game. `game_seconds` marks a game and says how long it has been open |
| `StartStream` / `StopStream` | `kind` (VIDEO/SCREEN), `codec`, `renditions[]`, `app_audio`, `update_track_id`, `resume` / — | Requires voice membership and STREAM. One publication per connection. A nonzero update ID changes quality or resumes a paused screen (section 5). |
| `PauseStream` | `track_id` | Owner only. Retire picture and sound together while preserving subscriptions. |
| `SubscribeTrack` / `UnsubscribeTrack` | `track_id`, `renditions`, `max_height`, `max_fps`, `prefer_full`, `tile` / `track_id` | Video (phase 5). Voice is auto-subscribed. `renditions` says the viewer decodes every rendition. The initial limits apply before the first group. |
| `RequestKeyframe` | `track_id` | Video (phase 5); the server asks for the rendition this viewer receives |
| `SetPreferredQuality` | `track_id`, `max_height`, `max_fps`, `prefer_full`, `tile`, `sample?` | Update limits or report local playback for this subscription. |
| `Logout` | — | Ends this connection's session (section 1.1). The `Ack` is the last frame; the server then closes with code 6 and closes the session's other connections with `SessionRevoked` |
| `ListSessions` | — | The caller's own live sessions; `Ack.sessions` lists `SessionInfo{id, device_name, created_at, last_seen_at, expires_at, current}`. Never tokens or hashes |
| `RevokeSession` | `session_id` | Ends one of the caller's own sessions and closes its connections. Another account's id is `NOT_FOUND`; the current session behaves as `Logout` |
| `CreateBot` | `username`, `display_name`, `scopes(u64)` | MANAGE_SERVER, never a bot; scopes only bits the caller holds. `Ack.bot` carries the token once (tag 46) |
| `ResetBotToken` | `bot_id`, `scopes(u64)` | New token, old one revoked and its connections and streams closed; also needs a role above the bot's (tag 47) |
| `RevokeBotToken` | `bot_id` | Revokes the live token and closes what used it (tag 48) |
| `ListBots` | — | `Ack.bots`: every bot with scopes and token state, never a token (tag 49) |
| `ListEmoji` | `cursor?`, `limit` | The custom emoji set, oldest first, at most 500 a page; any signed-in member or bot (tag 53). `Ack.emoji_page` (section 7, Custom emoji) |
| `DeleteEmoji` | `emoji_id` | Removes a custom emoji and its image. `CREATE_EMOJI` for one the member added, `MANAGE_EMOJI` for any; a bot needs the bit in its token's scopes too (tag 54) |
| `SetEmojiLimits` | `image_bytes?`, `frames?`, `emoji?`, `adds_per_10_minutes?` | `MANAGE_EMOJI`. Each present value from 1 to the operator's ceiling. `Ack.emoji_limits` (tag 55) |
| `AddReaction` | `message_id`, `emoji: ReactionEmoji{oneof kind {unicode, custom_id}}` | React to a message the caller can see; `ADD_REACTIONS`. A repeat is a no-op. Empty `Ack` (tag 56; section 7, Reactions) |
| `RemoveReaction` | `message_id`, `emoji` | Take back the caller's own reaction; needs no `ADD_REACTIONS`. Removing one the caller does not have is a no-op. Empty `Ack` (tag 57) |
| `ListReactions` | `message_id`, `emoji`, `cursor?`, `limit` | Who reacted with one emoji, oldest first, at most 100 a page. `Ack.reaction_page` (tag 58) |
| `PinMessage` / `UnpinMessage` | `message_id` | Pin or unpin a message in a text channel or voice room; `MANAGE_MESSAGES` there. A repeat is a no-op. Empty `Ack` (tags 76 and 77; section 7, [Pinned messages](#pinned-messages)) |
| `GetConnectionStats` | — | Read the authenticated connection’s current server-to-client QUIC path counters (tag 62). The client cannot select another session. The desktop requests at most once per second while diagnostics is open. |
| `GetReactionLimits` | — | The limits in force and the operator's ceilings; any signed-in member or bot. `Ack.reaction_limits` (tag 59) |
| `SetReactionLimits` | `emoji_per_message?`, `per_member?`, `expected_revision` | `MANAGE_SERVER`. Each present limit from 1 to the operator's ceiling. Missing or stale revision returns `CONFLICT`. `Ack.reaction_limits` (tag 60) |

The desktop sends `expected` with role edits, assignment changes and channel
exceptions. The server compares the supplied values within the write transaction.
A mismatch returns `CONFLICT` without saving or broadcasting changes.

### Server → Client

| Message | Fields | Purpose |
|---|---|---|
| `Welcome` | `user`, `server_info{name, version, features[], has_public_icon, profile_sync}`, `resume_token` (the session token, section 1.1), `Snapshot`, `conn_id`, `profile_grant_generation?`, `paging?` | `Snapshot` = visible channel tree, roles, members with presence, voice states, tracks, read states, the most recently active DMs with each conversation's last message id, `direct_messages_next?` when there are more, and `emoji_revision?`, the custom emoji set's 16-byte marker (tag 9; never the set itself). `conn_id` names this connection (see below). `profile_grant_generation` is set for profile sessions ([recovery grant generations](../protocol/profile-identity.md#recovery-grant-generations)). `paging` (tag 7) selects [paged sign-in](#paged-sign-in) and defers other members and video tracks. |
| `Ack` | `request_id`, `oneof result { Empty, MessageId, ChannelId, Invite, DmChannel, Role, User, Webhook, TrackId, Sessions, DmPage, Bot, Bots, EmojiPage, EmojiLimits, ReactionPage, ReactionSettings, WelcomePage, ConnectionStats, PostingStatus, FollowedTopics }` | `Webhook.token` is only on `CreateWebhook`. `Sessions` answers `ListSessions`. `DmPage{channels[], read_states[], next?, older_dm_unread}` answers `ListDms` (tag 13). `Bot{user, scopes, active, token_created_by, token_created_at, token?}` answers `CreateBot` and `ResetBotToken`, the only place `token` is set (tag 14); `Bots` answers `ListBots` (tag 15). `EmojiPage{emoji[], next?, revision, limits, ceilings, total}` answers `ListEmoji` (tag 16); `EmojiLimits` answers `SetEmojiLimits` (tag 17). `ReactionPage{message_id, emoji, reactors[]{user, created_at}, next?, count}` answers `ListReactions` (tag 18); `ReactionSettings{limits, ceilings, revision, change?, field_changes[]}` (`ReactionLimits{emoji_per_message, per_member}`) answers `GetReactionLimits` and `SetReactionLimits` (tag 19). `WelcomePage{generation, members[], tracks[], next?}` answers `ListWelcomePage` (tag 20). `ConnectionStats{sent_packets, lost_packets}` answers `GetConnectionStats` (tag 21). Both counters are cumulative for the current sending path. `PostingStatus{timeout_until?, reason, slow_mode_until?, server_time}` answers `GetPostingStatus` (tag 22). Times are Unix milliseconds. |
| `Error` | `request_id`, `code` (enum), `message`, `min_version?`, `max_version?`, `retry_after_ms?` | Codes: `UNAUTHENTICATED`, `FORBIDDEN`, `NOT_FOUND`, `INVALID`, `RATE_LIMITED`, `CONFLICT`, `BANNED`, `INTERNAL`, `PROTOCOL_VERSION`, `MESSAGE_REACTION_LIMIT` (10) and `MEMBER_REACTION_LIMIT` (11) (section 7, Reactions), and `PIN_LIMIT` (14) (section 7, Pinned messages). `retry_after_ms` is set on every `RATE_LIMITED`: the wait, rounded up, before the same request can succeed |
| `Pong` | `sent_at`, `server_time` | |
| `ChannelCreated` / `ChannelUpdated` / `ChannelDeleted` | `Channel` | |
| `MemberJoined` / `MemberLeft` / `MemberUpdated` | `Member{user, roles, presence}` | `MemberJoined` when an account registers, before its `PresenceUpdated`; not sent to the new member. Also for a bot: on `CreateBot`, and on the first sign-in (HTTPS or QUIC) of a bot the operator CLI created while the server ran, as the CLI writes from another process. `MemberLeft` is reserved: no server path disables or removes an account, and a banned account stays in the member list |
| `PresenceUpdated` | `user_id`, `status`, `activity`, `game_since_ms?` | `game_since_ms`: `activity` is the name of a game that the member's computer found, and when it started |
| `VoiceStateUpdated` | `user_id`, `conn_id`, `channel_id?`, `self_mute`, `self_deaf`, `server_mute` | |
| `TrackAdded` | `track_id`, `user_id`, `conn_id`, `kind` (AUDIO/VIDEO/SCREEN), `codec{name, sample_rate, channels}`, `channel_id`, `renditions[]`, `app_audio` | Mapping for datagram demux; a video track's renditions (tag 7) with their size, frame rate and codec |
| `TrackRemoved` | `track_id` | |
| `MessageCreated` / `MessageUpdated` / `MessageDeleted` | `Message`, `nonce?`, `followed` | `Message` includes author, content, `emoji_refs[]` (tag 14, see Custom emoji), reply, attachments, mentions, `link_previews[]` (may arrive later via `MessageUpdated`), `card[]` (tag 16, see [Cards](#cards)), `topic` and `group` (tags 18 and 19, see [Groups and topics](#groups-and-topics)), and for a webhook post `webhook_id` and `webhook_name` instead of an author. `test` (tag 17) marks a post sent from the webhook settings. `Message.reactions` (tag 13) is filled in history and search only, never in these events |
| `TypingStarted` | `channel_id`, `user_id` | |
| `ReadStateUpdated` | `channel_id`, `last_read_message_id`, `mention_count`, `unread_count` | Sent to every connection of the user with the stored cursor and its counts. Ignore one older than the cursor held: two marks at once can arrive in either order. `unread_count` is for DMs and group DMs ([DM unread counts](#dm-unread-counts)) |
| `TopicFollowChanged` | `topic_id`, `followed` | To the member's own other connections only, so their devices agree (tag 44) |
| `AppUpdate` | `watch_id`, `reset`, `more`, `round?`, `manager?`, `lists[]` | To the connection that watches only: what its member may see of an app, or what changed in that (tag 45) |
| `AppWatchEnded` | `watch_id` | The app is gone, or this member can't use it any more (tag 46) |
| `AppsUpdated` | `apps[]` | To connections that sent `WatchApps`: every app this member may know about, whole each time (tag 47) |
| `RoleCreated` / `RoleUpdated` / `RoleDeleted` | `Role` | |
| `MemberRolesUpdated` | `user_id`, `role_ids[]` | |
| `InviteCreated` / `InviteRevoked` | `Invite` | admins only |
| `Kicked` / `Banned` | `reason`, `expires_at?` | sent then connection closed |
| `RequestKeyframe` | `track_id`, `rendition` | Private relay to publisher, at most once per 500 ms per track and rendition |
| `SubscriberHint` | `track_id`, `max_height`, `max_fps`, `viewer_count` | Private aggregate to publisher; server never transcodes |
| `SubscriberStats` | `track_id`, `media_id`, `revision`, `full_probes`, `renditions[]{index, subscribers, congested, resets, max_backlog_ms, bytes}` | Private per-rendition delivery report to the publisher, once per second and immediately when demand changes (tag 33) |
| `MemberTimeoutChanged` | `user_id` | The affected member and authorized moderators refetch the status. Clients also check after reconnect and calculate expiry from server time. |
| `ServerNotice` | `text` | shutdown warnings etc. |
| `SessionRevoked` | `reason`, `cause` | This connection's session was ended elsewhere (logout, revoke, removed device, operator); sent, then closed with code 6. `cause` says when an administrator removed the device or deleted the account. Do not reconnect with the token |
| `EmojiCreated` / `EmojiDeleted` | `CustomEmoji{id, name, attachment_id, created_by, created_at, mime, size, width, height, animated}`, `revision`, `previous_revision` | A custom emoji was added or removed, with the set's new marker and the one before it. To every connection and bot event stream (tags 34 and 35) |
| `EmojiLimitsChanged` | `limits`, `ceilings` (`EmojiLimits{image_bytes, frames, emoji, adds_per_10_minutes}`), `revision`, `previous_revision` | A `SetEmojiLimits` changed the limits in force, with the set's new marker and the one before it. To every connection and bot event stream (tag 36) |
| `ReactionAdded` / `ReactionRemoved` | `message_id`, `channel_id`, `user_id`, `emoji`, `count` | A member added or took back a reaction; `count` is that emoji's count on the message after the change. Only to sessions and bot streams that can see the channel, the actor's own included (tags 37 and 38) |
| `MessagePinned` / `MessageUnpinned` | `message_id`, `channel_id` | A message was pinned or unpinned. Only to sessions that can see the channel, the actor's own included (tags 48 and 49) |
| `ServerSettingsChanged` | `name`, `has_public_icon`, `profile_sync`, `change?` | Current public identity and sync availability after a profile save (tag 39). See [Live settings](#live-settings) |
| `ReactionLimitsChanged` | `settings: ReactionSettings` | Current limits, ceilings and revision after a limits save (tag 40). See [Live settings](#live-settings) |
| `Empty` | No fields | On `welcome_page_changed`, refetch the member’s [Welcome page](#welcome-page) after publish or reset (tag 41) |

`Welcome.conn_id` (bytes, tag 5) is the receiving connection's 16-byte id: the
`conn_id` on its own `VoiceState` and tracks. A user may be signed in on several
devices, each its own connection, but holds one voice seat: `JoinVoice` on one
connection first removes the user's seat on any other. Clients find their own
seat and audio track by `conn_id`, never by user id. A resume that restores a
leased voice seat keeps the old id; any other Hello gets a new one. After a
reconnect, a client rejoins voice only if no connection of its user holds a
seat, so a device that lost the seat to another does not take it back. Track
ids are unique only within one server run and start again from 1 after a
restart, so receivers key per-sender state by track id and `conn_id`. Servers
that predate the field send it empty; clients then match their user instead.

`Channel.effective_permissions` (optional uint64, tag 12) contains permissions
resolved for the receiving user, including channel overrides. An absent field
means unknown, not an empty permission set. Welcome and channel events include
it. After role, grant, override, or channel changes, the server diffs each
session's visible channel view: `ChannelCreated` grants visibility,
`ChannelUpdated` refreshes metadata/permissions, and `ChannelDeleted` also
means visibility was revoked. Clients discard that channel's cached content.
Shared command acknowledgements may omit personalized permission bits.

Servers supporting `invite-only-rooms` send `Channel.invite_only` (tag 14) in authorized views. An individual grant triggers the normal personalized channel diff. Revocation also rechecks active voice seats. Room and server administrators have implicit admission. A room manager can read individual invitations and administrative admissions using authenticated `GET /api/v1/channels/{channel_id}/room-access`.

Servers supporting `room-administration` include the recipient’s `Channel.can_manage_room` (bool, tag 13) in their channel view. It defaults to false on older servers. Changing a room appointment refreshes the affected sessions. Delegates can update room settings, delete that room and change its text or voice access bits for eligible roles. Moving rooms, editing categories and appointing other admins require server-wide channel management. Server-wide managers can list explicit appointments with authenticated `GET /api/v1/channels/{channel_id}/admins`. Room admins can read their room’s `/overrides`.
`TrackAdded` and `VoiceStateUpdated` reach only sessions that may view the
named channel; `TrackRemoved` carries only the opaque track id. A
`VoiceStateUpdated` without a channel (a leave) reaches only sessions that were
told that connection was in a channel and still have that channel, and always
the connection that left. The actor's own command reply is
filtered the same way. A member who loses `VIEW_CHANNEL` or `CONNECT` is removed
from voice with the usual leave events.

### Paged sign-in

A member client that can merge pages with events sets `Hello.paged_welcome`.
Only the presence of `Welcome.paging` selects this mode. An older server
ignores the offer. Without selection, use the legacy snapshot and never send
`ListWelcomePage`. Bots and clients that omit the flag or set it to false
keep the legacy exchange, including its [size limit](#direct-messages-and-the-welcome-size).
The protocol version and the 1 MiB frame limit stay the same.

The initial reply still carries identity, session and connection details,
server information, the caller's membership, grants and presence, all roles,
visible channels with effective permissions, all visible voice seats and
audio tracks, read states, the first DM page and the emoji revision.
The read states and event subscription share the usual [delivery boundary](#delivery).
The client can resume audio immediately.

Use the opaque 16-byte `generation` with either `member_cursor` or the
optional `track_cursor` from `Welcome.paging`. Send `ListWelcomePage` on
the same connection. Match the Ack by request id and check its generation.
Use `WelcomePage.next` to continue the same sequence. A missing `next`
ends that sequence, even for an empty page. Fetch video first when in a call.

- Roster pages omit the caller and return up to 128 members in increasing
  user id order, including presence and grants.
- Track pages return currently visible video and screen tracks in increasing
  track id order. The server checks room access again before writing the reply.
- The whole encoded page envelope, including the Ack and any next cursor,
  fits 128 KiB. The server halves a batch until it fits and advances only
  through that batch. A single entry too large to send yields `INVALID`.

The generation identifies one sign-in. Each request reads current state.
Between requests the server retains the cursor positions and deadline.
It releases the read transaction and event bus lock. Keep receiving events and
sending heartbeats during paging. Merge by user id and track id. For each
field changed by an event since `Welcome`, keep the event value even when
the page arrives later. Preserve removals until paging ends, including
departed members, revoked grants, removed tracks and hidden channels.
Ignore tracks without known viewing rights. Pages never change read counts.

Every page requires an active session for the same enabled, unbanned account.
Failed authorization invalidates both cursors and returns `UNAUTHENTICATED`.
A kick or session termination can close the stream. Stop both sequences on
disconnect or sign-out and discard replies from the old connection.
Each cursor works once. Both sequences expire five minutes after sign-in,
even if requests continue. A reused, expired, foreign or unknown cursor or
generation yields `CONFLICT`. Restart with a fresh `Hello` on a new connection
and replace the partial state. Even a resume that restores the same voice
seat gets a fresh generation. A transient database error or rate limit
leaves the cursor available for retry.

The [Rust client](tasks/T-141-paged-welcome-client.md) offers paging on
member sign-in and resume. It runs one page request at a time, video first,
alongside live events, commands and history recovery. It retries explicit
`RATE_LIMITED` and `INTERNAL` replies up to three times, honoring the
server's retry delay. A page timeout after 30 seconds or a generation
mismatch starts a fresh connection. The client never replays a cursor
whose reply may have been lost. Bots and standalone CLI connections that
omit the offer keep the legacy size limit.

### Direct messages and the Welcome size

`Snapshot.direct_messages` holds at most the 100 most recently active
conversations (by newest message, else creation). When there are more,
`Snapshot.direct_messages_next` (tag 8) is an opaque cursor; `ListDms` with it
returns the next page of at most 100, newest first, with the caller's read
states for those conversations, and `DmPage.next` while more remain.
`Snapshot.older_dm_unread` (tag 10) and `DmPage.older_dm_unread` (tag 4)
count incoming unread messages in older conversations beyond the cursor.
Stop counting at 100 for the **99+** badge. Replace this subtotal on each
page and add the loaded conversations’ counts. Frame size trimming moves
the discarded rows’ counts into that subtotal. If another device reads an
unloaded conversation or a live event brings an older thread into view,
the client invalidates a potentially stale subtotal. Loading one additional
page refreshes the subtotal without opening the thread or marking it read.
`Snapshot.read_states` covers guild channels and the DMs included, every
included DM with a read state (an empty `last_read_message_id` when never
read). If a `Welcome` would exceed one frame, the server repeatedly halves
the DM page and removes the corresponding read states. A cursor remains even
when no DMs fit. If the envelope still exceeds 1 MiB, the server replies with
`INVALID`. Visible screen tracks and member grants can cause this
[legacy refusal](tasks/T-139-welcome-size-coverage.md#measurements).
A conversation the session was
not sent is announced with `ChannelCreated` before the first event in it.

DM channel events reach only that conversation's members: a member sees
`ChannelCreated` the first time and `ChannelUpdated` after; a session that
knew the conversation and is no longer in it sees `ChannelDeleted`. The diff
after role, grant, override and guild channel changes covers guild channels
only and runs at most once per 100 ms per session for a burst. Changes to a DM
reach every session in the order they were saved, the session that made one
included, after the reply to its command. A guild channel
the session was not sent yet does not wait for that: `ChannelCreated` comes
before the first event in it.

After the `ChannelCreated` of a voice room come a `TrackAdded` for each voice
and screen share in it and a `VoiceStateUpdated` for each member, as in a
`Welcome`. They show the room as it is then: what happened before is not sent
as news afterwards. They leave out the receiver's own seat, whose events
follow the command that made it. The same list is sent, without a new
`ChannelCreated`, when access was gone so briefly that the client kept the
room but missed someone's arrival, or was sent a `Welcome` that lists the room
without the people in it.

### Delivery

Each session's control frames are delivered in order or not at all. A
session that cannot keep up (the event bus 1024 events ahead of it, frames
addressed to it backed up for 10 s, or one write stalled for 10 s) gets
`ServerNotice` and the connection closes with code 2; the client reconnects
and resyncs from `Welcome`. A newer `SubscriberHint`, `SubscriberStats` or
`RequestKeyframe` (per rendition) for a track replaces one not yet sent. A command that waits on the database
does not stop delivery of events.

The `Welcome` and the events after it do not overlap for new messages: a
message counted in a `Snapshot.read_states` `mention_count` or `unread_count`
is never sent after the `Welcome` as `MessageCreated`, and every later message
is. A client adds the mentions and DM messages it receives to the snapshot's
counts. The server subscribes
the session to its event bus at the snapshot's read point, while no message
is between its commit and its publish.

`VoiceStateUpdated`, `TrackAdded`, `TrackRemoved` and `PresenceUpdated` reach
every session in the order the changes happened, the session that caused one
included. That session gets the reply to its command first. A `Welcome` shows
the voice rooms as of one change, and only later changes follow it.
`MoveUser` and `ServerMuteUser` write their audit entry first and are refused
with `INTERNAL`, changing nothing, when it cannot be written. If only the final
commit of that entry fails, the change stands and is announced, the moderator
gets `INTERNAL`, and the server log records the action.

### Limits

Quotas and input limits are listed in [`docs/security.md`](../security.md)
sections 6 and 7. The ones a client must handle:

- A rejected `Hello` because of a quota is `RATE_LIMITED` with
  `retry_after_ms`, and the connection closes. Reconnect after the wait
  (section 1.2 lists which `Hello` errors are retryable).
- Commands other than `Ping` share a per-account budget (burst 100, then 20
  per second). `SendMessage` and `Typing` have tighter quotas of their own.
  `Ping` is never rate limited. `AddReaction` and `RemoveReaction` share
  a quota of their own (burst 20, then 5 per second), on top of the budget.
- The server answers every first Initial with a QUIC Retry (address
  validation); `quinn` clients follow it transparently. Then at most 32
  connections per address (IPv6: per /64), pending handshakes
  included. Further handshakes are refused.
- Names (display, channel, group DM, role, webhook) are trimmed and stored in
  NFC; hidden characters are `INVALID`: Unicode categories Cc, Cf, Zl, Zp,
  Co, Cn and every default-ignorable code point, except U+200D and
  U+FE0E/U+FE0F, which emoji need. Topics are at most
  1024 characters. A message carries at most 10 attachments, each once.
  Changing the display name needs `CHANGE_NICKNAME`.

## 4. Media datagrams (audio)

```
byte 0   : vv kk ffff   v=version(2 bits, =0) k=kind(2 bits: 0=voice, 2=app audio) f=flags
                        voice flags: bit0 TALK_START, bit1 TALK_END, bits2–3 reserved
                        app audio flags: all reserved, zero
varint   : track_id (server-assigned per (connection, kind); canonical unsigned LEB128, 1–3 bytes)
u16 BE   : seq (wraps)
u32 BE   : timestamp in 48 kHz samples (wraps)
payload  : one Opus packet (may contain DRED extension; ≤ 1150 bytes)
```

- Track ids use the shortest unsigned LEB128 representation (7 data bits
  per byte, high bit indicates continuation), range `0..=0x1f_ffff`.
  This is not QUIC's 1/2/4/8-byte varint. Overlong encodings, a fourth byte,
  nonzero versions, non-audio datagram kinds, and reserved flags are rejected.

### 4.1 Microphone (kind 0)

- Client sends only while gated open (PTT/VAD). `TALK_START` on the first
  packet of a burst, `TALK_END` on the last (encoder flushed). Receivers derive
  speaking indicators from these plus a 200 ms arrival timeout.
- The server validates that `track_id` belongs to the sending connection and
  that the sender has `speak` and is not server-muted, then forwards the
  datagram **unchanged** to every other member of the sender's voice channel
  that is not self-deafened.
- Receivers keep one jitter buffer + decoder per `track_id`. Unknown
  `track_id`s are buffered for 500 ms awaiting `TrackAdded`, then dropped.
- Encoder profiles (chosen by channel `VoiceSettings`):

| Profile | Application | Bitrate | Channels | FEC | Frame |
|---|---|---|---|---|---|
| `voice` (default) | VOIP | 80 kb/s (range 48–96) | 1 | on, expected loss 5 % | 20 ms |
| `music` | AUDIO | 128 kb/s (range 96–192) | 2 | on | 20 ms |
| `low_latency` | RESTRICTED_LOWDELAY | 64 kb/s | 1 | on | 10 ms |

Decoder: complexity 10, Deep PLC always on; DRED decode on if the build has
it; BWE off (voice profile is already fullband).

Bitrates are decimal (80 kb/s = 80_000 bit/s). Expected loss is set only
where the table states a percent. Why these profiles, and what the encoder
must leave off, is in [`docs/design/voice.md`](../design/voice.md).

### 4.2 Screen-share audio (kind 2)

`StartStream.app_audio` (tag 4) opts one SCREEN publication into a stereo
Opus companion. `Track` and `TrackAdded` mirror this bit (tag 8). It describes
the current source, even during silence. No process identifier,
application name or audio-selection preference crosses the wire. VIDEO and
microphone tracks cannot carry it.

- Use the screen media ID with a separate sequence counter for sound. Send one
  nonempty Opus packet each 20 ms on the shared 48 kHz timeline, using the
  music profile regardless of channel settings. Mark the first sample of
  each packet. Both video renditions share the same audio.
- Validate connection ownership, current room and publication on every
  datagram. Require STREAM and SPEAK. A moderator mute silences app audio.
  Local mic mute, voice activation and push-to-talk only gate kind 0.
- Forward unchanged to current non-deafened subscribers. An unsubscribe
  (including a hidden player), departure, revoked access or publication stop
  cuts off delivery. Never send app audio through the room broadcast path.
- Budget app traffic independently of speech. Drop it under send-buffer
  pressure and skip late frames. The receiver queues at most six packets
  before its jitter buffer. Discard unknown, paused and stale packets
  before decode. App sound never contributes to speaking indicators.

## 5. Media streams (video, phase 5; defined now)

One QUIC unidirectional stream per *group* (keyframe + dependents). Stream
begins with the same header as a datagram with `kind=1 (video)` and an extra
big-endian `u32 group_id`; then a sequence of `u32 len | u32 timestamp | u8 flags | frame`.
The sender resets the previous group's stream when a new keyframe starts if
it hasn't finished. The server forwards each stream only to connections that
sent `SubscribeTrack` for that `track_id` and resets streams to a subscriber
whose send queue exceeds a budget (drop-oldest). Codec parameters are carried
in `TrackAdded.codec` (e.g. `avc1.64001f` + `description`).

T-070 makes this path available after authenticated Hello (`video-streams`
feature in Welcome). `StartStream` appends client envelope tag 39 and returns
`Ack.track_id` (tag 10); `StopStream` is tag 40. Private server events append
`RequestKeyframe` tag 30 and `SubscriberHint` tag 31. T-074 appends `SubscriberStats`
(server envelope tag 33) and new fields only. Existing tags are unchanged.

Control commands, quality feedback and viewer subscriptions use the stable
`track_id`. Video groups and share audio packets use `Track.media_id`
(tag 9, also on `TrackAdded`) in the common header's ID field. This starts
equal to the publication ID. Microphone packets still use their voice track ID.

`PauseStream` (client envelope tag 65) revokes a screen's current media ID,
resets outstanding groups and announces `media_id = 0`. Viewers immediately
discard queued sound, pictures and codec state and cover the surface. A
repeated pause is safe. A pause neither ends the voice call nor removes
subscribers. To resume, prepare a fresh decodable keyframe, then send
`StartStream` with the paused `update_track_id` and `resume = true` (tag 6).
The server checks ownership, room, permissions and metadata again, keeps
each viewer's preferences, allocates a fresh media ID and broadcasts the
new description. Both renditions and the audio flag may change. Sequence
and group counters restart. Reject delayed media from any previous ID.
No source identity crosses the wire. Stop or leave removes both IDs.

For a live quality change the publisher first verifies a decodable keyframe
from the replacement encoder. It sets `StartStream.update_track_id` to its
existing track. The server checks the current owner, room and permissions
and validates the announcement before changing metadata. The track kind,
app-audio flag, number of renditions and any low rendition must be unchanged.
The relay returns the same track ID and broadcasts `TrackAdded` for that ID
to refresh its description. Clients replace the description in place.
The next full group begins with the verified keyframe. Group IDs continue
on the same timeline. Viewer limits and the low session survive.

Frame `len` is the encoded payload length, excluding the nine-byte frame prefix,
range 1..=4 MiB. Timestamp is on the shared 48 kHz clock. Frame flag bit 0 means
keyframe; other bits are reserved. The first frame in a group must be a keyframe.
The byte-level client rejects invalid/truncated framing; the server treats the
body as opaque and bounds the whole group to 32 MiB instead of parsing a codec.
Sequence/group ids wrap. Senders use common-header flags zero for video.

Publication requires VIEW_CHANNEL + STREAM on the joined voice channel.
Codec name is 1–128 UTF-8 bytes, description at most 64 KiB; video sample_rate
and channels are zero. Audio and video share the monotonically allocated track
id space. A subscriber must be another member of that same voice channel with
VIEW_CHANNEL. At most 16 video subscriptions per connection. Self-deaf and
microphone mute govern audio, independently of video subscriptions.

Each publisher and each subscription retain at most two groups. A newer group
cancels the oldest; each viewer's worker additionally has an eight-chunk queue
(16 KiB chunks). Queue overflow resets that viewer's group without waiting or
stalling other viewers. A finished outgoing group remains cancellable until
QUIC acknowledges it. Reset/stop application code is 0x70. Unsubscribe, leave,
switch, disconnect, channel deletion, or permission revocation cancel affected
streams. A subscriber starts with the next group and may request a keyframe;
there is no GOP replay buffer. StopStream is idempotent cleanup, including after
permission loss.

The server accepts at most eight incoming group tasks per connection, allows
five seconds for a header/idle read and thirty seconds total per group. Senders
should open a new group at each keyframe and reset superseded unfinished groups.
`SubscribeTrack` sets initial limits and `SetPreferredQuality` updates an
existing subscription. Both accept height 0..=4320 and fps 0..=240.
Zero means unspecified. Both commands can set `prefer_full` to tolerate a
single persistent queue or reset. A second signal within two seconds moves
that viewer down. An explicit cap still applies immediately. The usual
quiet interval and probe apply to both automatic modes.

Admission requests a keyframe on the selected lane. Requests within 500 ms
coalesce. A new group satisfies the pending request, otherwise the relay
tries again after the cooldown if that lane is still needed. One receiver
owns the QUIC accept queue and reads up to 16 headers concurrently, with
one second per header. It checks connection generation, active route,
watch start and wrapping lane-local group order before delivery.

A `tile` has lower forwarding priority than a focused view. A
`SetPreferredQuality` containing a `PlaybackSample` only reports the last
local interval. It cannot change limits, priority, permissions or subscription
state. The viewer reports received bytes, groups, decoded pictures, successful
distinct submissions, late drops, queued frames and surface availability.
Audio settings stay local. The relay rejects samples from another route,
out-of-order sequences, unreasonable counts and intervals outside 0.5–2.5 s.
Feedback expires after three seconds. Two consecutive visible samples with
substantial decoding or scheduling pressure can reduce this subscription.
Reports do not represent physical display times.

Hints use the highest requested value per dimension,
or zero when any viewer leaves it unspecified, and include the viewer count.
Removing the last viewer reports count zero. These are adaptation hints to the
publisher, not promises that the server filters or re-encodes frames.

**Renditions (T-074).** A publisher may send a second, lower rendition of the
same pictures, for example 640×360 at 15 fps next to 1080p30. `StartStream`
announces them in `renditions` (full first, index 0, then index 1; each
1..=7680 × 1..=4320 at 1..=240 fps, the low one no larger than the full one,
an optional per-rendition `codec` with a description of at most 4 KiB);
`TrackAdded` and `Snapshot.tracks` carry
them. Empty means one rendition. Each rendition is its own run of groups with
its own `group_id` and `seq` counters. Bit 0 of a video stream header's
common flags marks rendition 1; it is clear for rendition 0. A header naming
a rendition the track did not announce is rejected. Older parsers already
accept bits 0–1 on video headers, so the wire stays version 0.

The server forwards one rendition to each subscriber that set
`SubscribeTrack.renditions`; others get rendition 0 only. It switches a
subscriber only when a new group of the target rendition begins, so the first
frame it forwards after a switch is a keyframe. Persistent link pressure
(300 ms of excess writes or a 60 ms RTT rise) sheds one allocation per
half-second, starting with probes and tiles. An individual queue failure
targets only that subscription. While a queue persists, the relay estimates
the connection's available video bitrate from delivered UDP bytes, reserving
20% or at least 160 kb/s for audio, control and overhead. The estimate gates
new probes for up to four seconds. Healthy, static content cannot permanently
lower the estimate. The relay limits queued writes to 350 ms
from enqueue. Reliable controls retain higher priority than video.

After a quiet period (4 s, doubling on failure to 16 s), or when lifting a
cap, the relay reserves one upgrade per receiving connection. A reservation
counts towards `full_probes` before the first full group arrives. It has a
four-second lifetime and an 8 MiB payload budget. The relay keeps low video
flowing and promotes at a subsequent full group at least one second later.
Failure cancels the probe and requests a new low keyframe.
When the full rendition exceeds a viewer's height or frame-rate limit,
the relay keeps that viewer on the low rendition. A hidden player can
unsubscribe and retain the choice locally. It includes the limits in
`SubscribeTrack` on resume so even the first group respects them. The per-subscriber
two-group budget applies per rendition.

A publisher accepts increasing `SubscriberStats.revision` values for its
current nonzero `media_id`. A probing viewer still counts as a low subscriber.
Encode full while full subscribers or probes exist, low while low subscribers
exist, and opted-in app sound while there is an audience. Demand never
overrides a privacy pause. Keep capture and source validation live while idle.
Start each returning lane with a keyframe and drop pre-wake sound. Each lane
has its own writer limited to six queued frames and 4 MiB including the frame
being written. Expiry at 200 ms or overflow resets that group and suppresses
dependent frames until an IDR. A single-encoder publication reduces bitrate
for sustained uplink pressure or when all full viewers are congested. Sustained
uplink pressure at the floor also reduces full cadence with gradual recovery.

## 6. REST (HTTPS, `Authorization: Bearer <session_token>`)

| Method | Path | Purpose |
|---|---|---|
| GET | `/join` | Public invitation page on ACME or operator-supplied TLS. The invitation stays in the tab for explicit opening or copying. |
| GET | `/api/v1/server` | Public identity, cert fingerprint, registration mode, `serverPasswordRequired`, capabilities, optional iconUrl |
| GET | `/api/v1/me/profile-devices` | Active devices on the profile session's own membership: key, client name, enrollment time, current |
| POST | `/api/v1/me/profile-devices/remove` | Remove another device of the membership by key, end its sessions and cancel outstanding recovery grants; repeating it for a revoked key changes nothing |
| GET / PUT | `/api/v1/server/settings` | MANAGE_SERVER profile: name, description, iconId, publicIcon, profileSync, registrationMode, revision and optional change and fieldChanges metadata in replies. Stale PUT returns 409 |
| GET / PUT | `/api/v1/server/welcome` | Signed-in member reads a filtered [Welcome page](#welcome-page). MANAGE_SERVER to publish or reset. A stale revision returns 409 |
| GET | `/api/v1/server/storage/period` | Effective upload period for the signed-in member. No administrator metadata. |
| GET | `/api/v1/server/storage` | Human managers with MANAGE_SERVER receive policy, revision, editor and usage. Private uploads contribute only to combined totals. |
| GET | `/api/v1/server/storage/files` | Manager only. Visible channel files ordered by largest or oldest, with offset and limit. |
| GET | `/api/v1/server/storage/breakdown` | Manager only. Group visible uploads by channel or member, with offset and limit. |
| POST | `/api/v1/server/storage/review` | Manager only. Preview a retention or cleanup change. Only age and size cleanup rules can explicitly include private uploads. Returns count, bytes, estimated savings and a review token. |
| POST | `/api/v1/server/storage/apply` | Manager only. Recheck the change and token under the writer lock. A different actor, policy revision or affected set invalidates the review. Return 409 and make no change. |
| POST | `/api/v1/pairing/owner` | Start, inspect, approve or cancel a five-minute request using the originating profile-device session |
| POST | `/api/v1/pairing/device` | Claim an invitation, collect its encrypted delivery or finish using the requesting computer’s credential |
| GET | `/api/v1/profile-sync/status` | 204 for an eligible enrolled device when the operator offers sync |
| GET / PUT / DELETE | `/api/v1/profile-sync/copy` | Read, conditionally replace or delete the signed-in member’s encrypted profile copy. Deletion requires an exact reviewed ETag in `If-Match`. |
| GET | `/api/v1/profile-sync/stats` | Names and ETags of the member’s encrypted [stats parts](../protocol/profile-identity.md#stats) |
| GET / PUT / DELETE | `/api/v1/profile-sync/stats/{part}` | Read, conditionally replace or delete one part. 413 when the member’s 8 MiB are used. |
| GET | `/api/v1/server/icon` | Public raster logo when the operator enables it and a valid icon exists. Otherwise 404 |
| POST | `/api/v1/server/icon` | MANAGE_SERVER raw raster upload, up to 2 MiB. Returns iconId for a later profile or Welcome PUT |
| GET | `/api/v1/channels/{id}/messages?before=<id>&limit=50` | History page before cursor, ascending ULID order. `after=<id>` instead returns the page after the cursor; `before` and `after` together are `400` |
| GET | `/api/v1/channels/{id}/messages/around/{message_id}?limit=` | Jump to message |
| GET | `/api/v1/channels/{channel_id}/messages/{message_id}/reaction-summaries?cursor=` | Continue a history or search result with more than 100 reaction groups |
| GET | `/api/v1/channels/{channel_id}/pins` | Every pinned message in the channel, newest pin first ([Pinned messages](#pinned-messages)) |
| GET | `/api/v1/search?q=&channel=&from=&before=&after=&has=&limit=` | Message search (FTS5, T-065), below |
| GET | `/api/v1/recent-channels` | [Recent chat on Welcome](../message-search.md#recent-chat-on-welcome) for up to two visible text channels |
| GET | `/api/v1/me/text-stats?from=&to=` | Session bearer. [Counts](notes/usage-stats.md#from-each-server) of the caller’s own messages, replies and reactions between two times in Unix milliseconds, at most 32 days apart, otherwise `400`. Never message text. `Cache-Control: no-store`. |
| GET | `/api/v1/me/photo` | Authenticated caller’s most recent photo revision, including a removal. Zero if no photo was ever published. |
| POST | `/api/v1/me/photo` | Authenticated square JPEG upload up to 512 px and 144 KiB. The server re-encodes without metadata and returns `{attachmentId}`. No signed link. Once published, members can read `photo.jpg` through the authenticated attachment route. |
| POST | `/api/v1/attachments` | multipart upload → `{attachment_id, url, mime, size, width?, height?}` |
| POST | `/api/v1/messages/{message_id}/thumbnail` | Session bearer. Body is the exact UTF-8 `LinkPreview.url` of a visible, current message card (16 KiB maximum). The optional `slot` query selects the primary image (0), additional images (1 and 2), author portrait (3) or site icon (4). If the primary image fails, the server tries other addresses the page gives for it. Set `alone=true` when the card shows only that image, so the page's additional images can stand in too. `size` is the room the app has, in screen pixels: `icon` (at most 64 × 64), `small` (at most 320 × 480), `medium` (640 × 960, the default), `large` (1040 × 1560) or `viewer` (1600 × 1200). Ask for `viewer` only when the reader opens the image. An image is never enlarged. Returns a static `image/jpeg`, or a lossless `image/webp` when the image is transparent in places, up to 512 KiB, or 1 MiB for `viewer`, with `Cache-Control: private, no-store`. Inaccessible messages, suppressed links and unavailable images return `404`. Never request `image_url` directly. |
| GET | `/api/v1/messages/{message_id}/card/pictures/{index}` | Session bearer. Picture number `index` (from 0, in reading order) of the card on a visible message, as a static picture under the same rules as a `medium` thumbnail. `404` when it can't be shown. Never request `CardPart.picture` directly. |
| POST | `/api/v1/gifs/search` | Session bearer. Plain UTF-8 query up to 100 characters. Blank requests featured GIFs. Returns a JSON array of up to 12 `{id,title}` results. The operator configures the provider with `SIDEBAND_GIFBOX_API_KEY`. |
| GET | `/api/v1/gifs/{variant}/{id}` | Session bearer. `preview` returns MP4 up to 2 MiB and `media` up to 5 MiB. The `x-sideband-gif-title` header contains the base64-encoded UTF-8 title. A withdrawn GIF returns `410`. When the provider limits this server, the answer is `429` with the provider's `Retry-After` (30 s if it gives none, at most 1 h). |
| GET | `/api/v1/attachments/{id}/{filename}` | Download (auth required, signed URL variant for previews). Also serves avatars (`User.avatar_attachment_id`) and the active server icon and Welcome cover to signed-in members. Never a custom emoji image (`404`) |
| POST | `/api/v1/apps/check` | Say whether an [app's file](notes/app-file.md) can be installed, and save nothing. `MANAGE_APPS`. The body is the file |
| POST | `/api/v1/apps/{app_id}/check` | The same for an update of this app |
| POST | `/api/v1/apps?roles=` | Install it for these role ids, with commas between them, or for everyone without `roles` → `201 {"id"}` |
| PUT | `/api/v1/apps/{app_id}/file?revision=` | Update the app → `204`. `409` when `revision` is old |
| GET | `/api/v1/apps/{app_id}/file` | The file as its author signed it, for those who can use the app or have `MANAGE_APPS`. `ETag` is its hash |
| POST | `/api/v1/emoji` | Add a custom emoji: multipart `name`, then `file`. A member bearer or a `Bot` token; `CREATE_EMOJI` → `EmojiCreated` JSON (section 7, Custom emoji) |
| GET | `/api/v1/emoji/images/{attachment_id}` | A custom emoji's image, to a member bearer or a `Bot` token; no signed links, no anonymous access |
| POST | `/api/v1/members/{member_id}/role-access` | A role manager posts `{roles: [roleId, …]}` to preview an assignment. A channel manager adds `proposed: {channel, roleId, allow, deny}` to preview only that room against the saved roles. The server includes the automatic role. The reply contains `server` and three maps keyed by visible text or voice channel ID. `current` and `channels` give saved and proposed access, with zero for a hidden room. `reasons` reports `inviteRequired`, `administrator` and the highest allow and deny per displayed permission in ascending precedence. All masks are decimal strings. Previews never write. |
| GET | `/api/v1/channels/{channel_id}/overrides` | A server channel manager or room administrator with VIEW_CHANNEL can read role overrides. Each row contains `roleId`, `allow` and `deny`. |
| GET | `/api/v1/channels/{channel_id}/admins` | A server channel manager who can manage this room can list its appointed administrators by user ID. |
| GET | `/api/v1/channels/{channel_id}/room-access` | A manager of an invite-only room can list the user IDs in its `invited` and `administrators` groups. |
| GET | `/api/v1/webhooks?before=&limit=` | Metadata and waiting groups; requires `MANAGE_SERVER` |
| POST | `/api/v1/webhooks/{id}/{token}` | Incoming webhook `{content, username?, card?, id?, topic?, group?}`; no bearer needed → `{id, changes?}`, `202` with `{waiting, postsAt, changes?}`, `{id?, repeated: true}`, or `400` with `{error, problems[]{at, problem}}` |
| POST | `/api/v1/webhooks/{webhook_id}/preview` | Checks a webhook post and posts nothing; requires `MANAGE_SERVER` → `{name, content, card, topic, group, changes}`, or the same `400` as a real post |
| POST | `/api/v1/webhooks/{webhook_id}/preview/pictures/{index}` | A picture in the post in the body, as a JPEG; requires `MANAGE_SERVER` |
| POST | `/api/v1/webhooks/{webhook_id}/test` | Posts once, marked as a test; requires `MANAGE_SERVER` → `{id, changes?}` |
| POST | `/api/v1/webhooks/{webhook_id}/groups/{group_id}/post` | Posts a waiting group now, without a body; requires `MANAGE_SERVER` → `{id}` |
| GET | `/api/v1/moderation/members?before=&q=` | KICK_MEMBERS or BAN_MEMBERS; 50-row member metadata/capability page, literal search up to 100 characters |
| GET | `/api/v1/moderation/bans?before=&q=` | BAN_MEMBERS; 50-row active ban metadata/capability page, expired/lifted bans omitted |
| GET | `/api/v1/moderation/devices?user=` | `ADMINISTRATOR`; `{devices: [{id, addedAt, lastUsedAt, connected}]}` for the active devices. No names, since the server has none |
| GET | `/api/v1/audit-log?before=&limit=&actor=&action=&since=&until=` | Requires `VIEW_AUDIT_LOG` |
| GET | `/api/v1/invites?before=&limit=` | Invite metadata: managers see all; creators see their own |
| POST | `/api/v1/channels/{id}/messages` | Bot API (`Authorization: Bot`): `SendMessage` JSON → `{messageId}` |
| PATCH / DELETE | `/api/v1/messages/{message_id}` | Bot API: `EditMessage` JSON, or delete → `204` |
| POST | `/api/v1/dms` | Bot API: `CreateDm` JSON → `{dmChannel}` |
| GET | `/api/v1/members?after=&limit=` | Bot API: `{members[], next?}`, by user id, at most 1000 |
| GET | `/api/v1/channels` | Bot API: `{channels[], directMessages[]}` the bot can see |
| GET | `/api/v1/events?prefix=` | Bot API: `text/event-stream` of `ServerEnvelope` JSON, `Welcome` first |
| GET | `/api/v1/emoji?cursor=&limit=` | Bot API: `ListEmoji` → `{emojiPage}`; `cursor` is the last page's `next` |
| DELETE | `/api/v1/emoji/{emoji_id}` | Bot API: `DeleteEmoji` → `204`; `CREATE_EMOJI` for the bot's own emoji, `MANAGE_EMOJI` for any, in its scopes and roles |
| PUT | `/api/v1/messages/{message_id}/reactions/{emoji}` | Bot API: `AddReaction` → `204`. `{emoji}` is the percent-encoded Unicode emoji, or `c:<id>` for an upload and `l:<id>` for an unresolved group (list/remove only) (section 7, Reactions) |
| DELETE | `/api/v1/messages/{message_id}/reactions/{emoji}` | Bot API: `RemoveReaction` of the bot's own reaction → `204` |
| GET | `/api/v1/messages/{message_id}/reactions/{emoji}?cursor=&limit=` | Bot API: `ListReactions` → `{reactionPage}`; `cursor` is the last page's `next` |
| GET | `/healthz` | internal listener only (`127.0.0.1:9101`) |
| GET | `/metrics` | internal listener only |
| GET | `/connections` | internal listener only: live connections for `ss-server conn list` |
| GET | `/.well-known/acme-challenge/{token}` | ACME HTTP-01 listener on TCP 80 only. It rejects `/join` and redirects other non-challenge paths to HTTPS. |

The bot routes take `Authorization: Bot <token>` and refuse a session bearer;
the other routes refuse a bot token, except the two custom emoji routes
(`POST /api/v1/emoji` and the image route), which take either, each under
its own scheme. Their bodies and replies are canonical
protobuf JSON (as below), generated from the `.proto` files by `pbjson`.
They are described in [`docs/bots.md`](../bots.md) and in section 7.

`scripts/check-protocol-doc.py` fails when this table and the axum routes in
`ss-server`, or the message tables in section 3 and the envelope `oneof`s,
name different things.

History JSON uses camelCase fields, base64 bytes, decimal strings for 64-bit
integers, and named protocol enums. Pages contain at most 100 messages (the
client requests 50). A message a webhook posted has no `author` and carries
`webhookId` and `webhookName` (`Message.webhook_id`/`webhook_name`, tags 11
and 12) instead. A message with reactions carries `reactions`, an array
of `{emoji: {unicode} | {customId: {id, name, legacy?}}, count, me?}` as
the reader sees them. A message with custom occurrences carries
`emojiRefs` in source order. A missing array is empty. History, search and
bot streams advertise `x-sideband-emoji-version: 2`. After a migration,
more than 100 groups can exist. Follow each hit or message's opaque
`nextReactions` cursor on the reaction-summaries route until absent.
Each page returns `reactions` and optional `nextReactions`. On HTTP 409 the
counts or membership changed. Fetch the original page again.

A history page is at most 1 MiB: when the messages asked
for would not fit, the server returns the ones nearest the cursor (the
newest for a page without one, the target's neighbours for `around`), at
least one, and sets the header `x-sideband-partial-page: 1`. A client then
does not take a short page for the end of the channel. The client sends the connected HTTPS bearer (section 1.1)
and verifies the certificate with the trust policy of the authenticated QUIC
session (section 1): the same leaf pin for a self-signed server, hostname and
CA chain for a public certificate. "Pinned HTTPS" below means this. It is the same session
token as on QUIC, with the same lifetimes (section 1.1); ending the session
makes the next request `401`. No redirects are followed.
The public listener terminates TLS itself with the same hot-reloaded leaf
certificate as QUIC, so one trust decision covers both transports. Plain HTTP on
the public port is refused; only the loopback health/metrics listener remains
unencrypted. ACME HTTP-01 uses TCP 80 for challenges and redirects other paths
to this HTTPS listener except `/join`. A [redirect can carry the original URL
fragment](https://www.rfc-editor.org/rfc/rfc9110.html#section-10.2.2), so
an invitation must start on the verified HTTPS origin.

Search takes a literal query `q` of 1 to 16 words and at most 256
characters, and optional filters: `channel` and `from` (author) are ULIDs,
`before` and `after` are Unix milliseconds (`after` must be earlier), `has` is
`link`, `file` or `image`, and `limit` is 1–100 (default 50). Only channels the
caller can see, and DMs they belong to, are searched, and each hit is checked
again after the query. Results are an array of `{id, channelId, authorId,
authorName, createdAt, excerpt}` with ULID strings and a decimal `createdAt`,
newest first, and `reactions` (in the history form) on a hit that has any.

A message with a card carries `card`, the list of parts in the same form its author wrote, such as
`[{"text": "Film night", "as": "title"}]`. The bot event stream uses that form too.

### Cards

A bot or webhook post can carry a card, shown instead of its `content`. The
[card format](notes/card-format.md) is the reference for authors. On the wire
it is a list of `CardPart`, top to bottom, and its protobuf JSON is the format
itself.

- The server checks a card before it stores it, and stores and sends only the
  result. A client never sees more than 50 parts, 2,000 characters, five
  buttons, four pictures or a row inside a row, and every `link` and `picture`
  is `https://` with an ASCII host.
- A member who sends a card gets `FORBIDDEN`. A bad card gets `INVALID` with
  the first problem in `message`.
- `content` is still required. Search, replies and notifications use it.
- A message with a card has no `link_previews`.
- A client that meets a part with none of the five names set shows that part's
  `fallback` as a paragraph. Without one, it shows `content` instead of the
  card.

The webhook settings preview a post with the checker a real post goes through.
The routes for it take a session and a webhook's ID, not its token, and
answer `404` for a revoked webhook. A test counts toward the webhook's limit
and is recorded as `webhook.test`. Its message carries `test`, which a post
can't set. The desktop never repeats a test: a lost answer or a `5xx` is shown
as one that may have been sent.

### Groups and topics

[Groups and topics](notes/groups-and-topics.md) is the reference for authors.

- `Message.group` is what a grouped post stands for: how many posts, the
  sender's words after the number, and up to 20 lines. `content` says the same
  in plain text.
- `Message.topic` is what members can follow. A topic belongs to one sender in
  one channel. A bot sets it with `SendMessage.topic`. A member who sends one
  gets `FORBIDDEN`, and in a DM it is ignored.
- Who is alerted is settled when the message is posted: the followers who can
  see the channel then. It counts in `mention_count` for them, also if they
  stop following later.
- `MessageCreated.followed` is true only in the copy that goes to a member who
  follows the topic. Nothing tells the sender, a manager or another member who
  follows what.
- Posts that wait are stored before the `202`. A group goes out and is removed
  in one transaction, so a restart neither loses nor repeats it.
- Posting a waiting group early is recorded as `webhook.post_now`.
- A webhook post's `id` is saved in the transaction that posts it or adds it to
  a group, so a failed post leaves it free. For 30 days a repeat posts nothing
  and returns the first message's `id`, or none if the first joined a group.
  This is the webhook's counterpart to `SendMessage.nonce`.
- A test goes out at once, alerts nobody and doesn't use up its `id`.
- A server with these commands has the feature `topics`.

### App data

[What an app remembers](notes/app-data.md) has the rules an author writes. The server keeps the
data and enforces them, and never runs the app.

- A device sends `WatchApp` with a `watch_id` it chose and gets `AppUpdate` with `reset`: everything
  its member may see in that round. After that come only the differences. `more` says that another
  part follows, so show nothing until the last. A large list takes several parts of about 512 KB.
- A device that reads slowly gets one update later, with everything that changed, instead of a queue of them.
- Without `round`, the watch follows the open round and starts over with `reset` when the next one
  starts. With it, the watch stays in that round, also when it closes.
- **Nothing tells that something is hidden.** A change this member may not know about sends no
  `AppUpdate`, and `AppListFacts` leaves out what they may not know.
- An entry's id is made by the device from 16 random bytes. `Id::generate` and other ids with the
  time in them are refused, because others see the id. Sending a `ChangeApp` again saves nothing
  twice if it adds something.
- `ChangeApp.round` is the round the member was looking at. Lists that belong to rounds need it.
- There is no message for what an entry was before, and nothing that says who has looked.
- An app the member can't use answers `NOT_FOUND`, like one that doesn't exist. Bots always get that.
  Someone in a timeout can watch and gets `FORBIDDEN` when they change something.
- A server with these commands has the feature `apps`.

### Installing apps

An app comes as [one file](notes/app-file.md), which is too large for a control frame. It goes over HTTPS,
and everything else about it is a command. All of it needs `MANAGE_APPS`, except using an app.

- `WatchApps` sends `AppsUpdated` at once, and again when that member's list is another one: an app came,
  changed or went, or the member's roles did. Each holds the whole list. Bots get `FORBIDDEN`.
- A member gets the apps they can use. `InstalledApp.settings` and the apps they can't use are there only for
  someone with `MANAGE_APPS`, with the removed ones and when those are deleted.
- A device gets the file by `file_hash`, and must check that the hash fits before it runs anything.
- `AppSettings.revision` goes up with each update and each change of who can use the app. Send the one that
  was on the screen, so two people don't undo each other's work.
- An update reaches everyone at once. Watches stay open, and `AppUpdate` brings entries that got new fields.
- A removed app answers like one that doesn't exist, except to the commands that bring it back or delete it.
  Its data stays for 7 days. The server deletes it when it starts or within an hour after that.
- A file that can't be used is a `400` with `{"error", "code", "app"}`. `code` is one of
  [these](notes/app-file.md#when-a-file-cant-be-used), and `app` is the ULID of the app here that it is about,
  or `null`. Over 4 MB is a `413`. One member can have 4 files on the way at once.

Webhook metadata pages are newest-first by ULID with an exclusive `before` cursor
and default limit 50 (allowed 1–100). Rows contain `id`, `channelId`, `name`,
`createdBy`, `createdAt`, nullable `revokedAt` and `waiting`, the groups that
haven't gone out yet as `{id, name, posts, postsAt}`. IDs are base64 and timestamps
are decimal strings. Tokens, token hashes and posting URLs are never included.
CreateWebhook still reveals its token only in the acknowledgement. The desktop
constructs the HTTPS posting URL from its connected server address and keeps it
only in the open creation panel. Metadata requests use pinned HTTPS,
a ten-second timeout and a 256 KiB response cap.

Audit pages are ordered by creation time and ID descending. The optional `before`
ULID is exclusive; an unknown cursor produces an empty page. The default limit is
50, at most 100 (zero returns an empty page). Optional `actor` (ULID) and `action`
(1–128 bytes) are exact matches. `since` is inclusive and `until` exclusive, both
Unix milliseconds; when both are present, `since` must be earlier. Filters combine
with AND before pagination. Response IDs are base64, `createdAt` is a decimal
string, and `details` is JSON data. The desktop requests 50 rows, caps responses at
1 MiB and uses a ten-second timeout over pinned HTTPS.

Invite pages are newest-first by ULID with a default limit of 50 (allowed 1–100).
`MANAGE_SERVER` grants all records; otherwise `CREATE_INVITES` grants only records
created by the caller. Records use protobuf-JSON identifiers/timestamps and include
creator, uses, optional maximum uses, creation/expiry/revocation timestamps. Neither
plaintext codes nor hashes are returned. A plaintext code is available only in the
successful `CreateInvite` control response; it is not recoverable from history.

Routes for a signed-in member share one sign-in check and one error shape,
`{"error": "…"}` with fixed text. `401` means no session bearer, an unknown,
expired or revoked session, or a disabled or banned account. When the server
cannot check, for example because its database fails, the answer is `500`,
never `401`: signing in again would not help. The custom emoji routes add a
`code` and `field` (section 7, Custom emoji). A body or query the route
cannot parse is a plain-text `4xx`.

Every public response carries `X-Content-Type-Options: nosniff`,
`X-Frame-Options: DENY`, `Referrer-Policy: no-referrer`, a
`default-src 'none'; frame-ancestors 'none'; sandbox` CSP, and
`Cache-Control: no-store` unless the route sets its own. A request over a
quota or a limit on open work is `429`, always with `Retry-After`
(seconds). Bodies are capped at 64 KiB
except uploads; webhook posts need `Content-Type: application/json` (`415`
otherwise). A request has 10 s to send its head and 30 s to finish (300 s for
attachment and app file transfers, including sending a download body). At most 64
connections per address; a connection idle for 60 s or open for 10 minutes is
closed, so clients must reconnect.

An upload form must send `channel_id` before `file` (`400` otherwise): upload
permission is checked before any file byte is read, and the file streams to
disk. Downloads stream from disk. One account may have 16 uploads and downloads
open at once; more get `429` with `Retry-After: 1`. Signed-URL downloads have
their own pool of 16 per signer, never per client address, separate from the
signer's own transfers, so a leaked URL cannot lock the uploader out. A download is cut
off 300 s after it starts even if the client has stopped reading, which frees
its slot. A deleted message's attachments return `404`, signed URLs included,
and their files are deleted by the next cleanup pass.

The upload reply's `url` carries `token=base64url(expiry ‖ signer ‖ mac)`:
big-endian Unix-millisecond expiry (8 bytes), the uploader's id (16), and
HMAC-SHA256 over attachment id ‖ signer ‖ expiry (32), keyed by
`data-dir/attachment.key`. It is opaque to clients and lives 10 minutes; tokens
issued before this layout stop verifying on upgrade.

### Upload storage

Under `/api/v1/server/storage`, `GET /period` returns only the effective
`period` to signed-in members. A null period means Forever. Otherwise
`value` is a positive integer and `unit` is `days`, `weeks`, `months` or
`years`. The manager overview includes the policy revision and `needsChoice`
for upgraded servers awaiting an explicit choice. A successful policy
save publishes an empty `upload_period_changed` event. Refresh the period
in a composer with pending files, or the authorized snapshot in Storage.

Send a [change](../../crates/ss-core/src/uploads.rs) to `POST /review`.
Retention takes the current revision and proposed period. Cleanup takes
a selection of up to 1,000 distinct IDs or a channel, member, age or size
rule. Only `olderThan` (strictly before `beforeMs` in UTC) and `largerThan`
(strictly over `bytes`) accept `serverWide: true`. This includes private
uploads in the count and byte totals without listing them.

The response includes a token and `usage`. The `bytes` total counts each
upload, `storedBytes` counts shared content once and `reclaimableBytes`
excludes anything another reference would retain. Send the same `change`
alongside the token to `POST /apply`. A conflict requires a new review.
Manual cleanup retires IDs at commit. A retention change wakes the expiry
worker. Both publish updated messages and revoke access to the retired IDs,
even when other uploads still use the same bytes.

## 7. Versioning

Until the first major release, build and upgrade the client and server
together from the same revision. Mixed builds may work incidentally.
Change both sides of the protocol in the same task. Reserve negotiation
for capabilities that can vary between supported peers.

`Hello.protocol_version = 2`. Both minimum and maximum are 2. Upgrade the
server and clients together when moving from v1. Version 1 clients would
resolve old messages by name and merge independent reaction groups. The protobuf package and
HTTP route prefix stay at v1. A mismatch returns `Error
PROTOCOL_VERSION` with `min`/`max`. Protobuf fields are only ever added; never
renumbered. Datagram header version bits allow one future header change.
Clients ignore unknown fields. The following behavior describes the
current implementation and carries no cross-version guarantee.

- [Paged sign-in](#paged-sign-in) requires both the client's
  `Hello.paged_welcome` offer and the server's `Welcome.paging` selection.
- A server event (request id 0) whose `msg` variant the client does not know
  decodes with no message. The client skips and counts it
  (`ClientControl::unknown_messages`). A reply in an unknown shape still ends
  its own request, with an error for that request only.
- An `Error` with request id 0 is an unsolicited notice, for example the
  `RATE_LIMITED` sent before a media rate-limit close. It reaches the
  application as `ClientEvent::ServerError` with its `retry_after_ms`; the
  connection stays up until the server closes it.
- Permission masks keep bits the client has no name for. The mirrored
  `Channel` and `Role` hold the raw mask; `State::permissions` returns only
  the known bits, so an unknown grant enables nothing.
- The server answers a command variant it does not know `INVALID`
  ("unsupported command") and keeps the connection.
- Video renditions (T-074) degrade both ways. A viewer declares support
  through `SubscribeTrack.renditions`. Without it the viewer only ever
  receives rendition 0. A publisher on a server that predates renditions
  gets no `SubscriberStats`, so it never encodes its low rendition.

### Role management compatibility

Servers advertise `role-management-v2` in Welcome server features for `MoveRole`
and explicit color clearing. Clients disable those additions on older servers.
Role moves and deletion compaction emit `RoleUpdated` for every changed position.
Override reads use the session bearer over pinned HTTPS (section 6).

### Voice room chat

A server advertising `voice-room-chat` in `Welcome.server_info.features`
accepts chat in channels of kind `VOICE`. The room's channel ID identifies
both the conversation and the audio destination. Chat uses the existing
message, typing, attachment, reaction, search and read-state operations.
There is no extra join command. History is persistent when the room empties.
Clients hide room chat when the server omits the feature.

The server checks `VIEW_CHANNEL` for reads and `SEND_MESSAGES` for
posting and typing. Files additionally require `ATTACH_FILES`. The same
room grants and invitation rules govern visibility in live events, history
and search. Neither `CONNECT` nor `SPEAK` is required to chat. Voice
rooms use guild read cursors and mention counts, like text channels.
Bot and webhook posts remain limited to their existing destinations.

### DM unread counts

Servers advertise `dm-unread-counts` in Welcome server features (#108). In
`Snapshot.read_states`, `DmPage.read_states` and `ReadStateUpdated`, a DM's or
group DM's `unread_count` is the number of its messages after the read cursor
that someone else wrote; deleted messages do not count. Every DM in a
`Welcome` or `DmPage` has a read state, with an empty `last_read_message_id`
if the user never marked it read. Guild channels report 0. A client adds one
for each later `MessageCreated` from someone else after the cursor, removes one
for each `MessageDeleted` of such a message, and takes `ReadStateUpdated`'s
count as it is. A conversation first announced by `ChannelCreated` starts at
0 if it has no messages; one announced with history has no count until a
`ReadStateUpdated` or the next `Welcome`. Older servers send no count, and
clients show only whether a DM is unread.

### Session commands

Servers advertise `sessions` in Welcome server features for `Logout`,
`ListSessions`, `RevokeSession`, `SessionRevoked` and close code 6. An older
server answers those commands `INVALID` ("unsupported command"); a client
that is signing out then only forgets the token locally.

### Bot accounts

Servers advertise `bots` in Welcome server features (T-080). A bot is a
`User` with kind `USER_KIND_BOT`, shown with a BOT tag. It has no profile
and no sessions: `Hello{bot_token}` signs it in, and `Welcome.resume_token`
echoes that token, which a client presents as `bot_token` again after a
drop. A bot token is never accepted as `session_token`, `resume_token` or a
`Bearer`, and a session token never as `bot_token` or `Bot`. A bot holds the
bits its roles grant that are also in its token's scopes, never `CONNECT`,
`SPEAK` or `STREAM` (`JoinVoice` is `FORBIDDEN`), and `ADMINISTRATOR` only
when both have it; every check and visibility filter applies this cap.

Revoking or replacing a token closes the QUIC connections that used it
(`SessionRevoked`, code 6) and ends its event streams with a
`sessionRevoked` event, at once; the operator CLI's changes are picked up
within 30 s (section 1.1). A stream request that signed in before a revoke
is refused (`401`) without a `welcome`. A kick or ban ends a bot's streams
at once with `kicked` or `banned`. `Logout`, `ListSessions` and
`RevokeSession` are `FORBIDDEN` for a bot. An event stream gets the events a QUIC session of
the bot would, with the same filters, and also the bot's own actions. It
ends after 9 minutes or when it falls behind the event bus, with a
`serverNotice` event, and the bot reconnects for a new `welcome`; events
between two streams are not replayed. Each bot spends a budget of 50
requests, then 5 a second, across both transports, and holds at most two
streams.

### Custom emoji

Servers advertise `custom-emoji` and `emoji-ids-v2` in Welcome server
features. The server retains plain `:name:` text. `Message.emoji_refs`
binds each eligible occurrence independently by `start_byte` and
`byte_len` in the trimmed UTF-8 body. An optional `emoji_id` identifies
a server-local upload. Render the exact source text when absent or
unavailable. An empty list is authoritative. Never resolve saved text
against the current owner of a name. Code spans, code blocks, links and
images have no bindings. Search excerpts and clipped previews stay text.

`SendMessage` and `EditMessage` can supply `emoji_bindings`. An omitted
wrapper lets the writer resolve text-only input, including bots and
webhooks. Text-only edits keep existing identities in occurrence order
and leave ambiguous duplicate matches literal. With an explicit wrapper,
unselected custom names stay literal. References must match the spelling,
byte ranges, order and eligibility of the submitted body. New selections
must identify active uploads. An edit may retain each deleted ID from the
previous body once per old occurrence. Explicit edits send `base_edited_at`
equal to the last edit time or zero for an unedited message. A stale edit
or selection returns `INVALID`. Retrying a committed send with its nonce
returns the same message ID.

The set does not travel in `Welcome`, whose size it would otherwise grow
without bound: `Snapshot.emoji_revision` is a 16-byte marker, random and
changed on every add and remove, and whenever the limits in force or the
operator's ceilings change: a `SetEmojiLimits` that changes a value, or a
start after the operator edited `config.toml` (never a counter, so a
restored backup cannot repeat one). A client whose stored copy has another marker pages
through `ListEmoji`; each `EmojiPage.revision` is the marker the page was
read at, and when it changes between pages the client starts again.
Each page also carries the limits in force and the operator's ceilings, so
the add flow can check an image before upload.

Every later change comes as an event that carries the new marker
(`revision`) and the marker just before the change (`previous_revision`):
`EmojiCreated`, `EmojiDeleted`, and `EmojiLimitsChanged` with the new limits
and the ceilings when a `SetEmojiLimits` changes a value. A client applies
an event only when its `previous_revision` is the marker it holds, then
holds the event's `revision`. Any other `previous_revision` means it missed
a change (a dropped event, a limits change it did not see, events out of
order), so it pages through `ListEmoji` again instead; events that arrive
during that fetch are checked the same way against the marker it ends with.
A client never adopts a marker from an event it did not chain, so it cannot
skip the fetch on reconnect while holding stale emoji or limits. A change of
the ceilings takes a restart, which ends every connection, and the next
`Snapshot.emoji_revision` differs. `SetEmojiLimits` stores only the values
it names.

`POST /api/v1/emoji` is one multipart request of exactly two fields: a
`name` field, then a `file` field. A first field that is not `name` is
refused without its body being read. It takes `Authorization: Bearer
<session>` or `Authorization: Bot <token>`. `CREATE_EMOJI`, the name, the
30-day hold on removed names (`MANAGE_EMOJI` may reuse one), the per-server
count, the per-member add rate and the 16 open transfers it shares with
attachments are checked first, before any image byte is read; only an add
that passes them all spends the upload rate it shares with attachments.
The image then streams to disk, capped by the current image limit; the
limit holds for the stored file too, which removing metadata can grow by a
few bytes (`image_too_large`). It is checked without decoding: PNG, JPEG or GIF by content; at most 128 pixels on
each side and at least 32 on the longer side, as shown after its EXIF
orientation; a GIF with at most the frame limit; no animated PNG; a PNG with
image data; the file ending exactly at its end marker, with nothing after it
(see `crates/ss-server/src/emoji/image.rs`).

Emoji images are not stored byte for byte as uploaded. Every member sees and
can download them, so the server removes the metadata that could expose
personal information and keeps everything that changes how the image looks,
for every client and bot alike. Pixel data is never decoded or re-encoded:
chunks, segments and blocks are dropped, kept whole, or rewritten without
the parts that do not affect how the image looks, so the stored file
decodes to the same pixels, orientation, colours and animation as the
upload.

- Removed: in a JPEG, all of EXIF except the orientation (location, make,
  model and serial numbers, lens, dates and times, software, artist,
  copyright, user comments, maker notes and the `IFD1` thumbnail, which can
  show the uncropped original), XMP, IPTC and Photoshop `APP13`, FlashPix,
  MPF and every other `APPn` segment not kept, `COM` comments, a JFIF
  thumbnail and JFXX thumbnails. In a PNG, `tEXt`, `zTXt`, `iTXt`, `tIME`,
  all of `eXIf` except the orientation, and private or unknown ancillary
  chunks, and an `iCCP` or `eXIf` with a bad CRC or a `tRNS` in an image
  with an alpha channel, which decoders ignore. In a GIF, comment
  extensions, plain text extensions (no decoder
  the apps use draws them, so they are a hidden text field), application
  extensions other than looping, and unknown extensions.
- Kept: in a JPEG, the orientation, the first JFIF header with its density,
  a matrix colour profile (below), the `APP14` Adobe segment, and the frame, table,
  `DNL`, restart and scan segments. In a PNG, `IHDR`, `PLTE`, `IDAT`,
  `IEND`, `tRNS`, `gAMA`, `cHRM`, `sRGB`, `iCCP`, `sBIT`, `cICP`, `mDCv`,
  `cLLi`, `pHYs`, `bKGD` and the orientation. In a GIF, the header, logical
  screen, colour tables, frames, graphic control extensions and the
  `NETSCAPE2.0` and `ANIMEXTS1.0` looping extensions.
- Each kept block must have the length its own structure gives it, or the
  file is refused as malformed (`image_unreadable`): in a PNG, `gAMA` 4
  bytes, `cHRM` 32, `sRGB` 1, `cICP` 4, `mDCv` 24, `cLLi` 8, `pHYs` 9,
  `PLTE` 3 to 768 in steps of 3 and only in a colour or palette image,
  `tRNS`, `sBIT` and `bKGD` the length their colour type gives (a palette's
  `tRNS` at most one byte per entry); in a JPEG, `DQT` and `DHT` exactly the
  tables their fields announce, `DRI` and `DNL` 2 bytes, the frame and scan
  headers exactly their components; in a GIF, a graphic control extension of
  one 4-byte sub-block. Two blocks are cut back to what decoders read
  instead: the Adobe segment to its 12 bytes (one shorter is dropped), and a
  looping extension to the one 3-byte sub-block holding its loop count (one
  without a count is dropped).
- Kept blocks may not repeat to carry data: a second PNG chunk of a kept
  kind other than `IDAT` (the PNG specification allows one), a second Adobe
  segment or a second looping extension is dropped when it says the same
  and refused when it differs, since decoders disagree on which they
  honour; of several graphic control extensions before a frame only the
  last, which decoders apply, is written, just before the frame, and one
  after the last frame is dropped. A looping extension where decoders
  could read different loop counts (WebKit takes the last sub-block whose
  first byte has 1 in its low three bits, the `gif` crate one whose first
  byte is 1) is refused. An application extension with an empty identifier
  block ends there, as decoders read it, and is dropped.
- A colour profile (`iCCP` with a good CRC, or the `ICC_PROFILE` `APP2`
  segments of a JPEG, reassembled across segments) is kept only when a few
  simple tags describe it whole: a display, input or colour space profile,
  version 2 or 4, RGB through a colourant matrix and three tone curves or
  grey through one tone curve, to the XYZ connection space. It is rewritten
  from those tags alone: the white and black point, colourants and
  luminance (one `XYZ ` number each), chromatic adaptation (an `sf32`
  matrix), `cicp`, and the tone curves (a `curv` of at most 4096 points or
  a `para`), each of exactly its type's length with its reserved bytes
  zeroed, plus a fixed neutral description and copyright. Of the header
  only the version, device class, colour and connection spaces and the
  rendering intent (0 to 3) are kept and the illuminant set to D50; the
  preferred CMM, platform, flags, date, device manufacturer, model and
  attributes, creator, profile ID and reserved bytes are zero. Every other
  tag goes: lookup tables (`A2B`/`B2A`/`D2B`/`B2D`, whose contents could
  carry anything), device and measurement descriptions, calibration date,
  viewing conditions, private and unknown tags. A matrix profile converts
  the same after this. A profile with lookup tables beside its matrix keeps
  the matrix and loses the tables, so a CMM that preferred the tables
  converts by the matrix. A profile without a complete matrix (tables only,
  CMYK, Lab, a device link, a curve past 4096 points) is removed and the
  image stored without it, so it shows in default colours; the upload is
  not refused. A PNG profile's name becomes `ICC profile`. A profile that
  cannot be read (bad size, signature or tag table, a kept tag of another
  type or shorter than its type, a kept tag given twice with different
  data, a kept tag whose data overlaps any other tag's except another kept
  tag's whole, a missing, repeated or misnumbered JPEG segment, more than
  1 MiB inflated or reassembled) refuses the file; one after the image data
  is dropped, as decoders ignore it there.
- An orientation other than the default is written as a minimal EXIF block
  holding one `IFD0` entry, Orientation, and nothing else, where the
  original EXIF stood (an `APP1` segment, or an `eXIf` chunk with its CRC).
  The orientation is read as decoders read it: the first EXIF segment before
  the first scan in a JPEG, an `eXIf` chunk with a good CRC before the image
  data in a PNG. EXIF that cannot be read is dropped and the orientation
  taken as absent. The listed width and height are as shown: swapped when
  the orientation turns the image a quarter turn.

The stored size, SHA-256 and ETag are those of the file after this.

Refused as unreadable, because the size, end or orientation cannot be
established or the server cannot measure the file: an unknown critical PNG
chunk or a second `IHDR`; a JPEG with no frame header or more than one, a
scan before it, a second `SOI`, a restart marker outside a scan, a frame
other than baseline, extended or progressive Huffman with 8-bit samples
(lossless, differential, arithmetic and its `DAC`, hierarchical `DHP` and
`EXP`, `JPG` and `JPGn`, 12-bit), a reserved marker, or no scan; a JPEG or
PNG with two EXIF blocks that disagree on the orientation; a kept block of
the wrong length or a colour profile that cannot be read, as above. A JPEG
frame header with a height of 0, left to a later `DNL`, is refused as
`image_dimensions`: its size cannot be checked before the scan.

The permission, name, hold and count are checked again before the emoji is
stored. The add counts against the daily upload quota. The answer is
`EmojiCreated` as JSON, with `revision` and `previousRevision`. Every refusal the route makes is `{"error", "code",
"field"}`, with `field` `null` when no one field is at fault, and a `429`
carries `Retry-After` in seconds. The listener's own limits in front of
every route, the per-address request rate (`429`) and the request deadline
(`408`), answer `{"error"}` without a code, as everywhere:

| Status | `code` | `field` | When |
|---|---|---|---|
| 400 | `upload_invalid` | `null` | Not `multipart/form-data`, or a broken or unterminated body |
| 400 | `name_missing` | `name` | No field at all |
| 400 | `field_order` | `name` | The first field is not `name` |
| 400 | `field_order` | `file` | The second field is not `file` |
| 400 | `file_missing` | `file` | Nothing after the name |
| 400 | `field_unexpected` | `null` | A field after the file |
| 400 | `name_length`, `name_invalid`, `name_reserved`, `name_built_in` | `name` | The name rules |
| 409 | `name_taken`, `name_held` | `name` | Another emoji has the name, or it is held |
| 409 | `emoji_limit_reached` | `null` | The server is at its emoji count |
| 401 | `unauthorized` | `null` | No credential, or an unknown, expired or revoked session or token, or a banned or disabled account |
| 403 | `forbidden` | `null` | No `CREATE_EMOJI`, also when it is lost while the image streams |
| 413 | `image_too_large` | `file` | Over the image limit as uploaded or as stored, or a body over the route's cap |
| 415 | `image_type`, `image_animated_png` | `file` | Not PNG, JPEG or GIF; an animated PNG |
| 400 | `image_dimensions`, `image_frames`, `image_unreadable` | `file` | The image rules above; `image_unreadable` is also an empty, truncated or trailing-byte file, a PNG without image data and a file whose size, end or orientation cannot be established |
| 429 | `emoji_rate_limited` | `null` | The member's add rate |
| 429 | `upload_rate_limited` | `null` | The upload rate shared with attachments |
| 429 | `too_many_transfers` | `null` | 16 open transfers |
| 429 | `upload_quota` | `null` | The daily upload quota |
| 429 | `rate_limited` | `null` | A bot's request budget |
| 500 | `internal` | `null` | A server fault |

The image route answers in the same shape, with `401 unauthorized`,
`400 invalid_id`, `404 not_found`, `429 too_many_transfers`, `429
rate_limited` (bots) and `500 internal`.

Names are 2 to 32 characters of `a-z 0-9 _ + -`, stored lowercase, starting
and ending with a letter or digit and holding a letter, not a JavaScript
object property name and not a built-in shortcode or alias
(`crates/ss-core/data/emoji-catalog.json`, generated from the emoji data
Slack's names come from and shared with the desktop app). A custom emoji that
already has a name a later catalog adds keeps it on that server; only new adds
under the name are refused.

`GET /api/v1/emoji/images/{attachment_id}` serves only images of the current
set, to a member bearer or a bot token, with its own allowance of 16 open
transfers per account apart from attachments. It takes no signed links. A
removed emoji's image is `404` at once, to its uploader too; the general
attachment route never serves an emoji image.

### Reactions

Servers advertise `reactions` in Welcome server features (#79, T-123). A
client offers reacting only when it is there; an older client ignores
`Message.reactions` and the reaction events.

A reaction is one member's emoji on one message. `ReactionEmoji.unicode` is
exactly one emoji of the built-in catalog
(`crates/ss-core/data/emoji-catalog.json`): an entry's `emoji` or one of its
`skins`. Anything else (text, two emoji, an emoji the catalog lacks) is
`INVALID`. The match ignores U+FE0F: the server stores the sequence with
every U+FE0F removed and always sends the catalog's spelling, so `❤` and
`❤️` are one reaction. U+FE0E is not removed and makes the text `INVALID`.
`ReactionEmoji.custom_id` carries the 16-byte upload ID, the server's
fallback name without colons, and a `legacy` flag. A legacy ID identifies a
single unresolved group for one message. Only a live upload can receive
new reactions. Deletion preserves listing and removal by ID. Names are
display-only. Name-only `custom` commands return `INVALID`.

`AddReaction` needs `VIEW_CHANNEL` and `ADD_REACTIONS` (bit 22) in the
message's channel. Every fresh server grants `ADD_REACTIONS` to `@everyone`,
and the upgrade adds it there on existing servers; a channel override can
deny it, or allow it where `SEND_MESSAGES` is denied. A message the caller
cannot see, deleted or unknown, is `NOT_FOUND`. A repeat of a reaction the
member has is acked and changes nothing. `RemoveReaction` takes back only
the caller's own reaction and needs only `VIEW_CHANNEL`; there is no way to
remove another member's, with `MANAGE_MESSAGES` or any other bit. Deleting a
message deletes its reactions.

Two limits apply, each adjustable with `SetReactionLimits` by
`MANAGE_SERVER` up to the operator's ceiling in `config.toml`
(`[limits] reaction_emoji_per_message` and `reaction_per_member`, at most
100 and 50, the defaults): at most `emoji_per_message` different emoji on a
message (default 50), refused as `MESSAGE_REACTION_LIMIT` for a new emoji
(an emoji already on the message can still be added), and at most
`per_member` reactions by one member on a message (default 23), refused as
`MEMBER_REACTION_LIMIT`. The member limit is checked first. Lowering a limit
removes nothing. `GetReactionLimits` returns the limits in force and the
ceilings. A save publishes [`ReactionLimitsChanged`](#live-settings).

Reactions stay when the member who added them leaves (the account is
anonymised, and `ListReactions` returns its `User` with `deleted` set) and
when their custom emoji is removed: clients show such a reaction as
`:name:` text. Members can still take theirs back. An upload with the
same name starts an independent group.

History pages and search hits carry each message's reactions as
`ReactionSummary{emoji, count, me}`, one per emoji, ordered by the oldest
reaction each emoji still has; `me` says whether the reader is one of them.
Who reacted is not sent with them: `ListReactions` pages through one
emoji's reactors, oldest first, at most 100 a page (0 means 100), with an
opaque `next` cursor and the emoji's `count`. `Welcome` carries no
reactions.

Each change is published on the event bus before the next one can be stored,
so every session receives `ReactionAdded` and `ReactionRemoved` in the order
the changes were made, and each event's `count` is the emoji's count after
it. A client sets the count it holds to the event's, and sets its own `me`
from events naming its user. The events reach only the sessions and bot
streams that can see the message's channel, the actor's own included; the
command's own reply is only the ack. A repeat or a removal of a missing
reaction sends no event. `MessageUpdated` and `MessageDeleted` carry no
reactions; a client keeps the ones it holds on an edit.

### Pinned messages

Servers advertise `pins` in Welcome server features (#191). A text channel
or voice room holds at most 50 pinned messages. A direct message or category
has none: `PinMessage` there is `INVALID`.

`PinMessage` and `UnpinMessage` need `VIEW_CHANNEL` and `MANAGE_MESSAGES`,
both checked in the write that stores the change. A voice room does not
have to be joined. A message the caller cannot see, and a deleted one, are
`NOT_FOUND`. Pinning a pinned message, or unpinning one that is not pinned,
changes nothing and sends no event. A pin past the limit is `PIN_LIMIT`.

A pin points at the message and holds no copy. An edit shows in the list at
once, and deleting the message removes its pin. A client drops the pin on
`MessageDeleted`; no `MessageUnpinned` is sent for it. The deleted message
frees its place.

`GET /channels/{channel_id}/pins` returns
`[{message, pinnedBy?, pinnedAt}]`, newest pin first and never paged.
`message` has the history form without `reactions`, and `pinnedBy` is a
display name. Any member who can see the channel may read it; it is `404`
for everyone else, and for a direct message or category. The attachment
route decides about files as it does for the same message in history.

History sets `pinned` on each pinned message. `MessageCreated` and
`MessageUpdated` do not: a client keeps the value it holds and changes it on
`MessagePinned` and `MessageUnpinned`. These are published before the next
pin can be stored, so every session gets them in the order they were made.

### Server invitation links

**Copy link** and **Copy invitation** use the same invitation URL.
Only that link supplies the destination,
identity policy and 16-byte invitation code. Binary values below use canonical
unpadded base64url. No code or identity is sent in a discovery request.

| URL | Source of trust and ports |
|---|---|
| `sideband://join?address=<endpoint>#s.<payload>` | A private payload contains the raw 16 code bytes followed by all 32 SHA-256 fingerprint bytes from the host’s authenticated connection. |
| `sideband://join?address=<endpoint>#p.<code>` | Require public verification. Used for browser handoff and public endpoints shared under an edited address. |
| `https://<authority>/join#<code>` | Only generated for the exact verified DNS endpoint. The HTTPS origin supplies the host and port. Voice uses the same port unless the fragment is `#<voicePort>:<code>`. |

A direct link encodes the host and optional voice port as one query value,
with IPv6 in brackets. Voice defaults to 443. Include `&https=<port>` only
for a separate HTTPS port. Require the exact canonical form. Reject missing
or duplicate fields, unexpected paths, credentials and malformed fragments.
Device pairing has its own `sideband://pair` handler.

A paired alpha with a configured download site includes the public full
Git revision in `Invite.install_revision` on the creator’s acknowledgement
only. Broadcasts and lists omit it. A direct invitation’s full message adds
a separate installation step. Only include the desktop’s packaged download
URL when its revision matches. Otherwise ask the guest to get the installer
from the host. Pasting a full message accepts only the packaged URL in
that position and never treats it as a destination. A verified HTTPS
invitation uses its own page for installation help.

**Get Sideband** opens the build’s fixed `/download/<revision>/` route in
a separate tab. No host data or invitation accompanies this visit. Return
to the original tab for **Open Sideband** or **Copy invitation**. The page
never infers launch success or attempts to join.

After destination review, **Find server** checks the invitation against
QUIC and HTTPS without writing new trust. Join checks again with the
current saved policy before sending credentials. A mismatched invitation
or changed saved identity stops the flow. See [security §3](../security.md#3-tofu-what-it-protects-and-what-it-does-not).

### Public server identity

The discovery document includes `name`, `fingerprint`, `registrationMode` and a
`capabilities` array of strings. A missing array means no advertised capabilities.
Clients ignore unknown names. Each capability describes a separate available feature.

| Capability | Meaning |
| --- | --- |
| `profileSignIn` | A person can use a local Sideband profile to join or sign in on this device. |
| `linkedDeviceSignIn` | A linked device can sign in to an existing profile membership. |
| `profileSync` | The operator offers encrypted profile storage and relay for members. |

The optional `iconUrl` is the same-origin path `/api/v1/server/icon`. The desktop
fetches it after certificate approval using the same HTTPS host, port and trust
policy as discovery. A missing or unavailable logo displays as initials.
Build information is available to signed-in managers in Server settings.

### Device pairing

An operator offering profile sync on a pairing-capable relay advertises both `profileSync` and `linkedDeviceSignIn`. The two POST routes use the versioned [device pairing exchange](../protocol/device-pairing.md). Device enrollment on each community independently checks the original membership and the trusted device’s authorization.

### Encrypted profile copies

The operator flag `profileSync` defaults to false. While enabled, discovery
includes `profileSync` and the relay accepts active profile-device sessions.
Each request carries the ordinary HTTPS bearer and `X-Sideband-Membership`,
the unpadded base64url membership public key for this server. The server
checks the session, enrolled device, account and scoped membership together.
There is one row per member. Disabling hosting retains the encrypted rows
and makes them unavailable for reads and writes.

GET copy returns 204 for an empty slot or 200 with ciphertext and a strong
ETag. For the first PUT send `If-None-Match: *`. To replace a copy send
`If-Match` with the ETag from GET. A conflicting change returns 412 and an
identical retry succeeds. SQLite commits the full request atomically. Each
member can store up to 512 KiB. Both status and copy routes return 404 for
authenticated requests while hosting is off. A session whose device or
membership does not match gets 403.

The version-1 envelope consists of byte 1, a random 12-byte nonce and a
ChaCha20-Poly1305 ciphertext with its 16-byte tag. Derive the 32-byte AEAD
key using HMAC-SHA-256 keyed by the membership root over the purpose
`Sideband/v1/encrypted-profile-copy\0` followed by the canonical server ID.
Use the purpose (including its terminal NUL) as AEAD associated data. The
plaintext contains the profile name and the portable member records,
including addresses, usernames, local member IDs and certificate trust.
Recovery secrets, device keys and sessions stay on the client.

### Welcome page

The [Welcome document](../../crates/ss-proto/src/welcome.rs) is fetched over
authenticated HTTPS after sign-in. The connection’s `Welcome` message stays
independent of this page. GET returns `page`, a separate opaque `revision`,
the announcement’s `author`, and optional `coverFilename` and `coverMime`.
Managers can also receive `change` and `fieldChanges` as in [live settings](#live-settings).
A publication stores the latest audit ID for each changed field, including
`order`, `accent` and `section.<id>`. The audit entries contain no page content.

PUT accepts `{action: "publish", revision, page}` or `{action: "reset", revision}`.
Check permission and revision in the write transaction. A successful write
returns the resulting snapshot and broadcasts an empty `welcome_page_changed`.
Refresh on that event, resync and channel visibility changes. A conflict
requires a fresh read, a review of the draft and an explicit new publish.

- The page is bounded to 64 KiB of JSON. Its order contains `introduction`,
  `announcement`, `shortcuts` and each of up to 12 additional section IDs
  exactly once. Accents are `mint`, `lilac`, `sky` and `sand`.
- Greeting, announcement body and text sections each allow 4,096 characters
  of Markdown. Titles and button labels allow 120 plain characters. Events
  carry `startsAtMs` as Unix milliseconds, the input time zone and up to
  512 characters of description. Each resource section has 1–8 buttons.
  Destinations are HTTP(S) URLs without credentials, up to 2,048 bytes.
- A cover references an uploaded PNG, JPEG or WebP with alt text up to
  512 characters. Retrieve the active asset through authenticated attachment
  download. Publishing a cover does not opt into the public server logo.
- Resolve up to 12 text or room chat shortcuts with current VIEW_CHANNEL
  permission on every read, including manager reads. Keep inaccessible
  destinations in their slots when replacing an editor’s visible list.
  Deleted channels disappear. A reset clears the entire publication.

### Live settings

Both settings events go to every session, including the editor, and to bot
event streams. `Welcome` supplies the current name, public icon flag and sync flag
on every connection. Refresh the icon from `/api/v1/server/icon` when
`has_public_icon` is true and clear a previously public icon when false.
A new image can replace an existing one without changing that flag.

Managers can read the last known `SettingsChange{revision, actor_name, changed_at_ms}`
in events and settings replies. The HTTP profile snapshot uses
`change{revision, actorName, changedAtMs}` with Unix milliseconds encoded
as a decimal string. Metadata can be missing before the first edit or
when the audit entry is unavailable. The server checks `MANAGE_SERVER` at
delivery and omits this metadata for other viewers and bots. Profile
events never carry private settings, filenames or attachment IDs.

Manager reads and save replies also include the last actual edit to each
field with known history. Profile `fieldChanges` entries carry `field`,
`actorName`, `actorUsername` (without the leading @) and `changedAtMs`.
Field keys are `name`, `description`, `iconId`, `registrationMode`,
`publicIcon` and `profileSync`. Reaction limits use `field_changes` with
`SettingsFieldChange{field, actor_name, actor_username, changed_at_ms}` and
keys `emojiPerMessage` and `perMember`. Neither event carries this list.

The server ties each changed field to the corresponding audit row in the
same transaction. Saving another field or resubmitting an unchanged value
preserves its editor. A missing entry means the editor is unknown. This
includes deleted accounts, changes before tracking started,
operator renames and limits clamped below the manager’s saved value.
Never infer an individual field’s editor from the most recent form save.

A profile save and a reaction limits save each use a separate opaque
revision. The server checks it under the database writer lock. A stale
profile PUT returns HTTP 409. Editors must send the revision
from `GetReactionLimits` or the last successful save as `expected_revision`.
A missing or stale revision returns `CONFLICT`, even if different limits
were edited. Either refusal leaves the entire resource unchanged and
publishes no event. Editors refresh clean forms on change and after
reconnect. Preserve unsaved edits until the editor reloads or reapplies
them against the latest revision.

### Server settings

Settings GET returns `name`, `description`, nullable `iconId`, `publicIcon`, `profileSync`, `registrationMode`, `serverPasswordRequired`,
opaque `revision`, nullable `iconFilename`, `iconMime`, `change` and [`fieldChanges`](#live-settings). PUT sends the editable fields and the revision from the last read.
Both `publicIcon` and `profileSync` default to false. PUT requires both
choices. Updates are atomic and audited. Names are 1–100 visible characters, descriptions at most 2048.
Icons are PNG/JPEG/WebP, at most 2 MiB and 4096×4096 pixels. A new icon must be an
unattached upload owned by the caller. A null iconId clears the icon.

Registration defaults to `invite`, which consumes one use on successful
enrollment. On an `open` server a new member can enroll by address and an
invitation code is ignored. Only the private owner code can claim an empty
server. The `closed` mode blocks all enrollment. Returning members may sign
in under every mode.

Only Open permits `serverPasswordRequired: true`. It defaults to false.
When enabling protection, PUT must supply a nonblank `serverPassword`
of at most 256 UTF-8 bytes. While enabled, omit it to keep the password
or supply a new value to replace it. Setting the flag to false removes the
verifier. The password and verifier never appear in responses or events.
Settings routes and uploads use the bearer rules in section 1.1.

Member moderation pages use `{members, bans, nextCursor, canBan}`; only the requested
collection is populated. Cursors are exclusive ULIDs, newest first. Timestamps are
decimal Unix milliseconds. Member `lastSessionAt` is the maximum retained session
activity timestamp, not precise offline history. Role names include the default
role. `canManageAccount` says that the caller may see and remove the member's devices and
delete the account; `administrator` marks an account that can't be deleted before the
role is taken away. `lastUsedAt` of a device is null when it has no session.
Per-target `canKick`, `canBan` and `canUnban` reflect current authority and
hierarchy; mutations still use the existing audited QUIC moderation commands and
recheck server authority. Session tokens and account credentials are never projected.
