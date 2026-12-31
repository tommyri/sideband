# Security

What a self-hosted Sideband server protects, from whom, and how. Written
for T-061 against the server at the end of phase 2 (T-020 to T-034).

> **Review status:** the acceptance criterion "reviewed by a second person"
> is **pending** (T-067). The maintainer has to name the reviewer here:
> `Reviewed by: <name>, <date>`. The 2026-11-09 code review at `d861a0a` was
> a full read of the code, not that second-person review; what it changed in
> this document, and what is still open, is in section 13.

## 1. Assets

| Asset | Where it lives | Why it matters |
|---|---|---|
| Profile keys | Client only, in the OS credential store. Server stores the public membership and device keys in `profile_memberships` and `profile_devices` | A device key signs in as the member until that device is revoked |
| Session tokens | Client only. Server stores SHA-256 hex in `sessions.token_hash` | On unprotected servers the token alone permits sign-in and HTTPS. See section 4 for protection, expiry and revocation. |
| Optional Open server password | Server stores a salted Argon2id verifier in `server_settings.server_password`. A member may opt into device credential storage per server and profile. Removing the server deletes it, also when a linked device removed the last local membership. A locked store delays that until the next local change or restart. | Admission to a protected server requires this shared secret as well as the member’s credential. |
| Owner bootstrap code | `server_settings.owner_invite` until the first registration | Grants `Admin` |
| Invite codes | Client only. Server stores SHA-256 hex in `invites.code_hash` | Registration on an invite-only server |
| Webhook tokens | Client only. SHA-256 hex in `webhooks.token_hash` | Posting into a channel as a bot |
| Bot tokens | Client only. SHA-256 hex in `bot_tokens.token_hash` | Acting as that bot account on QUIC and HTTPS, within its roles and scopes, until revoked or replaced (section 4) |
| Attachment signing key | `<data>/attachment.key`, mode 0600 | Forges 10-minute download links |
| TLS private key | `<data>/tls/identity.json` (self-signed), operator PEM files, or `tls/acme/` | Impersonating the server |
| Message history, DMs, attachments | `sideband.db`, `attachments/` | Privacy of the group |
| Voice | Never stored. Opaque Opus datagrams | Eavesdropping in transit |
| Availability | One process, one SQLite writer | A friend group with no voice chat |

## 2. Trust boundaries

```
 internet ──UDP 443 (QUIC, TLS 1.3)──► ss-server ◄──TCP bind_http (HTTPS)── internet
                                          │
                                          ├── SQLite + data dir  (trusted, operator-owned)
                                          ├──► link-preview fetches to the internet (untrusted responses)
                                          └── 127.0.0.1:9101 /healthz /metrics (internal only)
```

| Boundary | Who is on the other side | What they can do before any check | Main controls |
|---|---|---|---|
| Internet → QUIC | Anyone | Complete a handshake, send one `Hello` | Stateless Retry before any slot, 256 sessions total, 32 per validated address, connection, Hello and profile sign-in quotas, 10 s handshake and Hello deadlines, 1 MiB frames, no video streams and 64 KiB of unread stream data before sign-in |
| Internet → HTTPS | Anyone | Complete a TLS handshake, then send requests; the server identity document, its opt-in public logo and webhook posts need no bearer | Same server certificate as QUIC (a reverse proxy may use another valid domain certificate for public-trust clients), handshake deadline, per-address quota, header and request deadlines, body caps, strict headers, attachments streamed from and to disk with 16 open transfers per account |
| Members → server | Authenticated accounts | Every control command and REST call | `PermissionService::check` per command, role hierarchy, per-account quotas, input limits |
| Bots → server | Holders of a bot token | The bot API (REST actions, event stream) and native QUIC, as the bot account | The same command handlers and visibility filters, capped by the token's scopes; no voice; per-bot budget and two streams; tokens revocable at once (sections 4 to 6) |
| Moderators and admins → server | Accounts with management bits | Kick, ban, mute, move, roles, channels, webhooks, invites; administrators also remove another member's device or account | Bits plus strict hierarchy (`can_act_on`), or equal-or-lower for moves (`can_move`); only `ADMINISTRATOR` grants `ADMINISTRATOR`; nobody removes their own device or account this way, a member's only device, or an administrator's account; audit log |
| Server → previewed sites | Arbitrary web servers | Return any bytes to the preview fetcher | SSRF address filter after DNS, pinned socket address, proxy variables ignored, 3 redirects re-checked, 5 s, 1 MiB, fuzzed parser |
| Apps → desktop | Code written by anyone, on a member's own device | Nothing before the protection around it is in place | A hidden page with its own process, a worker with no access to anything, checked views, and limits on time and memory (section 8.3) |
| Operator → server | Whoever has shell on the host | Everything | Out of scope. The data dir is the trust root |

The unauthenticated voice spike (`ss-server spike`) accepts any username. It
binds `127.0.0.1:4433` by default and must not be exposed. `ss-server` with no
subcommand prints usage and exits; it never starts a listener.

## 3. TOFU: what it protects and what it does not

Self-signed is the default (decision D10). The client stores a SHA-256
leaf fingerprint per host and QUIC port. A pinned connection requires that
exact leaf, including on HTTPS. An already approved exact pin retains its
existing identity semantics without hostname or expiry revalidation.

- **Private invitations.** A connected host shares the complete trusted
  leaf fingerprint together with the code in a link fragment. The desktop
  validates the destination locally. **Join server** checks QUIC and HTTPS
  against the expected identity without saving a new pin. A new private
  certificate must qualify for self-signed first use. On **Join with profile**,
  the client checks both transports again. The credential exchange requires
  the same policy in memory. Only an authenticated Welcome commits the new
  policy to the device, with an atomic check against the previous policy.
  Rejected credentials leave the new identity unsaved. A restored profile
  may supply existing trust. A conflict stops the operation.
- **Address only.** A new self-signed server requires **Trust and continue**.
  That first-use approval can only create a missing pin. On a first visit an
  interceptor could supply a different self-signed identity. For an independent
  check compare **Security details** with `ss-server fingerprint` through a
  trusted channel. An unauthenticated server description cannot establish trust.
- **Verified domains.** Public policy validates hostname, validity and chain
  on each QUIC and HTTPS connection. Normal renewals work automatically.
  Verification failure never falls back to first-use approval. An invitation
  requiring public verification keeps that requirement through the browser
  handoff. HTTPS credentials use the policy of the authenticated QUIC session.
  Redirects are disabled.
