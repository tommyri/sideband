"""Move the approved sections from media-previews.py to Chat and voice.

Run it after media-previews.py. Frame IDs, links and flows are kept.
"""

from voice_figcraft import doc, kids, node, nodes, save

pages = {node(i)["name"]: node(i) for i in doc["pages"]}
draft, page = pages["Drafts · Media previews (#223)"], pages["Chat and voice"]
sections = kids(draft)
assert [len(kids(s)) for s in sections] == [24, 24]
for section in sections:
    bottom = max(n.get("transform", [0] * 6)[5] + n["height"] for n in kids(page))
    section.update(
        name=section["name"].removeprefix("→ Chat and voice · "),
        parent=page["id"],
        transform=[1, 0, 0, 1, 0, bottom + 180],
    )
    page["children"].append(section["id"])
page.setdefault("flows", []).extend(draft["flows"])
doc["pages"].remove(draft["id"])
del nodes[str(draft["id"])]
doc["current_page"] = page["id"]
save()
