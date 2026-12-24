#!/usr/bin/env python3
"""Send one message to Slack and to Sideband. Neither can stop the other.

    python3 slack_and_sideband.py "Giveaway in five minutes"

Keep this file next to sideband.py. SLACK_WEBHOOK is the address your script
already uses, and SIDEBAND_WEBHOOK is the one from Sideband.
"""
import json, os, sys, urllib.request

import sideband


def post_to_slack(text):
    request = urllib.request.Request(
        os.environ["SLACK_WEBHOOK"],
        json.dumps({"text": text}).encode(),
        {"Content-Type": "application/json"},
    )
    urllib.request.urlopen(request, timeout=10).close()


def announce(text):
    """Returns whether both got it. Slack goes first, as before."""
    slack = True
    try:
        post_to_slack(text)
    except Exception as problem:  # Its text could repeat the address.
        print("Slack: %s" % type(problem).__name__, file=sys.stderr)
        slack = False
    return sideband.try_post(text) and slack


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit('usage: python3 slack_and_sideband.py "text"')
    sys.exit(0 if announce(sys.argv[1]) else 1)
