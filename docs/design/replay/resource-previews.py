"""Draft the link cards that maps, events and code need (#224). Run with python3 -B.

Each frame is a copy of an approved link scene (#204 and #219). Only the message
with the link and its card change. Sites, files and icons are samples. The other
kinds of links in #224 use the approved cards as they are.
"""

from display_settings import LIGHT, rgb
from voice_figcraft import (
    box, clone, colors, kids, label, link, new_page, node, nodes, part, save, walk
)

page = new_page("Drafts · Resource previews (#224)")
source = {
    f["name"]: f
    for p in map(node, [i for i in nodes if nodes[i].get("name") == "Chat and voice"])
    if p["id"] != page["id"]
    for s in kids(p)
    if s["name"].endswith(("· #204", "· #219")) and not s["name"].startswith("Archive")
    for f in kids(s)
}
CODE = (
    "import csv",
    "from datetime import datetime",
    "",
    "def tides(path):",
    '    """High and low water, in metres."""',
    "    with open(path) as rows:",
    "        for day, clock, metres in csv.reader(rows):",
    "            yield datetime.fromisoformat(day + clock), float(metres)",
)


def light(item):
    """Use the approved light values. Pictures keep their own colours."""
    for field, variable in list(item.get("bound", {}).items()):
        token = next((t for t in LIGHT if colors[t][0] == variable), None)
        if token and item.get(field + "s"):
            del item["bound"][field]
            item[field + "s"][0]["color"] = rgb(LIGHT[token])
    if item.get("characters") == "3":
        item.pop("bound", None)
        item["fills"][0]["color"] = rgb("ffffff")
    for child in kids(item):
        if child["name"] != "Map":
            light(child)


def retitle(root, texts):
    for item in walk(root):
        if item.get("characters") in texts:
            title = texts[item["characters"]]
            item.update(name=title, characters=title)


def remove(item):
    node(item["parent"])["children"].remove(item["id"])
    for piece in list(walk(item)):
        del nodes[str(piece["id"])]


def message_of(frame, sender, start):
    """The conversation, and the sender's message with a card named `start…`."""
    chat = next(k for k in kids(part(frame, "Conversation")) if k["name"].endswith("Messages"))
    for message in kids(chat):
        if message["name"] == "Message from " + sender:
            cards = [k for k in kids(message) if k["name"].startswith(start)]
            if cards:
                return chat, message, cards
    raise LookupError(sender)


def grow(chat, message, by):
    """Make room for a taller card. The chat stays at its newest message."""
    end = message["transform"][5]
    message["height"] += by
    for other in kids(chat):
        if other["transform"][5] <= end:
            other["transform"][5] -= by


def pigment(item, code):
    item.pop("bound", None)
    item["fills"] = [
        {"type": "solid", "visible": True, "opacity": 1, "blend": "normal", "color": rgb(code)}
    ]


def apple(frame):
    _, _, (card,) = message_of(frame, "Alex", "Google Maps")
    card["name"] = "Apple Maps · Place"
    part(card, "Google Maps mark")["name"] = "Map mark"
    retitle(frame, {"https://maps.app.goo.gl/6Xv3…": "https://maps.apple.com/place?name=Bryggen…"})


def openstreetmap(frame):
    _, _, (card,) = message_of(frame, "Owen", "Compact")
    card["name"] = "Compact · OpenStreetMap"
    part(card, "Google Maps mark")["name"] = "Map mark"
    retitle(
        node(card["parent"]),
        {
            "https://maps.google.com/maps/dir/…": "https://www.openstreetmap.org/directions?route=…",
            "Google Maps": "OpenStreetMap",
            "Bryggen to Fløibanen": "60.3975, 5.3245 to 60.3964, 5.3286",
        },
    )


def event(frame):
    retitle(
        frame,
        {
            "Sat 12 Jun, 20:00   ·   Bergenhus Fortress": "Sat 12 Jun, 20:00 UTC+2   ·   Bergenhus Fortress"
        },
    )


