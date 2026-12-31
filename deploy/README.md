# Installing Sideband

To set up a server, follow the [server guides](../website/src/content/docs/docs/server/index.mdx).
This page has the details behind the files in this folder.

Two ways onto a VPS: a static binary with the systemd unit, or
`docker compose up`. Both listen for QUIC on UDP 443 and HTTPS on TCP 443.
Clients use one port number for both, so people can enter just the host name.
A fresh machine should be serving within a few minutes of the download.

Tags named `server-v*` carry `ss-server-x86_64-unknown-linux-musl` and
`ss-server-aarch64-unknown-linux-musl`. Neither binary needs glibc.

## Binary and systemd

```sh
sudo install -m 0755 ss-server-x86_64-unknown-linux-musl /usr/local/bin/ss-server
sudo cp deploy/sideband.service /etc/systemd/system/sideband.service
sudo systemctl daemon-reload
sudo systemctl enable --now sideband
sudo journalctl -u sideband -n 40
```

The unit uses `DynamicUser` and stores the database under
`/var/lib/sideband`. Optional overrides go in `/etc/sideband.env`
(`SS_SERVER_NAME`, `SS_PUBLIC_HOST`, `SS_TLS_MODE`, and the other `SS_*`
keys from `config.toml`). The first start writes that config
(`bind_quic` and `bind_http` both on port 443) and prints the owner invite
and certificate fingerprint in the journal.

`AmbientCapabilities=CAP_NET_BIND_SERVICE` lets the dynamic user bind
port 443. Do not run the process as root. If the service dies before it
logs a listening line, comment out `MemoryDenyWriteExecute=yes` in the
unit and reload. Ring does not JIT, so that line should stay.

## Docker Compose

The manual **Release server** GitHub Actions workflow publishes
`ghcr.io/tommyri/sideband-server` for `linux/amd64` and `linux/arm64`.
Docker selects the correct architecture. No Rust toolchain or source checkout
is needed on the server: copy `deploy/docker-compose.yml` there, then run:

```sh
docker compose pull
docker compose up -d
docker compose logs
```

