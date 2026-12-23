"""Move the approved sections from krillion-day.py to their themed pages.

Run it after krillion-day.py. Frame IDs, links and flows are kept.
"""

from voice_figcraft import doc, kids, node, nodes, part, save, walk

pages = {node(i)["name"]: node(i) for i in doc["pages"]}
draft = pages["Drafts · Krillion day (#246)"]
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
    "Krillion day · #246",
    "Krillion on compact screens · #246",
    "Krillion day · #246",
]
doc["pages"].remove(draft["id"])
del nodes[str(draft["id"])]
doc["current_page"] = pages["Chat and voice"]["id"]

crumb = part(node(kids(moved[2])[0]["id"]), "INTERACTION PLAN     /     KRILLION DAY     /     DRAFT")
crumb["characters"] = crumb["name"] = "INTERACTION PLAN     /     KRILLION DAY"

frames = {f["id"] for s in moved for f in kids(s)}
assert len(frames) == 12
for s in moved:
    for item in walk(s):
        for event in item.get("interactions", []):
            for action in event["actions"]:
                assert action["dest"] in frames
save()
