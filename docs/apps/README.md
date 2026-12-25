# Post to Sideband from a script or Jellyfin

Anything that can send a web request can post in a Sideband text channel. You
need one secret address for the channel. There is no bot to create and nothing
to install on the server.

A post like this can only write. It can't read messages, see members or do
anything else, so nobody helping you needs access to your chat.

To answer messages instead, see [Writing a bot](../bots.md).

## Send one message

**1. Get the address.** You need **Manage server**. Open **Server
administration → Webhooks**, enter a name, choose a text channel and select
**Create webhook**. Select **Copy URL**. The address is shown only once.

Use a test channel until everything works.

**2. Give the address to your terminal.** Anyone who has it can post in the
channel, so treat it like a password. Keep it out of code, logs, screenshots
and chats, including chats with a coding agent.

On Mac or Linux:

```sh
export SIDEBAND_WEBHOOK='PASTE-THE-ADDRESS-HERE'
```

In PowerShell on Windows:

```powershell
$env:SIDEBAND_WEBHOOK = 'PASTE-THE-ADDRESS-HERE'
```

**3. Post.** Save [`sideband.py`](../../examples/posting/sideband.py). It needs
Python 3.9 or later and nothing else. On Windows, type `py` instead of
`python3`.

```sh
python3 sideband.py "The backup is done"
```

It prints `posted` and the message's ID, and the message is in the channel. If
it says the certificate isn't trusted, see [Certificates](#certificates).

On Mac or Linux you can also use `curl`, if your server has a trusted
certificate:

```sh
curl --max-time 10 "$SIDEBAND_WEBHOOK" \
  -H 'Content-Type: application/json' \
  -d '{"content": "The backup is done"}'
```

### Other languages

Any language that can send a web request works. This is JavaScript for Node, for
a server with a trusted certificate. It tries three times at most, and it never
stops the rest of your script:

```js
const body = JSON.stringify({
  content: "The backup is done",
  id: crypto.randomUUID(), // The same for every try, so it can't post twice.
});
for (let left = 2; left >= 0; left--) {
  try {
    const response = await fetch(process.env.SIDEBAND_WEBHOOK, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body,
      signal: AbortSignal.timeout(10_000),
    });
    if (response.ok) break;
    console.error("Sideband answered", response.status);
    if (response.status < 500 && response.status !== 429) break;
  } catch (problem) {
    console.error("Sideband:", problem.name);
  }
  if (left) await new Promise((done) => setTimeout(done, 2000));
}
```

