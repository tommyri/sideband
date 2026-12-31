---
title: Troubleshooting
description: Fix a Sideband server that doesn't start, can't be reached or sounds bad.
---

## Start here

Four commands on the server tell you most of what you need:

```sh
curl -fsS http://127.0.0.1:9101/healthz && echo running
sudo ss -lntup | grep -E ':(443|9101)\b'
curl -ks https://127.0.0.1/api/v1/server
sudo sideband-admin conn list
```

Then read the log: `sudo docker compose logs --tail 50` or `sudo journalctl -u sideband -n 50`. The line `listening quic=… https=… internal=…` shows the addresses the server really uses. If it's missing, the server didn't start.

## What the app says

| Message | Usual cause |
|---|---|
| **The server did not respond in time** | [UDP doesn't arrive](#udp-doesnt-arrive) |
| **Cannot reach both the voice and HTTPS services** | Wrong address or port, or TCP is closed. If UDP and TCP use different ports, set the HTTPS port under **Advanced connection options**. |
| **HTTPS metadata and QUIC certificate do not match** | Something else answers on the TCP port, for example a proxy with its own certificate in front of a self-signed server. See [Behind NGINX](/docs/server/nginx/). |
| **This server's identity changed** | The certificate isn't the one the app remembers. [Restore `tls/`](#the-identity-changed). |
| The app can't connect right after an upgrade | The app and server have different versions |

## UDP doesn't arrive

The typical sign: `curl` works from outside, but the app doesn't connect.

1. **Watch for packets** while someone tries to connect:

   ```sh
   sudo tcpdump -ni any udp port 443
   ```

2. **Nothing at all?** Something in front of the server stops them. Check the hosting provider's firewall, then the router, then `sudo ufw status`.
3. **Packets in, but none out?** Check that the server listens: `sudo ss -lnup 'sport = :443'`.
4. **Works from home but not from work, school or a hotel?** That network blocks UDP, or only UDP 443. Try a phone's hotspot to be sure. There's no TCP fallback.
5. **Works without a VPN but not with it?** The VPN's packets are too small. See [VPNs and packet size](/docs/server/network/#vpns-and-packet-size).
6. **Is the domain proxied?** With Cloudflare, the DNS record must be **DNS only**, the grey cloud. The orange one doesn't carry this traffic.

## The server doesn't start

| In the log | Do this |
|---|---|
| `Address in use` | Another program has the port: `sudo ss -lntup 'sport = :443'`. Move one of them. |
| `unknown config key` | A typing mistake in `config.toml`. `sudo sideband-admin check-config` checks again. |
| `unable to open database file` or `Permission denied` | Files in the data folder have the wrong owner, often after running something as root. Stop the server and run the command below. |
| `migration … was previously applied but is missing` | The database was used by a newer version. Install that version, or restore a backup from before. |
| `cert_path and key_path must exist` | The files for `files` mode aren't where the settings say. A relative path starts in the data folder. |
| Nothing, and systemd restarts it over and over | An old or unusual kernel may refuse the unit's memory protection. Try without `MemoryDenyWriteExecute=yes`, and please [report it](https://github.com/tommyri/sideband/issues). |

To give the files back to the server:

```sh
# systemd
sudo chown -R --reference=/var/lib/private/sideband /var/lib/private/sideband
# Docker
sudo chown -R 65532:65532 "$(sudo docker volume inspect -f '{{ .Mountpoint }}' sideband_sideband)"
```

## The server is empty after a change

The data isn't gone. The server is looking in another place and made a new, empty folder.

With Docker, the volume's name begins with the project's name, which is the folder's name. If you renamed or moved `/opt/sideband`, Compose made a new volume. `sudo docker volume ls` shows both. Move the folder back, or set the old name with `name:` at the top of the Compose file.

Don't invite people to the empty server while you look.

## The identity changed

The app refuses a server whose self-made certificate changed. You'll see this after a reinstall without the old `tls/` folder. **Restore it from a backup**, and people connect again without doing anything:

```sh
sudo sideband-backup --restore /var/backups/sideband/FOLDER
```

If the messages are fine and only the identity is wrong, stop the server and copy just `tls/` from the backup to the data folder, with the right owner, as above.

No backup? Then the old identity is lost, and the server [needs a new address](/docs/server/certificates/#choose-before-you-invite-people).

If you **didn't** change anything, stop. Someone may be between your members and the server. Check where the DNS name points.

## Let's Encrypt fails

Look for `acme` in the log.

- **The name must point at this machine,** with the A record, and the AAAA record if there is one. Check with `dig voice.example.com A voice.example.com AAAA`.
- **The port must be open from the internet:** TCP 443 for `tls-alpn-01`, TCP 80 for `http-01`.
- **Too many attempts?** Let's Encrypt makes you wait. Its answer in the log says until when.
- **`acme_email is required`** means that `SS_ACME_EMAIL` is missing.

The server keeps running without a certificate while it tries, but nobody can connect.

## Sound breaks up

- **For one person:** it's their connection. Look at their loss in `conn list`. A cable instead of Wi-Fi is the usual fix.
- **For everyone, at busy times:** check the UDP buffers. `sysctl net.core.rmem_max` should say at least 2500000. `nstat -az UdpRcvbufErrors` counts packets lost there, and shouldn't grow.
- **When someone shares a screen:** the server's upload is full. Do the [math](/docs/server/#bandwidth-for-screen-sharing), and ask them to share in lower quality.
- **On a very small rented machine:** look at `%st` in `top`. If it's more than a few percent, the provider gives the processor to others.

## Error 429, too many requests

Someone hit a limit, and it passes by itself. If many people get it behind a proxy, they share the limit for one address. See [your own NGINX configuration](/docs/server/nginx/#if-you-use-your-own-nginx-configuration).

## Ask for help

[Open an issue](https://github.com/tommyri/sideband/issues) with the version (`sudo sideband-admin --version`), how you installed it, what the app says, and the lines from the log around the problem. The log can hold your domain name and IP addresses, and the owner invite on a new server. Remove them first.
