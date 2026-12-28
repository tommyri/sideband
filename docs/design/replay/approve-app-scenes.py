"""Move the approved sections from app-scenes.py to their themed pages.

Run it after app-scenes.py. Frame IDs, links and flows are kept.
"""

from voice_figcraft import doc, kids, node, nodes, save, walk

pages = {node(i)["name"]: node(i) for i in doc["pages"]}
draft = pages["Drafts · Apps draw anything (#244)"]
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
assert [s["name"] for s in moved] == [
    "Apps outside voice · #244",
    "Apps in voice rooms · #244",
    "Apps draw anything · #244",
], [s["name"] for s in moved]
doc["pages"].remove(draft["id"])
del nodes[str(draft["id"])]
doc["current_page"] = pages["Chat and voice"]["id"]

crumbs = [n for n in walk(moved[-1]) if n.get("characters", "").endswith("     /     DRAFT")]
assert len(crumbs) == 4
for crumb in crumbs:
    crumb["characters"] = crumb["name"] = crumb["characters"].removesuffix("     /     DRAFT")

frames = {f["id"] for s in moved for f in kids(s)}
assert len(frames) == 55
for s in moved:
    for item in walk(s):
        for event in item.get("interactions", []):
            for action in event["actions"]:
                assert action["dest"] in frames
save()
