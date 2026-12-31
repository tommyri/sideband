---
title: Previews and integrations
description: Link previews, GIF search, profile sync, bots and webhooks from the operator's side.
---

## Link previews

When someone posts a link, **the server** fetches the page and makes the card. The people who read the message never contact the site, so the site sees the server's address and not theirs.

The server refuses private and local addresses, also after a redirect, so a link can't be used to look into your network. It fetches at most three links in a message.

Turn previews off completely:

```sh
SS_LINK_PREVIEWS=false
```

Or allow only some sites, or block some. Separate host names with commas. `*.example.com` covers everything below a name.

```sh
SS_LINK_PREVIEW_ALLOW=youtube.com,*.youtube.com,github.com
SS_LINK_PREVIEW_DENY=tracker.example
```

Preview images are kept in `thumbnails/` for up to 24 hours and use at most 128 MiB. Set `SS_LINK_PREVIEW_IMAGE_CACHE_BYTES=0` to keep them in memory only. You can delete the folder at any time.

### Nostr links

Nostr posts come from relays instead of websites. The server asks three public relays. If a link names its author and the post isn't found, it also tries up to three relays that the author lists.

| To | Set |
|---|---|
| Ask only your own relays | `SS_LINK_PREVIEW_NOSTR_RELAYS=wss://relay.example` and `SS_LINK_PREVIEW_NOSTR_DISCOVERY=false` |
| Ask none | `SS_LINK_PREVIEW_NOSTR_RELAYS=` with nothing after it |

## GIF search

GIF search uses [Gifbox](https://gifbox.me/dev/docs/compat/overview) and is off until you add a key. Uploading GIF files works without it.

1. Get an API key and read the [terms](https://stoat.chat/legal/terms-gifbox-supplement).
2. Add `SIDEBAND_GIFBOX_API_KEY=…` to `/opt/sideband/.env` with Docker, or to `/etc/sideband.env` with systemd. Only root should be able to read the file: `sudo chmod 600` it.
3. Restart the server.

Note that Docker uses **`.env`** for this one, not `sideband.env`.

Search words go from the server to Gifbox. The clips also pass through your server, up to 5 MiB for each one. If you remove the key, GIFs in old messages stop playing.

## Profile sync

Members can use your server to keep an encrypted copy of their profile, so that their other computers stay up to date. It's off until you turn on **Offer profile sync to members** in **Server settings**.

A copy takes up to 512 KiB for each member, plus up to 8 MiB for their statistics. You can't read any of it. You can see who uses it, how much it takes and when it changes.

## Webhooks and bots

- A **webhook** lets a script or a service such as Jellyfin post in one channel. Create it in **Server administration → Webhooks**. See [Post from a script or Jellyfin](https://github.com/tommyri/sideband/blob/main/docs/apps/README.md).
- A **bot** has its own account and can read and answer. Create one in the terminal, and give it roles in the app:

```sh
sudo sideband-admin bot create --username dice --scopes VIEW_CHANNEL,SEND_MESSAGES
```

The token is shown once. The bot can do what its roles **and** its scopes both allow. See [Writing a bot](https://github.com/tommyri/sideband/blob/main/docs/bots.md).

## Apps

Members with **Manage apps** can install small apps, such as Krillion, from a file in **Server administration → Apps**. Apps run inside each member's Sideband app. Their code never runs on your server.
