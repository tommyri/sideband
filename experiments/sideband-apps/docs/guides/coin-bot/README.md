# Build a bot that listens

A bot is a program that you run. It has its own account, sees what its roles let
it see, and can answer. Use one when Sideband has to reach something it can't
reach itself: a game server, your lights, another service.

Someone writes `!coin`, and yours answers **Heads** or **Tails**.

**You'll learn** to give a bot an account, listen and answer.
**You need** Python 3, a Sideband server you can run commands on, and about 20
minutes. This works today, without the app kit.

> Only need something in Sideband itself? An [app](../campfire/README.md) is
> easier. It has no program to keep running, and it can draw.

## 1. Give it an account

On the machine that runs the server:

```bash
ss-server bot create --username coin --scopes VIEW_CHANNEL,SEND_MESSAGES
```

It prints a token, once. The token is the bot's password. The two scopes let it
read and write where its roles allow, and nothing more, even if someone later
gives it a powerful role.

Tell the program where to go:

```bash
export SIDEBAND_HOST='chat.example.org'
```

```bash
read -rs SIDEBAND_BOT_TOKEN && export SIDEBAND_BOT_TOKEN
```

The second one waits for you to paste the token, without showing it or saving it
in your history.

## 2. Say who you are

```python guides/coin-bot/bot.py
def connect():
    context = ssl.create_default_context()
    if FINGERPRINT:  # The server made its own certificate, so compare it instead.
        context.check_hostname = False
        context.verify_mode = ssl.CERT_NONE
    server = http.client.HTTPSConnection(HOST, PORT, context=context, timeout=60)
    server.connect()
    if FINGERPRINT:
        certificate = server.sock.getpeercert(binary_form=True)
        if hashlib.sha256(certificate).hexdigest() != FINGERPRINT:
            raise SystemExit("This is not the server you think it is.")
    return server
```

Many Sideband servers make their own certificate. Then set
`SIDEBAND_FINGERPRINT` to what `ss-server fingerprint` prints. The bot compares
it **before** it sends the token.

## 3. Listen

```python guides/coin-bot/bot.py
def listen():
    """Every event the bot may see, one at a time."""
    server = connect()
    server.request("GET", "/api/v1/events?prefix=!", headers={"Authorization": f"Bot {TOKEN}"})
    reply = server.getresponse()
    if reply.status == 401:
        raise SystemExit("The token doesn't work any more.")
    for line in reply:
        if line.startswith(b"data:"):
            yield json.loads(line[5:])
```

The server keeps this answer open and adds a line each time something happens.
`prefix=!` leaves out messages that don't start with `!`, so the bot never gets
the rest of what people write.

## 4. Answer

```python guides/coin-bot/bot.py
def main():
    while True:
        try:
            for event in listen():
                if "welcome" in event:
                    print("Signed in as", event["welcome"]["user"]["username"], flush=True)
                elif "messageCreated" in event:
                    message = event["messageCreated"]["message"]
                    if message.get("content", "").strip() == "!coin":
                        say(message["channelId"], secrets.choice(["Heads", "Tails"]))
        except OSError as problem:
            print("Lost the server:", problem, flush=True)
        time.sleep(3)
```

The loop matters. The server ends the stream after nine minutes, and connections
break. Then the bot waits three seconds and starts again. `say` is in
[the whole file](bot.py).

**Try it.**

```bash
python3 bot.py
```

It prints `Signed in as coin`. Write `!coin` in a channel.

## 5. Keep it running

The bot works while the program runs. Start it the way you start other things on
that machine, and restart it if it stops. If the token gets out, run
`ss-server bot reset --username coin --scopes VIEW_CHANNEL,SEND_MESSAGES` for a
new one. The old one stops at once.

## What next

- [Everything a bot can do](../../bots.md)
- `examples/bot-rust` does the same in Rust.