From a repository checkout, add `-f deploy/docker-compose.yml` to these commands.
The default image version matches the checkout. Override it with `SIDEBAND_IMAGE` in a
Compose `.env` file, for example `SIDEBAND_IMAGE=ghcr.io/tommyri/sideband-server:latest`.
A published version is replaced only by a deliberately forced rerun, and `latest`
never moves to an older version. The workflow also publishes `sha-<full-commit>`
tags; use an image digest for immutable deployment. Binaries and images carry
build provenance attestations; see [verify a download](../docs/release.md#verify-a-download).

The official `sideband-server` package is public and can be pulled without login.
For a fork/new package, GitHub initially defaults to private: set the package
visibility to **Public** in its GitHub package settings for anonymous pulls.
If keeping it private, authenticate to GHCR on the server with a token that has
`read:packages` before pulling.

The container runs as uid 65532. Compose publishes UDP and TCP 443, and
publishes the metrics port only on `127.0.0.1:9101`. The data volume is
`/data` inside the container. `docker logs` shows the owner invite and
the fingerprint.

Both Compose files drop every capability, set `no-new-privileges`, and run
with a read-only root filesystem; only the `/data` volume and a `/tmp` tmpfs
are writable. Port 443 still binds without `NET_BIND_SERVICE`, because Docker
sets `net.ipv4.ip_unprivileged_port_start=0` inside containers (Docker 20.10
and later, not with `network_mode: host`). The healthcheck runs
`/ss-server conn list` in the container, which fails unless the internal
listener answers; `docker compose ps` shows the result and
`docker compose up --wait` waits for it. Docker does not restart an unhealthy
container on its own.

For an optional local source build:

```sh
docker build -f deploy/Dockerfile -t sideband:local .
SIDEBAND_IMAGE=sideband:local docker compose -f deploy/docker-compose.yml up -d
```

To publish a new image, tag a commit on `main` as `server-vX.Y.Z` (matching the
`ss-server` version) and manually run **Release server** on that tag; see
[release the server](../docs/release.md#release-the-server). It compiles once on
each architecture's native runner, checks static linkage and smoke-tests the
non-root runtime locally. After CI and both builds pass and the release is
approved, it pushes one two-architecture image. Nothing is pushed per
architecture, and nothing runs on pushes or pull requests.

## Host NGINX and a public domain certificate

The examples use `sideband.example.com`, a placeholder. You must register or
otherwise control your own domain and configure its DNS. Before installing the
examples, replace every `sideband.example.com` in `nginx-sideband.conf` and
`renew-sideband-certificate.sh` with your chosen hostname. Use that hostname in
the commands below too; no domain or certificate is provided with Sideband.

For NGINX installed on Ubuntu, use `docker-compose.nginx.yml` **instead of**
`docker-compose.yml`. Do not combine them: the latter reserves public TCP 443.
The NGINX variant keeps the same Compose service/data volume, publishes only UDP
443 publicly, and exposes HTTPS on `127.0.0.1:8443` and metrics on localhost.
Run it from the same checkout/project name as the original deployment to preserve
the existing `deploy_sideband` volume. A server from alpha.10 or older has
[another volume name](#from-alpha10-or-older). Do not use `down -v` during migration.

1. Point `sideband.example.com` directly at the VPS. Ordinary HTTP-only CDN proxies
   cannot carry Sideband's QUIC traffic. Check that NGINX HTTP/3 or another service
   does not already bind UDP 443 (`sudo ss -lunp`). Keep existing website configs.
2. Obtain a publicly trusted certificate for `sideband.example.com` using your existing
   certificate manager. The supplied examples use Certbot paths; adjust them if
   your certificate name/path differs. Certificate issuance remains operator-owned.
3. Install the renewal hook and run it once:

   ```sh
   sudo install -m 0755 deploy/renew-sideband-certificate.sh \
     /etc/letsencrypt/renewal-hooks/deploy/sideband
   sudo /etc/letsencrypt/renewal-hooks/deploy/sideband
   ```

   The hook checks the certificate hostname, expiry and matching private key, then
   atomically installs a combined PEM file in `/etc/sideband/tls`. Only root and
   container group 65532 can read it. The directory is mounted read-only; do not
   mount the entire Let's Encrypt directory or make private keys world-readable.
   Sideband's file watcher reloads new identities without dropping existing
   connections.
   The bundle is installed before `nginx -t` runs, so a broken unrelated NGINX
   site does not hold back the QUIC certificate; the hook then fails without
   reloading NGINX. The hostname check compares OpenSSL's verdict text, because
   OpenSSL 3.0 `x509 -checkhost` exits 0 on a mismatch. On renewal failure,
   investigate Certbot/hook logs; existing certificates still have an expiry date.
4. Start the container and install the additional NGINX site:

   ```sh
   docker compose -f deploy/docker-compose.nginx.yml pull
   docker compose -f deploy/docker-compose.nginx.yml up -d
   sudo install -m 0644 deploy/nginx-sideband.conf /etc/nginx/sites-available/sideband
   sudo ln -s /etc/nginx/sites-available/sideband /etc/nginx/sites-enabled/sideband
   sudo nginx -t && sudo systemctl reload nginx
   ```

5. Verify `curl --fail https://sideband.example.com/api/v1/server` and
   `curl --fail http://127.0.0.1:9101/healthz`. Open UDP 443 in the firewall and
   connect the desktop app to `sideband.example.com`; it uses 443 for both QUIC
   and HTTPS. Public traffic is HTTPS at NGINX; its HTTPS upstream also validates the
   hostname and certificate chain. Keep metrics out of the NGINX site.

Forward `/join` to Sideband over HTTPS for the browser invitation page.
Public certificate renewals use hostname and chain validation automatically.
A saved strict pin stays in force. To migrate a pinned, already publicly
valid certificate, disconnect, enter the address in **Add server**, expand
**Advanced connection options** and choose **Use domain certificate
validation**. The pinned QUIC leaf must still match and both transports
must validate. If changing certificates would break a pin, plan a different
endpoint and confirm it independently with your users.

NGINX and QUIC may present different valid certificates for the same hostname to
updated public-trust clients. This example shares one certificate for operational
simplicity. Self-signed/pinned deployments still require the same leaf on both
transports.

HTTP traffic reaches Sideband from the proxy address, so the server's per-address
limits (a 200-request burst refilled at 50 per second, 64 open connections) are
one budget shared by every proxied client; forwarded headers are not treated as
trusted client identities. The sample site therefore limits each client address
itself (10 requests per second with a burst of 40, 16 connections; NGINX answers
429 past that) and keeps a pool of reused upstream connections capped below the
server's connection limit. The shared budget remains the ceiling for all clients
together: a busy group can still see 429 from Sideband. Raise the NGINX limits
only together with that in mind.

## Firewall rules

Open the voice port. Forgetting UDP is the usual outage: clients look
connected to TCP and never hear anyone.

```sh
sudo ufw allow 443/udp
sudo ufw allow 443/tcp
```

ACME with `challenge = "http-01"` also needs TCP 80. Other TLS modes do
not open it, so the default Compose file does not reserve that host port.
For HTTP-01, configure ACME and add the optional port mapping:

```sh
docker compose -f deploy/docker-compose.yml -f deploy/docker-compose.acme-http.yml up -d
```

Use both files for subsequent Compose operations on that deployment. TCP 80 must
be available on the host. If an existing web server owns it, route the ACME
challenge through that server or use another TLS mode instead of stopping it.
The default deployment still requires both TCP and UDP 443 to be available.

Leave `9101` on loopback. `/healthz` and `/metrics` are not public.

```sh
curl -fsS http://127.0.0.1:9101/healthz
curl -fsS http://127.0.0.1:9101/metrics
```

## UDP buffers

QUIC drops bursts when the socket buffers stay at the kernel default.
Set both directions and keep the setting across reboot:

```sh
sudo tee /etc/sysctl.d/80-sideband.conf >/dev/null <<'EOF'
net.core.rmem_max = 2500000
net.core.wmem_max = 2500000
EOF
sudo sysctl --system
```

## TLS

`bind_http` is an HTTPS listener. It serves the same live certificate as
QUIC. Pinned clients require that leaf on both transports. Public-certificate
clients independently validate each transport for the configured hostname. The internal health and metrics listener stays plain HTTP on
loopback.

`self-signed` is the default. `ss-server tls rotate` replaces
`tls/identity.json`. A running server loads the new leaf without closing
the QUIC or HTTPS socket, and pinned clients re-prompt on their next handshake. Public-certificate clients
accept valid domain-certificate renewals automatically.

`files` uses `cert_path` and `key_path` (PEM, leaf first). Replacing
either file reloads the certificate for new QUIC and HTTPS handshakes.
Existing handshakes stay up.
Relative paths are inside the data directory.

`acme` orders a certificate for `public_host`. Set `acme_email`.
`challenge = "http-01"` always opens TCP 80 for
`/.well-known/acme-challenge/` and redirects every other request to the
HTTPS `bind_http` port. Do not set `bind_http` itself to port 80. The
legacy `http_redirect` setting remains accepted for old config files but
is no longer needed.
`challenge = "tls-alpn-01"` answers the CA's `acme-tls/1` handshake on TCP
at the QUIC port, which the CA reaches as TCP 443. With `bind_http` on that
port (the default) the HTTPS listener answers it; otherwise a separate
listener binds TCP on `bind_quic`. Either way the validation connection
closes after its handshake. QUIC still needs UDP. The cache is `tls/acme/`.
The issued leaf is used by both QUIC and HTTPS.

## Backup and restore

`ss-server backup` is consistent while the server is running. The tar
contains `sideband.db` and `attachments/`. It does not contain
`config.toml` or `tls/` (the identity pinned clients trust); keep copies of
those with the tar. It leaves out `thumbnails/`, a cache of preview images that
the server fills again by itself.

The new backup is written to a temporary file in the target's folder, flushed
to disk and then renamed over the target. A run that fails leaves the previous
backup as it was. The folder needs room for both files. The server's user must
be able to create files in it, so mount a folder into a container, not a
single file.

| Exit status | Meaning | What a scheduled job should do |
| --- | --- | --- |
| 0 | Everything was saved | Keep the new file |
| 3 | The new file is in place, but some attachment files are missing from the server's disk | Keep the new file and send a warning |
| 1 | Nothing was saved; the previous file is unchanged. This includes a server where every attachment file is missing | Send an error |

With status 3, standard error names each missing file by its stored path, such
as `attachments/26/12/01…`, and never by the name or sender of the upload. A
file removed during the run is reported too, so run the backup again first. If
the file is still missing, look for it in an older backup and put it back at
the same path in the data directory, owned by the server's user. A new backup
under the same name replaces the older one, so **keep dated copies**: one of
them may hold the only copy of a lost file.

When the database lists attachments and none of them is on the disk, the
backup fails with status 1. The usual cause is a disk or volume that isn't
mounted, and the previous backup may have the only copies. Mount it and run the
backup again. The same happens when a server's only attachment is lost, since
the two look alike. If the files really are gone, restore them from an older
backup, or share any new file on the server: the next backup is then saved with
status 3. A server that has no attachments backs up with status 0.

**The backup holds private messages.** On Linux and macOS only its owner can
read it, whatever the umask, and that includes the temporary file. On Windows
it gets the permissions of its folder, so choose a folder that only you and
the server's account can open. Copies you make follow your own settings; the
commands below keep them private.

The target must be a regular file or a new name. If it is a symbolic link, the
link stays and the file it points at is replaced. Folders, devices, pipes and
`/dev/stdout` are refused.

If a run is killed or the machine stops, a file named `.ss-backup-….partial`
can stay behind. The next backup into the same folder removes it.

### systemd

The unit's dynamic user is named after the unit, `sideband`, and owns
`/var/lib/sideband` (really `/var/lib/private/sideband`). Run backup
and restore as that same user with `systemd-run`, so they share the running
server's UID:

```sh
sudo systemd-run --wait --pipe --collect \
  --property=User=sideband \
  --property=DynamicUser=yes \
  --property=StateDirectory=sideband \
  --property=UMask=0077 \
  /usr/local/bin/ss-server backup /var/lib/sideband/sideband.tar \
  --data-dir /var/lib/sideband
```

`systemd-run` returns the backup's own exit status. After 0 or 3, copy the file
out. The copy is private, and an existing `sideband.tar` is replaced only
when it is complete:

```sh
rm -f sideband.tar.new
(umask 077 && sudo cat /var/lib/sideband/sideband.tar > sideband.tar.new) &&
  mv sideband.tar.new sideband.tar &&
  sudo rm /var/lib/sideband/sideband.tar
```

`User=sideband` matters. Without it the transient unit gets its own
dynamic user, named after `run-u….service`, and systemd changes the owner of
a `StateDirectory=` to the unit's user when the unit starts: the whole state
directory would be chowned to that transient UID under the running server.
If you renamed the unit file, use its name instead of `sideband`.

Restore only while the server is stopped. The tar is streamed on standard
input, and `tar` runs as the service user, so every restored file belongs to
it (a root `tar` would leave `sideband.db` owned by root, and the server
could not write it). The current database is removed first, with its WAL files,
so SQLite does not replay them over the snapshot. Backups made by alpha.10 and
older name the database `socialspeak.db`; the server renames it when it starts:

```sh
sudo systemctl stop sideband
sudo systemd-run --wait --pipe --collect \
  --property=User=sideband \
  --property=DynamicUser=yes \
  --property=StateDirectory=sideband \
  --property=UMask=0077 \
  /bin/sh -c 'cd /var/lib/sideband && rm -f sideband.db* socialspeak.db* && exec tar -xf -' \
  < sideband.tar
sudo systemctl start sideband
```

If a restore was already extracted as root, give the files back to the
directory's owner while the server is stopped:
`sudo chown -R --reference=/var/lib/private/sideband /var/lib/private/sideband`.

A backup made with status 3 restores the same way. The server starts, and
messages keep their text and file names. Downloading a missing file answers
"not found" until it is put back or someone uploads the same file again.

### Docker

While the container is up:

```sh
docker compose -f deploy/docker-compose.yml exec sideband \
  /ss-server backup /data/sideband.tar --data-dir /data
```

`docker compose exec` returns the backup's own exit status. In a scheduled job
without a terminal, use `exec -T`. After 0 or 3, copy the file out:

```sh
rm -f sideband.tar.new
docker compose -f deploy/docker-compose.yml cp sideband:/data/sideband.tar ./sideband.tar.new &&
  chmod 600 sideband.tar.new &&
  mv sideband.tar.new sideband.tar
```

The copy in the volume stays until the next backup replaces it. The image
has no shell or `tar`, so restore through a throwaway container that mounts
the same volume and runs as the server's uid 65532:

```sh
docker compose -f deploy/docker-compose.yml stop sideband
docker run --rm -i --network none --user 65532:65532 \
  --volumes-from "$(docker compose -f deploy/docker-compose.yml ps -aq sideband)" \
  alpine:3.22 \
  sh -c 'cd /data && rm -f sideband.db* socialspeak.db* && exec tar -xf -' \
  < sideband.tar
docker compose -f deploy/docker-compose.yml start sideband
```

Use `-f deploy/docker-compose.nginx.yml` throughout for the NGINX variant.

## Upgrade

Migrations run on the next start.

### Binary

Replace `/usr/local/bin/ss-server`, then
`sudo systemctl restart sideband`. An existing `config.toml` is never
rewritten: one written by an older `init` keeps `bind_http = "0.0.0.0:4430"`.
Move it to 443 or keep telling clients that HTTPS port; see
[upgrading from an older release](../docs/self-hosting.md#3-ports).

### Docker Compose

`deploy/upgrade-server.sh` does the whole upgrade on the server. It needs no
checkout and works with either Compose file, or your own that uses the official
image. Service, project and volume names don't matter, and other containers
aren't touched:

```sh
curl -fsSLO https://raw.githubusercontent.com/tommyri/sideband/main/deploy/upgrade-server.sh
bash upgrade-server.sh
```

Without a version it takes the newest release, alphas included; to choose one,
add it, such as `bash upgrade-server.sh 0.1.4-alpha.10`. Use `sudo` if your
account can't run `docker`. The script:

1. finds the running server and shows the version before and after;
2. downloads the new image while the server still runs, and asks before going on;
3. stops the server and saves its database, uploads, `config.toml` and `tls/` in
   `~/sideband-backups`, in a new folder only you can read. The
   server is down from here until the last step;
4. sets `SIDEBAND_IMAGE` in the `.env` file beside the Compose file, or changes
   the version in the Compose file if it is written there, then starts the new
   version and waits until it answers.

If the new version doesn't start, the script puts back the old version and its
data. To go back later, use the command it prints at the end:

```sh
bash upgrade-server.sh --restore ~/sideband-backups/<folder>
```

That replaces everything on the server with the backup, so messages sent since
then are gone from it. The script saves them in another backup first. Backups
are never deleted for you; remove old ones when you no longer need them. They
are on the same machine as the server, so also keep a copy somewhere else.

It stops before changing anything when the Compose file now names another data
volume than the running server uses, when a setting such as `SIDEBAND_GIFBOX_API_KEY` was only
given in the shell and would be lost, or when there isn't room for the backup.
The certificate folder of the NGINX variant, `/etc/sideband/tls`, isn't changed
or backed up.

By hand: take a [backup](#backup-and-restore), set `SIDEBAND_IMAGE` in `.env`,
then run `docker compose -f deploy/docker-compose.yml pull` and
`docker compose -f deploy/docker-compose.yml up -d`. The volume keeps the
database.

### From alpha.10 or older

These files used the product's old name, `socialspeak`, for the service and
its data. The server renames its database by itself on the first start, but the
service and the folder or volume have to be moved once. If you use your own unit
or Compose file, you can keep its names and skip this section. Take a
[backup](#backup-and-restore) first. An older server can't use the database
afterwards; to go back, restore the backup.

For systemd, with the new `ss-server` in `/usr/local/bin`:

```sh
sudo systemctl disable --now socialspeak
sudo mv /var/lib/private/socialspeak /var/lib/private/sideband
sudo rm /var/lib/socialspeak /etc/systemd/system/socialspeak.service
[ ! -e /etc/socialspeak.env ] || sudo mv /etc/socialspeak.env /etc/sideband.env
sudo cp deploy/sideband.service /etc/systemd/system/sideband.service
sudo systemctl daemon-reload
sudo systemctl enable --now sideband
```

If `config.toml` or `sideband.env` names files under `/var/lib/socialspeak`,
change those paths before the last command.

For Docker Compose, in the updated checkout and with the new version set in
`SIDEBAND_IMAGE`. This copies the data and leaves the old volume as it was:

```sh
docker compose -f deploy/docker-compose.yml down --remove-orphans
docker compose -f deploy/docker-compose.yml create
docker run --rm --network none -v deploy_socialspeak:/from:ro -v deploy_sideband:/to \
  alpine:3.22 cp -a /from/. /to/
docker compose -f deploy/docker-compose.yml up -d
```

Without the copy the server starts empty. The volume names begin with the
Compose project, `deploy` unless you chose another. Once the server works,
remove the old volume with `docker volume rm deploy_socialspeak`.

## Next to TeamSpeak

TeamSpeak's default voice port is UDP 9987. Sideband's is UDP 443.
They can share a host. If 443 is already taken, set `bind_quic` and
`bind_http` (or `SS_BIND_QUIC` and `SS_BIND_HTTP`) to one other port,
publish it on UDP and TCP, and open both in the firewall. Point clients at
`host:port`; they use that port for QUIC and HTTPS. Do not move
Sideband onto 9987 just to share a number; the protocols are not
interchangeable.

## Smoke test

`deploy/smoke.sh` builds the image, waits for `/healthz`, verifies the
public endpoint answers HTTPS and refuses plaintext HTTP, then runs
`ss-cli connect --bots 2` against a second container started from the
same image with the explicit `spike` subcommand. That is the unauthenticated
voice spike. `ss-cli` still speaks that spike; it does not log into
`ss-server run`.

It then starts `docker-compose.yml` and `docker-compose.nginx.yml` as
shipped, replacing only the host ports and (for NGINX) the certificate
directory with a throwaway self-signed bundle. Each must become healthy,
answer `/healthz` and HTTPS, and run `ss-server conn list` in the container.
Every run starts from new volumes and removes its containers, volumes and
log afterwards. Override the host ports with `SMOKE_HEALTH_PORT`,
`SMOKE_QUIC_PORT`, `SMOKE_SPIKE_PORT`, `SMOKE_COMPOSE_HEALTH_PORT` and
`SMOKE_COMPOSE_PORT` when the defaults are taken.

`python3 deploy/check-nginx-events.py` checks that a bot event passes through
`nginx-sideband.conf` within a second. It runs a built `ss-server` on
localhost and NGINX in a container, and needs Docker Desktop. CI does not run it.
