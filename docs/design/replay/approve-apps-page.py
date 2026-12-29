"""Move the approved sections from apps-page.py to their themed pages.

Run it after apps-page.py. Frame IDs, links and flows are kept.
"""

from voice_figcraft import doc, kids, node, nodes, part, save, walk

pages = {node(i)["name"]: node(i) for i in doc["pages"]}
draft = pages["Drafts · Apps page (#87)"]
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
    "Apps page · #87",
    "Apps page on compact screens · #87",
    "Apps page · #87",
]
doc["pages"].remove(draft["id"])
del nodes[str(draft["id"])]
doc["current_page"] = pages["Server administration"]["id"]

plan = kids(moved[-1])[0]
crumb = part(plan, "INTERACTION PLAN     /     APPS PAGE     /     DRAFT")
crumb["characters"] = crumb["name"] = "INTERACTION PLAN     /     APPS PAGE"
answers = {
    "To decide": "Decided on 29 December 2026",
    "How long can a removal be undone? Drawn: 7 days. Posts in channels stay.": "A removal can be undone for 7 days. Posts in channels stay.",
    "Can anyone with Manage apps change every app? Drawn: yes.": "Anyone with Manage apps can change every app.",
    "Updating from a file now, not later? Drawn: yes, or a fix costs you the data.": "An app can be updated from a file from the start, and keeps its data.",
}
for old, new in answers.items():
    text = part(plan, old)
    text["characters"] = text["name"] = new
for text in kids(plan):
    if text["name"] == "?":
        text["characters"] = text["name"] = "✓"

frames = {f["id"] for s in moved for f in kids(s)}
assert len(frames) == 22
for s in moved:
    for item in walk(s):
        for event in item.get("interactions", []):
            for action in event["actions"]:
                assert action["dest"] in frames
save()
