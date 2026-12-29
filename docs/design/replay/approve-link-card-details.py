"""Move the approved section from link-card-details.py to Chat and voice.

Run it after link-card-details.py. Frame IDs, links and flows are kept.
"""

from voice_figcraft import doc, kids, node, nodes, save

pages = {node(i)["name"]: node(i) for i in doc["pages"]}
draft, page = pages["Drafts · Link card details (#219)"], pages["Chat and voice"]
(section,) = kids(draft)
assert len(kids(section)) == 8
bottom = max(n.get("transform", [0] * 6)[5] + n["height"] for n in kids(page))
section.update(
    name="Link card details · #219", parent=page["id"], transform=[1, 0, 0, 1, 0, bottom + 180]
)
page["children"].append(section["id"])
page.setdefault("flows", []).extend(draft["flows"])
doc["pages"].remove(draft["id"])
del nodes[str(draft["id"])]
doc["current_page"] = page["id"]
save()
