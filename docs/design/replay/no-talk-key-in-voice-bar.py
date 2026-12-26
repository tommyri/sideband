"""Take the push-to-talk key out of the voice bar, as the maintainer decided on 2026-12-26.

Run: python3 docs/design/replay/no-talk-key-in-voice-bar.py

With push-to-talk ready and nobody talking, the line below the room name is empty.
The room name stays where it was, and the line still shows Transmitting, Muted and
the other states. Every layer is checked first, so a second run stops here.
"""

from voice_figcraft import node, nodes, save

HINT = "Hold Space to speak"
FRAMES = {
    672744: "Push-to-talk ready · desktop",
    672841: "Push-to-talk ready · compact",
    678547: "Long room · Reply · desktop",
    678652: "Long room · Reply · compact",
    678889: "Long room · Sent · desktop",
    678994: "Long room · Sent · compact",
    685337: "Long room · Reply · 125%",
    685435: "Full name on focus · 125%",
    685543: "Long room · Sent · 125%",
}
PLAN = 1916
OLD = (
    "Identify the active room in the dock and show the configured shortcut. "
    "Hold the shortcut to speak."
)
NEW = "Identify the active room in the voice bar. Hold the shortcut to speak; the bar shows Transmitting."


def frame_of(it):
    while node(it["parent"])["type"] != "section":
        it = node(it["parent"])
    return it["name"]


found = {
    int(key)
    for key, it in nodes.items()
    if it.get("characters") == HINT and node(it["parent"])["name"] == "Persistent call controls"
}
assert found == set(FRAMES), found ^ set(FRAMES)
for key, name in FRAMES.items():
    assert frame_of(node(key)) == name, (key, frame_of(node(key)))
assert node(PLAN)["characters"] == OLD, node(PLAN)["characters"]

for key in FRAMES:
    node(node(key)["parent"])["children"].remove(key)
    del nodes[str(key)]
plan = node(PLAN)
plan.update(name=NEW, characters=NEW)
save()
print("Removed the hint from", len(FRAMES), "frames")
