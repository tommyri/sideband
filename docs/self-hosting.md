# Self-hosting guide

How to run a Sideband server for your group on a Linux VPS, from choosing an
install method to fixing the usual "connected but nobody hears anything"
problem.

This guide explains and decides; it does not repeat commands that live
elsewhere. The exact install, TLS, backup and upgrade commands are in
[deployment](../deploy/README.md), and every server command describes itself
with `ss-server <command> --help`.

> **Setting up a server?** Follow the [server guides](../website/src/content/docs/docs/server/index.mdx)
> instead. They're written for operators, and their commands were run on test
> servers. This page keeps the background and the details that other project
> documents link to.

> **Status.** Sideband is a development preview. Nobody outside the project
> has yet followed this guide on a fresh VPS; that check is open in the
> [acceptance matrix](plan/tasks/ACCEPTANCE.md). The backup and restore
> procedure and the NGINX renewal hook have also not been run on a real VPS
> yet (T-098). Report anything that does not work as written.

## 1. What you need

- **A Linux server** with a public address, x86_64 or arm64. Release binaries
  are static musl builds and the container image is published for both
  architectures, so the distribution does not matter. The deployment examples
  assume Ubuntu with systemd or Docker.
- **UDP reachable from the internet.** Voice and the control channel are QUIC,
  which is UDP only. There is no TCP fallback.
- **Optionally a domain name**, if you want a publicly trusted certificate
  and browser links that launch Sideband (section 5).
- **Sizing.** There is no measured minimum yet. Local load runs are in the
  [load test notes](plan/notes/load-test.md); the full-length VPS runs are
  still owed. The server forwards encoded audio and never decodes it, so CPU
  use is low for a friend group.
- **Upload for screen sharing.** The server never decodes or re-encodes
  video. It sends each viewer one rendition of a share, so its upload grows
  with every viewer. Measured on macOS at the 1080p30 preset (4 Mb/s ceiling)
  for T-074, per viewer:

  | Content | Full rendition (1080p30) | Low rendition (360p15) |
  |---|---|---|
  | Mostly static desktop | 0.9 Mb/s | 0.15 Mb/s |
  | Screen-like: typing, scrolling, a moving window | 1.8 Mb/s | 0.3 Mb/s |
  | Full-frame motion (games, video) | 4.0 Mb/s | 0.3 Mb/s |

  Small tiles, a playback limit, congestion or sustained viewer overload
  can select the low rendition. Each connection can briefly receive one
  extra full stream during an upgrade. Allow for this overlap, room voice,
  game sound (up to 128 kb/s per subscription), overhead and retries.
  An idle share retains its capture grant and local preview. The desktop
  stops outgoing share media after the relay reports zero viewers. When
  only low viewers remain, full video runs only during upgrades.
  To size the server, budget the
  preset's bitrate for each viewer: 4 Mb/s at 1080p30, 8 Mb/s at 1080p60,
  2 Mb/s at 720p30. Ten viewers of a full-motion 1080p30 share need about
  40 Mb/s of upload. The sharer uploads each rendition to the server once,
  whatever the number of viewers. **Nothing caps the viewers of one stream**
  (Discord caps one at 50), so the server's uplink is what limits a large
  audience. When it runs short, every viewer's link falls behind and the
  server moves those viewers to the low rendition; that case was not
  measured, only one slow viewer was. The relay's own CPU was about 1–1.5 %
  of a core.

