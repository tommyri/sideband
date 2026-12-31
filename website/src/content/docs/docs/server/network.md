---
title: Network and ports
description: Ports, firewalls, home connections, IPv6 and how to use a port other than 443.
---

## Ports

| Port | What for | Open it |
|---|---|---|
| **UDP 443** | Voice, video, chat and sign-in (QUIC) | Yes, always |
| **TCP 443** | History, uploads and invitation pages (HTTPS) | Yes, always |
| **TCP 80** | Let's Encrypt, only with the `http-01` challenge | Only then |
| **TCP 9101** on `127.0.0.1` | Health, metrics and connection list | **Never.** It has no sign-in. |

The app uses one number for both UDP and TCP. It assumes 443 when an address has no port.

Outbound, the server needs DNS and HTTPS for link previews, GIF search and Let's Encrypt. Nothing else.

## Firewalls

Most hosting providers have a firewall of their own in front of the machine. Open the ports there **and** on the machine:

```sh
sudo ufw allow 443/udp
sudo ufw allow 443/tcp
```

**Forgetting UDP is the most common mistake.** The server then answers `curl`, but the app never connects.

:::note[Docker and ufw]
Docker opens published ports by itself, before `ufw` sees the traffic. A server in Docker is reachable even if `ufw` says that the port is closed. Use the provider's firewall to limit it.
:::

## Use another port

Choose one free number and use it for both UDP and TCP, for example 8443. People then connect to `voice.example.com:8443`.

**Docker Compose:** change the left number of both lines under `ports` in `docker-compose.yml`, then run `sudo docker compose up -d --wait`:

```yaml
    ports:
      - "8443:443/udp"
      - "8443:443/tcp"
      - "127.0.0.1:9101:9101"
```

**systemd:** add two lines to `/etc/sideband.env`, then restart:

```sh
SS_BIND_QUIC=0.0.0.0:8443
SS_BIND_HTTP=0.0.0.0:8443
```

Three things to know:

- Choose before you invite people. If you change the port later, everyone comes back [as a new member](/docs/server/#pick-an-address-you-can-keep).
- Let's Encrypt only checks ports 80 and 443. On another port, use `http-01` with TCP 80 open.
- Some networks block UDP 443 to turn off HTTP/3. Another port can work there.

## At home, behind a router

Forward **both UDP and TCP** 443 from the router to the server. People who connect don't have to change anything in their own routers.

- If your address changes, use a dynamic DNS name and give people that name.
- If your provider puts you behind a shared address (CGNAT), forwarding can't work. Compare the address in your router with the one that `curl https://api.ipify.org` shows. If they differ, ask for a public address or rent a small server.
- If people at home can't connect with the public name, the router doesn't support loopback. Turn on loopback (also called hairpin NAT), or let your local DNS answer the public name with the server's local address. Don't give people the local IP address: they'd get [a second account](/docs/server/#pick-an-address-you-can-keep) for it.

## IPv6

The server listens on IPv4 only unless you change it. **Don't add an AAAA record for a server that only listens on IPv4,** because some people's apps will try it.

To listen on both with systemd, set this in `/etc/sideband.env`:

```sh
SS_BIND_QUIC=[::]:443
SS_BIND_HTTP=[::]:443
```

With Docker, first [turn on IPv6 for the Compose network](https://docs.docker.com/engine/daemon/ipv6/). Without that, Docker passes IPv6 traffic on from an address of its own, and the server's limit of 32 connections for one address is then shared by everyone who uses IPv6.

## VPNs and packet size

QUIC needs a path that carries UDP packets of 1200 bytes. Some VPNs and tunnels carry less, and then the connection fails while websites still work. Raise the tunnel's MTU, or connect without it. Above 1200 bytes the app and the server find the best size by themselves.

## Next to other voice servers

Sideband can share a machine with TeamSpeak or Mumble. They use other ports: 9987 and 64738.
