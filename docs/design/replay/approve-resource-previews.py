"""Move the approved sections from resource-previews.py to Chat and voice.

Run it after resource-previews.py. Frame IDs, links and flows are kept.
"""

from voice_figcraft import doc, kids, node, nodes, save

pages = {node(i)["name"]: node(i) for i in doc["pages"]}
draft, page = pages["Drafts · Resource previews (#224)"], pages["Chat and voice"]
sections = kids(draft)
assert [len(kids(s)) for s in sections] == [10, 10]
for section, theme in zip(sections, ("dark", "light"), strict=True):
    bottom = max(n.get("transform", [0] * 6)[5] + n["height"] for n in kids(page))
    section.update(
        name=f"Places, code and event times · {theme} · #224",
        parent=page["id"],
        transform=[1, 0, 0, 1, 0, bottom + 180],
    )
    page["children"].append(section["id"])
page.setdefault("flows", []).extend(draft["flows"])
doc["pages"].remove(draft["id"])
del nodes[str(draft["id"])]
doc["current_page"] = page["id"]
save()