def code(frame):
    chat, message, (card,) = message_of(frame, "Mina", "Event")
    retitle(
        message,
        {
            "This is on while we’re there.": "This reads the tide table.",
            "https://bergenfest.no/wharf": "https://gist.github.com/livstrand/6cad3268…",
            "bergenfest.no": "gist.github.com   ·   livstrand",
            "Music on the wharf": "Tide table for the harbour",
            "Sat 12 Jun, 20:00   ·   Bergenhus Fortress": "tides.py   ·   2 files",
        },
    )
    card["name"] = "Code · gist.github.com"
    for item in walk(part(card, "Site icon")):
        if item["name"] == "Icon":
            pigment(item, "f4f7f8")
        elif item["name"].startswith("Icon "):
            pigment(item, "24292f")
    remove(part(card, "Harbour"))
    remove(part(card, "Three bands by the water. Doors open an hour before."))
    wide = card["width"] - 28
    block = box(card, "First lines", 14, 93, wide, 24 + 18 * len(CODE), "Raised", 6)
    for i, line in enumerate(CODE):
        if not line:
            continue
        indent = len(line) - len(line.lstrip())
        row = label(block, line.lstrip(), 12 + 7.22 * indent, 12 + 18 * i, 600, 7, "Ink")
        row["style"].update(font_family="Menlo", font_style="Regular", font_size=12)
        row["style"].pop("style_id", None)
        row.pop("styles", None)
        # A long line ends at the edge of the card.
        row["auto_resize"] = "none"
    height = 93 + block["height"] + 14
    by = height - card["height"]
    card["height"] = height
    grow(chat, message, by)


def several(frame):
    chat, message, (first, second, third) = message_of(frame, "Jules", "Compact")
    retitle(
        frame,
        {
            "Any more ideas for the weekend?": "What do we need for Saturday?",
            "Gig tickets, dinner and a waterproof bag.": "The gig, the tide table and where to meet.",
            "bergenfest.no/…   matprat.no/…   outdoors.example/…": "bergenfest.no/…   gist.github.com/…   openstreetmap.org/…",
            "Saturday, 20:00   ·   Bergenhus Fortress": "Sat 12 Jun, 20:00 UTC+2   ·   Bergenhus Fortress",
            "matprat.no": "gist.github.com",
            "Bergen fish soup": "Tide table for the harbour",
            "40 min   ·   Serves 4": "tides.py   ·   2 files",
            "outdoors.example": "OpenStreetMap",
            "Waterproof daypack": "Bryggen",
            "22 litres   ·   NOK 699": "60.3975, 5.3245   ·   Open in Maps",
            "Saved all three. Thanks!": "See you there!",
        },
    )
    second["name"], third["name"] = "Compact · gist.github.com", "Compact · OpenStreetMap"
    globe = part(third, "outdoors.example mark")
    pin = clone(third, part(node(pins[frame["width"]]), "Google Maps mark"))
    pin["name"] = "Map mark"
    pin["transform"] = globe["transform"][:]
    remove(globe)
    if frame["width"] > 900:
        # On a wide window the first link has the full card, as in #204.
        full = message_of(source["Facts on a large card · desktop"], "Mina", "Event")[2][0]
        large = clone(message, full)
        large["transform"] = first["transform"][:]
        event(large)
        by = large["height"] - first["height"]
        remove(first)
        for card in (second, third):
            card["transform"][5] += by
        grow(chat, message, by)


# The approved small Google Maps cards, for their pin.
pins = {}
for size in ("desktop", "compact"):
    f = source["Directions without a map · " + size]
    pins[f["width"]] = message_of(f, "Owen", "Compact")[2][0]["id"]

rows = [
    ("Apple Maps place", "Google Maps", apple),
    ("OpenStreetMap route", "Directions without a map", openstreetmap),
    ("Event with its time zone", "Facts on a large card", event),
    ("Code keeps its lines", "Facts on a large card", code),
    ("Three links in one message", "Event, recipe and product", several),
]
for s, theme in enumerate(("dark", "light")):
    section = clone(page, node(8816), True)
    section.update(
        name=f"→ Chat and voice · Resource previews · {theme} · #224",
        width=2344,
        height=48 + 960 * len(rows),
    )
    section["transform"] = [1, 0, 0, 1, 2524 * s, 0]
    made = []
    for i, (name, base, change) in enumerate(rows):
        pair = []
        for c, size in enumerate(("desktop", "compact")):
            f = clone(section, source[f"{base} · {size}"])
            f["name"] = f"{name}{' · light' if s else ''} · {size}"
            f["transform"] = [1, 0, 0, 1, 1544 if c else 48, 48 + 960 * i]
            change(f)
            if s:
                light(f)
            pair.append(f)
        made.append(pair)
    for i, pair in enumerate(made):
        for c, f in enumerate(pair):
            link(f, made[(i - 1) % len(made)][c], "ArrowLeft")
            link(f, made[(i + 1) % len(made)][c], "ArrowRight")
            link(f, pair[1 - c], "ArrowUp" if c else "ArrowDown")
            print(f["id"], f["name"])
    page["flows"] += [
        {
            "name": f"Resource previews · {theme}" + (" · compact" if c else ""),
            "start": made[0][c]["id"],
        }
        for c in (0, 1)
    ]
save()
