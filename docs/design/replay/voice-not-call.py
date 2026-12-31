"""Give the account switch on Home the app's wording: voice, not a call (#131).

Run: python3 -B docs/design/replay/voice-not-call.py

Changes one text on Chat and voice, in List · Switch · Home. Running it again
changes nothing. It still takes three lines, so the dialog keeps its size.
"""

from voice_figcraft import nodes, save

OLD = "Your drafts stay with @riska. Any call on this server will end. Your other servers stay connected."
NEW = (
    "Your drafts stay with @riska. Voice and any screen share on this server will end."
    " Your other servers stay connected."
)

found = [n for n in nodes.values() if n.get("characters") in (OLD, NEW)]
assert len(found) == 1, found
if found[0]["characters"] == OLD:
    found[0].update(name=NEW, characters=NEW)
    save()
