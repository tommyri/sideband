---
title: Security
description: A checklist for the server, what you can see as its operator, and what to do after a break-in.
---

## Checklist

- [ ] Only **UDP 443** and **TCP 443** are open for Sideband. Port 9101 isn't reachable from outside. Try it: `curl http://voice.example.com:9101/healthz` must fail.
- [ ] The machine installs security updates, and SSH uses keys.
- [ ] The server runs as the locked-down service or container from these guides, never as root.
- [ ] [Backups](/docs/server/backups/) run every night, a copy is on another machine, and you've restored one once.
- [ ] Only people you trust have **Admin**. Anyone with that role can do everything in the app.
- [ ] **Registration** is **Invite only** or **Closed**, unless you want strangers.
- [ ] Invitations have an end date and a use limit. Old ones are revoked.
- [ ] `sideband.env` and `.env` are readable only by root if they hold a key.
- [ ] You follow the [releases](https://github.com/tommyri/sideband/releases). During the alpha, only the newest version gets fixes.

:::danger
Never run `ss-server spike` on a machine that others can reach. It's a test program without any sign-in.
:::

## What you can see as the operator

Tell your members this. It's fair, and they can't check it themselves.

**Connections are encrypted between each app and the server, not from person to person.** Whoever controls the machine can read what's on it:

| | Can the operator read it? |
|---|---|
| Messages, **direct messages included** | Yes, in the database |
| Uploaded files | Yes |
| Voice and shared screens | They aren't stored. But they pass through the server unencrypted by anything of their own, so a changed server could record them. |
| IP addresses | Yes, while people are connected |
| Profile sync copies | No. Only the member's own key opens them. |
| Profile keys | No. They never leave people's computers. |

**Administrators in the app** can't read direct messages, or private rooms' files in the storage list. But anyone with access to the machine or its backups can.

## What the server protects against

- Sign-in uses keys that are tied to one connection, so there's no password to guess and nothing to reuse.
- The database holds only hashes of sessions, invite codes, bot tokens and webhook addresses.
- Sign-in attempts, messages, uploads and requests are limited for each account and address.
- Uploads are checked by content, and are sent so that they can't run as a web page.
- Link previews never contact private addresses.

The [security design](https://github.com/tommyri/sideband/blob/main/docs/security.md) has the details and the known gaps. Sideband hasn't been reviewed by outside experts yet.

## If someone broke in

If somebody may have had root access or a copy of the data folder:

1. **Take the server offline.** Save the logs and a backup to look at later.
2. **Set up a new machine** and restore a backup from before it happened. Don't clean up the old one and keep using it.
3. **Replace the server's identity.** With Let's Encrypt, revoke the certificate and delete `tls/acme/` before you start. With a self-made certificate, the stolen key can be used to pretend to be your server. There's no safe way to replace it [at the same address](/docs/server/certificates/#choose-before-you-invite-people), so move to a new name.
4. **End every session**, account by account: `sudo sideband-admin user sessions revoke --username NAME --all`.
5. **Replace all secrets:** bot tokens (`bot reset`), webhooks, open invitations, the server password and any API key.
6. **Tell your members** what may have been read, direct messages included.

To report a security problem in Sideband itself, see [SECURITY.md](https://github.com/tommyri/sideband/blob/main/SECURITY.md). Don't open a public issue with the details.
