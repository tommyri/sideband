"""Move the approved sections from message-yourself.py to their themed pages.

Run it after message-yourself.py. Frame IDs, links and flows are kept.
"""

from voice_figcraft import caption, doc, kids, node, nodes, save, walk

pages = {node(i)["name"]: node(i) for i in doc["pages"]}
draft = pages["Drafts · Message yourself"]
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
    "Message yourself · desktop",
    "Message yourself · compact",
    "Message yourself",
]
pending = next(t for t in kids(moved[-1]) if t["name"].startswith("Pending review."))
caption(
    pending,
    "Approved on 2026-12-24 and built. The message box keeps “Write a message…”, as in every conversation.",
    "Canvas",
)
doc["pages"].remove(draft["id"])
del nodes[str(draft["id"])]
doc["current_page"] = pages["Chat and voice"]["id"]

frames = {f["id"] for s in moved for f in kids(s)}
for s in moved:
    for item in walk(s):
        for event in item.get("interactions", []):
            for action in event["actions"]:
                assert action["dest"] in frames
save()
print("Moved", [s["name"] for s in moved])