- **Changes.** Removing a saved server retains its trust. Neither startup,
  manual join nor another invitation can replace a changed pin. The version-2
  trust file keeps legacy fingerprints as strict pins. An explicit switch to
  public trust while disconnected requires the pinned QUIC certificate to
  match and both transports to validate. Future or invalid trust file formats
  fail closed. See [host recovery](self-hosting.md#5-certificates) for identity loss.

A matching invitation depends on the sender and the channel that delivered
it. Someone replacing the entire link can choose a different destination and
identity. Pinning also cannot detect a stolen server identity or a compromised
host. Treat the entire link as a bearer secret. The code stays out of HTTP
request targets and discovery. Chat services, browser history, operating
system link handlers and clipboard tools can still see the link.

## 4. Authentication and secrets

Desktop profiles use OS-protected keys to sign in to each participating
server. The [profile sign-in model](protocol/profile-identity.md) describes
what the server learns, how it authorizes a device and how to revoke one.

- **Profile authentication** uses an Ed25519 device key. Its proof is bound
  to the connection's TLS exporter, so a captured `Hello` works on no other
  connection (tested). Password login, password registration and the
  `users.password_hash` column were removed; `Hello` tags 7 and 8 are
  reserved. An account without a profile cannot sign in: the operator
  removes it with `ss-server user delete` and the person joins again.
- **Registration** defaults to Invite only. Open admits new profiles by
  address and ignores ordinary invite codes. Closed blocks new memberships.
  Only the private owner invite can claim an empty server. Bans and device
  revocations still apply to existing members.
- **Optional server password** defaults off, including on Open servers.
  A member with Manage server can enable or rotate it in Open mode. The
  server verifies it over QUIC after TLS on every human sign-in, recovery
  and resume, after the credential itself, so an unknown session or device
  never starts the slow check. On an Open server a new profile still can,
  within the sign-in quota of its address.
  A password never grants a role or identifies a member.
  The server and any proxy terminating the admin HTTPS connection can see
  the password when set. Use a distinct secret for each server. The database
  contains a randomly salted Argon2id verifier. The server rechecks it before
  admitting the connection. Settings responses, conflict history and audit
  details contain no secret or verifier. Removing protection allows existing
  members to return with their ordinary credentials under any mode.
- **Usernames** contain 3–32 extended grapheme clusters after NFC normalization.
  Letters and numbers can include attached accents and vowel marks. Dots,
  underscores and [Unicode emoji sequences](../crates/ss-core/data/username-emoji.txt)
  are also allowed. Only recognized emoji may include invisible joiners,
  selectors or tags. A 1,120-byte cap bounds combining marks and still fits
  32 of the longest emoji. The original case is preserved.
  The unique `users.username_key` stores the Unicode case fold in NFC for
  lookup. Migration 25 backfills earlier ASCII usernames without renaming them.
  Registration also rejects matches under compatibility normalization, case
  folding, [Unicode confusable mapping](https://www.unicode.org/reports/tr39/#Confusable_Detection)
  and Sideband’s ASCII rules (`rn`→`m`, `vv`→`w`, `cl`→`d`, `0`→`o`,
  `1`/`i`→`l`, `_`→`.`). Look-alike checks never resolve a name to an account.
- **Session tokens**: 32 bytes from the OS RNG, base64url. Only the SHA-256
  hex digest is stored. Two lifetimes (T-093): a token unused for 90 days
  expires, and every token expires 180 days after the sign-in that issued it
  however often it is used. Each use moves expiry to the earlier of now +
  90 days and sign-in + 180 days, so a token presented every 89 days still
  dies. `Welcome.resume_token` is this session token. For HTTPS a connected
  client appends a [connection grant](plan/02-protocol.md#11-session-tokens).
  On protected servers each request needs the matching session and a grant
  from its live QUIC connection. A copied bearer can still be replayed while
  that connection remains active. Enabling or rotating protection keeps
  current connections and grants working. Disconnecting invalidates their
  grants. The 60-second voice-seat lease gives no HTTPS access. The server
  looks up tokens on a read connection to keep bogus bearer requests off the
  SQLite writer.
- **Ending sessions** (T-093): a token stops working when its `sessions` row
  is deleted. That happens on `Logout` (this session), `RevokeSession` (one
  of the caller's own sessions), `ss-server user sessions revoke --username U
  --id ID` or `--all` (the operator), removing or revoking the profile device
  that issued it (its owner, an administrator or the operator), and deleting
  the account in the app or with `ss-server user delete` (every session of
  the account, in the same transaction as the removal).
  Every `Hello` and every HTTPS request reads the row, so the next request
  fails at once. Live QUIC connections that used the token get
  `SessionRevoked` and close code 6: at once when the server itself ran the
  revoke, and within 30 seconds (the sweep interval) when the CLI changed the
  database from another process. Expired rows are deleted at startup and then
  hourly. A stolen token can therefore be killed without banning the victim
  or editing the database.
- **Kicks and bans**: a kick is only a disconnect. The session stays valid
  and the member can reconnect at once (tested). A ban keeps the rows but
  refuses every token of the account, on `Hello` and HTTPS, while it lasts;
  lifting it makes them work again. After a theft, remove the stolen device
  from the profile or revoke the sessions instead. An administrator can
  remove it for the member in **Members → ⋯ → Devices…**. Deleting an account
  ends its bans, so someone who should stay out is banned and not deleted.
- **Owner code**: 16 random bytes, stored in `server_settings` until the
  first registration, deleted when a member exists. A member is a human
  account that has not been deleted; bots and deleted accounts do not count,
  so a server whose last member was removed with `ss-server user delete` can
  be claimed again with a new code (tested). Printed to stdout only; it is
  not written to the log files.
- **Deleted accounts**: `ss-server user delete` keeps the `users` row as a
  tombstone named `deleted-<id>`, a name the username rule refuses, so no
  registration can take it. The tombstone is disabled and has no session,
  role or profile membership. Messages and audit entries keep their author.
- **Invite codes**: 16 random bytes (128 bits), SHA-256 stored and returned
  once to the creator. The migration revokes legacy plaintext codes and logs
  how many were invalidated.
- **Webhook tokens**: 16 random bytes, SHA-256 stored, returned once.
- **Bot tokens** (T-080): 32 random bytes, base64url, SHA-256 stored in
  `bot_tokens`, returned once on `CreateBot`/`ResetBotToken` or printed once
  by `ss-server bot create|reset`. One live token per bot; no expiry, since a
  bot cannot sign in again by itself, so revocation is the remedy. They are a
  separate credential: `Hello.bot_token` and `Authorization: Bot` look only
  in `bot_tokens`, session lookups only in `sessions`, and both refuse a
  credential that names the other kind of account. A bot account has no
  profile membership and never gets a session. Revoking or replacing a token
  closes its QUIC connections (`SessionRevoked`, code 6) and ends its event
  streams at once; the CLI's changes are picked up by the 30 s sweep, and
  streams recheck their token and account every 30 s, failing closed (a
  recheck that errors twice, a second apart, ends the stream with a notice,
  and a stream that cannot be checked at open is not opened: `503`). A stream
  cannot open on a token revoked after its request signed in: the process
  remembers the token ids it revoked, and the stream takes its slot before
  it rechecks the token in the database, so a revoke either commits before
  that recheck or signals the slot (tested with a pause between sign-in and
  slot). A kick or ban from a moderator ends the bot's streams at once with
  `Kicked` or `Banned`, as it closes the bot's QUIC connections; a role or
  override change re-filters them at once, as for a QUIC session. Issuing
  needs
  `MANAGE_SERVER`, a bot never issues, scopes are limited to the issuer's
  bits, and resetting or revoking another member's bot also needs a role
  above it. The issued plaintext is held in a `Zeroizing` buffer; the copy
  in the ack frame, like a session token's, is not wiped.
- **Attachment links**: HMAC-SHA256 over attachment id, signer (the
  uploader's account id) and expiry; the token carries expiry, signer and MAC
  (layout in `02-protocol.md` §6, T-092). 10-minute lifetime, 32-byte key
  created with mode 0600 before any byte is written. Signed downloads use
  their own pool of 16 open transfers per signer, so a leaked link cannot
  use up the uploader's own transfer slots.
- **Zeroization** (`zeroize`): issued session tokens, the token, server
  password and invite code fields of the sign-in `Hello`, the server password
  buffers used for hashing, and the attachment signing key on drop.
  Tokens also exist in prost messages and
  the client; zeroization reduces lifetime in freed memory, it is not a
  guarantee.
- **Never logged**: `Debug` for `auth::Authenticated` and `db::BotToken`
  prints `<redacted>` for tokens and token hashes
  (tested). No `tracing` call takes a token or code (checked by
  grep for T-061). There is no HTTP request logging, so `?token=` download
  links do not reach logs.

## 5. Authorization

`ss_core::Permissions` and the resolution rules are in
`docs/plan/03-data-model.md`. Every authenticated command is dispatched to a
handler that calls `PermissionService::check` with the bit the data model
assigns. Commands that need no bit are scoped by construction: own voice
flags, own presence, DMs (membership is the grant; only the creator adds).

`crates/ss-server/tests/authorization_audit.rs` enforces this:

- every `ClientEnvelope` variant must have a policy in its table;
- every `Msg::X(..) =>` dispatch arm under `src/` must match a policy for
  that file, and the handler (plus the same-file helpers it calls) must name
  each required `Permissions::BIT`, call a check, and reach the listed guards
  (`can_act_on`, `membership`, author or creator comparisons);
- every `.route(..)` must have a policy and reach `caller(` plus its checks.

- every outbound path in its `OUTBOUND` list (the actor's reply, fan-out,
  the voice-state gate, seat refresh and resume, `MoveUser`'s view checks,
  the CLI ban) must keep reaching its visibility or revocation call, and the
  audit-log query must keep hiding `dm.*` rows.

Behavior is covered by `tests/permissions.rs` (table-driven), `tests/revocation.rs`,
and the feature suites. T-061 fixed two gaps the audit surfaced: `UpdateProfile`
changed the display name without `CHANGE_NICKNAME`, and `ServerMuteUser` did not
apply the role hierarchy, so a moderator could server-mute the owner.

T-090 closed the gaps a later review found, each with a test that failed first:

- *Granting.* Role creates, role edits, and role assignments could add any bit
  except `ADMINISTRATOR`, so a `MANAGE_ROLES` holder could put `MANAGE_SERVER`
  or `BAN_MEMBERS` on `@everyone`. Override `allow` masks were unlimited. Now
  only bits the actor holds can be added: server-wide for roles, in that
  channel for overrides.
- *Hidden channels.* Overrides and channel update, move, and delete needed only
  server-wide `MANAGE_CHANNELS`, so a manager could allow `VIEW_CHANNEL` on a
  channel hidden from them and read it. Every channel command now needs
  `VIEW_CHANNEL` on each channel it touches; a hidden one is not found.
- *Voice seats.* The post-command refresh only updated the speak bit, and a
  resume restored a seat unchecked. A member who loses `VIEW_CHANNEL` or
  `CONNECT` is now removed and stops receiving datagrams; resume rechecks.
- *Administrators.* `03-data-model.md` promised an owner who always wins. There
  is none: administrators are peers, a non-administrator can no longer act on
  an administrator even from a higher role position, and the seeded Admin role
  cannot be deleted or stripped, so `role grant-admin` keeps working.
- *Leaks.* The actor's own reply skipped the fan-out filter, so muting someone
  in a hidden voice channel returned that channel's id; replies now pass the
  same filter. A leave (`VoiceStateUpdated` without a channel) went to every
  session; the registry now sends it only to connections that were told about
  the arrival, and forgets that arrival when the member loses the room. `MoveUser` needs the actor to see both channels. The audit-log
  API no longer returns `dm.*` rows.
- *Invites.* A ban left the member's invites usable, and `CREATE_INVITES` is
  in the default role. A ban, from the command or the CLI, now revokes them.

Bots (T-080) go through the same handlers: an HTTPS action builds the
QUIC command and runs the same dispatch, and the event stream applies the
same visibility filter, DM rules, guild channel diff and voice-state gate a
QUIC session does. `PermissionService` caps a bot by its token's scopes on
every resolution (server-wide, per channel, `is_administrator`, and so
`effective_permissions` in its `Welcome`), never grants it `CONNECT`, `SPEAK`
or `STREAM`, and `JoinVoice` refuses bots outright. When an HTTPS request
carries a token the snapshot does not cap by yet (the CLI created or
replaced it from another process), the snapshot is reloaded first, and the
request is refused if it still does not match. `tests/bots.rs` covers each
property; the audit lists the bot commands, routes, the stream filter and
that reload.

T-120 adds two bits for custom emoji. `CREATE_EMOJI` (bit 20, in the default
role; migration 0017 adds it to `@everyone` only where `@everyone` already
had `ATTACH_FILES`) lets a member add an emoji and remove the ones they
added, only while they hold it: a member who loses the bit can no longer
remove their own.
`MANAGE_EMOJI` (bit 21, not in the default role) removes anyone's, sets the
server's emoji limits, and may reuse a name in its 30-day hold. Adding is
`POST /api/v1/emoji`, which checks `CREATE_EMOJI` before it reads the image
and again under the write lock; removing is `DeleteEmoji`, which checks the
bit when it runs. A bot needs the bit in its token's scopes as well as its
roles, so `CREATE_EMOJI` in both for an emoji it added and `MANAGE_EMOJI` in
both for anyone's. `ListEmoji` and the image route need only a
signed-in member or bot. An emoji image is an attachment row, but no
message, avatar or server icon may claim it, and the attachment download
route answers `404` for it, so only `GET /api/v1/emoji/images/{id}` serves
it, and only while the emoji exists. Removing an emoji deletes its
attachment row and, unless another row shares the blob, the file. The
audit test lists the three commands and four routes; `tests/emoji.rs`
covers each refusal.

T-123 adds `ADD_REACTIONS` (bit 22) for reactions (#79). Migration 0018 adds
it to `@everyone` on every server, so reacting works where it did not exist
before; a channel override can deny it, or allow it in a channel where
`SEND_MESSAGES` is denied. `AddReaction` and the bot `PUT` route need
`VIEW_CHANNEL` and `ADD_REACTIONS` in the message's channel, checked under
the write lock with the message read in the same transaction; a deleted,
unknown or hidden message answers `NOT_FOUND`, like any channel the actor
cannot see. `RemoveReaction` deletes only the row keyed by the actor's own
id and needs only `VIEW_CHANNEL`: the command has no field that names
another member, so no bit (`MANAGE_MESSAGES` included) removes someone
else's reaction. Deleting the message removes all of them. `ListReactions`
needs `VIEW_CHANNEL`, `GetReactionLimits` only a signed-in member or bot,
`SetReactionLimits` `MANAGE_SERVER`. A bot needs each bit in its token's
scopes as well. Reaction events reach only the sessions and bot streams
that can see the message's channel (`snapshot::delivers`), so a reaction in
a DM or a hidden room tells no one else that the message exists. The audit
test lists the five commands and three routes; `tests/reactions.rs` covers
each refusal and the event filter.

Audit log: a `SetReactionLimits` is recorded (`reactions.limits`, with the
values before and after). Adding and removing a reaction are not: they are
ordinary member activity, as sending a message is, and would flood the log.

### Text moderation

`TIMEOUT_MEMBERS` is a server permission independent of voice mute. The
server protects administrators, the caller and peers from timeouts. It checks
rank and permission for both applying and lifting a timeout. The affected
member and eligible moderators can request its reason. Live notifications
carry only a member ID. DMs never expose their participants or activity
through the moderation query.

The server checks restrictions on channel sends and edits, new DM contacts
and reaction additions, including bot requests. Opening an existing DM,
posting and editing in existing DMs, removing one's own reaction, reading
and voice remain available. Slow mode limits new channel posts per member
unless they have Manage messages in that room. The ordinary rate limits
still apply. The server uses its clock and serializes posting decisions
with writes so simultaneous sessions cannot bypass a wait.

## 6. Rate limits

All quotas are in-memory GCRA buckets (`governor`) for the process lifetime.
Per-address keys use the IPv4 address or the IPv6 /64. A control-stream
rejection is `Error{code: RATE_LIMITED, retry_after_ms}`; HTTP is `429` with
`Retry-After` in whole seconds, rounded up.

| Surface | Key | Quota | On rejection |
|---|---|---|---|
| Unvalidated QUIC Initial | source address | none counted: answered with a stateless Retry | client retries with the token |
| QUIC sessions, pending included | server | 256 validated | handshake refused |
| QUIC sessions, pending included | validated address | 32 | handshake refused |
| QUIC connections accepted, whether or not they sign in | validated address | burst 64, then 1 per s; a refused one is not counted | handshake refused |
| Handshake, control stream, `Hello` | connection | 10 s each | closed |
| Message before sign-in | connection | 64 KiB | closed |
| Unread stream data before sign-in | connection | 64 KiB, on the control stream only; datagrams are dropped | the sender waits |
| Unread stream data after sign-in | connection | 4 MiB, 1.25 MB per stream, 64 incoming video streams | the sender waits |
| Unread datagrams | connection | 512 KiB | oldest dropped |
| `Hello`, any credential | address | burst 30, then 1 per 2 s | `RATE_LIMITED` + retry, closed |
| Profile sign-in, registration and recovery | address | burst 5, then 1 per 12 s | `RATE_LIMITED` + retry, closed |
| Open server password | process | 2 concurrent hash or verification jobs, outside the database writer | `RATE_LIMITED` + retry; `429` + `Retry-After` |
| Invite brute force | — | 128-bit codes behind the two rows above | — |
| Control commands except `Ping` | account | burst 100, then 20 per s | `RATE_LIMITED` + retry |
| `SendMessage` | account | burst 5, then 1 per 5 s | `RATE_LIMITED` + retry |
| `CreateDm` that would open a new conversation | account | burst 10, then 1 per 6 s; reopening an existing 1:1 DM is free | `RATE_LIMITED` + retry |
| `Typing` | account and channel | 1 per 5 s | `RATE_LIMITED` + retry |
| `AddReaction` and `RemoveReaction`, together (bot `PUT` and `DELETE` included) | account | burst 20, then 5 per s, on top of the command budget; a repeat or a removal of a missing reaction counts too | `RATE_LIMITED` + retry; `429` + `Retry-After` |
| Webhook posts, tests from the settings included | webhook | burst 30, then 1 per 2 s | `429` + `Retry-After`; a group that is ready waits its turn |
| Webhook posts that join a group | webhook | burst 500, then 5 per s | `429` + `Retry-After` |
| Groups that wait or are on their way out | webhook | 20 waiting; one more sends the quietest early; never more than 50 stored | `429` + `Retry-After` |
| Pictures in a webhook preview | account | burst 30, then 1 per 2 s | `429` + `Retry-After` |
| Bot requests: QUIC commands and HTTPS calls together | bot account | burst 50, then 5 per s, on top of the account's command budget and each command's quota | `RATE_LIMITED` + retry; `429` + `Retry-After` |
| GIF searches | account | burst 6, then 2 per s | `429` + `Retry-After` |
| GIF downloads | account | burst 24, then 5 per s | `429` + `Retry-After` |
| GIF requests to the provider | server | 16 open | `429` + `Retry-After` |
| Device pairing invitations | server | 64 open, one per member, 5 min each | `429` + `Retry-After` until the next one expires |
| Bot event streams | bot token | 2 open; each ends after 9 min, or when 1024 events behind or blocked 10 s on its client | `429` + `Retry-After`; `serverNotice` and end |
| Uploads | account | burst 10, then 1 per 6 s | `429` + `Retry-After` |
| Upload bytes | account | 500 MiB per rolling 24 h | `429` + conservative 24 h `Retry-After` |
| Custom emoji adds | member or bot | a sliding window, not a GCRA bucket, kept in memory: 30 per rolling 10 min by default, set per server from 1 to the operator ceiling (100 unless `config.toml` lowers it); an add that passes every check made before the image (permission, name, hold, count, this add rate, open transfers) also spends the upload rate above, and a refused one spends none of it; a failed add gives its slot back | `429`, code `emoji_rate_limited` (or `upload_rate_limited`), + `Retry-After` |
| Custom emoji count | server | 1000 by default, 1 to the ceiling (5000) | `409`, code `emoji_limit_reached` |
| Custom emoji image downloads | account | 16 open, counted apart from attachment transfers; an add holds one of the attachment transfers | `429` + `Retry-After` |
| Public HTTP requests | address | burst 200, then 50 per s | `429` + `Retry-After` |
| Public HTTP connections | listener | 1024 open | accept waits |
| Public HTTP connections | address | 64 open | closed on accept |
| Public HTTP connection lifetime | connection | closed after 60 s with no bytes either way, and at 10 min of age (graceful, then hard after 300 s); HTTP/1 keep-alive and HTTP/2 alike | connection closed |
| Link previews | server | queue of 32 (full drops), 2 workers, one page fetch per host at a time, 3 URLs per message, 5 s deadline and 10 s for DOI citation data | dropped silently |
| Preview images | server | 2 concurrent downloads or decodes, one image download per host, 10 s deadline, 4 MiB input, 512 KiB output (1 MiB for the image viewer) | image unavailable, link remains usable |
| Preview images on disk | server | 24 hours and 128 MiB (`previews.image_cache_bytes`) | expired, then oldest, images are removed |
| Image header of an upload, server icon or preview image | image | 4 MiB, its colour profile and metadata included | a larger PNG profile or WebP metadata block is ignored, and so is all GIF metadata; otherwise the size is unknown, and an icon or preview is refused |
| Outbound control queues | connection | 32 frames for replies and bus events (the session waits for room); frames other tasks address to it (moves, stream hints, keyframe requests) held past 32 for a 10 s grace, at most 1024, with one pending `SubscriberHint`, one `SubscriberStats` and one `RequestKeyframe` per track and rendition; event bus 1024 behind; one write stalled 10 s | `ServerNotice`, close with code 2; never a dropped frame on an open connection |
| Guild channel-view diff | session | at most once per 100 ms for a burst of role, override or guild channel changes; DM events never trigger it | — |
| Session `last_seen_at` write | session token | at most once per 60 s; a token Hello or HTTP request within that reads only | — |
| Media datagrams | connection | header, track ownership, `SPEAK`, server mute validated; microphone and shared app audio each get a token bucket of 1.5× the profile maximum (headers count) with a 2 s burst; full send buffers drop | excess dropped and counted; still dropping after 5 s, with no 1 s pause between drops, gets `RATE_LIMITED` then close; never awaited |

The media burst lets a sender whose packets were held for up to 2 s, by a
Wi-Fi stall for example, deliver them all at once and keep talking. A longer
stall loses the excess, not the connection. In any period of `t` seconds one
bucket forwards at most `t + 2` seconds of its rate to each listener: 18 kB/s
for `voice`, 36 kB/s for `music` and app audio, 12 kB/s for `low_latency`.
A flood at twice that rate or more is disconnected within 7 s, and in about
5 s when it is much faster.

There is no per-username quota. A token `Hello` uses the general address
quota. When protected, both token and profile sign-ins also use the shared
password worker limit.

The sign-in bucket is process-local. This is a small, self-hosted server
whose restarts are controlled by its operator, not by an internet client.

Every QUIC connection whose source address has not been validated gets a
stateless Retry before it is counted against any session slot, so spoofed
source addresses cannot use up a victim's per-address slots or the server's
pending-handshake budget.

The connection quota is twice the session cap and twice the `Hello` quota.
Everyone behind one address can lose their connection and return at once, and
people who sign in reach the `Hello` quota first, which says when to retry.
The receive limits after sign-in leave room for the highest screen-share
preset, 16 Mb/s, at a 300 ms round trip with a group's worth to spare.

T-091 bounded what one member can make others pay for. Before it, group
DMs were unlimited and every one went into each member's `Welcome`, so about
4,000 with long names pushed a target's `Welcome` past 1 MiB and the server
refused the login ("welcome response is too large"), owner included, until
someone edited the database. Every DM event made every session re-read every
channel, and a burst of events larger than the 32-frame queue was dropped
silently while the connection stayed open (measured: 33 of 90 presence
updates arrived after one command waited on the writer). One command that
published more than the bus held (deleting a category of hundreds of
channels) closed every other session. Each has a test in
`tests/dm_fanout.rs` that failed first.

## 7. Input limits

| Field | Limit |
|---|---|
| Control frame | 1 MiB protobuf, length-prefixed |
| Username | 3–32 graphemes, at most 1,120 UTF-8 bytes, unique ignoring case and checked for look-alikes (section 4) |
| Display name | Initially the username. Changes need `CHANGE_NICKNAME` and accept 1–64 scalar values, trimmed, NFC, no hidden characters (below) |
| Channel and group-DM name | 1–64, same rules |
| Channel topic | ≤ 1024 |
| Role name | 1–100, same rules |
| Roles | ≤ 250 per server, counting `@everyone` and Admin (`limits::MAX_ROLES`); `CreateRole` at the cap fails with `FORBIDDEN` |
| Channels | ≤ 500 live guild channels per server, categories included (`limits::MAX_CHANNELS`); DMs and deleted channels do not count. `CreateChannel` at the cap fails with `FORBIDDEN` |
| Channel topics, all together | ≤ 65,536 UTF-8 bytes across live guild channels (`limits::CHANNEL_TOPIC_BYTES`); a `CreateChannel` or `UpdateChannel` that adds topic bytes past it fails with `FORBIDDEN` |
| Webhook name and `username` override | 1–80, same rules |
| Bot username, display name | As a member's username (look-alike check included) and display name |
| Bot token scopes | Known permission bits only, and only bits the issuer holds |
| Bot event-stream `prefix` | 1–32 characters |
| Bot member page | 1–1000 members (`GET /api/v1/members`) |
| Message body | 1–4000 after trimming; webhook bodies and posts with a card ≤ 2000 |
| Card in a bot or webhook post | ≤ 50 parts, 2,000 characters, 5 buttons, 4 pictures, 4 parts in a row; label 1–40 with the name rules; addresses `https://` only, ≤ 2048 |
| `id`, `topic` and `group` in a post | IDs 1–100 characters; names 1–80 on one line; line shortened to 100; `count` ≤ 40; `wait` 1–30 minutes; 1,000 posts in a group; unknown fields refused |
| Topics a member follows | ≤ 500 |
| Mentions per message | ≤ 50 distinct `<@ULID>` |
| Attachments per message | ≤ 10, each listed once, uploaded by the sender, unused |
| `SendMessage.nonce` | ≤ 128 |
| Presence activity | ≤ 128 |
| App rules | ≤ 64 KB, ≤ 20 lists of ≤ 20 fields |
| App file | ≤ 4 MB: code ≤ 2 MB, icon ≤ 256 KB and 512 px, picture ≤ 1 MB and 2,048 px (PNG, JPEG or WebP); signature checked before anything in it is read; ≤ 4 files at once for each member |
| Apps on a server | ≤ 50, with those removed less than 7 days ago |
| Entry in an app | ≤ 16 KB saved; a text ≤ 2,000, ≤ 50 rows |
| Changes in one `ChangeApp` | ≤ 50 |
| What an app keeps | ≤ 50 MB, of which one member ≤ 5 MB; ≤ 1,000 entries for each member in a list and round, 100 unless the app says otherwise |
| Apps followed at once | ≤ 64 for each connection |
| Sent of an app | A member's own entries, and of others' the newest 500 in each list, ≤ 4 MB shared evenly between the lists |
| Entries and members one `ChangeApp` points at | ≤ 500 |
| Kick/ban reason | ≤ 500 |
| Group DM | caller plus 2–9 others |
| Group DMs started | ≤ 100 live per account, counted even after the creator leaves. A group is deleted, and stops counting, when its last member leaves or has their account deleted |
| Group DMs joined | ≤ 200 live per account; leaving frees a slot. Creating or adding fails with `FORBIDDEN` for anyone at the cap |
| DMs in `Welcome` | the 100 most recently active, halved further if the frame would pass 1 MiB; `ListDms` pages ≤ 100 load the rest |
| Voice user limit | 0–99 |
| History page | ≤ 100 messages and ≤ 1 MiB of JSON; a page cut to fit carries `x-sideband-partial-page: 1` and keeps the messages nearest its cursor, at least one |
| Reaction emoji | one built-in catalog emoji (an entry's `emoji` or a skin tone of it) after removing U+FE0F, ≤ 64 bytes, or the name of an existing custom emoji; anything else `INVALID` (`NOT_FOUND` for an unknown custom name) |
| Reactions per message | ≤ 50 different emoji (`MESSAGE_REACTION_LIMIT`) and ≤ 23 per member (`MEMBER_REACTION_LIMIT`) by default; `MANAGE_SERVER` sets each from 1 to the operator ceiling, at most 100 and 50 (`config.toml` may lower, never raise them). A history message therefore carries at most 100 summaries |
| `ListReactions` page | ≤ 100; zero means 100 |
| Upload | ≤ 25 MiB by default (`limits.upload_max_bytes`), one file per request, file name normalized to ≤ 200 |
| Custom emoji name | 2–32 of `a-z 0-9 _ + -` after trimming and lowercasing, starting and ending with a letter or digit, with at least one letter; not a built-in shortcode or alias or a reserved word; unique; a removed name is held 30 days except for `MANAGE_EMOJI` |
| Custom emoji image | PNG, JPEG or GIF by magic bytes (WebP, SVG, animated PNG and everything else refused); at most 128 px on each side and at least 32 px on the longer side; ≤ 128 KiB by default and ≤ 50 GIF frames, each set per server from 1 to the operator ceiling (512 KiB and 100 frames unless `config.toml` lowers them; the byte ceiling never passes `upload_max_bytes`). Walked in memory by its chunks, segments and blocks (at most 4,096, plus two per allowed GIF frame) without decoding pixels; a PNG needs image data, the file must end at its end marker with nothing after it, and a GIF frame outside its screen is refused. A file whose size, end or orientation cannot be established or that the server cannot measure (an unknown critical PNG chunk; a JPEG frame other than 8-bit baseline, extended or progressive Huffman, a hierarchical, `JPGn` or reserved marker, more than one frame header; two EXIF blocks that disagree on the orientation) is refused, and so is a kept block of any length but the one its structure gives it (PNG colour, density and background chunks, JPEG tables and headers, GIF graphic control) or a repeat of one that may appear once that differs from the first (a kept PNG chunk, an Adobe segment, a looping extension, or a GIF loop count decoders could read differently; identical repeats and all but the last graphic control before a frame are dropped). Every member can see the image, so it is not stored byte for byte as uploaded: whatever client or bot uploads it, the server removes what could expose personal information (all of EXIF but the orientation, with location, camera, dates and the thumbnail; XMP; IPTC; FlashPix and MPF; comments; JFIF and JFXX thumbnails; PNG text, time, private and unknown chunks; GIF comments, plain text and non-looping application extensions; a colour profile's whole header but the version, classes, spaces and rendering intent, its description, copyright, lookup tables and every tag that is not matrix colour data, and a PNG profile's name, with each kept colour tag rewritten at its type's exact length and refused when its data overlaps another tag's; a profile without a matrix (tables only, CMYK, Lab) is removed and the image stored in default colours; an `iCCP` with a bad CRC and a `tRNS` decoders ignore are dropped; anything after the 12 bytes of an Adobe segment or the loop count of a looping extension) and keeps what changes how it looks (orientation, the matrix and curves of an ICC profile, JFIF density, Adobe segment, PNG colour, density and background chunks, GIF frames, timing and looping), without decoding or re-encoding pixels; the image limit holds for the stored file (`02-protocol.md`, Custom emoji) |
| Custom emoji fields | exactly `name` (≤ 256 bytes read), then `file`; any other first field is refused without reading its body |
| `ListEmoji` page | ≤ 500; zero or more means 500 |

Except for usernames, text lengths count Unicode scalar values after
normalization. Hidden characters are identified by Unicode property (`ss_server::text`, data from
`icu_properties`): general categories Cc, Cf, Zl, Zp, Co (private use), and Cn
(unassigned), plus every `Default_Ignorable_Code_Point`. That covers bidi
marks, overrides and isolates, tag characters, zero-width space and
non-joiner, the combining grapheme joiner, Hangul fillers, the Mongolian
vowel separator, the soft hyphen, and all variation selectors. The only
exceptions are U+200D (zero-width joiner) and U+FE0E/U+FE0F (text and emoji
presentation), so emoji sequences such as families, keycaps, skin tones,
and the rainbow flag still work. Subdivision flags (tag sequences) do not.
Message bodies are stored as sent; clients render them as text.

Only usernames must be unique, and they are compared by confusable skeleton
(section 4). Display, channel, and role names have no uniqueness rule, so
there is no duplicate check to run under NFKC. A display name can still
imitate another member's name. The protocol always includes the immutable
username in each `User` carried by snapshots and member/message events, and
the voice and text UI tasks require rendering it beside every display name.

**`Welcome` size.** A QUIC sign-in must fit the entire protobuf
`ServerEnvelope` in 1,048,576 bytes. This includes field tags and nested
length prefixes. The four-byte transport prefix is separate. A legacy reply
includes the member list and grants, roles, visible channels, read cursors,
voice seats and visible audio, video and screen tracks. Track descriptions
travel at sign-in even if the viewer has not subscribed to the media.

The first DM page contains at most 100 conversations. If the reply is too
large, the server repeatedly halves this page, drops the corresponding read
states and sets a cursor for `ListDms`. Even an empty deferred page keeps a
cursor. If the remaining envelope exceeds the limit, the first reply is an
`INVALID` error with “welcome response is too large”. The oversized candidate
never goes on the wire. Which rooms the viewer can see can change the outcome.

With [paged sign-in](plan/02-protocol.md#paged-sign-in), the server keeps
the caller's membership and grants, current channel permissions, visible
seats and audio tracks in the first reply. Other members and visible video
tracks follow in separate sequences of at most 128 KiB per encoded reply.
Each cursor is single-use, scoped to one authenticated connection and valid
for at most five minutes. Each request checks the session, account and bans.
The server filters video by current room access at page construction and
again before writing. Resuming always starts a new generation. Neither
sequence holds a transaction open between requests.

The [size tests](../crates/ss-server/tests/welcome_bound.rs) measure individual
costs with the production builder. The long example uses four-byte characters
for display names, 32-byte ASCII usernames, avatars and full activities.
Long emoji usernames can take more space and require more roster pages.
The typical example uses short ASCII names, no topics, no avatars and no activity. Field sizes vary with
the data and protobuf length prefixes.

| Item | Long example | Typical example |
|---|---:|---:|
| Member including `@everyone` | 361 B | 70 B |
| Online activity | +523 B | 0 |
| Role | 436 B | 44 B |
| Additional role held by a member | 18 B | 18 B |
| Channel without topic (configured voice or plain text) | 342 B | 86 B |
| Full 1,024-character topic | +4,099 B | 0 |
| Guild read state with maximum mention count | 44 B | 44 B |
| Audio seat with flags and track at maximum field widths | 138 B | 138 B |
| Custom emoji revision marker | 18 B | 18 B |
| Reactions | 0 | 0 |

The audio-only example with 1,000 long profiles, five grants each, 256 seats,
a read state budgeted for every channel and all role, channel and topic limits
reached measured 987,137 B. The typical example with 8,000 members, two grants
each, 200 channels plus a category and all 250 roles measured 884,214 B.
Neither figure guarantees a successful sign-in with video. One visible screen
track with a 65,536-byte codec description and two 4,096-byte rendition
descriptions added 73,883 B in the [loopback tests](plan/tasks/T-139-welcome-size-coverage.md#measurements).

With 1,000 members and 18 grants on each of 998 background accounts, the
live test admitted the viewer with audio alone. Adding the visible screen
left 1,098,926 B even after all 100 DMs were deferred. The same viewer could
sign in when the room was hidden. With 14 grants instead, the visible screen
fit after 50 DMs were deferred. With paging enabled, [both cases](plan/tasks/T-140-paged-welcome-server.md#measurements)
kept all 100 DMs in a 399,931-byte first reply. Nine pages completed each
sign-in, with the largest reply after `Welcome` measuring 85,169 bytes.

The server preserves all stored content.
Older servers above the channel or topic cap can still rename, move, shrink,
clear and delete existing channels. They cannot increase an exceeded budget.

The internal `/metrics` endpoint reports `sideband_welcome_before_bytes`
and `sideband_welcome_after_bytes` for candidate sizes, including refusals.
`sideband_welcome_trimmed_total` counts candidates trimmed at least once,
`sideband_welcome_dms_removed_total` counts entries deferred and
`sideband_welcome_oversize_total` counts size refusals. The series have
no member, credential or room labels.

## 8. Transport and HTTP hardening

- QUIC: TLS 1.3 only, ALPN `sideband/1`, datagrams required, 30 s idle
  timeout. rustls uses the **ring** provider everywhere (QUIC, ACME, preview
  fetches); `deny.toml` bans `aws-lc-rs`, `aws-lc-sys`, OpenSSL, and
  `native-tls`.
- HTTPS accept loop (`http::hardening::serve_tls`): 10 s to complete the TLS
  handshake, then 10 s to send each HTTP/1
  request head, at most 1024 open connections and 64 per address (IPv4, or
  IPv6 /64). A connection that moves no bytes for 60 s, or reaches 10 min of
  age, gets a graceful shutdown (HTTP/1 finishes its request, HTTP/2 sends
  GOAWAY) and is dropped after a grace period.
- Every public response gets `X-Content-Type-Options: nosniff`,
  `X-Frame-Options: DENY`, `Referrer-Policy: no-referrer`,
  `Content-Security-Policy: default-src 'none'; frame-ancestors 'none'; sandbox`,
  and `Cache-Control: no-store` unless the route sets its own (attachments
  use `private, no-cache` with an ETag; custom emoji images use
  `private, max-age=86400` with an ETag, since an image never changes and a
  removed emoji's route answers `404`).
- Request deadline 30 s, 300 s for attachment and app file transfers (`408`).
- Body cap 64 KiB on every route; uploads alone keep their own cap (the
  upload limit plus 256 KiB of multipart framing), a profile photo has
  144 KiB, and a custom emoji add
  has the emoji image ceiling plus 64 KiB, with the image itself cut off at
  the server's current image limit.
- `Content-Type`: webhook posts must be `application/json` (`415`); uploads
  and custom emoji adds must be `multipart/form-data`.
- No static file serving, so no directory listing: unknown paths are `404`.
  Attachments are read only by database id through a path that cannot leave
  the data directory.
- Downloads: sniffed MIME only (client type ignored), executables refused
  unless allow-listed, `Content-Disposition: attachment` except images and
  video, and the CSP `sandbox` keeps an opened HTML or SVG file inert.

### 8.1 REST transport

`bind_http` accepts TLS only and uses the same hot-reloaded certificate
resolver as QUIC. Clients verify the same leaf fingerprint for history and
attachment requests and do not follow redirects. Plain HTTP on that port is
closed during the TLS handshake. The internal `127.0.0.1:9101` health and
metrics listener remains plain HTTP and must stay private. ACME HTTP-01 uses a
separate TCP 80 listener for challenges. It refuses `/join` to avoid forwarding
an invitation fragment on a redirect and redirects other ordinary requests
to the configured HTTPS port. TLS-ALPN-01 is answered by the HTTPS listener when
`bind_http` shares the QUIC port (the default), and otherwise by its own
listener with the same per-address cap and 10 s handshake deadline. Either
closes a connection that negotiated `acme-tls/1` after its handshake, before
any HTTP is read. `tls/acme/`, which holds the issued key, is created `0700`.

Only the ACME and files HTTPS listeners serve the standalone `/join`
page. Its route-specific Content Security Policy allows the exact embedded
script and style by hash. The page uses no external resources, refuses
framing, disables caching and sends no referrer. Its destination comes from
the HTTPS origin. It hands off to the desktop only on **Open Sideband**.
Loading the page cannot consume an invitation. Once the script runs, it
removes the fragment from the address bar. The original HTTPS URL stays
in the tab’s memory for retry or explicit copying. If copying fails, the
page selects the link for manual copying. Reloading requires the original
message. With scripts off, copy the link from that message.

**Get Sideband** opens a separate tab without an opener or referrer. Only
the release workflow supplies the public download origin and full revision.
A private invitation can include a separate installation URL when the
creator’s desktop build and server agree on the revision. The desktop
accepts only its own packaged URL in that step. The installer, download
site and release manifests have no role in establishing server trust.

### 8.2 Desktop webview

The webview gets no bearer or bot token and no server URL for API requests. Its content security policy (`apps/desktop/src-tauri/tauri.conf.json`)
is `default-src 'self'`, with images also from `asset:`, `data:`, `blob:`
and, for custom emoji (T-121), `sideband-emoji:` and
`http://sideband-emoji.localhost` (the form WebView2 uses on Windows);
`connect-src` allows only `'self'` and Tauri's IPC. History, attachments,
previews, uploads and emoji images go through Rust, which keeps the pinned
certificate and the token.

The only remote frame allowed by `frame-src` is
`https://www.youtube-nocookie.com/embed/`. Choosing Play on an eligible
YouTube link can load that sandboxed player, disclosing the viewer’s IP
address and the app origin to YouTube. The app constructs the player URL
from the shared video ID and a numeric start time. A page cannot supply
embed markup or a frame address. Reading a chat does not load any player.

The `sideband-emoji:` handler serves
`sideband-emoji://localhost/<url-encoded server id>/<attachment id>` (and a
`/still` variant, the first frame of an animated emoji, for reduced motion).
It splits the raw path before decoding, takes the server id only as the app
writes it and the attachment id only in its canonical spelling, refuses
every other host, query or segment, and serves only images of that server's
current emoji set, as PNG, JPEG or GIF by content with `nosniff`. Images come
from a disk cache under the app's data folder (one folder per server, named
by the hex-encoded server id or its SHA-256 hash when the id exceeds 127
bytes, files named by parsed ids), at most 256 MiB per
server, least recently used out; a miss is downloaded over the server's
pinned HTTPS with the session bearer, four at a time per server, waiting out
a `429`'s `Retry-After`. Removing an emoji drops its files and removing a
server drops its folder. A cached image of a removed emoji is never served,
even while the app is offline.

### 8.3 App code

Sideband Apps are programs that anyone can write. They run on each member's
device, not on the server. An app runs for the members who can use it, once
someone with *Manage apps* has installed it, and before that only for
someone who presses **Try it first**. The
[plan](plan/07-sideband-apps.md#running-app-code) has the reasons, and the
[isolation test](../experiments/app-isolation/README.md) has the measurements.

An app is treated as hostile. Between its code and the member there are these
layers:

1. **A process of its own.** All apps run on a hidden page, away from the
   window that holds the chat. The page may send Sideband two things: that it
   is ready, and an answer. The desktop refuses every other command from it,
   and it can't leave its own address.
2. **A worker with a policy that allows nothing.** Each app has its own. The
   policy is `default-src 'none'`, so the app can't load, send or connect to
   anything. If the policy is missing, no app runs.
3. **Only plain JavaScript.** Network, storage, timers, messages and the rest
   of what a worker offers are removed before the app's code runs. It can't
   get them back, import code or make new code from text.
4. **Checked answers.** An app returns data, never HTML. A view can have 5,000
   parts, 40 levels and 256 KB, and the window checks every part again before
   it is used. Links must start with `https://` and can't hold a user name or
   password.
   A [scene](plan/notes/scene-format.md) is shapes, plain colours and text, so it
   can't load anything. It stays inside its frame, and Sideband writes people's
   names itself.
5. **Limits in native code.** One second for an answer, 512 MB for all apps
   together, and at most four apps at work. Over a limit, Sideband ends the
   hidden page's process and stops the app that caused it. If the desktop
   can't measure that process, no app runs.
   Pictures in an app's form are read by the window's own process, and the
   app gets the text in them, never the picture. That text goes to nobody but
   the app, which can't send it anywhere. A file can have 20 MB and its
   models are part of Sideband.
6. **Only tested systems.** No app runs on a system or web engine older than
   the oldest one that passed these attacks, or on an Intel Mac. Newer ones may
   run apps before they are tested.

Development builds have the same layers. Hostile apps are part of the desktop's
browser tests (`apps/desktop/e2e/apps.mjs`), which also check that the same
attempts do get out when the protection is off.

What this does not protect against:

- **A flaw in the browser engine.** It could let an app out of its worker. It
  would then be in the hidden page's process and see the data of other apps
  there. The engine's own sandbox is the next layer, and we haven't tested how
  well it holds on each system. Keep WebView2, macOS and WebKitGTK updated.
- **What an app is given.** It sees the data that Sideband hands it, and can
  put that in a link. Nothing is sent until a member presses the link.
- **What an app says.** It can write anything in its own place, including
  something untrue. Drawing apps must keep it apart from Sideband's own
  controls and words.
- **Sealed things, from whoever runs the server.** The server keeps what is
  sealed from every member, also administrators and the owner. The person who
  has the server's computer can still read its files.
- **Short bursts.** An app can use its cores for a second, and memory can pass
  the limit before the process ends: 1.4 GB was the most we measured. Nothing
  limits how often an app sends a large view, which uses memory in Sideband's
  own window (section 12).

### 8.4 What apps keep

Apps can keep data that members share (issue #243). The rules an
author can write are in [What an app remembers](plan/notes/app-data.md). The server reads them as
plain data, checks them when the app is installed, and refuses anything it doesn't know.

**The seal.** An entry can be hidden until a member has added theirs, or until the round closes.
Nobody gets around it in Sideband, also not administrators and the owner:

- One function, `sees_others`, decides whether a member sees what others added. It never asks which
  permissions they have.
- A device gets the difference between what it was sent and what its member may see now. A hidden
  change makes no difference, so nothing is sent. Tests compare what is sent about two apps that
  differ only in what is hidden.
- Asking for a hidden entry by its id answers like one that doesn't exist.
- An entry can't point at something that others who see it may not know about. Pairs of lists where
  that would always happen are refused when the app is installed.
- Adding yours opens the seal once it is saved, not for the rest of the same command. That could
  still be refused, and then you would have looked without adding.
- Entries have random ids made by the device. The server refuses an id with the present time in it.
- The server's clock decides, in the transaction that saves. An entry in a closed round is refused,
  and a clock set back by less than an hour doesn't open the round again while the server runs.

**An app's chat has the seal of its list.** It is a channel of its own kind, so messages, search, pictures and
notifications all ask the same permission check. Before the round closes, only those who may see the others' entries
pass it, and no role or permission changes that, also not for the owner. To everyone else the chat doesn't exist,
and nobody is told that it got something new. A reply to an entry is checked: it must be in that list and round.
Taking the app away closes its chats too.

**What an app posts tells nothing sealed.** The server writes the message from the rules, with the same words each
time, and the author's code has no part in it. It comes before the round closes only if the app shows who is in
anyway. The card is drawn on each member's device from what that member may see. Someone with *Manage apps* chooses
the channel, and must be able to write there.

What the seal can't do:

- **Whoever runs the server can read its database,** also what is sealed. Backups hold it too.
- **Someone can add nonsense to look,** when a list opens for those who have added. A later change
  is marked for everyone, and nothing sealed can be removed.
- Two accounts are two members. One can add nonsense for the other to look.
- When an app is full, everyone is told, whatever fills it. Close to the limit, someone who changes
  the size of their own entries can work out how much others have added, also what is sealed.
- An account deleted with the operator's command stays on screens that are open until something in
  that app changes, because the command runs outside the server.

**Installing an app.** Only someone with *Manage apps* can, and it opens nothing that is sealed:

- The permission is checked before the file is read, and again in the transaction that saves it.
- The author signs the file. The server checks the signature before it reads anything in it, and refuses any
  part it doesn't know. **A signature says that an update comes from the same author.** It doesn't say who
  that is, or that the app is good.
- The server never runs what is in the file. Pictures must be PNG, JPEG or WebP, and their size is checked.
- An update from another author is refused, and so is one that would show more of what members added while
  something was hidden. Taking the app away and installing another one starts empty.
- A member can get the file of an app they can use, with its source if the author put it in.
- Every member who can use an app sees who added it. Only those with *Manage apps* see which roles can use it.
- **Try it first** runs the app on that computer only, with made-up members and data. It gets no names or
  data from the server, and nothing it does is sent.
- The audit log says who installed, changed, updated, removed, brought back or deleted an app. When the server
  deletes one after 7 days, no name is there.

The limits are in section 7. A deleted account takes everything it added with it. Members can't
export or delete it themselves yet.

## 9. Link previews (SSRF)

The server considers the first three distinct HTTP, HTTPS or public `nostr:` links in a new
message, skipping those enclosed in angle brackets and links with a
`/join` path and a fragment. Sideband invitation cards use local parsing. Editing a message can
remove cards or change their order. It does not initiate new fetches. A
worker rechecks the message before it attaches any results. Public metadata
expires after 24 hours and failed lookups after one hour. Each page and
oEmbed document is limited to 1 MiB, except that Google Photos share
pages can use up to 2 MiB. They share a five-second
deadline and each may follow up to three redirects. When a page omits
oEmbed discovery or refuses the request, the server can query a known
endpoint for YouTube, YouTube Music, X, Bluesky, TikTok, Flickr, Vimeo,
SoundCloud, Spotify, Deezer, Mixcloud, Figma, Dailymotion or Modrinth using the
public resource identifier. Host restrictions apply to
these requests too. The server reads selected fields from Open Graph,
Twitter cards and JSON-LD, in the order given in
[Link metadata](plan/notes/link-metadata.md). It sends post excerpts and a
single level of quoted text as plain text. Control characters and marks that
reorder text are removed. Publisher scripts never run, and publisher HTML is
never sent to the app.

A link to a file gets a card from the headers of the response: the type, the
name and the size the site gives. The server closes the connection without
downloading the file. The app never downloads one either, and opening the
card opens the link in the browser. The type on the card is the one the site
declares, so a name ending in `.pdf` can't make a program look like a document.
When a link redirects to another site, the card names both.
A site the owner blocked isn't asked about through its provider's oEmbed
endpoint either.

For a DOI, the server also asks `doi.org` for citation data. That request
follows redirects to the agency that registered the DOI, such as Crossref or
DataCite, under the same checks. It has a deadline of 10 seconds, because
those agencies can be slow. Blocking `doi.org` stops it.

Documents, code and calendars can be private, so these rules apply to them:

- The server never signs in, asks for access or answers an invitation. A page
  that sends it to a sign-in gets no card.
- It never requests a link that could answer a Google Calendar invitation, or
  a calendar feed: an address ending in `.ics`, Google's private `ical`
  addresses, published Outlook calendars and iCloud calendar shares. The
  check is repeated after every redirect. A response of type `text/calendar`
  is never read.
- A link that adds an event to a calendar is read from its address alone.
  Nothing is requested.
- Anyone who can read a message has the link in it, with any share key. The
  key is never copied into a card's text or sent to another provider. Dropbox
  puts it in the address of its cover, so readers get that address without its
  query. The database keeps the full address in the preview cache, because
  the server needs it to fetch the cover.
- When a shared file is downloaded from the provider's own storage address,
  the card doesn't name that address.
- Excerpts of code are short plain text and never run or rendered.

An RSS or Atom feed is one more page under the same limits. The parser never
loads external entities and never expands the ones a feed declares. It stops
after three items, 20,000 parts or 24 levels, and keeps at most 4 KiB of a
value. Episodes and links in a feed are never requested. The picture of the
feed follows the rules for other preview images.

The address of a private feed often contains the subscriber's key. The server
leaves out any value from the feed that repeats such a part of the address, and
its logs name the message and never the address. The message itself has the
address as it was written, so everyone who can read the message can use the key.

The server rejects credentials in URLs and checks host policy and DNS at
each hop. Any non-public answer blocks the entire lookup. The connection is
pinned to the first checked address and ignores proxy environment variables.
The following addresses are excluded. IPv4 0/8, 10/8, 100.64/10, 127/8,
169.254/16, 172.16/12, 192.0.0/24, 192.0.2/24, 192.88.99/24, 192.168/16,
198.18/15, 198.51.100/24, 203.0.113/24, 224/4, 240/4, broadcast; IPv6 `::`,
`::1`, `::/96` (IPv4-compatible), `::ffff:0:0/96` judged by its IPv4 address,
`64:ff9b::/96` judged by its IPv4 address, `64:ff9b:1::/48`, `100::/64`,
`2001::/32` (Teredo), `2001:db8::/32`, `2002::/16` judged by its embedded
IPv4 address, `fc00::/7`, `fe80::/10`, `fec0::/10`, `ff00::/8`.

### Public Nostr lookups

With link previews enabled, the server queries `nos.lol`, `relay.damus.io`
and `relay.primal.net` in parallel by default. This includes
recognized resource links on njump.me, primal.net, nostr.band and
nostrudel.ninja. Each contacted relay can see the server address and
which events, authors and quoted posts it requests. Sideband ignores
embedded relay hints and never authenticates or publishes.

Discovery is enabled by default. It allows a single additional hop after
a miss for a link that includes the author's key. Sideband asks the
configured relays for the author's signed kind 10002 list and may query
up to three public write relays outside the configured set. Discovered
relays require WSS on port 443. All relays are subject to the same
host rules, public DNS checks and connection pinning. Set
`previews.nostr_discovery = false` to restrict queries to configured
relays or `previews.nostr_relays = []` to disable relay lookups entirely.

The server checks the public reference, event ID, signature and query
match. Only profiles, text notes and long-form articles are eligible.
Events marked protected, expiring or carrying a content warning are
skipped. An exact ID lookup accepts the first verified match. For
profiles, addressed articles and relay lists, the newest verified
response in the collection window wins. Equal timestamps favor the
lowest event ID. Each query reads at most eight messages per relay,
each limited to 128 KiB. All queries share the five-second preview
deadline. A verified signature establishes
authorship by a key. Profile names and pictures are self-reported.

### Preview images

**Settings → Privacy → Show link previews** defaults to on. Turning it off
shows plain links and prevents thumbnail requests from this device. Other
readers may still receive previews. The server can still fetch page metadata.
An external site can see the server address and request timing. Opening
the original link explicitly contacts that site from the reader’s browser.

For a visible card, the app sends the message ID and shared page URL to
the signed-in Sideband server. The server checks the session, conversation
access and current message links before lookup and again before returning
the image. The page URL only selects an existing card. The server chooses
the image address from stored metadata. The requested slot can only
select the main image, two additional images, the author portrait or the
site icon. The preview switch and host rules
on the server apply to this request as well.

When the main image fails, the server tries other addresses the page gives
for it: the secure Open Graph address, the Twitter card and the oEmbed
thumbnail, keeping at most two. A card that shows a single picture can also
use one of the page's other photos. A gallery never does, so no photo appears
twice. At most four addresses are tried within one ten-second deadline. The
app is never told which one was used or what the alternatives are.

Images require public HTTPS on port 443. Each address may redirect up to
three times, and every hop passes the same HTTPS, port, credential, host rule
and DNS checks as the first. The server
accepts PNG, JPEG, GIF and WebP images of at most 12 million pixels and
8,192 pixels on each axis. It re-encodes a single frame, discarding metadata
and trailing data. The app asks for one of five fixed sizes and can't ask for
any other. A site icon is at most 64 × 64 pixels and 32 KiB. Cards use at most 320 × 480, 640 × 960 or 1040 × 1560 pixels, and
the image viewer at most 1600 × 1200. The
result is a JPEG, or a lossless WebP when the image is transparent in places.
One over 512 KiB, or 1 MiB for the viewer, is made smaller until it fits.
Readers share a bounded in-memory cache of 96 entries for cards, 16 for
the viewer and 96 for site icons, so at most 67 MiB. An entry holds the result
for one size of a picture and its alternatives, so a broken main image isn't
requested again for each reader. Another size is downloaded separately.
Successful images expire 24 hours after the download,
failures after one second. The app never requests an image directly from
the publisher, including on retry.

Successful images are also [kept on the server's disk](#preview-images-on-disk),
so a restart doesn't request them again.

The app asks for the viewer's size only when a reader opens an image, or moves
to it with Previous or Next, so the publisher sees one more request from the
server and none from the reader. Every request passes the same checks on the
message, its current links and the reader's access, before and after the
download. The viewer closes when the message, the link or the previews go
away. **Open link** in the viewer is the only way from it to the publisher's
page, and opens the shared URL in the browser.

#### Preview images on disk

The server keeps the images it re-encoded in `<data dir>/thumbnails/`. It never
stores the publisher's original file, and it doesn't store failures.

- **What a file holds:** the image, its type, the time of the download and a
  checksum. File names are SHA-256 hashes of the size and the image's
  addresses. Neither gives an address, a member or a message, and the cache
  never logs one.
  Someone who can read the folder can see the images, and can check whether an
  address they already know is among them. Only the server's account can read
  the folder on Linux and macOS. On Windows it has the permissions of the data
  directory.
- **How long:** 24 hours from the download, as in memory. A restart doesn't
  extend it. Expired files are removed at the start, every hour, and when they
  are asked for. Deleting a message or its link stops the image from being
  served at once, but its file stays until it expires.
- **How much:** 128 MiB unless `previews.image_cache_bytes` says otherwise,
  counted in blocks of 4 KiB and including the file being written. The oldest
  downloads are removed to make room. `0` keeps images in memory only.
- **What is checked first:** the session, access to the conversation, the
  link in the message, the preview switch and the host rules, exactly as
  for a download. The image is kept under a hash of the host rules it was
  downloaded with, because its address may have redirected through other
  sites. When the rules change, the next start removes every kept image, so
  one that came from or through a newly denied site can't be served.
  Turning previews off removes them too.
- **When something goes wrong:** a file is written under a temporary name and
  renamed when it is complete. A file that is damaged, too large or
  unreadable is removed and the image is downloaded again. If the disk is full
  or can't be written, the server logs one warning and uses memory only until
  a write succeeds.

Pictures in the preview of a webhook post are kept in memory only, because
the post may never be sent. Backups don't include the folder. To clear it, see
[Preview images on disk](self-hosting.md#preview-images-on-disk).

#### Pictures from particular providers

Some providers need care so a picture is never passed off as something else.
Sideband only uses what they answer to an ordinary request without an account.

- **Bluesky:** a post shows its own photos or the still of its video. When it
  has neither, Bluesky offers the author's portrait, which is only used as a
  portrait. Profile banners are ignored, and so is the artwork of a link in
  the post, which belongs to the linked page. Bluesky doesn't list the
  pictures of a quoted post.
- **Nostr:** a note's pictures come from its signed text and `imeta` tags,
  including the still of a video. A tag's `fallback` addresses count as other
  addresses for the main image. Pictures in a quoted note aren't shown.
- **X:** posts have a text card only. The page has no metadata and the public
  oEmbed answer has no picture. Pictures would need the X API and a
  credential, which is a separate decision.
- **Google Maps:** labels come from the address after redirects. Google's map
  is shown only when it is centred on the view in that address and contains
  the place or stops the address gives positions for. Otherwise Google draws
  the area around the server, which would be wrong and hint at where the
  server is, so the card has text only. A link that ends on `maps.google.com`
  can stop at Google's consent page and then has no card. A map for every
  place would need a Google Maps Platform key, also a separate decision.
- **Apple Maps:** the same rule. The map on the page is kept when it marks the
  place, or when it lies where the link points. A search without a position
  has text only.
- **OpenStreetMap:** text only. Its pages have no picture of a place, and
  Sideband doesn't request map tiles.

### Cards from bots and webhooks

Anyone with a webhook address can send a card, so nothing in one is trusted.
The [format](plan/notes/card-format.md) has no markup, script, colour or
size. The server checks a card in `cards::check` and keeps only what passed:
an unknown field is never stored, even next to a fallback. Members can't send
cards.

- A webhook's token is checked before its body is read, so a stranger gets
  the same `404` for any body. Whoever has the token is told what to fix.
- Addresses must be `https://` without a username or password. They are stored
  as the URL parser writes them, so the site a reader sees and the one that
  opens can't differ. A look-alike site shows in its ASCII form.
- A button's label can't have line breaks, hidden characters or characters
  that change reading direction. A button may open an address on a private
  network, because the reader's browser opens it and the server never does.
- A picture's address is refused if it is visibly private. The server fetches
  pictures, under every rule in [Preview images](#preview-images), including
  the DNS check, the host rules and the switch that turns link previews off.
  The app asks for a picture by its place in a message it can see, never by
  address. With link previews off in the app, it asks only when the reader
  chooses **Show picture**.
- The preview in webhook settings is the one exception, because its post has no
  message yet. The app sends the whole post, the server checks it and fetches
  the picture under the same rules. Only a member with `MANAGE_SERVER` can do
  this. They could already have the server fetch a picture by posting it.
- A test from the settings needs `MANAGE_SERVER`, not the webhook's token. It
  is marked **TEST** for everyone, and the audit log says who sent it.
- The app shows a card's text as written, without Markdown or links. A button
  always shows the site it opens, however long, and the full address on hover
  and keyboard focus.
- What a member follows is private. The server never tells the sender, a
  manager or another member, in an answer, an event or the audit log. Losing a
  channel hides its topics and stops their alerts.
- Anyone with the webhook's address can add to a group that is waiting in it,
  as they can post there. **Post now** needs `MANAGE_SERVER` and is in the audit
  log.
- Posts from bots and webhooks have a square icon and an **APP** tag, so one
  using a member's name still looks different.

### GIF search and playback

When the operator [enables Gifbox](self-hosting.md#optional-gif-search),
signed-in members can search its public catalog and request clips by ID.
The server can see the search terms and requested IDs. Gifbox receives
requests from the server, including search terms and the server's API key.
Readers do not contact Gifbox directly. Chat permissions still govern
who can post a GIF or read the message that contains it.

The server limits searches and downloads per account. It caches catalog
metadata for up to two minutes and accepts media URLs only from Gifbox
metadata on `gifbox.me` or its subdomains over HTTPS without redirects.
Messages store an ID. A removed clip or disabled integration can therefore
leave a message without playable media.

## 10. Fuzzing

`fuzz/` is a separate cargo-fuzz workspace. Targets:

| Target | Input | Checks |
|---|---|---|
| `control_frames` | one control frame, both envelope types | protobuf decode: no panic, round-trip equality |
| `control_stream` | a control stream in arbitrary chunks, both envelope types | `ss_net::control::FrameDecoder`, the parser both peers run: same messages and outcome as a whole-buffer reference parse, never reads past a frame, oversize prefixes rejected, errors sticky, round-trip equality |
| `video_group` | a video group stream in arbitrary chunks | `ss_net::media::stream::GroupParser` (behind `read_header` and `GroupReader`): same items as one whole-stream feed, items re-encode to exactly the bytes consumed, frame limits hold, errors sticky |
| `media_headers` | datagram and video stream headers | byte-exact re-encode |
| `mentions` | message bodies | mention parser and preview URL extractor invariants |
| `preview_html` | fetched HTML or a feed, plus oEmbed JSON | terminates, clipped fields, http(s)-only URLs |
| `multipart_upload` | upload request bodies | size cap, file-name normalization |
| `emoji_image` | a custom emoji upload | `ss_server::emoji::image::prepare`: no panic; whatever passes is PNG, JPEG or GIF within the size box and frame limit, and passes again unchanged |
| `card` | the card of a bot or webhook post | `cards::check`: no panic; whatever passes keeps every limit, has only https addresses, and passes again unchanged |
| `icc_profile` | a colour profile | `ss_server::emoji::icc::sanitize`: no panic; a kept profile is within the size its kept tags allow and passes again unchanged |

Until T-101, `control_frames` read its chunks through `ss_proto::read_frame`,
which only tests call; the production readers had no target. Both stream
parsers are now sans-IO state machines that the QUIC readers drive, so the
targets exercise the code that runs.

There is no Markdown parser on the server; it stores raw text. `.github/
workflows/fuzz.yml` runs every target for 10 minutes on manual dispatch. The
first run of `preview_html` found a hang: a non-name byte inside a tag stalled
the attribute loop forever (fixed in `previews::parse`, regression test added).

## 11. Dependencies

`cargo deny check` runs in CI over the graph with every feature enabled:
RustSec advisories and yanked crates fail, licenses are a permissive
allow-list with per-crate exceptions recorded in `deny.toml`
(CDLA-Permissive-2.0 for the Mozilla root stores, MPL-2.0 for
`audio_thread_priority` and Tauri's CSS and directory helpers), crates.io is
the only source. T-061 dropped the unmaintained `rustls-pemfile`
(RUSTSEC-2025-0134) for `rustls-pki-types` PEM parsing and updated `h2` past
RUSTSEC-2026-0258.

The only ignored advisory is the [chrono maintenance notice](https://rustsec.org/advisories/RUSTSEC-2026-0543.html).
The server uses chrono for retention dates and the upload CLI. Its ACME
dependency also uses chrono. Remove the exception once both have migrated.

The December dependency refresh removed the exception for
[RUSTSEC-2026-0459](https://rustsec.org/advisories/RUSTSEC-2026-0459.html).
SQLx 0.9.1 now uses `libsqlite3-sys` 0.40.0 with bundled SQLite 3.54.1.
Only the server links SQLite in production. Keep its data directory private
and restore only trusted backups. A foreign archive can include a write-ahead
log alongside the database.

Build tooling is pinned too. Actions are pinned by commit, and the Docker
base images and the release BuildKit image (`.github/buildkit/Dockerfile`)
by digest; Dependabot updates all of these. It does not update the Rust
version (`rust-toolchain.toml` and the workflow `toolchain` inputs), the
nightly used for fuzzing, the `cargo-deny` and `cargo-fuzz` versions that
`taiki-e/install-action` installs (the newest, unpinned), the runner images, or
the NSIS and WiX tools that Tauri downloads while bundling.

Release signing keys are kept out of every job that installs or builds
dependencies. The platform build jobs are in no environment and get no secret.
Windows code signing has its own job since T-111 (see `docs/release.md`,
"Windows"): the build runs `tauri build --no-bundle` without the certificate,
and `windows-signing`, on a fresh runner, checks the uploaded executable before
any secret, imports the PFX, and runs `tauri bundle`, which signs the
executable, the NSIS plugins, the uninstaller and both installers. That job runs
no package manager, `cargo build` or dependency script. The only third-party
code it runs after the import is the Tauri CLI, fetched as the two tarballs
`apps/desktop/pnpm-lock.yaml` pins and checked against their sha512 integrity,
`cargo metadata --no-deps`, signtool, and the NSIS and WiX tools Tauri downloads
and checks by hash. The key is imported non-exportable, which code running as
the same administrator user could bypass, so the protection is that nothing
from the build runs in that job. As for macOS and the updater key, the job signs
whatever the build produced: a compromised npm or crates.io dependency can still
ship code inside a signed release, but it cannot use or take the key.

## 12. Known gaps

- Fuzz targets have not yet run the 1 h each that T-061 asks for, and
  `fuzz.yml` has never been dispatched. Tracked as T-067.
- Files saved from chat carry no download mark on Linux, which has no
  equivalent. macOS and Windows mark them (T-104).
- The `windows-signing` job (section 11, T-111) has not run on GitHub yet.
  Until a dispatched test build passes `signtool verify /pa` on the
  executable, the uninstaller and both installers, Windows signing is
  unverified.
- A ban recorded by the operator CLI ends a bot's open event streams only
  at their next 30 s recheck (a ban from the app ends them at once). Events
  between two of a bot's streams are not replayed (T-080).
- Bots cannot upload attachments (T-080).
- The desktop app's `sideband-emoji:` handler and the CSP that allows it
  are covered by tests only (T-121): no running webview has loaded an emoji
  image yet, on macOS (WKWebView), Windows (WebView2) or Linux (WebKitGTK).
- Custom emoji images keep their pixel data as uploaded (T-120): the server
  removes metadata blocks but never decodes or re-encodes pixels, so
  arbitrary bytes can still ride inside compressed image data (bytes after
  the end of the zlib stream in `IDAT`, LZW codes a GIF decoder ignores,
  bytes inside a JPEG scan), and so can values that are part of how the
  image is coded (JPEG quantization and Huffman tables, the points of a
  kept colour profile's tone curves, up to 4096 per curve). Colour profile
  lookup tables, whose contents could carry anything, are never kept: a
  profile that needs them is removed. Any member can
  download them. They cannot run or be rendered as anything but the image:
  the image route serves only
  emoji images to signed-in members and bots, with the media type fixed by
  the sniffed format (`image/png`, `image/jpeg` or `image/gif`),
  `X-Content-Type-Options: nosniff`, and the sandboxing
  `Content-Security-Policy` of every public response (section 8), and the
  general attachment route refuses them. Re-encoding every upload would
  close this, at the cost of colour and animation fidelity.
- Search results are not cut to a byte budget as history pages are
  (T-123). A hit carries its message's reactions, at most 100 summaries:
  at the hard reaction ceilings with the longest custom emoji names they
  add about 380 KB to a page of 50 hits, the page the desktop asks for
  (`reactions_at_the_ceilings_fit_a_search_page`). The desktop reads a
  search page up to 1 MiB (raised from 512 KiB for this). A page whose
  excerpts are also long (an excerpt is up to 48 words, which can be a
  whole 4,000-character message) can still pass 1 MiB, and the desktop then shows a search
  error; a page of 100 hits, the most a request may ask for, passes it
  sooner. Bots have no search route.
- Nothing limits how often an app may send a large view (section 8.3). Ten apps
  that did so without pause made Sideband's window grow to about 0.6 GB for some
  seconds. This must be closed before apps are drawn (issue #244).
- While apps misbehave, voice lost some packets on CI's Macs with 3 cores. The
  test can't tell whether the apps caused it, so it must be tried on a real Mac
  with few cores before anyone outside the project installs an app (issue
  #239). With an open microphone, voice passed on a Mac and is not tested on
  Windows and Linux.
- Members and role grants are not capped, so a guild past the bound in
  section 7 (about 1,000 long profiles with 32-byte usernames, 8,000 typical)
  refuses every `Hello` until it shrinks. Roles and channels are capped so
  that no member can reach the bound by creating them (T-109, T-112);
  member paging, a protocol change, would lift the rest.

## 13. Review of 2026-11-09

A full read of the code at `d861a0a` found defects and plan drift, recorded
as T-081 to T-101 in [`tasks/INDEX.md`](plan/tasks/INDEX.md). The findings
that changed a guarantee this document states:

| Task | What was not true | Now | Status |
|---|---|---|---|
| T-090 | Role and override edits could grant bits the actor lacks; channel commands worked on channels hidden from the actor; seats survived losing `VIEW_CHANNEL` or `CONNECT`; the documented owner did not exist | Fixed, section 5 and `03-data-model.md` | done |
| T-091 | One member could push another's `Welcome` past 1 MiB with group DMs, and event bursts were dropped on open connections | Fixed, sections 6 and 7 | merged; VPS load check open |
| T-092 | Transfers were buffered in memory and uploads read before the permission check; a deleted message's files stayed downloadable; the TLS-ALPN listener had no cap or deadline; `ss-server` with no subcommand started the unauthenticated spike on `0.0.0.0:443` | Fixed, sections 2, 4 and 8, `02-protocol.md` §6 | done |
| T-093 | A stolen token could not be revoked; "resume token" lifetimes were misdescribed | Fixed, section 4 | merged; in-app checks open |
| T-094 | A message deleted while its link preview was fetched was republished in full; permission reloads could race and leave a demoted user's old rights | Fixed (`01-architecture.md`, `02-protocol.md`) | done |
| T-095 | The webview could load the store plugin and read `sessions.json` (every bearer token); the shell skipped the workspace lints | Fixed, `04-conventions.md` Frontend | merged; installed-build checks open |
| T-096 | Evidence exports include server addresses | Open | in progress |
| T-097 | Any branch could publish a signed update; signing secrets were in the whole build's environment; server images were not tied to a tested commit | Fixed in the workflows (`docs/release.md`) except Windows signing (T-110) | merged; needs GitHub environments and a first real run |
| T-098 | `check-deps.sh` passed when `cargo tree` failed; the public-repo check missed `*pins.json`; the sample Compose ran without dropped capabilities or limits | Fixed in `deploy/` | merged; VPS backup/restore open |
| T-101 | The fuzz targets did not exercise the parsers that run; the router rejected messages the protocol allows | Fixed, section 10 | done |
| T-104 | Saved files carry no download mark | `com.apple.quarantine` and `Zone.Identifier` on every saved file; Linux noted in section 12 | merged; Gatekeeper, SmartScreen and Windows CI checks open |
| T-105 | Shell permission hints are derived in several places | Open, section 12 | todo |

Hands-on checks for these tasks are in
[`tasks/ACCEPTANCE.md`](plan/tasks/ACCEPTANCE.md).
