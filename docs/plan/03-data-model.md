# Data model

SQLite, WAL mode, `sqlx` with embedded migrations in
`crates/ss-server/migrations/` (the listing below is the schema after
0008, with later changes marked by their number). All ids are ULIDs stored as 16-byte BLOBs
(`ss_core::Id`). Timestamps are `INTEGER` Unix milliseconds. Soft deletes only
where history matters (messages, channels).

## Tables

```sql
users            (id PK, username UNIQUE COLLATE NOCASE, display_name, password_hash,
                  avatar_attachment_id NULL, kind INTEGER /*0 user,1 bot*/, created_at,
                  disabled_at NULL)
sessions         (id PK, user_id FK, token_hash UNIQUE, device_name, created_at,
                  last_seen_at, expires_at NULL)
invites          (id PK, code_hash UNIQUE /*0004: SHA-256 hex*/, created_by FK users,
                  max_uses NULL, uses, expires_at NULL, revoked_at NULL, created_at)

roles            (id PK, name, color NULL, permissions INTEGER /*u64 bitflags*/,
                  position INTEGER, is_default INTEGER /*the @everyone role*/,
                  created_at)
user_roles       (user_id FK, role_id FK, PRIMARY KEY(user_id, role_id))

channels         (id PK, kind INTEGER /*0 category,1 text,2 voice,3 dm,4 group_dm*/,
                  name, topic NULL, parent_id FK channels NULL, position INTEGER,
                  voice_profile TEXT NULL /*voice|music|low_latency*/,
                  voice_bitrate INTEGER NULL, user_limit INTEGER NULL,
                  created_by FK users, created_at, deleted_at NULL)
channel_members  (channel_id FK, user_id FK, PRIMARY KEY(channel_id,user_id))  -- DMs only
channel_overrides(channel_id FK, role_id FK, allow INTEGER, deny INTEGER,
                  PRIMARY KEY(channel_id, role_id))

messages         (id PK, channel_id FK, author_id FK users NULL, webhook_id FK NULL,
                  content TEXT, reply_to FK messages NULL, created_at, edited_at NULL,
                  deleted_at NULL,
                  mentions_everyone INTEGER DEFAULT 0 /*0002: @everyone in content*/,
                  webhook_name NULL /*0003: name shown for a webhook post*/,
                  card TEXT NULL /*0026: json list of the checked card's parts*/,
                  is_test INTEGER DEFAULT 0 /*0027: sent by a manager to try a webhook*/,
                  topic_id FK topics NULL /*0028*/,
                  post_group TEXT NULL /*0028: json count, label and lines*/)
topics           (id PK, channel_id FK, sender_id /*webhook or bot*/, key TEXT, name,
                  UNIQUE(channel_id, sender_id, key))  -- 0028
topic_followers  (user_id FK, topic_id FK, PRIMARY KEY(user_id, topic_id))  -- 0028, private
message_followers(message_id FK, user_id FK, PRIMARY KEY(message_id, user_id))
                  -- 0028: who followed the topic when it was posted; counts as a mention
message_mentions (message_id FK, user_id FK, PRIMARY KEY(message_id,user_id))
apps             (id PK, rules TEXT /*json, checked*/, everyone INTEGER /*0: only app_roles*/,
                  installed_by FK users, installed_at, version INTEGER /*never sent*/,
                  revision INTEGER, removed_at NULL)  -- 0034; 0035: kept for 7 days when removed
app_files        (app_id PK FK, author_key BLOB, name_id, name, version, author, places, hash BLOB,
                  size, file BLOB, UNIQUE(author_key, name_id))  -- 0035: the file as it was signed
app_roles        (app_id FK, role_id FK, PRIMARY KEY(app_id, role_id))  -- 0034: who may use it
app_entries      (app_id FK, id, list TEXT, round TEXT /*its first date, or empty*/, user_id FK,
                  at, changed NULL, version INTEGER /*never sent*/, size INTEGER, item TEXT /*json*/,
                  PRIMARY KEY(app_id, id))
                  -- 0034: read only through crate::apps, which decides who sees what
app_pointers     (app_id FK, target /*an entry's id*/, entry_id FK, PRIMARY KEY(app_id, target, entry_id))
                  -- 0034: to empty what points at an entry that is removed
message_nonces   (user_id FK, nonce TEXT, message_id FK, created_at,
                  PRIMARY KEY(user_id, nonce))  -- 0005: SendMessage replay dedupe
message_search   FTS5(content) over view searchable_messages (rowid, content of
                  messages not deleted), kept by triggers  -- 0006
attachments      (id PK, uploader_id FK, message_id FK NULL, filename, mime, size,
                  sha256, width NULL, height NULL, storage_path, created_at)
link_previews    (url_hash PK, url, status INTEGER, title NULL, description NULL,
                  image_url NULL, site_name NULL, fetched_at, expires_at,
                  alternates NULL /*json; 0033: server only*/)
message_links    (message_id FK, url_hash FK, position INTEGER,
                  PRIMARY KEY(message_id, url_hash))
message_pins     (seq PK, message_id FK UNIQUE, channel_id FK,
                  pinned_by FK users, pinned_at)  -- 0039 (#191)
read_states      (user_id FK, channel_id FK, last_read_message_id,
                  PRIMARY KEY(user_id, channel_id))

bans             (id PK, user_id FK, banned_by FK users, reason NULL,
                  created_at, expires_at NULL, lifted_at NULL)
audit_log        (id PK, actor_id FK NULL, action TEXT, target_kind TEXT,
                  target_id BLOB NULL, details TEXT /*json*/, created_at)
webhooks         (id PK, channel_id FK, name, token_hash UNIQUE, created_by FK,
                  created_at, revoked_at NULL)
webhook_post_ids (webhook_id FK, post_id TEXT, created_at,
                  message_id FK NULL /*0029; NULL: joined a group*/,
                  PRIMARY KEY(webhook_id, post_id))  -- 0028: kept 30 days
waiting_groups   (id PK, webhook_id FK, key TEXT, name, post TEXT /*json: the newest post*/,
                  posts INTEGER, first_at, post_at, closed INTEGER)  -- 0028
waiting_lines    (group_id FK, place INTEGER, line TEXT,
                  PRIMARY KEY(group_id, place))  -- 0028
bot_tokens       (id PK, bot_id FK users, token_hash UNIQUE /*SHA-256 hex*/,
                  scopes INTEGER /*u64 bitflags*/, created_by FK users NULL
                  /*NULL: operator CLI*/, created_at, revoked_at NULL)
                  -- 0008 (T-080): at most one live token per bot
server_settings  (key PK, value TEXT)  -- name, description, icon, registration_mode,
                                         -- server_password (optional Argon2id verifier on Open),
                                         -- owner_invite until the first account,
                                         -- emoji_max_bytes, emoji_max_frames,
                                         -- emoji_max_count, emoji_adds_per_window,
                                         -- emoji_revision (0017),
                                         -- emoji_advertised (written at start),
                                         -- reaction_max_emoji,
                                         -- reaction_max_per_member (0018)
custom_emoji     (id PK, name UNIQUE /*lowercase*/, attachment_id FK UNIQUE,
                  created_by FK users, created_at, animated INTEGER)
                  -- 0017 (#78, T-120)
custom_emoji_removed (name PK, removed_at, removed_by FK users NULL)
                  -- 0017: removed names, held 30 days for MANAGE_EMOJI
message_reactions (message_id FK messages ON DELETE CASCADE, user_id FK users,
                  emoji TEXT /*1-64 bytes*/, created_at, custom_name TEXT NULL,
                  PRIMARY KEY(message_id, user_id, emoji)) WITHOUT ROWID
                  -- 0018 (#79, T-123), custom_name in 0019
message_emoji_refs (message_id FK messages ON DELETE CASCADE, start_byte,
                  byte_len, emoji_id NULL, PRIMARY KEY(message_id, start_byte))
                  WITHOUT ROWID -- 0019
```

