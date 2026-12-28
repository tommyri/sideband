"""Move the approved sections from link-image-viewer.py to their themed pages.

Run it after link-image-viewer.py. Frame IDs, links and flows are kept. Frames
that only repeat an approved link card frame (#204) are left out.
"""

from voice_figcraft import caption, colors, doc, kids, node, nodes, part, save, walk

pages = {node(i)["name"]: node(i) for i in doc["pages"]}
draft = pages["Drafts · Link images in the viewer (#218)"]
chat = pages["Chat and voice"]
approved = {
    f["name"]: f["id"]
    for s in kids(chat)
    if s["name"].endswith("· #204") and not s["name"].startswith("Archive")
    for f in kids(s)
}
REPEATED = {
    "Invitation keeps View invite": "Sideband invitation",
    "Image unavailable in chat": "Image unavailable",
    "No image to open": "Restricted post",
    "Previews off": "Previews off",
}


def remove(item):
    node(item["parent"])["children"].remove(item["id"])
    for piece in list(walk(item)):
        del nodes[str(piece["id"])]


redirect = {}
for section in kids(draft):
    for frame in kids(section):
        title, _, size = frame["name"].rpartition(" · ")
        if title in REPEATED:
            redirect[frame["id"]] = approved[f"{REPEATED[title]} · {size}"]
            remove(frame)
    rows = sorted({f["transform"][5] for f in kids(section)})
    for frame in kids(section):
        if len(rows) > 1:
            frame["transform"][5] = 48 + 960 * rows.index(frame["transform"][5])
            section["height"] = 48 + 960 * len(rows)

moved = []
for section in kids(draft):
    if section["name"].startswith("Questions for review"):
        page, title = chat, "Archive · Choices for link images · #218"
    else:
        theme, title = section["name"].removeprefix("→ ").split(" · ", 1)
        page = pages[theme]
    bottom = max(n.get("transform", [0] * 6)[5] + n["height"] for n in kids(page))
    section.update(name=title, parent=page["id"], transform=[1, 0, 0, 1, 0, bottom + 180])
    page["children"].append(section["id"])
    moved.append(section)
    frames = {frame["id"] for frame in kids(section)}
    page.setdefault("flows", []).extend(f for f in draft["flows"] if f["start"] in frames)
assert [s["name"] for s in moved] == [
    "Archive · Choices for link images · #218",
    "Link images in chat · #218",
    "Link image viewer · #218",
    "Missing and restricted link images · #218",
    "Link images in the viewer · #218",
    "Link image sizes · #218",
]
doc["pages"].remove(draft["id"])
del nodes[str(draft["id"])]
doc["current_page"] = chat["id"]


def reword(board, changes):
    for old, new in changes.items():
        text = next(t for t in kids(board) if t.get("characters", "").startswith(old))
        bound = text["bound"].values()
        color = next(c for c in ("Ink", "Secondary", "Muted", "Mint") if colors[c][0] in bound)
        caption(text, new, color)


reword(
    kids(moved[0])[0],
    {
        "DESIGN REVIEW": "ARCHIVE     /     #218",
        "Seven choices": "Seven choices, approved on 2026-12-28",
        "The frames show": "The first answer was approved and built. The grey line was not chosen.",
    },
)
reword(
    kids(moved[5])[0],
    {
        "Only the Sideband": "Only the Sideband server fetches images. Cards get at most 640 × 960, or 1040 × 1560 on a 2× display.",
        "With today’s": "With a 640 × 480 copy",
        "Proposed: a second": "A second, larger copy for the viewer",
        "What the server has": "What the server allows",
        "A larger byte limit": "At most 1 MB for this copy, and 512 KB for a card’s. The permission checks are the same. The server keeps the 16 newest larger copies, apart from the cards’ copies.",
        "If only one size": "If the larger copy fails",
        "The design still works": "The card’s copy stays, at its own size in the middle, as in Viewer · Small image, and zoom enlarges it. A card’s copy that is already larger stays too.",
        "Use the backing": "A transparent image has the light or dark plate that its card has (#216), so it looks the same in both places. These frames use opaque images only.",
    },
)

for page in (node(i) for i in doc["pages"]):
    for section in kids(page):
        for item in walk(section):
            for event in item.get("interactions", []):
                for action in event["actions"]:
                    if action.get("dest") in redirect:
                        action["dest"] = redirect[action["dest"]]
for section in moved:
    for item in walk(section):
        for event in item.get("interactions", []):
            for action in event["actions"]:
                assert str(action["dest"]) in nodes, item["name"]
assert sum(len(kids(s)) for s in moved) == 41
save()
for section in moved:
    print(section["id"], section["name"])
    for frame in kids(section):
        print("  ", frame["id"], frame["name"])