Running the server on macOS from a source checkout works for development
(see the [README](../README.md#quick-start)). Windows is not a server target.

## 2. Pick an install method

| Method | When | Instructions |
|---|---|---|
| Docker Compose | Docker is installed, or you want upgrades to be `pull` and `up` | [Docker Compose](../deploy/README.md#docker-compose) |
| Binary and systemd | No Docker; one static file and a hardened unit | [Binary and systemd](../deploy/README.md#binary-and-systemd) |
| Compose behind host NGINX | The host already runs NGINX on TCP 443 with a domain certificate | [Host NGINX](../deploy/README.md#host-nginx-and-a-public-domain-certificate) |
| From source | Development and testing | [README quick start](../README.md#quick-start) |

Release binaries and images carry build provenance. Check them before
installing: [verify a download](release.md#verify-a-download).

Whichever you choose, also apply the
[UDP buffer settings](../deploy/README.md#udp-buffers). Without them QUIC
drops bursts of packets under load.

## 3. Ports

| Purpose | Protocol | Setting (`config.toml`) | Environment | Written by `init` | Compose files | Public? |
|---|---|---|---|---|---|---|
| Voice and control (QUIC) | UDP | `server.bind_quic` | `SS_BIND_QUIC` | `0.0.0.0:443` | `0.0.0.0:443` | Yes |
| HTTPS API: history, uploads, server info | TCP | `server.bind_http` | `SS_BIND_HTTP` | `0.0.0.0:443` | `0.0.0.0:443` | Yes |
| Health, metrics, connection list | TCP, plain HTTP | `internal.bind` | `SS_INTERNAL_BIND` | `127.0.0.1:9101` | published on host `127.0.0.1:9101` | **Never** |
| ACME HTTP-01 challenge | TCP | only with `tls.mode = "acme"` and `challenge = "http-01"` | | port 80 | optional override file | Yes, while used |

**One port number, both transports.** QUIC uses it on UDP and HTTPS on TCP.
The app uses 443 when an address has no port, and otherwise uses the port
given for both, so people can type just `voice.example.com`. If you move the
server, move `bind_quic` and `bind_http` to the same new port and give people
`host:port`. Only if HTTPS has to stay on another port does everyone need to
enter it as the HTTPS port in the app's **Advanced connection options**.

**Upgrading from an older release:** `ss-server init` used to write
`bind_http = "0.0.0.0:4430"`, and an existing `config.toml` is never
rewritten. Check yours (`sudo cat /var/lib/sideband/config.toml` under
systemd). Either move HTTPS to 443 (edit the file, or put
`SS_BIND_HTTP=0.0.0.0:443` in `/etc/sideband.env`), open TCP 443 and
restart, or keep 4430 and keep telling people to set it as the HTTPS port.
The Compose files already set both to 443. Servers already saved in the app
keep the ports they were added with.

To use other ports (for example next to a web server or TeamSpeak), see
[next to TeamSpeak](../deploy/README.md#next-to-teamspeak). Open the ports in
the [host firewall](../deploy/README.md#firewall-rules) **and** in your cloud
provider's firewall or security group, which is a separate layer on most VPS
providers. Never publish the internal listener or run the `spike`
subcommand on a public address: the spike lets anyone join without logging
in.

## 4. First start and the owner account

1. Install with the method you picked. On first start the server writes
   `config.toml`, the database and a TLS identity into its data directory,
   then prints two lines to its log: `owner invite: …` and `fingerprint: …`.
   Read them with `sudo journalctl -u sideband` or `docker compose logs`.
   Until someone registers, every start prints the same owner invite again.
2. Check the server answers. On the server itself:
   `curl -fsS http://127.0.0.1:9101/healthz`. From outside:
   `curl -k https://<host>:<https port>/api/v1/server` returns the server name
   and certificate fingerprint (`-k` because a self-signed certificate is not
   publicly trusted; compare the fingerprint instead).
3. In Sideband, add the server by address. For a self-signed server,
   compare **Security details** with the fingerprint in your private log
   before choosing **Trust and continue**. Use the owner invite with
   **Join with profile**. The first account gets the seeded **Admin** role.
   Keep that invite to yourself. See the [user guide](user-guide.md#add-a-server).
4. Open **Invites** on the connected server. Create a separate invitation
   for each friend, check the address and expiry, then choose **Copy link**
   or **Copy invitation** for a message containing the same link. If the
   clipboard is unavailable, select and copy the value before closing the
   result. Send it privately in a conversation your friend trusts.
   The link already carries the identity your app checked. Anyone who gets
   a usable link can try to join. Revoke it if it goes astray.

   A verified public domain at the connected address and ports can open
   a browser page at `/join`. Keep that path available over HTTPS through
   your reverse proxy. Self-signed servers and edited addresses use direct
   Sideband links. Either kind can be pasted into the app. If the server is
   on your LAN, make sure the address is reachable from your friend’s computer.
5. Review **Server administration → Server settings → Registration**.
   **Invite only** is the default. **Closed** blocks new memberships while
   preserving existing accounts and unexpired invitations. Choose **Open**
   and confirm **Save settings** to let anyone with the address join.
   Ordinary invitation links work as address shortcuts on Open servers.

   **Require a server password** is optional and starts off. If enabled,
   give members the password separately. Keep a copy in a secure place for
   administrators. Anyone reconnecting needs the current password, including
   admins. Changing it leaves live connections in place. Profile sync and
   pending device changes on a protected server need an active connection
   for that membership. See [Who can join](user-guide.md#who-can-join)
   and the [security model](security.md).

Lost the owner invite before anyone registered?
`ss-server invite create --owner` prints a new one; it fails once any account
exists.

### Running server commands

Every command takes `--data-dir`, which must be the server's own data
directory. List them with `ss-server --help`.

- **Docker:** run the binary inside the container, for example
  `docker compose -f deploy/docker-compose.yml exec sideband /ss-server user list --data-dir /data`.
- **systemd:** the unit's files belong to a dynamic user, so run commands as
  that same user, the way the
  [backup procedure](../deploy/README.md#systemd) does:

  ```sh
  sudo systemd-run --wait --pipe --collect \
    --property=User=sideband --property=DynamicUser=yes \
    --property=StateDirectory=sideband --property=UMask=0077 \
    /usr/local/bin/ss-server user list --data-dir /var/lib/sideband
  ```

  Running them directly as root can leave database files the server cannot
  write. This pattern is the deployment guide's, applied to other commands;
  it has not been run on a VPS yet.

Account removal and moderation from the command line:

| Task | Command | Note |
|---|---|---|
| Remove an account so the person can join again | `ss-server user delete --username …` | See [Delete an account](#delete-an-account) below |
| See or end sessions | `ss-server user sessions list` / `revoke --id … \| --all` | A running server closes the connections within 30 seconds |
| Make someone an administrator | `ss-server role grant-admin --username …` | Takes effect after a server restart; in the app it is immediate |
| Ban or unban | `ss-server user ban` / `unban --username …` | A live session stays connected until restart; banning from the app disconnects at once |
| Create a bot, or replace or revoke its token | `ss-server bot create --username … [--scopes VIEW_CHANNEL,SEND_MESSAGES]` / `list` / `reset` / `revoke --username …` | Prints the token once; see [writing a bot](bots.md) |
| Rebuild message search | `ss-server reindex-search` | See [message search](message-search.md#rebuild-the-index) |
| Review or remove message uploads | `ss-server uploads list` / `cleanup` | [Preview a cleanup](#cleanup-from-the-command-line) before confirming |

### Delete an account

There are no passwords to reset. A member who has lost every device and has
no backup of their profile cannot sign in to their account again. Delete the
account, then send them a new invite: they join with a new profile, and can
take the same username.

Administrators can do this in the app, in **Server administration → Members**:
open **⋯** beside the member and choose **Delete account…**. The same menu has
**Devices…**, which removes one lost computer and keeps the account. In the
app, everyone who is connected sees the change at once. The command does the
same from the server, also for an administrator's account:

```sh
ss-server user delete --username mika --data-dir /var/lib/sideband
```

The command:

- ends every session of the account. A running server closes its connections
  within 30 seconds;
- removes the account's profile membership and enrolled devices, its roles,
  its room administration and room invitations, and its read positions;
- revokes the open invites the account created;
- keeps the account's messages, attachments, direct messages, channels,
  webhooks, bans and audit entries. The account row stays as their author
  under the name `deleted-<id>` and is shown as **Deleted member**. It can
  never sign in again;
- deletes the group conversations where no other member is left, with their
  messages and files. Other deleted accounts do not count as members;
- writes a `user.delete` entry to the audit log.

The new account is a different member. It does not get the old account's
roles, direct messages or message history as its own.

If the person still has their profile and the server saved in Sideband, the
app keeps the old membership and the server declines it. They choose
**Remove server**, add the server again and join with the new invite. The
desktop app shows a deleted account's name on its old messages and leaves it
out of the member list, mention suggestions and member pickers.

After the command, clients that are connected keep the old name in their
member list until they reconnect. Restart the server to apply the change everywhere at once.

Bots are not deleted this way; revoke the token with `ss-server bot revoke`.

If you delete the last member, nobody is left to create invites. Run
`ss-server invite create --owner` for a new owner invite. It is also printed
the next time the server starts. Whoever joins with it gets the **Admin**
role.

## 5. Certificates

Pick one `tls.mode`:

| Mode | Use it when | What clients do |
|---|---|---|
| `self-signed` (default) | No public domain required | Match the private invitation, or ask for trust when only an address is available. Stop if the identity changes. |
| `acme` | The server has a DNS name pointing straight at it, and TCP 80 (HTTP-01) or TCP 443 (TLS-ALPN-01) reaches it | Validate the hostname and CA chain; renewals need no action |
| `files` | You already manage certificates, for example with Certbot behind NGINX | As `acme` when the certificate is publicly trusted |

Details of each mode, reloading and rotation are in
[TLS](../deploy/README.md#tls). How the app treats each kind of certificate,
and what pinning does and does not protect against, is in
[security §3](security.md#3-tofu-what-it-protects-and-what-it-does-not).

Things worth knowing before you start:

- With a self-signed certificate, the `tls/` directory **is** the server's
  identity. Back it up (backups do not include it) and keep it across
  reinstalls. A changed identity stops returning clients.
- `ss-server fingerprint` prints the current fingerprint at any time.
  `ss-server tls rotate` replaces a self-signed identity. Affected guests
  cannot accept a new one at the same address and voice port through Join.
  Restore the original identity from a trusted backup only if it is safe
  to reuse. If the key was compromised or unavailable, arrange a different
  endpoint with members over an independently trusted channel.
- A switch to public certificates that changes a saved leaf also needs
  a new endpoint. See [domain certificate validation](../deploy/README.md#host-nginx-and-a-public-domain-certificate).

## 6. Configuration

`ss-server init` writes `config.toml` with a comment on every key, and the
comment at its top lists the `SS_*` environment variable that overrides each
one. That file is the reference; this guide does not copy it. A key the
server does not know is an error, so `ss-server check-config` catches typos
before a restart.

Settings people usually change:

- `server.name`: the initial server name. Administrators can rename the
  server in **Server settings**; a later edit of this key replaces that name
  on the next start.
- `server.public_host`: the DNS name, needed for `acme`.
- `limits.upload_max_bytes`: the largest attachment, 25 MiB by default.
- `limits.emoji_image_bytes`, `emoji_frames`, `emoji_count` and
  `emoji_adds_per_10_minutes`: the ceilings for custom emoji. Members with
  **Manage emoji** set the server's limits in the app, from 1 up to these:
  by default 128 KiB per image, 50 frames, 1,000 emoji and 30 adds per
  member in any 10 minutes, under ceilings of 512 KiB, 100 frames, 5,000
  emoji and 100 adds. Only you can change a ceiling, and none can be 0. The
  image ceiling never exceeds `upload_max_bytes`. The server applies each
  limit as the lower of the value set in the app and its ceiling, from the
  next restart, but keeps the value set in the app: lower a ceiling for a
  while and raise it again, and the app's value is back in force. Emoji
  already added are kept. A restart that changes the limits in force tells
  the apps to read them again. Emoji images are stored as attachments in the data
  directory, with the metadata that could expose personal information
  removed, and are part of every backup.
- `limits.reaction_emoji_per_message` and `reaction_per_member`: the
  ceilings for reactions. Members with **Manage server** set the server's
  limits in the app, from 1 up to these: by default 50 different emoji on a
  message and 23 reactions by one member on a message, under ceilings of
  100 and 50, which are also the most you can set (a ceiling bounds the
  size of history pages). As with the emoji limits, the lower of the app's
  value and the ceiling applies from the next restart, and lowering one
  removes no reaction.
- `previews.enabled`, `allow`, `deny`: link previews fetch pages from the
  server; see [security §9](security.md#9-link-previews-ssrf) before
  loosening them.
- `previews.image_cache_bytes`: the most disk space for preview images,
  128 MiB (`134217728`) by default. See
  [Preview images on disk](#preview-images-on-disk).
- `logging.json`: JSON log lines for a log collector. `RUST_LOG` sets the
  level (default `info`). Logs go to standard error and to daily files in
  `<data dir>/logs/`.

### Preview images on disk

The server keeps the small copies of preview images it has made, so opening
recent messages after a restart doesn't download them again. They are in
`<data dir>/thumbnails/` for at most 24 hours. The oldest are removed first
when they reach `previews.image_cache_bytes`. A card image is usually well
under 100 KB, so the default of 128 MiB holds more than a thousand. A larger
limit helps only if members open more than that in a day.

Set `image_cache_bytes = 0`, or `SS_LINK_PREVIEW_IMAGE_CACHE_BYTES=0` in the
environment, to keep images in memory only. The next start then removes the
stored ones. So does turning previews off, or changing `allow` or `deny`.

To clear the images yourself, stop the server, delete the `thumbnails` folder
in the data directory and start the server again. Deleting it while the server
runs is safe, but the images in memory are still shown until the restart. The
folder is created again when needed. It isn't part of `ss-server backup`, and
there is no reason to copy it to another machine.

If the folder can't be written, the log says `preview images can't be kept on
disk` once. Previews keep working. Check the free space and that the server's
account owns the folder.

### Nostr previews

Public Nostr previews work out of the box. The `[previews]` section
uses these defaults when the settings are absent.

```toml
nostr_relays = ["wss://nos.lol", "wss://relay.damus.io", "wss://relay.primal.net"]
nostr_discovery = true
```

Sideband queries up to eight relays in parallel. A note, its author profile and
its quoted post can come from different relays. Each contacted relay can
see the server address and the public identifiers requested. The preview
switch and host rules apply to all relays and image hosts.

**Discovery can contact relays outside the configured list.** If a link
includes the author's key and the configured relays miss, Sideband checks
the author's signed [NIP-65 relay list](https://github.com/nostr-protocol/nips/blob/master/65.md)
and tries up to three additional public write relays. Links with only an
event ID stay on the configured relays.

Set `nostr_discovery = false` to use only your chosen relays. Set
`nostr_relays = []` to disable all relay lookups, including discovery.
Restart the server after changing these settings. Existing explicit
values, including an empty list, override the defaults.

Environment overrides are `SS_LINK_PREVIEW_NOSTR_RELAYS` (comma-separated)
and `SS_LINK_PREVIEW_NOSTR_DISCOVERY` (`true` or `false`). Existing `nostr_relay`
entries still work. Replace the singular key when adding a list.
After changing relays, share a previously missed link again to retry it.

### Optional GIF search

Sideband can search [Gifbox](https://gifbox.me/dev/docs/compat/overview)
and serve the resulting clips to members. Without a key the picker is
unavailable. Uploading ordinary files, including GIFs, still works.

1. Obtain a Gifbox API key for your server and review the
   [developer terms](https://stoat.chat/legal/terms-gifbox-supplement),
   quota and pricing for your account.
2. Set `SIDEBAND_GIFBOX_API_KEY` in the **server** process environment. With
   the repository Compose template, put it in the private `.env` beside
   the Compose file. Protect that file with `chmod 600 .env` and keep it
   out of source control. For an existing Compose service, add
   `SIDEBAND_GIFBOX_API_KEY: ${SIDEBAND_GIFBOX_API_KEY:-}` under
   `environment`. Treat expanded Compose output and Docker inspection
   results as sensitive.
3. Recreate the service with `docker compose up -d --wait`, or restart the
   binary with the new environment. Choose **GIF** in a conversation where
   you can attach files. Check search, preview, sending and playback from
   another account. Remove the key and restart to disable the integration.

The server sends search terms to Gifbox with a high content filter request.
It needs outbound HTTPS access to the API and media hosts. Test filtering
and search relevance before inviting your community. Each search returns
up to 12 items. The server temporarily caches metadata for two minutes.
Messages store the Gifbox ID. Requests for clips pass through your server,
so plan for its bandwidth (up to 2 MiB per small preview and 5 MiB per
full clip). Removing access also affects playback of earlier GIFs.

### Chat access in voice rooms

On servers advertising `voice-room-chat`, each voice room has a persistent
conversation. Review role permissions and invite-only access when upgrading.
Members who can see a room can read its history and find its messages in
search, even if they cannot join voice. To restrict who can read a room,
limit **View channel** or use an invite-only room. Denying **Connect** or
**Speak** affects audio only.

Posting requires **Send messages**. Sharing a file also requires **Attach
files**. The same upload limits and storage rules apply as in text channels.
Leaving voice or emptying the room keeps its chat history intact.

### Upload storage and retention

Open **Settings → Server administration → Storage**. The desktop and
[storage API](plan/02-protocol.md#upload-storage) require **Manage server**
to inspect storage or make changes. Operators can also [clean up files
from the command line](#cleanup-from-the-command-line).

The overview counts each stored file once. Channel and member totals count
each upload, so they can add up to more than the disk space used. Direct
messages, group messages and channels a manager cannot view contribute only
to combined private totals. Only visible channels have individual rows.

**Retention** applies to message uploads in every conversation, including
private messages. New servers keep files for seven days. An existing server
keeps its files indefinitely after an upgrade until a manager sets a period.
Managers see the upgrade prompt once per account on each device. Closing
it keeps the existing policy. **Keep forever** confirms that choice for
the server.

Choose **Set a period** and enter a positive whole number of days, weeks,
months or years. Sideband measures age from upload in UTC, using calendar
months and years. **Review changes** shows the impact, including the
combined private total. **Save and expire** starts removing older uploads.
The server catches up after downtime. Extending the period cannot restore
files that have expired. If another manager saves first, your draft stays
visible until you choose **Load changes**.

For a one-time cleanup, open **Files**, sort by **Largest** or **Oldest**
and select uploads. Or choose **Clean up by rule** to filter by size, date,
channel or member. Only size and date rules can include private uploads.
Check **Include private uploads across the server** to opt in.
**Review removal** shows the count, upload size and estimated disk savings.
Cancel or press Escape to leave the files untouched. Confirming permanently
removes the files. A changed selection requires another review. The server
records cleanups and retention changes in its audit log.

Both methods preserve message text, filenames and other uploads that share
the same bytes. They leave avatars, server icons, Welcome covers, custom
emoji and link previews alone. Old download links stop working. An online
backup keeps the files in its snapshot until it finishes. Files already
saved on a member's device and earlier backups are unaffected.

### Cleanup from the command line

Use the server's data directory and the [service account](#running-server-commands).
The operator can list uploads in all server channels, including restricted
channels. Direct and group messages contribute only to the private totals.
Listing and preview work while the server runs.

```sh
ss-server uploads list --data-dir ./data --sort largest --limit 50
ss-server uploads cleanup --data-dir ./data --larger-than 10485760
```

The first command prints JSON with totals and paged lists of files, channels
and members. Use `--sort oldest` for earliest uploads first. Each list starts
at `--offset` (default 0) and returns up to `--limit` rows (1–100).

The second previews files **larger than 10 MiB**. Choose exactly one rule.

| Rule | Scope |
|---|---|
| `--id ID` | One attachment ID from the list. Repeat for up to 1,000 distinct uploads. |
| `--channel ID` | All uploads in one server channel. |
| `--member ID` | One uploader's files in server channels. |
| `--older-than 2026-12-01` | Uploaded before 1 December 2026 at 00:00 UTC. |
| `--larger-than 10485760` | Strictly larger than the specified number of bytes. |

Add `--server-wide` to an age or size rule to include private uploads.
Review `usage.files`, `usage.bytes`, `usage.privateFiles`,
`usage.privateBytes` and `usage.reclaimableBytes`. A shared file frees
space only when its last reference disappears.

**Confirmation cannot be undone.** Stop the server, wait for backups to
finish, then repeat the same command with the token from that preview.

```sh
ss-server uploads cleanup --data-dir ./data --larger-than 10485760 --confirm='<preview token>'
```

With Docker Compose, stop the service and use
`docker compose -f deploy/docker-compose.yml run --rm --no-deps sideband uploads cleanup`
with `--data-dir /data` and the same rule and token. The command rechecks
the selection. If it changed, preview again and review the new impact.
Restart the service after cleanup. A nonzero `pendingUnlinks` means files
remain queued for disk cleanup. The server retries them after restart.

### Offer encrypted profile sync to members

Upgrade your server and desktop to a build with profile sync support. The
database migration runs when the service starts. An existing deployment
uses its current data directory, HTTPS port and certificate. Hosting starts off.

Sign in with **Manage server** permission. Open **Server settings**, turn on
**Offer profile sync to members**, and choose **Save settings**. Members with
a linked profile can now choose this community in their profile settings.
The public server document at `/api/v1/server` advertises `profileSync`
while hosting is enabled. **Show logo before people join** is independent.

Each member can store one encrypted copy up to 512 KiB in the server database.
Their encrypted stats take up to 8 MiB more.
The server can see which local member used the service, the size of their
copy, and how many parts their stats have and when those change. Only a client with the matching profile key can read its contents.
Turning hosting off stops reads and writes immediately. Existing copies stay
in the database and become accessible again if hosting is enabled.

## 7. Backups, upgrades and monitoring

- **Backup and restore:** `ss-server backup` is safe while the server runs. It
  covers the database and attachments but not `config.toml` or `tls/`; copy
  those too. A failed run (exit status 1) keeps the previous file. Status 3
  means the backup was saved without some attachment files that are missing
  from the server's disk. If all of them are missing, the run fails, because
  their disk is probably not mounted. On Linux and macOS only the owner can read the backup; on
  Windows it follows its folder's permissions. Keep dated copies. Procedures
  for both install methods:
  [backup and restore](../deploy/README.md#backup-and-restore).
- **Upgrade:** replace the binary or pull the image and restart; migrations
  run on start: [upgrade](../deploy/README.md#upgrade). Migrations only go
  forward, so the way back from a bad upgrade is the backup you took before
  it. The new binary's `ss-server check-migrations` exits non-zero when
  starting it would migrate the database, which is the moment to take that
  backup.
- **Monitoring:** `/healthz` and `/metrics` on the internal listener, a
  Grafana dashboard, and `ss-server conn list` for live per-connection RTT,
  loss and path MTU: [server diagnostics](../deploy/grafana/README.md).

### Custom emoji upgrade

**Upgrade clients and server together for protocol 2.** Version 1 clients
cannot connect. Update [bots](bots.md#reactions) that handle custom emoji.
The first opening of the database with the new server applies migration
0019 and converts existing messages and reactions before listening.

1. Rehearse on a consistent copy of the 0018 database. Use the new binary
   to preview the conversion without migrating it. The directory must
   contain `sideband.db`.

   ```sh
   ss-server preview-emoji-migration --data-dir /path/to/copy
   ```

2. Read the aggregate counts. A reaction must fall strictly inside one
   verified upload lifetime. For a message that lifetime must cover the
   entire period from creation through the last edit. Boundary ties, gaps,
   missing records and conflicting evidence can leave a name unresolved.
   Unresolved message occurrences remain literal. Unresolved reactions
   stay together by message and name in a text-only group that members
   can inspect and remove. Earlier edits and reactions already removed
   cannot be recovered.
3. Check `invalid_audit_entries`, `conflicting_names`, `split_groups`,
   `most_groups`, `largest_summary_bytes` (before paging) and the
   counts above the stored limit and the former 100-group ceiling.
   The preview uses the persisted reaction limit. A lower operator ceiling
   in `config.toml` can further restrict new reactions. The migration
   keeps existing reactions and pages oversized summaries. Allow space for the SQLite transaction and WAL.
4. Stop writers, take a final restorable backup with the old binary,
   including committed WAL data and matching media, and repeat the preview.
   Keep the old binaries and configuration. Start the upgraded server with
   traffic still blocked. Check the conversion log and `check-migrations`,
   then verify messages, search, counts and removal before reopening.
5. If conversion fails, the schema can already be at 0019. The data
   transaction rolls back and retries on the next start. To roll back
   before reopening, restore the backup and previous binaries together.
   Once new writes have arrived, repair forward to avoid losing them.

## 8. Troubleshooting

Start with the server's own view: the log line
`listening quic=… https=… internal=…` shows the addresses it actually bound,
and `ss-server conn list` shows whether a client's QUIC connection arrived.

### The app cannot reach the server

| The app says | Likely cause |
|---|---|
| "The server did not respond in time" (after about 12 seconds) | UDP does not reach the server. The server check talks QUIC first. |
| "Cannot reach both the voice and HTTPS services" | The address or a port is wrong, or the HTTPS port is closed. Check the HTTPS port under **Advanced connection options** (section 3). |
| "HTTPS metadata and QUIC certificate do not match" | Something other than Sideband answers HTTPS, for example a proxy with its own certificate in front of a self-signed server. |
| “This server’s identity changed” | Investigate the host, DNS and TLS identity before reconnecting. A new invitation cannot replace existing trust. See section 5. |

### UDP is blocked

A firewall that lets TCP through but not UDP gives the classic symptom: HTTPS
answers, `curl` works, but the app never connects or nobody is heard.

1. On the server, check the socket is bound: `sudo ss -lunp | grep 443` (or
   your port).
2. Check both firewall layers: the host (`sudo ufw status`) and the cloud
   provider's firewall or security group.
3. Watch for packets while a client tries to connect:
   `sudo tcpdump -ni any udp port 443`. Nothing at all means the packets are
   dropped before the server; fix the firewall or the port forward.
4. If packets arrive from home but not from a particular network (work,
   school, hotel, some mobile carriers), that network blocks UDP or UDP 443.
   There is no TCP fallback. Some firewalls block only UDP 443 (to turn off
   HTTP/3 in browsers), so another QUIC port can help there.

### The server is behind NAT

On a home connection or behind a router, forward **both** the UDP (QUIC) and
TCP (HTTPS) ports to the server. Clients behind NAT need nothing: they open
the connection, and the app's keepalive every 15 seconds keeps the router's
mapping alive (the idle timeout is 30 seconds).

If people on the same LAN as the server cannot connect by its public name,
your router probably lacks NAT loopback (hairpinning). Use the server's LAN
address there. The app treats each `host:port` as a separate server with its
own saved session and trust, so add the LAN address as its own entry.

### MTU and VPNs

QUIC requires a network path that carries 1200-byte UDP packets; the
handshake is padded to that size. A tunnel with a smaller MTU (some VPNs,
nested tunnels, misconfigured PPPoE links) makes connecting hang or fail
while ordinary web browsing works. Above 1200 bytes the client and server
discover the path MTU themselves; there is nothing to configure. A single
audio frame is at most 1150 bytes, so it always fits once connected.

To check a live connection, compare the **path MTU** in the app's
diagnostics panel ([testing builds](testing-app.md#live-diagnostics)) or the
MTU in `ss-server conn list`. If connecting only fails through a VPN, test
without it or lower the VPN's own MTU settings so it can carry 1200-byte
packets.

### Choppy audio under load

Check the [UDP buffer sysctls](../deploy/README.md#udp-buffers) are applied
(`sysctl net.core.rmem_max`) and look for receive buffer errors with
`netstat -su`. Behind NGINX, HTTP 429 answers come from the shared per-address
budget described at the end of
[host NGINX](../deploy/README.md#host-nginx-and-a-public-domain-certificate).

### The service does not start

Read the last lines of the log (`sudo journalctl -u sideband -n 40` or
`docker compose logs`). `ss-server check-config` reports a bad key or value. If
a systemd service dies before logging a listening line, see the
`MemoryDenyWriteExecute` note in
[binary and systemd](../deploy/README.md#binary-and-systemd). "Address in use"
means another program holds the port: `sudo ss -lunp` and `sudo ss -ltnp` show
which.

### Next to TeamSpeak

The two can share a host as long as they use different ports; Sideband
defaults to UDP 443 and TeamSpeak to UDP 9987. See
[next to TeamSpeak](../deploy/README.md#next-to-teamspeak).