Indexes: `messages(channel_id, id DESC)`, `messages(author_id)`,
`attachments(message_id)`, `sessions(user_id)`, `bans(user_id, lifted_at)`,
`audit_log(created_at)`, `link_previews(expires_at)`,
`message_nonces(created_at)`, `channel_members(user_id, channel_id)`
(migration 0007, T-109: the DM page and the group-DM count look members up
by user), and the partial unique `bot_tokens(bot_id) WHERE revoked_at IS
NULL` (migration 0008), and `message_reactions(message_id, emoji,
created_at, user_id)` (migration 0018: per-emoji counts, the first-added
order and the who-reacted pages).

A bot (`users.kind = 1`, T-080) has no usable password (`password_hash` is
not a PHC string, and login skips bot accounts) and never a `sessions` row.
It signs in with its live `bot_tokens` row.

A custom emoji's image is an `attachments` row with no message that no
avatar, icon or message may use, and that the general download route never
serves; removing the emoji deletes both rows in one transaction, and the
blob when no other row shares it. The unlinked-upload cleanup skips these
rows. The image is stored with the metadata that could expose personal
information removed (`02-protocol.md`, Custom emoji), so its size and
SHA-256 are those of that file, and its width and height are as shown after
the EXIF orientation it keeps. The
adjustable emoji limits are stored as plain values and clamped, when read,
to the ceilings in `config.toml`; a `SetEmojiLimits` writes only the values
it names. `emoji_revision` is 32 hex digits of random bytes that change on
every add and remove and whenever the limits in force or the ceilings
change; `emoji_advertised` records the limits and ceilings last advertised,
so a start after a `config.toml` edit can tell.

