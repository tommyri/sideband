"""Move the approved sections from game-previews.py to Chat and voice.

Run it after game-previews.py. A single game has the large card, so the frames with
the small one go away. Other frame IDs, links and flows are kept.
"""

from voice_figcraft import doc, kids, link, node, nodes, save, walk

pages = {node(i)["name"]: node(i) for i in doc["pages"]}
draft, page = pages["Drafts · Game previews (#222)"], pages["Chat and voice"]
sections = kids(draft)
assert [len(kids(s)) for s in sections] == [12, 12]
for section in sections:
    for frame in kids(section):
        if frame["name"].startswith("Alternative · "):
            section["children"].remove(frame["id"])
            for piece in list(walk(frame)):
                del nodes[str(piece["id"])]
    rows = kids(section)
    assert len(rows) == 10
    section["height"] = 48 + 960 * 5
    for at, frame in enumerate(rows):
        frame["transform"][5] = 48 + 960 * (at // 2)
        frame["interactions"] = [
            it
            for it in frame["interactions"]
            if it["trigger"].get("key") not in ("ArrowLeft", "ArrowRight")
        ]
        link(frame, rows[(at - 2) % 10], "ArrowLeft")
        link(frame, rows[(at + 2) % 10], "ArrowRight")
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
