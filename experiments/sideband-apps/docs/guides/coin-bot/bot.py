"""A bot that flips a coin when someone writes !coin. Python 3, nothing to install."""
import base64, hashlib, http.client, json, os, secrets, ssl, time

HOST = os.environ["SIDEBAND_HOST"]
PORT = int(os.environ.get("SIDEBAND_PORT", "443"))
TOKEN = os.environ["SIDEBAND_BOT_TOKEN"]
FINGERPRINT = os.environ.get("SIDEBAND_FINGERPRINT", "").replace(":", "").lower()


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


def say(channel, words):
    server = connect()
    channel = base64.urlsafe_b64encode(base64.b64decode(channel)).decode()
    server.request(
        "POST",
        f"/api/v1/channels/{channel}/messages",
        json.dumps({"content": words}),
        {"Authorization": f"Bot {TOKEN}", "Content-Type": "application/json"},
    )
    reply = server.getresponse()
    if reply.status != 200:
        print("Not sent:", reply.status, reply.read().decode(), flush=True)
    server.close()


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


if __name__ == "__main__":
    main()