Migration 0019 records custom emoji by server-local upload ID. Each
`message_emoji_refs` row names one UTF-8 byte range in the stored message.
A null ID protects literal text. There is no foreign key to the active
catalog because deleting an image must preserve its references. After
the schema change, the server reconstructs upload lifetimes from local
create/delete audits and the live catalog. It commits the backfill and
`server_settings.migration.emoji_ids` value `done` together before serving.
See the [upgrade procedure](../self-hosting.md#custom-emoji-upgrade).

A `message_reactions` row is one member's reaction to one message. Its key
is a built-in catalog emoji with every U+FE0F removed, `c:<ULID>` for a
known upload, or `l:<ULID>` for an unresolved group per message and name.
`custom_name` retains the lowercase fallback spelling for either custom
key. A soft delete clears both tables for the message. Cascades cover
a hard delete. A member who leaves keeps their rows. The two limits
(`reaction_max_emoji`, default 50, and `reaction_max_per_member`, default
23) are plain values clamped, when read, to the `config.toml` ceilings, and
checked in the write transaction that adds a row; lowering one deletes
nothing.

Nonces are kept 5 minutes after the message was stored (`02-protocol.md`
§1.2). Message search (T-065, migration 0006) is an FTS5 external-content
table with the `unicode61 remove_diacritics 2` tokenizer; deleting or
soft-deleting a message removes it from the index, and `ss-server
reindex-search` rebuilds it.

Caps the handlers enforce, counted in the write transaction: at most 250
roles, the automatic baseline and seeded roles included (`limits::MAX_ROLES`, T-109); at most
500 live guild channels, categories included, and 65,536 UTF-8 bytes of
topic across them (`limits::MAX_CHANNELS`, `limits::CHANNEL_TOPIC_BYTES`,
T-112). DMs and soft-deleted channels do not count. A database already past
a cap keeps its rows; only additions are refused (`docs/security.md` §7).

### Leaving a group conversation

Only leaving removes a `channel_members` row. Banning, disabling or deleting
an account keeps its rows. A banned or disabled member still counts, since
they can come back. A deleted account does not.

A group DM is deleted when nobody is left in it: no member row, or only rows
of deleted accounts (`users.deleted_at`). Two things can cause that, and each
does it in its own transaction (`channels::delete_empty_group`):

- the last remaining member leaves;
- `ss-server user delete` deletes the last remaining member's account.

This soft-deletes the channel and its messages and clears their reactions and
emoji references. The upload cleanup then deletes the files as it does for
any deleted message. The check is part of the `UPDATE` itself. DMs, a
conversation with yourself and a group with one remaining member are never
deleted. Migrations 0030 (no member rows) and 0031 (only deleted accounts)
do the same once for the groups that were already abandoned.

### Text moderation

Migration 0021 adds `channels.slow_mode_seconds` with a default of zero.
The latest accepted post for each author and channel determines when the
next one can be sent. The index on `messages(author_id, channel_id, created_at DESC)`
also supports author lookups. Soft deletion preserves the posting time.

`member_timeouts(user_id PRIMARY KEY, expires_at, reason)` holds at most one
deadline per member. A timeout is active exactly while its Unix millisecond
deadline is later than the server clock. Lifting it deletes the row.
Authorization, deadline changes and the audit record share a transaction.

## Permissions

`ss_core::Permissions` is a `bitflags! u64`:

| Bit | Name | Grants |
|---|---|---|
| 0 | `ADMINISTRATOR` | Everything; bypasses overrides. Only an administrator can grant it |
| 1 | `MANAGE_SERVER` | Server settings, invites, webhooks |
| 2 | `MANAGE_CHANNELS` | Create/update/delete/move channels they can see, overrides on them |
| 3 | `MANAGE_ROLES` | Create/update/delete roles below own highest role; assign them |
| 4 | `MANAGE_MESSAGES` | Delete others' messages, pin |
| 5 | `KICK_MEMBERS` | |
| 6 | `BAN_MEMBERS` | |
| 7 | `MUTE_MEMBERS` | Server mute/unmute |
| 8 | `MOVE_MEMBERS` | Move users between voice channels |
| 9 | `VIEW_CHANNEL` | See channel and read history |
| 10 | `SEND_MESSAGES` | |
| 11 | `ATTACH_FILES` | |
| 12 | `MENTION_EVERYONE` | |
| 13 | `CONNECT` | Join voice channel |
| 14 | `SPEAK` | Send audio |
| 15 | `STREAM` | Share screen (phase 5) |
| 16 | `CREATE_INVITES` | |
| 17 | `VIEW_AUDIT_LOG` | |
| 18 | `CHANGE_NICKNAME` | Change own display name |
| 19 | `CREATE_CHANNELS` | Create permanent text and voice rooms |
| 20 | `CREATE_EMOJI` | Add custom emoji, and remove the ones you added while you hold it |
| 21 | `MANAGE_EMOJI` | Remove any custom emoji and change the emoji limits; does not allow adding |
| 22 | `ADD_REACTIONS` | React to messages you can see. Taking your own reaction back needs no bit; nobody removes another member's |
| 23 | `TIMEOUT_MEMBERS` | Apply and lift text timeouts on lower-ranked members. Independent of server voice mute and off by default. |
| 24 | `MANAGE_APPS` | Install, configure and remove [apps](07-sideband-apps.md#managing-apps). Opens nothing that is sealed. Off by default |

`channel_admins(channel_id, user_id)` records explicit room administrators. Creating a text or voice room and assigning its human creator share a transaction. Managers can revoke that grant independently of the historical `created_by` field. Upgrading leaves existing rooms and role grants intact.

Fresh databases initialize **User** (the implicit `EVERYONE_ROLE_ID`) at
position 0, **Mod** at 1 and **Admin** at 2 after migrations. Only Mod gets a
generated ID. Its initial grants are `KICK_MEMBERS | TIMEOUT_MEMBERS |
MANAGE_MESSAGES | MUTE_MEMBERS | MOVE_MEMBERS`. Nobody holds Mod until
assigned. Reopening a database does not reapply this setup. Existing servers
keep their current names, ranks and grants. The `@everyone` mention remains
independent of the automatic role’s display name.

Default automatic role permissions include `VIEW_CHANNEL | SEND_MESSAGES | ATTACH_FILES |
CONNECT | SPEAK | STREAM | CREATE_INVITES | CHANGE_NICKNAME | CREATE_EMOJI |
ADD_REACTIONS`. Migration 0018 adds `ADD_REACTIONS` to every existing
`@everyone`; a channel override can still deny it. Migration 0017 adds `CREATE_EMOJI` to an existing `@everyone` only when it
holds `ATTACH_FILES`, so a server that stopped members posting images does
not start publishing emoji images. Default `Admin`
role: `ADMINISTRATOR`. The owner (first user) gets `Admin`. The seeded `Admin`
role cannot be deleted and cannot lose `ADMINISTRATOR`, so `role grant-admin`
always has a role to grant.

Resolution for user `u` in channel `c`:

```
base   = OR(permissions of u's roles) | @everyone.permissions
if base has ADMINISTRATOR → allow all
for each role r of u (plus @everyone), override = channel_overrides[c][r]:
    base = (base & ~override.deny) | override.allow
DM channels: VIEW_CHANNEL|SEND_MESSAGES|ATTACH_FILES|ADD_REACTIONS iff u ∈ channel_members
```

Bots: a bot account holds only the bits that its roles grant (as above,
overrides included) and its live token's `scopes` contain, and never
`CONNECT`, `SPEAK` or `STREAM`. `ADMINISTRATOR` applies only when both grant
it. Without a live token its scopes are empty. A token's scopes may only hold
bits its issuer holds on the server (the operator CLI may issue any). Role
positions, and so the hierarchy rule, are unchanged.

Hierarchy rule: an actor may kick/ban/mute/edit-roles-of a target only if
`actor.highest_role.position > target.highest_role.position`. Moving a member
between voice channels is looser (#113): `actor.highest_role.position >=
target.highest_role.position`, so members with the same top role can move each
other. An administrator may act on anyone, including another administrator,
and a non-administrator may never act on an administrator, whatever the
positions. Nobody moves themselves; that is a join. Roles can only be
granted/edited if positioned below the actor's highest role.

There is no owner above the administrators. The first user is an administrator
like any other, so give `ADMINISTRATOR` only to people trusted with the whole
server: one administrator can ban or demote another. The operator's CLI
(`role grant-admin`, `user unban`) is the recovery path. (T-090 chose this over
adding an owner column; the earlier text here promised an owner who always wins,
which the code never had.)

Granting rule: nobody can grant a bit they do not hold. A role create, a role
edit, and a role assignment may only add bits the actor holds on the server.
An override may only add `allow` bits the actor holds in that channel. Bits a
role or override already has may stay, and removing bits is not a grant.
`deny` masks are not limited.

Visibility rule: a command that names a channel needs `VIEW_CHANNEL` on it, and
a channel the actor cannot see answers as not found. This covers overrides,
channel update, move, and delete, a new parent category, and both channels of a
`MoveUser`. A category delete that would remove a channel the actor cannot see
is forbidden.

Voice seats follow permissions. After every command that changes them, a
seated member who lost `VIEW_CHANNEL`, or `CONNECT` on a seat they joined
themselves, is removed and the leave is announced. A seat placed by `MoveUser`
keeps bypassing `CONNECT` but not view. A resume rechecks the leased seat before
restoring it. Banning a member revokes every open invite they created.

Every command handler calls `perms.require(user, channel?, Permissions::X)`.
A table-driven test in `ss-server/tests/permissions.rs` covers every command.
`ss-server/tests/authorization_audit.rs` scans the handler source and fails
when a command or HTTP route is unclassified or its handler stops reaching
its permission check (see `docs/security.md` section 5).

## Ids and ordering

ULIDs give time-ordered ids, so `messages.id` doubles as a cursor for
pagination (`before=<id>`), and clients can sort without timestamps.

Plain ULIDs from one millisecond sort randomly. Message ids do not: the server
makes each one while it holds the write connection, after the newest message
id in the database, so messages sort in the order they were saved, whoever
sent them. When the clock has not passed that newest id (the same millisecond,
or a clock that moved back), the new id is the newest one plus a random step.
Unread counts, read positions and catching up after a reconnect compare message
ids and follow the same order. Other ids stay plain ULIDs.

The order survives a restart and a clock that moves back by up to a day. Until
the clock catches up, message ids carry the newest time seen, while `created_at`
shows the server's clock. If the clock was more than a day ahead and is
corrected, new messages use the corrected time at once. They keep their own
order but sort before the messages dated ahead, and members who read one of
those see no unread messages in that channel until the clock is within a day of
it again. A clock that is far ahead dates new messages with that time, since
the server has no other clock to compare it with.
