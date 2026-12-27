"""Move the approved sections from app-stopped.py to their themed pages.

Run it after app-stopped.py. Frame IDs, links and flows are kept.
"""

from voice_figcraft import doc, kids, node, nodes, part, save, walk

pages = {node(i)["name"]: node(i) for i in doc["pages"]}
draft = pages["Drafts · App stopped (#239)"]
moved = []
for section in kids(draft):
    theme, title = section["name"].removeprefix("→ ").split(" · ", 1)
    page = pages[theme]
    bottom = max(n.get("transform", [0] * 6)[5] + n["height"] for n in kids(page))
    section.update(name=title, parent=page["id"], transform=[1, 0, 0, 1, 0, bottom + 180])
    page["children"].append(section["id"])
    moved.append(section)
    ids = {frame["id"] for frame in kids(section)}
    page.setdefault("flows", []).extend(f for f in draft["flows"] if f["start"] in ids)
assert [s["name"] for s in moved] == ["App stopped · #239"] * 2, [s["name"] for s in moved]
doc["pages"].remove(draft["id"])
del nodes[str(draft["id"])]
doc["current_page"] = pages["Chat and voice"]["id"]

plan = kids(moved[-1])[0]
crumb = part(plan, "INTERACTION PLAN     /     APP STOPPED     /     DRAFT")
crumb["characters"] = crumb["name"] = "INTERACTION PLAN     /     APP STOPPED"

frames = {f["id"] for s in moved for f in kids(s)}
assert len(frames) == 19
for s in moved:
    for item in walk(s):
        for event in item.get("interactions", []):
            for action in event["actions"]:
                assert action["dest"] in frames
save()
