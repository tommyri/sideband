"""Move the approved sections from emoji-suggestions.py to their themed pages.

Run it after emoji-suggestions.py. Frame IDs, links and flows are kept. The
earlier frames of the list (#78, #157) get the same key cap and arrow hint.
"""

from voice_figcraft import clone, doc, kids, node, nodes, part, save, walk

pages = {node(i)["name"]: node(i) for i in doc["pages"]}
draft = pages["Drafts · Emoji suggestions (#309)"]
moved = []
for section in kids(draft):
    theme, title = section["name"].removeprefix("→ ").split(" · ", 1)
    page = pages[theme]
    bottom = max(n.get("transform", [0] * 6)[5] + n["height"] for n in kids(page))
    section.update(name=title, parent=page["id"], transform=[1, 0, 0, 1, 0, bottom + 180])
    page["children"].append(section["id"])
    moved.append(section)
    for frame in kids(section):
        for flow in draft["flows"]:
            if flow["start"] == frame["id"]:
                page.setdefault("flows", []).append(flow)
assert [s["name"] for s in moved] == [
    "Emoji suggestions · #309 · dark",
    "Emoji suggestions · #309 · light",
    "Emoji suggestions · #309 · compact",
    "Emoji suggestions · #309",
]
doc["pages"].remove(draft["id"])
del nodes[str(draft["id"])]
doc["current_page"] = pages["Chat and voice"]["id"]

# The earlier frames all have the first of the `:ta` rows selected.
sample = part(part(moved[2], "Suggestions · Server emoji · compact"), "Suggestions · one row selected")
hint, key = part(sample, "↑ ↓ to choose"), part(kids(sample)[1], "Key · Enter")
for i in (41358, 37783, 37885, 84082):
    shown = node(i)
    row = kids(shown)[1]
    assert row["name"] == ":tapeloop:" and not any(k["name"] == hint["name"] for k in kids(shown))
    clone(shown, hint)["transform"][4] += shown["width"] - sample["width"]
    clone(row, key)["transform"][4] += shown["width"] - sample["width"]
    part(row, "Night Shift")["transform"][4] -= key["width"] + 12
rule = node(37227)
old, new = "inserts :name: and a space.", "inserts :name: and a space (see #309)."
assert old in rule["characters"]
rule["characters"] = rule["characters"].replace(old, new)

frames = {f["id"] for s in moved for f in kids(s)}
assert len(frames) == 9
for s in moved:
    for item in walk(s):
        for event in item.get("interactions", []):
            for action in event["actions"]:
                assert action["dest"] in frames
save()
print("Moved", [s["name"] for s in moved])
