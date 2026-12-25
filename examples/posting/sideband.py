#!/usr/bin/env python3
"""Post to a Sideband channel. Python 3.9 or later, standard library only.

    python3 sideband.py "The backup is done"

SIDEBAND_WEBHOOK is the channel's webhook address. For a server with a
self-signed certificate, also set SIDEBAND_FINGERPRINT. See docs/apps/README.md.
"""
import hashlib, http.client, json, os, ssl, sys, time, urllib.parse, uuid


class NotPosted(Exception):
    """The post is not in the channel."""


class MaybePosted(Exception):
    """The connection broke after sending. The post may be in the channel."""


WHY = {
    400: "the text is empty or over 2,000 characters, or the name is over 80",
    404: "this address doesn't work. It may be revoked, or its channel deleted",
    413: "the post is too large",
}


def post(text, name=None, tries=3, post_id=None):
    """Posts text once and returns the message's ID.

    Waits when told to slow down, and tries again when the answer is lost.
    Sideband ignores a post_id it has seen, so that can't post twice. Give your
    own post_id if the whole script may run again for the same thing.
    """
    address = os.environ.get("SIDEBAND_WEBHOOK", "").strip()
    url = urllib.parse.urlsplit(address)
    if url.scheme != "https" or not url.hostname:
        raise NotPosted("set SIDEBAND_WEBHOOK to the https address from Sideband")
    body = {"content": text, "id": post_id or str(uuid.uuid4())}
    if name:
        body["username"] = name
    lost = None  # Set once a post may have arrived. A later problem doesn't change that.
    for left in reversed(range(tries)):
        try:
            status, wait, answer = _send(url, json.dumps(body))
        except MaybePosted as problem:
            lost, status, wait = problem, None, 2
        except NotPosted:
            if not lost:
                raise
            status, wait = None, 2
        if status in (200, 202):  # 202 waits in a group and has no ID yet.
            return answer.get("id")
        if status not in (None, 429):
            why = WHY.get(status, "Sideband answered %d" % status)
            if status == 400 and answer.get("problems"):  # Older servers don't say what is wrong.
                why = answer.get("error", why)
            raise lost or NotPosted(why)
        if left:
            time.sleep(min(wait, 60))
    raise lost or NotPosted("too many posts. Try again in a minute")


def try_post(text, name=None, post_id=None):
    """Like post, but never raises. Prints any problem and returns whether it posted."""
    try:
        post(text, name, post_id=post_id)
        return True
    except (NotPosted, MaybePosted) as problem:
        sure = isinstance(problem, NotPosted)
        print("Sideband: %s: %s" % ("not posted" if sure else "may be posted", problem), file=sys.stderr)
    except Exception as problem:  # Its text could repeat the address.
        print("Sideband: %s" % type(problem).__name__, file=sys.stderr)
    return False


def _send(url, body):
    pin = os.environ.get("SIDEBAND_FINGERPRINT", "").replace(":", "").strip().lower()
    context = ssl.create_default_context()
    if pin:  # The certificate must be exactly this one, so nobody else has to vouch for it.
        context.check_hostname, context.verify_mode = False, ssl.CERT_NONE
    conn = http.client.HTTPSConnection(url.hostname, url.port or 443, context=context, timeout=10)
    try:
        try:
            conn.connect()
        except ssl.SSLCertVerificationError:
            raise NotPosted("the server's certificate isn't trusted. See the guide on certificates") from None
        except OSError as error:
            raise NotPosted("can't reach the server (%s)" % type(error).__name__) from None
        if pin and hashlib.sha256(conn.sock.getpeercert(binary_form=True)).hexdigest() != pin:
            raise NotPosted("the server's certificate doesn't match SIDEBAND_FINGERPRINT")
        try:
            conn.request("POST", url.path, body, {"Content-Type": "application/json"})
            response = conn.getresponse()
            raw = response.read()
        except (OSError, http.client.HTTPException):
            raise MaybePosted("no answer. Look in the channel before you post again") from None
        if response.status >= 500:
            raise MaybePosted("Sideband answered %d. Look in the channel before you post again" % response.status)
        try:
            wait = int(response.headers.get("Retry-After", "2"))
        except ValueError:
            wait = 2
        try:
            answer = json.loads(raw)
        except ValueError:
            answer = {}
        return response.status, wait, answer if isinstance(answer, dict) else {}
    finally:
        conn.close()


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit('usage: python3 sideband.py "text"')
    try:
        print("posted", post(sys.argv[1]))
    except (NotPosted, MaybePosted) as problem:
        sys.exit("%s: %s" % ("may be posted" if isinstance(problem, MaybePosted) else "not posted", problem))
