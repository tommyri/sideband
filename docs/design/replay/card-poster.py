"""Draft a tall picture for cards on its own page. Run with python3 -B.

Each frame is a copy of the approved New season scene (#89). Only its card changes.
The film and the poster are samples.
"""

from display_settings import LIGHT, rgb
from voice_figcraft import box, clone, colors, doc, kids, label, link, new_page, node, nodes, part, save, walk

approved = {
    f["name"]: f
    for p in doc["pages"]
    if node(p)["name"] == "Chat and voice"
    for s in kids(node(p))
    if s["name"] == "Cards in chat · #89"
    for f in kids(s)
}
art = next(n for n in nodes.values() if n.get("name") == "Bergen · Northern lights")
page = new_page("Drafts · Poster in a card (#89)")
section = clone(page, node(8816), True)
section.update(name="→ Chat and voice · Poster in a card · #89", width=2344, height=48 + 960 * 4)
section["transform"] = [1, 0, 0, 1, 0, 0]


def light(item):
    """Use the approved light values."""
    for field, variable in list(item.get("bound", {}).items()):
        token = next((t for t in LIGHT if colors[t][0] == variable), None)
        if token and item.get(field + "s"):
            del item["bound"][field]
            item[field + "s"][0]["color"] = rgb(LIGHT[token])
    if item.get("characters") == "3":
        item.pop("bound", None)
        item["fills"][0]["color"] = rgb("ffffff")
    for child in kids(item):
        light(child)


def poster(card, w, h, state):
    """A 2:3 picture. Its title is part of the picture, not of the card."""
    slot = box(card, "Poster", 16, 16, w, h, "Rail", 8)
    if state == "shown":
        scale = h / 270
        picture = clone(slot, art)
        picture["transform"] = [scale, 0, 0, scale, (w - 480 * scale) / 2, 0]
        label(slot, "THE LAST", 0, 12, w, 7, "Ink", align="center")
        label(slot, "FERRY", 0, 26, w, 5, "Ink", align="center")
    elif state == "loading":
        label(slot, "Loading…", 0, h / 2 - 9, w, 7, "Muted", align="center")
    else:
        label(slot, "No picture", 0, h / 2 - 20, w, 7, "Secondary", align="center")
        again = label(slot, "Try again", 0, h / 2, w, 7, "Mint", align="center")
        return again


def scene(name, compact, row, state="shown", pale=False):
    size = "compact" if compact else "desktop"
    f = clone(section, approved["New season · " + size])
    f["transform"] = [1, 0, 0, 1, 1544 if compact else 48, 48 + 960 * row]
    f["name"] = f"{name} · {size}"
    if pale:
        light(f)
    post = next(n for n in walk(f) if n["name"] == "Message from Jellyfin")
    card = part(post, "Card")
    w, h = (84, 126) if compact else (100, 150)
    for item in kids(card):
        item["transform"][4] += w + 16
        if item["type"] == "text":
            item["width"] -= w + 16
    return f, poster(card, w, h, state)


rows = [
    ("Poster", "shown", False),
    ("Poster · light", "shown", True),
    ("Poster loading", "loading", False),
    ("Poster unavailable", "failed", False),
]
made = [[scene(n, c, i, s, pale) for c in (False, True)] for i, (n, s, pale) in enumerate(rows)]
for i in range(len(rows)):
    for c in (0, 1):
        f, again = made[i][c]
        link(f, made[i - 1][c][0], "ArrowLeft")
        link(f, made[(i + 1) % len(rows)][c][0], "ArrowRight")
        link(f, made[i][1 - c][0], "ArrowUp" if c else "ArrowDown")
        if again:
            link(again, made[2][c][0])
page["flows"] = [
    {"name": "Poster in a card" + (" · compact" if c else ""), "start": made[0][c][0]["id"]} for c in (0, 1)
]
save()
for row in made:
    for f, _ in row:
        print(f["id"], f["name"])
