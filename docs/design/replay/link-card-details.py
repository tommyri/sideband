"""Draft fuller link cards on their own page (#219). Run with python3 -B.

Each frame is a copy of an approved rich link scene (#204). Only the message with
the link, its card and what is below it change. Sites, files and icons are samples.
"""

from voice_figcraft import box, clone, kids, label, link, new_page, node, nodes, part, save, walk

page = new_page("Drafts · Link card details (#219)")
source = {
    f["name"]: f
    for p in map(node, [i for i in nodes if nodes[i].get("name") == "Chat and voice"])
    if p["id"] != page["id"]
    for s in kids(p)
    if s["name"] == "Posts and articles · #204"
    for f in kids(s)
}
section = clone(page, node(8816), True)
section.update(name="→ Chat and voice · Link card details · #219", width=2344, height=48 + 960 * 4)
section["transform"] = [1, 0, 0, 1, 0, 0]


def retitle(root, texts):
    for item in walk(root):
        if item.get("characters") in texts:
            title = texts[item["characters"]]
            item.update(name=title, characters=title)


def remove(item):
    node(item["parent"])["children"].remove(item["id"])
    for piece in list(walk(item)):
        del nodes[str(piece["id"])]


def pigment(item, code):
    item.pop("bound", None)
    rgba = dict(zip("rgb", (int(code[i : i + 2], 16) / 255 for i in (0, 2, 4)), strict=True), a=1)
    item["fills"] = [
        {"type": "solid", "visible": True, "opacity": 1, "blend": "normal", "color": rgba}
    ]
    return item


def site_icon(card, plate, mark, bar):
    """The site's own icon where the globe was, at the same size."""
    slot = next(k for k in kids(card) if k["name"].endswith(" mark"))
    for child in kids(slot):
        remove(child)
    slot["name"] = "Site icon"
    tile = pigment(box(slot, "Icon", 0, 0, 18, 18, "Rail", 4), plate)
    disc = clone(tile, node(43845))
    disc.update(name="Icon mark", width=8, height=8)
    disc["transform"] = [1, 0, 0, 1, 5, 3]
    pigment(disc, mark)
    pigment(box(tile, "Icon base", 3, 12.5, 12, 2.5, "Rail", 1), bar)


def card_of(frame, sender):
    """The conversation, the message with the link and its card."""
    chat = next(k for k in kids(part(frame, "Conversation")) if k["name"].endswith("Messages"))
    message = part(chat, "Message from " + sender)
    cards = [k for k in kids(message) if k["name"].startswith(("Article", "Compact"))]
    return chat, message, cards


def grow(chat, message, by):
    """Make room for a taller card. The chat stays at its newest message."""
    end = message["transform"][5]
    message["height"] += by
    for other in kids(chat):
        if other["transform"][5] <= end:
            other["transform"][5] -= by


def article(frame):
    _, _, (card,) = card_of(frame, "Mina")
    retitle(
        frame,
        {"visitbergen.com   ·   Travel guide": "visitbergen.com   ·   Liv Strand   ·   12 Jun 2026"},
    )
    site_icon(card, "1f6f8b", "ffd27a", "f4f7f8")


def facts(frame):
    chat, message, (card,) = card_of(frame, "Mina")
    retitle(
        frame,
        {
            "We can do this walk before lunch.": "This is on while we’re there.",
            "https://visitbergen.com/bryggen": "https://bergenfest.no/wharf",
            "visitbergen.com   ·   Travel guide": "bergenfest.no",
            "A walk along the old wharf": "Music on the wharf",
            "A short guide to the wooden houses of Bryggen.": "Three bands by the water. Doors open an hour before.",
        },
    )
    card["name"] = "Event · bergenfest.no"
    site_icon(card, "5b3a86", "ff8f6b", "ffd9a0")
    for item in kids(card):
        if item["transform"][5] > 60:
            item["transform"][5] += 24
    label(card, "Sat 12 Jun, 20:00   ·   Bergenhus Fortress", 14, 65, card["width"] - 28, 5, "Ink")
    card["height"] += 24
    grow(chat, message, 24)


def files(frame):
    _, _, cards = card_of(frame, "Jules")
    retitle(
        frame,
        {
            "Any more ideas for the weekend?": "Where’s the programme?",
            "Gig tickets, dinner and a waterproof bag.": "Programme, the new recording and all the photos.",
            "bergenfest.no/…   matprat.no/…   outdoors.example/…": "bergenfest.no/…   northpier.example/…   files.example.org/…",
            "Saved all three. Thanks!": "Got them. Thanks!",
        },
    )
    samples = (
        ("bergenfest.no", "PDF", "programme-2026.pdf", "PDF document   ·   2.4 MB"),
        ("northpier.example", "MP3", "last-ferry-live.mp3", "Audio   ·   8.1 MB"),
        ("files.example.org", "ZIP", "wharf-photos.zip", "Zip archive   ·   146 MB"),
    )
    for card, (site, short, name, about) in zip(cards, samples, strict=True):
        card["name"] = "File · " + site
        mark = next(k for k in kids(card) if k["name"].endswith(" mark"))
        texts = [k for k in kids(card) if k["type"] == "text"]
        for item in kids(card):
            if item["type"] == "frame" and item is not mark:
                remove(item)
        tile = box(card, "File type", 11, 11, 70, 70, "Rail", 8)
        label(tile, short, 0, 25, 70, 5, "Secondary", 1, "center")
        mark["name"], mark["transform"][4] = site + " mark", 95
        for item, title, x in zip(texts, (site, "↗", name, about), (120, None, 95, 95), strict=True):
            item.update(name=title, characters=title)
            if x:
                item["transform"][4] = x
                item["width"] = card["width"] - x - (43 if x == 120 else 12)


def short(frame):
    _, _, (card,) = card_of(frame, "Mina")
    retitle(
        frame,
        {
            "https://visitbergen.com/bryggen": "https://tinyurl.com/old-wharf",
            "visitbergen.com   ·   Travel guide": "visitbergen.com   ·   via tinyurl.com",
        },
    )
    site_icon(card, "1f6f8b", "ffd27a", "f4f7f8")


rows = [
    ("Author, date and site icon", "Featured article", article),
    ("Facts on a large card", "Featured article", facts),
    ("Linked files", "Event, recipe and product", files),
    ("Short link", "Featured article", short),
]
made = []
for i, (name, base, change) in enumerate(rows):
    pair = []
    for c, size in enumerate(("desktop", "compact")):
        f = clone(section, source[f"{base} · {size}"])
        f["name"] = f"{name} · {size}"
        f["transform"] = [1, 0, 0, 1, 1544 if c else 48, 48 + 960 * i]
        change(f)
        pair.append(f)
    made.append(pair)
for i, pair in enumerate(made):
    for c, f in enumerate(pair):
        link(f, made[(i - 1) % len(made)][c], "ArrowLeft")
        link(f, made[(i + 1) % len(made)][c], "ArrowRight")
        link(f, pair[1 - c], "ArrowUp" if c else "ArrowDown")
page["flows"] = [
    {"name": "Link card details" + (" · compact" if c else ""), "start": made[0][c]["id"]}
    for c in (0, 1)
]
save()
for pair in made:
    for f in pair:
        print(f["id"], f["name"])
