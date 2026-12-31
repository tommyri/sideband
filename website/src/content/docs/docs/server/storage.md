---
title: Storage
description: How long uploads are kept, how to free space, and what uses the disk.
---

## What uses the disk

Uploads do, almost always. Text takes very little. Look at **Server administration → Storage**, or run:

```sh
sudo sideband-admin uploads list --sort largest --limit 20
```

It prints JSON with totals and the largest files, and totals for each channel and member. Direct messages only count in the combined private totals, never one by one.

## How long uploads are kept

**New servers delete uploads after 7 days.** The message stays, and so does the file's name. This applies to every conversation, direct messages included.

Change it in **Server administration → Storage → Retention**: set a number of days, weeks, months or years, or choose **Keep forever**. **Review changes** shows what would be deleted before you save.

:::caution
A shorter period deletes files as soon as you save. Making it longer again doesn't bring them back.
:::

Profile pictures, the server icon and custom emoji are never deleted by this.

## Free some space now

In the app, open **Storage → Files** and select files, or choose **Clean up by rule**.

In the terminal it takes two steps, so that nothing disappears by accident. First look at what a rule would delete. This changes nothing, and the server can keep running:

```sh
sudo sideband-admin uploads cleanup --larger-than 10485760
```

| Rule | Selects |
|---|---|
| `--larger-than BYTES` | Files larger than this. `10485760` is 10 MiB. |
| `--older-than 2026-12-01` | Files uploaded before this day, in UTC |
| `--channel ID` | Everything in one channel |
| `--member ID` | One person's files in channels |
| `--id ID` | One file. Repeat it for more. |

Use one rule at a time. Age and size leave direct messages alone unless you add `--server-wide`.

`reclaimableBytes` in the answer is what you'd get back. If it looks right, stop the server and run the same command with the `token` from the answer:

```sh
sudo sideband-admin uploads cleanup --larger-than 10485760 --confirm='TOKEN'
```

Then start the server again. **This can't be undone.** If the selection changed in the meantime, the command stops and asks you to look again.

## Limit what comes in

- The largest file is 25 MiB. [Change it](/docs/server/configuration/#limits) with `SS_UPLOAD_MAX_BYTES`.
- One person can upload 500 MiB a day.
- Take **Attach files** away from a role, everywhere or in one channel.

## Logs

The server writes one log file a day to `logs/` in the data folder, and never deletes them. They're small, but add up over the years. Put this in root's crontab to keep 30 days:

```sh
# systemd
0 4 * * * find /var/lib/private/sideband/logs -name 'sideband.log.*' -mtime +30 -delete
# Docker
0 4 * * * find /var/lib/docker/volumes/sideband_sideband/_data/logs -name 'sideband.log.*' -mtime +30 -delete
```

Docker also keeps its own copy of the log, without a limit. Set one in `/etc/docker/daemon.json` if you haven't:

```json
{ "log-driver": "local" }
```

## If the disk fills up

Messages and uploads fail until there's room again. Deleting files from `attachments/` by hand breaks downloads, so use the cleanup. Safe things to delete by hand are `thumbnails/`, old files in `logs/`, and backups you no longer need.
