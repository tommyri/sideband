"""Move the approved sections from report-time-range.py to their themed pages.

Run it after report-time-range.py. Frame IDs, links and flows are kept. The
approved report on Settings keeps its frames as decision history.
"""

from voice_figcraft import doc, kids, node, nodes, save, walk

pages = {node(i)["name"]: node(i) for i in doc["pages"]}
draft = pages["Drafts · Report time range (#288)"]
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
    "Report a problem · Time range · #288 · desktop",
    "Report a problem · Time range · #288 · compact",
    "Diagnostics · Storage · #288",
    "Report a problem · #288",
]
doc["pages"].remove(draft["id"])
del nodes[str(draft["id"])]
doc["current_page"] = pages["Settings"]["id"]

frames = {f["id"] for s in moved for f in kids(s)}
assert len(frames) == 40
for s in moved:
    for item in walk(s):
        for event in item.get("interactions", []):
            for action in event["actions"]:
                assert action["dest"] in frames
save()
