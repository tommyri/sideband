# Let your oven speak

Not everything needs an app. If a script, a doorbell or a build only has
something to **say**, send a message. It takes one address and one line.

**You'll learn** to post in a channel from anything that can reach the internet.
**You need** a Sideband server where you have **Manage server**, and about ten
minutes. This works today, without the app kit.

## 1. Get an address

In Sideband, open **Server administration → Webhooks**. Give it a name, choose a
text channel and create it. Copy the address now, because it's shown only once.

> Anyone with the address can write in that channel. Keep it like a password: not
> in chat, not in code you share. If it gets out, revoke it and make a new one.

## 2. Say something

Put the address where your script can find it, and send some words:

```bash
export SIDEBAND_WEBHOOK='https://chat.example.org/api/v1/webhooks/…/…'
```

```bash
curl --header "Content-Type: application/json" --data '{"username": "Oven", "content": "Pizza is ready."}' "$SIDEBAND_WEBHOOK"
```

The message is in the channel, from **Oven**, marked as an integration.

If your server made its own certificate, `curl` refuses it. Don't turn the check
off. Ask whoever runs the server for the certificate, and add
`--cacert server.pem`.

## 3. Make it a script

[`say.sh`](say.sh) does the same, and stops with an error when it didn't work:

```sh guides/oven-speaks/say.sh
# Escape what JSON can't hold as it is.
words=$(printf '%s' "$1" | sed 's/\\/\\\\/g; s/"/\\"/g')
curl --fail-with-body --silent --show-error --max-time 10 \
```

```bash
./say.sh "Pizza is ready."
```

Now anything can call it: a timer, a backup, a sensor. For words with several
lines, use a language with real JSON instead of a shell script.

## 4. Be a good neighbour

- Say it once. Remember what you've already said, so that a restart doesn't
  repeat it.
- Wait when you're told to. After 30 messages at once, the server answers `429`
  and says how many seconds to wait in `Retry-After`.

Everything you can send is in [Messages from outside](../../messages.md). Want it
to answer as well? [Build a bot that listens](../coin-bot/README.md).
