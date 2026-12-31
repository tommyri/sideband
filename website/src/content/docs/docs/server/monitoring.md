---
title: Monitoring
description: Health check, live connections, Prometheus metrics, alerts and logs.
---

The server has a private address for checks, `http://127.0.0.1:9101`. It has no sign-in, so keep it off the internet.

## Is it up?

```sh
curl -fsS http://127.0.0.1:9101/healthz && echo ok
```

This says that the program runs. It can't tell whether people reach it, so also check from outside:

- **TCP:** let an uptime service request `https://voice.example.com/api/v1/server`. It should answer 200. With a self-signed certificate, turn off the certificate check there.
- **UDP:** most services can't test QUIC. If TCP works and people still can't connect, [check UDP](/docs/server/troubleshooting/#udp-doesnt-arrive).

Docker runs a health check of its own every 30 seconds. `docker compose ps` shows the result. Docker doesn't restart a server just because it's unhealthy.

## Who is connected?

```sh
sudo sideband-admin conn list
```

It prints one entry for each connection, without names or addresses:

| Field | Meaning |
|---|---|
| `rttMs` | Round trip in milliseconds. Above 150, conversation starts to feel slow. |
| `sentPackets`, `lostPackets` | More than one or two percent lost can be heard |
| `pathMtuBytes` | Largest packet on this path. Never below 1200. |
| `queuedControlMessages` | Should be close to 0. If it keeps growing, that connection can't keep up. |

## Prometheus

```yaml
scrape_configs:
  - job_name: sideband
    scrape_interval: 10s
    static_configs:
      - targets: ['127.0.0.1:9101']
```

Prometheus in a container can't reach the host's `127.0.0.1`. Give it host networking, or put it on the same Compose network and scrape `sideband:9101`.

There's a [Grafana dashboard](https://github.com/tommyri/sideband/blob/main/deploy/grafana/sideband.json) to import. The numbers that matter most:

| Metric | What it tells you |
|---|---|
| `sideband_connections` | People and bots connected now |
| `sideband_voice_members` | People in voice now |
| `sideband_video_tracks` | Video streams being shared now |
| `sideband_datagrams_forwarded_total` | Sound and other live packets delivered |
| `sideband_datagrams_dropped_total` | Live packets dropped. A steady rise means the network or the machine can't keep up. |
| `sideband_datagrams_rate_limited_total` | Packets refused because someone sent too much |
| `sideband_slow_disconnects_total` | Connections closed because they fell behind |
| `sideband_video_bytes_forwarded_total` | Screen sharing traffic. Compare it with your upload speed. |
| `sideband_db_seconds` | How long writes hold the database. The 0.95 quantile is normally a few milliseconds. |
| `sideband_messages_total`, `sideband_sessions_total` | Messages and sign-ins |

No metric names a person or a channel.

### Alerts to start with

```yaml
groups:
  - name: sideband
    rules:
      - alert: SidebandDown
        expr: up{job="sideband"} == 0
        for: 2m
      - alert: SidebandDroppingPackets
        expr: >
          rate(sideband_datagrams_dropped_total[5m])
          > 0.01 * rate(sideband_datagrams_forwarded_total[5m])
        for: 10m
      - alert: SidebandDatabaseSlow
        expr: sideband_db_seconds{quantile="0.95"} > 0.25
        for: 10m
```

Add two that aren't about Sideband itself: **free disk space**, and **a failed or missing backup**.

## Logs

| | |
|---|---|
| Docker | `sudo docker compose logs -f` in `/opt/sideband` |
| systemd | `sudo journalctl -u sideband -f` |
| Both | One file a day in `logs/` in the data folder |

Set `RUST_LOG=debug` for more detail while you look for a problem, and `SS_LOG_JSON=true` for a log collector. Logs never hold messages, invite codes, tokens or passwords. The owner invite is printed when the server starts, but not written to the files in `logs/`.

What administrators do in the app is in **Server administration → Audit log**.
