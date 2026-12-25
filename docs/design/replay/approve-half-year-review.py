"""Move the approved sections from half-year-review.py to their themed pages.

Run it after half-year-review.py. Frame IDs, links and flows are kept.
"""

from voice_figcraft import doc, kids, node, nodes, save, walk

pages = {node(i)["name"]: node(i) for i in doc["pages"]}
draft = pages["Drafts · Half-year review"]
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
assert [s["name"] for s in moved] == ["Half-year review · desktop", "Half-year review · compact", "Half-year review"]
doc["pages"].remove(draft["id"])
del nodes[str(draft["id"])]
doc["current_page"] = pages["Join a server"]["id"]

frames = {f["id"] for s in moved for f in kids(s)}
assert len(frames) == 32
for s in moved:
    for item in walk(s):
        for event in item.get("interactions", []):
            for action in event["actions"]:
                # Not now leads to Home as it was.
                assert action["dest"] in frames or node(action["dest"])["name"].startswith("Home · Your stats")
save()
