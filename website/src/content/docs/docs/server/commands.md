---
title: Command reference
description: Every ss-server command, what it does and whether the server can keep running.
---

Run commands through `sideband-admin`. It finds your server, Docker or systemd, and runs the command as the right user on the right data:

```sh
sudo sideband-admin user list
```

`sudo sideband-admin COMMAND --help` explains any of them. Those built for JSON print only JSON, so you can pipe them to `jq`. A command that fails exits with a status other than 0.

## The server

| Command | What it does |
|---|---|
| `conn list` | Live connections with delay, loss and packet size, as JSON. Fails if the server doesn't answer. |
| `check-config` | Checks `config.toml` and the environment |
| `fingerprint` | Prints the certificate's fingerprint |
| `check-migrations` | Fails if this version would change the database when it starts |
| `backup PATH` | Saves the database and uploads as a tar file. Use [`sideband-backup`](/docs/server/backups/) instead, which saves everything. |
| `reindex-search` | Builds the message search again, if search misses old messages |
| `tls rotate` | Makes a new self-made certificate. **[Locks out every member](/docs/server/certificates/#choose-before-you-invite-people).** |
| `init` | Creates the data folder without starting the server. Useful before a restore. |
| `run` | Starts the server. The service or container does this for you. |

## People

| Command | What it does | On a running server |
|---|---|---|
| `invite create --owner` | New owner invite. Only while nobody is a member. | Works at once |
| `user list` | Every username | |
| `user delete --username NAME` | [Removes an account](/docs/server/people/#someone-lost-their-computer), keeps its messages | Signed out within 30 seconds |
| `user ban --username NAME --reason TEXT` | Bans permanently | Can't sign in again. Stays connected until a restart. |
| `user unban --username NAME` | Lifts every ban | Works at once |
| `user sessions list --username NAME` | Sessions of one account | |
| `user sessions revoke --username NAME --id ID` | Ends one session, or all with `--all` | Within 30 seconds |
| `user devices --username NAME list` | Computers that can sign in | |
| `user devices --username NAME revoke --id ID` | Removes one for good | Within 30 seconds |
| `role grant-admin --username NAME` | Gives the Admin role | **After a restart** |

## Bots

| Command | What it does |
|---|---|
| `bot create --username NAME --scopes LIST` | Creates a bot and prints its token once. Without `--scopes` it can read channels and write messages. |
| `bot list` | Every bot and its scopes |
| `bot reset --username NAME --scopes LIST` | New token. The old one stops working. |
| `bot revoke --username NAME` | Removes the token |

## Uploads

| Command | What it does |
|---|---|
| `uploads list` | Totals and files, as JSON. `--sort largest` or `oldest`, `--limit` up to 100, `--offset`. |
| `uploads cleanup RULE` | Shows what a rule would delete |
| `uploads cleanup RULE --confirm=TOKEN` | Deletes it. **Stop the server first.** See [Storage](/docs/server/storage/#free-some-space-now). |

## Without sideband-admin

If you have a setup of your own, run the program directly and tell it where the data is. Run it as the user that owns the data, never as root:

```sh
# Your own Compose file
docker compose exec -T sideband /ss-server user list --data-dir /data

# Your own service
sudo -u sideband ss-server user list --data-dir /srv/sideband
```

`--data-dir` goes at the end, except for `user devices`, where it comes before `list` or `revoke`.
