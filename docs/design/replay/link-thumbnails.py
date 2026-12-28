"""Add the approved look for logos and small pictures in link cards (#216).

Run with python3 -B on a workspace without the section. Approved by the
maintainer on 28 December 2026 from a comparison of the running cards.

Each frame is a copy of an approved rich link scene (#204). Only its picture and
the texts that describe it change. The site and its logo are samples.
"""

from display_settings import LIGHT, rgb
from voice_figcraft import box, clone, colors, doc, kids, label, link, node, nodes, save, walk

SECTION = "Logos and small pictures · #216"
# The chat background of each theme, used in both.
PLATES = {"light": LIGHT["Canvas"], "dark": "11161c"}

page = next(node(p) for p in doc["pages"] if node(p)["name"] == "Chat and voice")
assert all(s["name"] != SECTION for s in kids(page)), "The section is already there"
approved = {
    f["name"]: f
    for s in kids(page)
    if s["name"] == "Posts and articles · #204"
    for f in kids(s)
}
bottom = max(n.get("transform", [0] * 6)[5] + n["height"] for n in kids(page))
section = clone(page, node(8816), True)
section.update(name=SECTION, width=2344, height=48 + 960 * 4)
section["transform"] = [1, 0, 0, 1, 0, bottom + 180]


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


def pigment(item, code):
    item.pop("bound", None)
    item["fills"][0]["color"] = rgb(code)
    return item


def empty(slot):
    """Remove the picture, and keep the room it had."""
    for item in [i for child in kids(slot) for i in walk(child)]:
        del nodes[str(item["id"])]
    slot["children"] = []


def logo(slot, tone):
    """The whole logo, on whichever plate makes it readable."""
    empty(slot)
    ink, plate = (("1a2026", "light") if tone == "dark" else ("ffffff", "dark"))
    pigment(slot, PLATES[plate])
    slot["name"] = f"Logo on a {plate} plate"
    tight = slot["width"] < 200
    size = 26 if tight else slot["height"] - 64
    text = 42 if tight else 72
    x, y = (slot["width"] - size - 8 - text) / 2, (slot["height"] - size) / 2
    for name, scale, code in (("Ring", 1, ink), ("Gap", 0.72, PLATES[plate]), ("Buoy", 0.34, "e8604c")):
        d = clone(slot, node(43845))
        side = size * scale
        d.update(name=name, width=side, height=side)
        d["transform"] = [1, 0, 0, 1, x + (size - side) / 2, y + (size - side) / 2]
        pigment(d, code)
    word = label(slot, "Harbour", x + size + 8, slot["height"] / 2 - (8 if tight else 10), text + 12, 7 if tight else 5, "Ink")
    pigment(word, ink)


def small(slot):
    """A 120 × 120 picture at its real size, or less when the card is lower."""
    art = next(k for k in kids(slot) if k["name"].startswith("Bergen"))
    side = min(120, slot["height"])
    slot["name"] = "Picture at its real size"
    frame = box(slot, "Picture · 120 × 120", (slot["width"] - side) / 2, (slot["height"] - side) / 2, side, side, "Rail")
    slot["children"].remove(art["id"])
    frame["children"].append(art["id"])
    art["parent"] = frame["id"]
    scale = side / 270
    art["transform"] = [scale, 0, 0, scale, (side - 480 * scale) / 2, 0]


def scene(name, compact, row, source, change, texts, pale=False):
    size = "compact" if compact else "desktop"
    f = clone(section, approved[f"{source} · {size}"])
    f["transform"] = [1, 0, 0, 1, 1544 if compact else 48, 48 + 960 * row]
    f["name"] = f"{name} · {size}"
    if pale:
        light(f)
    for item in list(walk(f)):
        for old, new in texts.items():
            if old in item.get("characters", ""):
                title = item["characters"].replace(old, new)
                item.update(name=title, characters=title)
        if item["name"] == "Harbour" and item["type"] == "frame":
            change(item)
    return f


ferry = {
    "visitbergen.com/bryggen": "harbour.example",
    "visitbergen.com   ·   Travel guide": "harbour.example",
    "A walk along the old wharf": "Harbour",
    "A short guide to the wooden houses of Bryggen.": "Boats, tickets and today’s departures.",
}
rows = [
    ("Dark logo", "Featured article", lambda s: logo(s, "dark"), ferry, False),
    ("White logo · light", "Featured article", lambda s: logo(s, "white"), ferry, True),
    ("Logo in a compact card", "Wikipedia and GitHub", lambda s: logo(s, "dark"), {}, False),
    ("Small picture", "Featured article", small, {}, False),
]


made = [
    # The small card looks the same at both sizes, so it is drawn once.
    [scene(n, c, i, source, change, texts, pale) for c in ((True,) if "compact" in n else (False, True))]
    for i, (n, source, change, texts, pale) in enumerate(rows)
]
for i, row in enumerate(made):
    for f in row:
        c = f is row[-1]
        for step, key in ((-1, "ArrowLeft"), (1, "ArrowRight")):
            link(f, made[(i + step) % len(made)][-1 if c else 0], key)
        if len(row) > 1:
            link(f, row[0 if c else 1], "ArrowUp" if c else "ArrowDown")
page.setdefault("flows", []).extend(
    {"name": "Logos and small pictures" + (" · compact" if c else ""), "start": made[0][c]["id"]} for c in (0, 1)
)
doc["current_page"] = page["id"]
save()
for row in made:
    for f in row:
        print(f["id"], f["name"])
