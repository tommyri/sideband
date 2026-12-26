"""Move the approved sections from larger-pictures.py to their themed pages.

Run it after larger-pictures.py. Frame IDs, links and flows are kept.
"""

from voice_figcraft import caption, doc, kids, node, nodes, save

pages = {node(i)["name"]: node(i) for i in doc["pages"]}
draft = pages["Drafts · Larger profile pictures"]
moved = []
for section in kids(draft):
    theme, title = section["name"].removeprefix("→ ").split(" · ", 1)
    page = pages[theme]
    bottom = max(n.get("transform", [0] * 6)[5] + n["height"] for n in kids(page))
    section.update(name=title, parent=page["id"], transform=[1, 0, 0, 1, 0, bottom + 180])
    page["children"].append(section["id"])
    moved.append(section)
    frames = {frame["id"] for frame in kids(section)}
    page.setdefault("flows", []).extend(f for f in draft["flows"] if f["start"] in frames)
assert [s["name"] for s in moved] == [
    "Larger profile pictures · desktop",
    "Larger profile pictures · compact",
    "Larger profile pictures",
]
lines = {t["name"].split()[0]: t for t in kids(moved[-1])}
caption(lines["Pending"], "Approved on 2026-12-26 and built.", "Canvas")
caption(
    lines["New"],
    "Pictures are kept at 512 × 512. A smaller original keeps its own size.",
    "Canvas",
)
caption(
    lines["Pictures"],
    "Before this change they were 128 × 128. Those show at 256 px until chosen again.",
    "Canvas",
)
doc["pages"].remove(draft["id"])
del nodes[str(draft["id"])]
doc["current_page"] = pages["Chat and voice"]["id"]
save()
print("Moved", [s["name"] for s in moved])
