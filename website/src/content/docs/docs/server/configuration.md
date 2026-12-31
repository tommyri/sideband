---
title: Configuration
description: Every setting of the Sideband server, with its environment variable and default.
---

There are three places for settings:

| Where | What | Takes effect |
|---|---|---|
| **The app**, in Server administration | Name, icon, who can join, roles, retention, limits for emoji and reactions | At once |
| **`sideband.env`** | The settings below, as `SS_*` variables | After a restart |
| **`config.toml`** in the data folder | The same settings, in a file with comments | After a restart |

If a setting is in both files, `sideband.env` wins. We recommend that file: it's outside the data, and it holds only what you changed.

| | Docker | systemd |
|---|---|---|
| `sideband.env` | In `/opt/sideband` | `/etc/sideband.env` |
| `config.toml` | `/data` in the volume | In `/var/lib/sideband` |

Restart the server after a change:

```sh
# Docker, in /opt/sideband
sudo docker compose up -d --wait   # after changing sideband.env
sudo docker compose restart        # after changing config.toml

# systemd
sudo systemctl restart sideband
```

The Compose file sets the three addresses (`SS_BIND_QUIC`, `SS_BIND_HTTP` and `SS_INTERNAL_BIND`) itself. Change ports [under `ports`](/docs/server/network/#use-another-port) instead.

Write one `NAME=value` on each line, without `export`. With systemd, check before you restart. A name that doesn't exist in `config.toml` is an error, so typing mistakes there are caught. A misspelled `SS_*` name is ignored.

```sh
sudo sideband-admin check-config
```

In Docker this checks the settings that the container was started with, so run it after `docker compose up`.

## Server

| Variable | `config.toml` | Default | |
|---|---|---|---|
| `SS_SERVER_NAME` | `server.name` | `Sideband` | The server's first name. You can rename it in the app. Changing this value later replaces that name at the next start. |
| `SS_PUBLIC_HOST` | `server.public_host` | `localhost` | The domain name. Needed for `acme`. |
| `SS_BIND_QUIC` | `server.bind_quic` | `0.0.0.0:443` | UDP address |
| `SS_BIND_HTTP` | `server.bind_http` | `0.0.0.0:443` | TCP address for HTTPS. Use the same port as above. |
| `SS_INTERNAL_BIND` | `internal.bind` | `127.0.0.1:9101` | Health and metrics. Keep it private. |

## Certificate

[Certificates](/docs/server/certificates/) explains these.

| Variable | `config.toml` | Default |
|---|---|---|
| `SS_TLS_MODE` | `tls.mode` | `self-signed` |
| `SS_TLS_CERT` | `tls.cert_path` | Empty |
| `SS_TLS_KEY` | `tls.key_path` | Empty |
| `SS_ACME_EMAIL` | `tls.acme_email` | Empty |
| `SS_ACME_DIRECTORY` | `tls.acme_directory` | Let's Encrypt |
| `SS_TLS_CHALLENGE` | `tls.challenge` | `http-01` |

`SS_HTTP_REDIRECT` and `tls.http_redirect` still exist for old configurations and do nothing you need.

## Limits

| Variable | `config.toml` | Default | |
|---|---|---|---|
| `SS_UPLOAD_MAX_BYTES` | `limits.upload_max_bytes` | `26214400` (25 MiB) | The largest file someone can upload. Behind NGINX, raise `client_max_body_size` too. |

One person can upload at most 500 MiB in 24 hours. That limit is fixed.

These are only in `config.toml`. They're **ceilings**: administrators choose the real limits in the app, up to these numbers.

| `config.toml` | Ceiling | From the start in the app |
|---|---|---|
| `limits.emoji_image_bytes` | `524288` (512 KiB) | 128 KiB |
| `limits.emoji_frames` | `100` | 50 |
| `limits.emoji_count` | `5000` | 1,000 |
| `limits.emoji_adds_per_10_minutes` | `100` | 30 |
| `limits.reaction_emoji_per_message` | `100`, also the most you can set | 50 |
| `limits.reaction_per_member` | `50`, also the most you can set | 23 |

Lowering a ceiling never removes emoji or reactions that exist.

## Link previews

[Previews and integrations](/docs/server/integrations/) explains these.

| Variable | `config.toml` | Default |
|---|---|---|
| `SS_LINK_PREVIEWS` | `previews.enabled` | `true` |
| `SS_LINK_PREVIEW_ALLOW` | `previews.allow` | Empty: every public site |
| `SS_LINK_PREVIEW_DENY` | `previews.deny` | Empty |
| `SS_LINK_PREVIEW_IMAGE_CACHE_BYTES` | `previews.image_cache_bytes` | `134217728` (128 MiB) |
| `SS_LINK_PREVIEW_NOSTR_RELAYS` | `previews.nostr_relays` | `nos.lol`, `relay.damus.io`, `relay.primal.net` |
| `SS_LINK_PREVIEW_NOSTR_DISCOVERY` | `previews.nostr_discovery` | `true` |

## Logs and the rest

| Variable | `config.toml` | Default | |
|---|---|---|---|
| `SS_LOG_JSON` | `logging.json` | `false` | One JSON object a line, for a log collector |
| `RUST_LOG` | | `info` | How much to log: `error`, `warn`, `info` or `debug` |
| `SIDEBAND_GIFBOX_API_KEY` | | Empty | Turns on [GIF search](/docs/server/integrations/#gif-search) |
| `SS_WORKER_THREADS` | | `1` | Leave it alone. In our tests more threads used three times the CPU for the same work. |
