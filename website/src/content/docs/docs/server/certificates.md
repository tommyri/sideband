---
title: Certificates
description: Self-made, Let's Encrypt or your own certificate, and what happens when one changes.
---

Every connection is encrypted with TLS 1.3. What you choose is how the app knows that it reached the right server.

| Mode | Use it when | Invitations open in |
|---|---|---|
| `self-signed` (from the start) | You have no domain name, or want nothing to renew | The app |
| `acme` | A domain name points at the server | A browser, then the app |
| `files` | You already have a certificate, for example [behind NGINX](/docs/server/nginx/) | A browser, then the app |

Set the mode with `SS_TLS_MODE` in `sideband.env`, or `mode` under `[tls]` in `config.toml`.

## Choose before you invite people

:::danger[A self-made certificate can't be replaced]
The app remembers a self-made certificate and refuses the server if it ever changes. Members can't click past that, and a new invitation to the same address doesn't help. They'd need **another address or port**, and that [gives them new accounts](/docs/server/#pick-an-address-you-can-keep).
:::

This happens if you:

- lose the `tls/` folder,
- run `ss-server tls rotate`, or
- change from `self-signed` to `acme` or `files`.

So keep [backups](/docs/server/backups/), which include `tls/`, and start with `acme` if you have a domain name. With a public certificate, renewals are never noticed.

If the certificate is lost or its key was stolen, there's no way around it: give the server another host name or port, tell people about it in a conversation they trust, and delete the old accounts so that they can take their names again. Messages and channels stay.

## Self-signed

There's nothing to set up. The server makes its certificate on the first start and keeps it in `tls/identity.json`. **That file is the server's identity.** Print its fingerprint with:

```sh
sudo sideband-admin fingerprint
```

An invitation link includes the fingerprint, so people who join with one don't compare anything. Someone who types the address has to compare it with what you tell them.

## Let's Encrypt

```sh
SS_PUBLIC_HOST=voice.example.com
SS_TLS_MODE=acme
SS_ACME_EMAIL=you@example.com
SS_TLS_CHALLENGE=tls-alpn-01
```

The server orders a certificate when it starts and renews it before it expires. It keeps the certificate in `tls/acme/`.

| Challenge | Needs | Use it when |
|---|---|---|
| `tls-alpn-01` | TCP 443 from the internet | The server uses port 443. Nothing else has to be open. |
| `http-01` (used if you don't choose) | TCP 80 from the internet | The server uses another port |

With `http-01` in Docker, also publish port 80: add `- "80:80/tcp"` under `ports`. The server then answers port 80 itself, and sends everything except the check to HTTPS.

To see how it went, look in the log for `acme certificate is ready`. If it fails, the server keeps running and tries again, and the log says why. Common causes are a name that doesn't point here yet and a closed port. Fix the cause before you restart many times, because Let's Encrypt limits failed attempts.

`SS_ACME_DIRECTORY` chooses another certificate authority. It must have a publicly trusted certificate itself, so a private one such as step-ca doesn't work. Use `files` for that.

## Your own files

```sh
SS_TLS_MODE=files
SS_TLS_CERT=tls/fullchain.pem
SS_TLS_KEY=tls/privkey.pem
```

- Both are PEM files. The server's own certificate comes first in the chain.
- A path without a leading `/` is inside the data folder. One file can hold both.
- The server's user must be able to read them. With systemd, put them in `/var/lib/private/sideband/tls/` and give them the folder's owner.
- The server notices when a file is replaced and uses the new certificate at once. Nobody is disconnected. Replace files with `mv`, so it never reads a half-written one.

People can connect without questions only if the certificate is publicly trusted. A certificate from a private authority is treated like a self-made one, so replacing it locks people out.

## Check what the server uses

```sh
sudo sideband-admin fingerprint
curl -ks https://voice.example.com/api/v1/server
openssl s_client -connect voice.example.com:443 </dev/null 2>/dev/null | openssl x509 -noout -subject -enddate
```