If the server uses its own certificate, run `sideband.py` from your script, or
[check the fingerprint](#certificates) in your own code.

### Try again without posting twice

If the connection breaks before the answer comes, you can't tell whether the
message was sent. Give the post an `id`, and send exactly the same post again.
If Sideband already has it, nothing new is posted, and the answer has the first
message's ID.

- Choose the `id` before the first try, and keep it for every try.
- Use a new `id` for a new message. Sideband remembers each one for 30 days, and
  ignores a new text with an old `id`.
- Each address has its own IDs, so two scripts with different addresses can use
  the same ones.
- A post that was refused or failed doesn't use up its `id`.

`sideband.py` and the JavaScript above do this with a random `id`. With `curl`
7.71 or later:

```sh
curl --max-time 10 --retry 2 --retry-all-errors "$SIDEBAND_WEBHOOK" \
  -H 'Content-Type: application/json' \
  -d '{"content": "The backup is done", "id": "backup-'"$(date +%F)"'"}'
```

The `id` here is the day's date, so the backup is announced once a day even if
the whole job runs again. In Python, `sideband.post("The backup is done",
post_id="backup-2026-12-25")` does the same.

### Scripts that run on a schedule

Variables you set in a terminal don't reach cron, systemd, Task Scheduler or a
container. Give the scheduled job `SIDEBAND_WEBHOOK` itself, and
`SIDEBAND_FINGERPRINT` if you use it. Use its settings or a file that only its
user can read. Then run the job once to check it.

## Add Sideband next to Slack

[`slack_and_sideband.py`](../../examples/posting/slack_and_sideband.py) sends
the same text to both. Slack goes first, and a problem with one never stops the
other. Save it next to `sideband.py`, set `SLACK_WEBHOOK` to the address your
script already uses, and run:

```sh
python3 slack_and_sideband.py "Giveaway in five minutes"
```

If your script is already in Python, leave its Slack code alone. Save
`sideband.py` next to it and add this after the Slack message:

```python
import sideband

sideband.try_post("Giveaway in five minutes")
```

`try_post` never stops your script. If something goes wrong, it prints why. A
script that already stops when Slack fails still stops there, so put the
Sideband line first if you want it sent anyway.

To test, run the Sideband line on its own, so nothing extra goes to Slack:

```sh
python3 sideband.py "Test, please ignore"
```

If Sideband doesn't answer, the script tries for about a minute at most. If you
are posting too much, it can wait up to two minutes. Slack already has the
message by then.

`slack_and_sideband.py` ends with an error if either post failed. Don't let a
scheduler run it again when that happens, or the other place gets the message
twice. Slack has nothing like `id`.

Slack and Sideband format text differently. Slack uses `*bold*` and
`<https://example.com|a link>`. Sideband uses Markdown: `**bold**` and
`[a link](https://example.com)`.

## Announce new films and episodes from Jellyfin

You need Jellyfin's own **Webhook** plugin, and Sideband must have a
[trusted certificate](#certificates).

1. In the Jellyfin dashboard, open **Plugins**, install **Webhook** and restart
   Jellyfin.
2. Open the plugin's settings. Fill in **Server Url** with your Jellyfin
   address, then select **Add Generic Destination**.
3. Enter a **Webhook Name**, and paste the Sideband address in **Webhook Url**.
4. Under **Notification Type**, tick only **Item Added**. Under **Item Type**,
   everything is ticked. Leave only **Movies** and **Episodes** on.
5. Leave **Send All Properties** off.
6. Paste this in **Template**. It is also in
   [`jellyfin.handlebars`](../../examples/posting/jellyfin.handlebars).

   ```handlebars
   {"content": "{{#if_equals ItemType 'Episode'}}New episode: {{#if_exist SeriesName}}**{{{SeriesName}}}** · {{/if_exist}}{{#if_exist SeasonNumber}}{{#if_exist EpisodeNumber}}S{{SeasonNumber00}}E{{EpisodeNumber00}} · {{/if_exist}}{{/if_exist}}{{{Name}}}{{else}}New film: **{{{Name}}}**{{#if_exist Year}} ({{Year}}){{/if_exist}}{{/if_equals}}"}
   ```

7. Select **Add Request Header**. Set **Key** to `Content-Type` and **Value** to
   `application/json`. Sideband refuses the post without it.
8. Select **Save**.
9. In the dashboard, open **Scheduled Tasks** and press play next to **Webhook
   Item Added Notifier**. Then restart Jellyfin once more. Otherwise nothing is
   posted for the first hour.
10. Add a film to try it.

The posts look like this:

> New film: **The Quiet Harbour** (2024)
>
> New episode: **Night Ferry** · S01E03 · The "Last" Crossing

Things to know:

- **A failed post is lost.** The plugin doesn't try again. If Sideband is down
  or restarting when a film is added, that film is never announced. Jellyfin's
  log shows the failure, and it also shows the address, so don't share that log.
- **It isn't instant.** The plugin checks for new items about every minute and a
  half. An item that Jellyfin can't identify waits about 15 minutes and is then
  posted with what is known.
- **A restart loses waiting posts.** Items that were found but not yet announced
  when Jellyfin restarts are never announced.
- **Large additions lose posts.** Every episode is its own post. After 30 quick
  posts Sideband accepts one every two seconds, and the plugin doesn't wait. Turn
  off **Enable** in the plugin before you add a whole series or a new library, and
  turn it on again a few minutes after the scan.
- **A backslash in a title stops that post.** Quotes and missing years, seasons
  and episode numbers are fine.

## Let a coding agent do it

Copy this, and fill in the first line. Don't put the address in it.

```text
I want this posted in a Sideband channel: [what, and when]

Read this guide first and follow it:
https://raw.githubusercontent.com/tommyri/sideband/main/docs/apps/README.md

- Links in the guide are relative to that address. Download the example files it
  names from there. Don't retype them.
- The channel's address is a secret. Read it from the environment variable
  SIDEBAND_WEBHOOK. I set it myself. Don't ask me for it, and never print it,
  log it or save it in a file. SIDEBAND_FINGERPRINT is set too if the server
  uses its own certificate.
- The address can only post. You don't need access to Sideband or its messages.
- If this script already posts somewhere else, that must keep working when
  Sideband is down.
- Give every post an `id`, and send the same post with the same `id` again when
  you can't tell whether it arrived.
- Send one test message to Sideband only, then tell me to look for it in the
  channel. If this runs on a schedule, tell me where to set the variables.
```

Set the address in the terminal before you start the agent there.

## What you can send

Send a `POST` with `Content-Type: application/json` to the address.

| Field | Meaning |
|---|---|
| `content` | The text, 1 to 2,000 characters. Markdown works, and links get previews. |
| `username` | Optional. The name on the message, up to 80 characters. Without it, the name you gave the webhook is shown. |

Add `card` for a post with a title, pictures and buttons. Chat shows the card,
and notifications, search and replies use `content`. The
[card format](../plan/notes/card-format.md) has every part and limit.

Three more fields help when a script posts often:

| Field | Meaning |
|---|---|
| `id` | Up to 100 characters. A second post with the same ID in 30 days is ignored, so a script can [try again safely](#try-again-without-posting-twice). |
| `group` | Posts in the same group wait until ten minutes have passed without a new one, then go out as one message. |
| `topic` | Members can follow it and be alerted about new posts. |

[Groups and topics](../plan/notes/groups-and-topics.md) shows how to write them.

To see a card before anyone else does, open **Server administration →
Webhooks** and select **Preview a card**. Paste the post there. It shows the
card, or which line to fix. Nothing is sent until you select **Send a test**,
which posts once with a **TEST** tag that everyone sees.

Posts can't mention people, attach files or be edited afterwards. Sideband also
understands the payloads GitHub sends for a push and Grafana sends for an alert.

A post that worked is answered with `200` and the message's ID:

```json
{"id": "MESSAGE-ID"}
```

A repeated `id` is answered with `200` and the first message's ID:

```json
{"id": "MESSAGE-ID", "repeated": true}
```

A post that waits in a group is answered with `202` and has no message ID yet.
Repeating it gives `{"repeated": true}` without one.

## When something goes wrong

| What you see | What it means | What to do |
|---|---|---|
| `400` | The text is empty or too long, the name is too long, or the JSON is broken. The answer's `error` says which. | Fix the post. Sending it again won't help. |
| `404` | The address is wrong or revoked, or its channel is deleted | [Create a new address](#send-one-message). |
| `413` | The whole post is over 64 KiB | Send less. |
| `415` | `Content-Type` isn't `application/json` | Add the header. |
| `429` | Too many posts. You can send 30 quickly, then one every two seconds | Wait the number of seconds in `Retry-After`, then send it again. It wasn't posted. |
| `500`, a timeout or a lost connection after sending | The post may or may not be in the channel | If it has an `id`, [send the same post again](#try-again-without-posting-twice). If not, look in the channel first. Sending it again can post it twice. |
| Can't connect at all | Nothing was posted | Check the address and that the server is running. It is safe to send again. |

`sideband.py` follows these rules. It waits when there are too many posts, and
it tries again with the same `id` when an answer is lost. When it stops, it says
`not posted` or `may be posted`. Running it again uses a new `id`, so after
`may be posted`, look in the channel first.

### If the address leaks or is lost

Open **Server administration → Webhooks**, select **Revoke** next to it and then
**Confirm revoke**. It stops working at once. A lost address can't be shown
again, so revoke it and create a new one.

### Certificates

If your server has a public domain with a trusted certificate, there is nothing
to do.

A Sideband server without one makes its own certificate, which other programs
don't trust. `sideband.py` can check for exactly that certificate instead. Ask
the person who runs the server for the fingerprint that `ss-server fingerprint`
prints, and set it next to the address:

```sh
export SIDEBAND_FINGERPRINT='PASTE-THE-FINGERPRINT-HERE'
```

In another language, compare the fingerprint yourself. It is the SHA-256 of the
server's whole certificate in DER form, written in hex. Check it as soon as you
are connected and before you send anything, because the address itself is secret.
`sideband.py` shows how.

If the server later gets a new certificate, posts stop with
`doesn't match SIDEBAND_FINGERPRINT`. Get the new fingerprint from the same
person, never from the error or the network.

Don't turn certificate checks off, as `curl -k` does. Someone in between could
then take the address.

Jellyfin's plugin can't check a fingerprint, so it needs a trusted certificate.
[Certificates in the hosting guide](../self-hosting.md#5-certificates) explains
how to get one.
