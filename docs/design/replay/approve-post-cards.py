"""Move the approved sections from post-cards.py to their themed pages.

Run it after post-cards.py. Frame IDs, links and flows are kept.
"""

from voice_figcraft import doc, kids, node, nodes, part, save, walk

pages = {node(i)["name"]: node(i) for i in doc["pages"]}
draft = pages["Drafts · Cards in posts (#89)"]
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
    "Cards in chat · #89",
    "Card states · #89",
    "Preview a card · #89",
    "Cards in posts · #89",
]
doc["pages"].remove(draft["id"])
del nodes[str(draft["id"])]
doc["current_page"] = pages["Chat and voice"]["id"]

plan = kids(moved[3])[0]
crumb = part(plan, "INTERACTION PLAN     /     CARDS IN POSTS     /     DRAFT")
crumb["characters"] = crumb["name"] = "INTERACTION PLAN     /     CARDS IN POSTS"

frames = {f["id"] for s in moved for f in kids(s)}
assert len(frames) == 35
for s in moved:
    for item in walk(s):
        for event in item.get("interactions", []):
            for action in event["actions"]:
                assert action["dest"] in frames
save()
