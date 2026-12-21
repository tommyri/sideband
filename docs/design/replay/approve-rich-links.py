"""Promote rich-links.py in place, retaining comments, frame IDs and navigation."""

from voice_figcraft import doc, kids, link, node, nodes, save, walk

pages = {node(i)["name"]: node(i) for i in doc["pages"]}
if draft := pages.get("Drafts · Rich links (#204)"):
    for section in kids(draft):
        theme, title = section["name"].removeprefix("→ ").split(" · ", 1)
        page = pages[theme]
        bottom = max(n.get("transform", [0] * 6)[5] + n["height"] for n in kids(page))
        section.update(name=title, parent=page["id"], transform=[1, 0, 0, 1, 0, bottom + 180])
        page["children"].append(section["id"])
        for frame in kids(section):
            for flow in draft["flows"]:
                if flow["start"] == frame["id"]:
                    page.setdefault("flows", []).insert(0, flow)
    doc["pages"].remove(draft["id"])
    del nodes[str(draft["id"])]

chat = pages["Chat and voice"]
doc["current_page"] = pages["Walkthrough index"]["id"]
archive = node(501254)
archive["name"] = "Archive · Link previews · #204"
sections = {"Weekend plans", "Posts and articles", "Media and invitations", "Preview controls", "Rich links"}
frames = {
    f["name"]: f
    for page in [chat, pages["Walkthrough index"], pages["Interaction plan"]]
    for section in kids(page)
    if section["name"].endswith(" · #204") and section["name"].split(" · ")[0] in sections
    for f in kids(section)
}
assert len(frames) == 68, len(frames)
replacements = {
    "YouTube": "YouTube at 2:14",
    "Fetching thumbnail": "Loading image",
    "Keyboard focus": "Keyboard focus",
    "X post": "X post",
    "Trail guide": "Featured article",
    "Image unavailable": "Image unavailable",
    "Text only": "Directions without a map",
    "Private post": "Restricted post",
    "Previews off": "Previews off",
}
redirect = {}
for frame in kids(archive):
    _, label, size = frame["name"].split(" · ")
    redirect[frame["id"]] = frames[f"{replacements[label]} · {size}"]["id"]

# Keep the archive's internal paths, while current walkthroughs and Settings
# point to the corresponding approved frame at the original window size.
for flow in chat["flows"]:
    if flow["start"] in redirect:
        flow["name"] = "Archive · " + node(flow["start"])["name"]
        flow["description"] = archive["name"]
for page in pages.values():
    for section in kids(page):
        if section["id"] == archive["id"]:
            continue
        for obj in walk(section):
            for event in obj.get("interactions", []):
                for action in event["actions"]:
                    if action.get("dest") in redirect:
                        action["dest"] = redirect[action["dest"]]

privacy = {f["name"]: f for f in kids(node(515613))}
for state, label in [("on", "YouTube at 2:14"), ("off", "Previews off")]:
    source = frames[label + " · desktop"]
    dest = privacy[f"Privacy · Show link previews {state} · desktop"]
    gear = next(item for item in walk(source) if item["name"] == "Settings")
    if not gear.get("interactions"):
        link(gear, dest)
    assert any(
        a.get("dest") == source["id"]
        for obj in walk(dest)
        for e in obj.get("interactions", [])
        for a in e["actions"]
    )

for frame in frames.values():
    for obj in walk(frame):
        for event in obj.get("interactions", []):
            for action in event["actions"]:
                assert str(action["dest"]) in nodes
        for key in ("name", "characters"):
            if key in obj and obj[key].startswith("Proposed option for review only."):
                obj[key] = obj[key].replace("Proposed option for review only. ", "Approved playback study. ")
save()
