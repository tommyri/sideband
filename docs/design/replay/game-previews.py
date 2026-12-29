"""Draft cards for game stores, Steam Community and mods on their own page (#222).

Run with python3 -B. Each frame is a copy of an approved scene (#204, #219, #223). Only
the messages with links and their cards change. Games, makers and icons are samples.
"""

from display_settings import LIGHT, rgb
from voice_figcraft import box, clone, colors, kids, link, new_page, node, nodes, part, save, walk

page = new_page("Drafts · Game previews (#222)")
approved = {
    f["name"]: f
    for p in map(node, [i for i in nodes if nodes[i].get("name") == "Chat and voice"])
    for s in kids(p)
    if s["name"]
    in (
        "Media and invitations · #204",
        "Link card details · #219",
        "Media previews · dark · #223",
    )
    for f in kids(s)
}
arts = {
    "Harbour": node(650102),
    "Fjord": node(650147),
    "Northern lights": node(650168),
    "Blue hour": node(652072),
    "Sunset": node(290294),
}
# The plate, the round mark and the bar of each sample site icon.
icons = {
    "GOG": ("6b3fa0", "ffffff", "d9c2f0"),
    "Nintendo": ("d8232f", "ffffff", "ffc9c9"),
    "itch.io": ("e8505b", "ffffff", "ffd0d3"),
    "Modrinth": ("1f8f55", "d6ffe8", "ffffff"),
}
DOT = "   ·   "
SCENE, LARGE, DIRECT = (
    "Channels, recordings and streams",
    "Facts on a large card",
    "Direct image",
)


def remove(item):
    node(item["parent"])["children"].remove(item["id"])
    for piece in list(walk(item)):
        del nodes[str(piece["id"])]


def say(item, words):
    item.update(name=words, characters=words)


def pigment(item, code):
    item.pop("bound", None)
    item["fills"] = [
        {"type": "solid", "visible": True, "opacity": 1, "blend": "normal", "color": rgb(code)}
    ]
    return item


def light(item):
    """Use the approved light values. Pictures keep their own colours."""
    for field, variable in list(item.get("bound", {}).items()):
        token = next((t for t in LIGHT if colors[t][0] == variable), None)
        if token and item.get(field + "s"):
            del item["bound"][field]
            item[field + "s"][0]["color"] = rgb(LIGHT[token])
    if item.get("characters") == "3":
        # The number on the green badge.
        pigment(item, "ffffff")
    for child in kids(item):
        light(child)


def texts(item):
    return [k for k in kids(item) if k["type"] == "text"]


def chat_of(frame):
    return next(k for k in kids(part(frame, "Conversation")) if k["name"].endswith("Messages"))


def grow(chat, message, by):
    """Make room below. The chat stays at its newest message."""
    end = message["transform"][5]
    message["height"] += by
    for other in kids(chat):
        if other["transform"][5] <= end:
            other["transform"][5] -= by


def site_mark(slot, site):
    """The mark Sideband draws itself, or a sample of the site's own icon."""
    for child in kids(slot):
        remove(child)
    if site not in icons:
        drawn = next(n for n in nodes.values() if n.get("name") == site + " mark" and kids(n))
        for child in kids(drawn):
            clone(slot, child)
        slot.update(name=site + " mark", clip=drawn.get("clip", True))
        return
    slot["name"] = "Site icon"
    plate, mark, bar = icons[site]
    tile = pigment(box(slot, "Icon", 0, 0, 18, 18, "Rail", 4), plate)
    disc = clone(tile, node(43845))
    disc.update(name="Icon mark", width=8, height=8)
    disc["transform"] = [1, 0, 0, 1, 5, 3]
    pigment(disc, mark)
    pigment(box(tile, "Icon base", 3, 12.5, 12, 2.5, "Rail", 1), bar)


def is_mark(item):
    return item["name"] == "Site icon" or item["name"].endswith(" mark")


def paint(card, picture, x, y, wide, high, radius):
    """Fill a box with a picture, cut at its edges."""
    art = box(card, picture, x, y, wide, high, "Rail", radius)
    piece = clone(art, arts[picture])
    scale = max(wide / piece["width"], high / piece["height"])
    piece["transform"] = [scale, 0, 0, scale] + [
        (wide - piece["width"] * scale) / 2,
        (high - piece["height"] * scale) / 2,
    ]


def small(card, site, title, line, picture, square=False):
    """The approved compact card with other words, mark and picture."""
    card["name"] = "Compact · " + site
    mark = next(k for k in kids(card) if is_mark(k))
    remove(next(k for k in kids(card) if k["type"] == "frame" and k is not mark))
    wide = 70 if square else 104
    paint(card, picture, 11, 11, wide, 70, 7)
    x = wide + 25
    mark["transform"][4] = x
    site_mark(mark, site)
    for item, words, left in zip(
        texts(card), (site, None, title, line), (x + 25, None, x, x), strict=True
    ):
        if words:
            say(item, words)
            item["transform"][4] = left
            item["width"] = card["width"] - left - (43 if words is site else 10)


def large(card, site, maker, title, facts, about, picture):
    """The approved large card with facts."""
    card["name"] = "Game · " + site
    site_mark(next(k for k in kids(card) if is_mark(k)), site)
    old = part(card, "Harbour")
    x, y = old["transform"][4:]
    wide, high = old["width"], old["height"]
    remove(old)
    paint(card, picture, x, y, wide, high, 8)
    source, _, headline, summary, fact = texts(card)
    for item, words in (
        (source, DOT.join((site, maker))),
        (headline, title),
        (summary, about),
        (fact, facts),
    ):
        say(item, words)


GAME = (
    "Steam",
    "North Pier Games",
    "The Silent Fjord",
    "Windows, Linux",
    "Sail between the islands and find out who lit the last lamp.",
    "Northern lights",
)
TINY = ("Steam", "The Silent Fjord", DOT.join(("North Pier Games", "Windows, Linux")), "Northern lights")


def without_address(chat, message):
    """A link on a line of its own is hidden while its card shows (#223)."""
    line = next(k for k in texts(message) if k["transform"][5] == 47)
    remove(line)
    for card in kids(message):
        if card["transform"][5] > 40:
            card["transform"][5] -= 21
    grow(chat, message, -21)


def one(frame, compact_card=False):
    chat = chat_of(frame)
    for message in kids(chat):
        if any(k["transform"][5] == 47 for k in texts(message)):
            without_address(chat, message)
    message = part(chat, "Message from Mina")
    say(texts(message)[2], "Shall we play this on Friday?")
    card = next(k for k in kids(message) if k["name"].startswith("Event"))
    if not compact_card:
        large(card, *GAME)
        return
    source = next(
        k
        for k in walk(chat_of(approved[f"{SCENE} · {'desktop' if frame['width'] > 900 else 'compact'}"]))
        if k["name"].startswith("Compact · ")
    )
    other = clone(message, source)
    other["transform"] = card["transform"][:]
    by = other["height"] - card["height"]
    remove(card)
    small(other, *TINY)
    grow(chat, message, by)


def three(frame, words, cards, reply, first=None):
    chat = chat_of(frame)
    message = part(chat, "Message from Jules")
    say(texts(message)[2], words)
    for item in walk(chat):
        if item.get("characters") == "Any more ideas for the weekend?":
            say(item, "What should we play this weekend?")
        elif item.get("characters") == "I missed that one. Thanks!":
            say(item, reply)
    drawn = [k for k in kids(message) if k["name"].startswith("Compact · ")]
    for card, content in zip(drawn, cards, strict=True):
        small(card, *content)
    if first and frame["width"] > 900:
        # On a wide window the first link has the large card, as in #204.
        owen = part(chat, "Message from Owen")
        room = owen["height"] + 20
        remove(owen)
        for other in kids(chat):
            other["transform"][5] += room
        base = part(chat_of(approved[LARGE + " · desktop"]), "Message from Mina")
        full = clone(message, next(k for k in kids(base) if k["name"].startswith("Event")))
        full["transform"] = drawn[0]["transform"][:]
        large(full, *first)
        by = full["height"] - drawn[0]["height"]
        remove(drawn[0])
        for card in drawn[1:]:
            card["transform"][5] += by
        grow(chat, message, by)


def screenshot(frame):
    chat = chat_of(frame)
    for message in kids(chat):
        if any(k["transform"][5] == 47 for k in texts(message)):
            without_address(chat, message)
    message = part(chat, "Message from Alex")
    say(texts(message)[2], "Look at the view from the lighthouse!")
    card = part(message, "Direct media")
    card["name"] = "Screenshot · Steam"
    old = part(card, "Fjord")
    x, y = old["transform"][4:]
    wide, high = old["width"], old["height"]
    remove(old)
    paint(card, "Blue hour", x, y, wide, high, 0)
    words = texts(card)[0]
    say(words, DOT.join(("Steam", "Screenshot", "The Silent Fjord")))
    mark = box(card, "Steam mark", 14, words["transform"][5] + 1, 18, 18, None)
    site_mark(mark, "Steam")
    words["transform"][4] += 25
    words["width"] -= 25


rows = [
    ("One game", LARGE, one),
    ("Alternative · Small card for one game", LARGE, lambda f: one(f, True)),
    (
        "Games in several stores",
        SCENE,
        lambda f: three(
            f,
            "One of these?",
            (
                TINY,
                ("GOG", "Keeper of the Quay", DOT.join(("Lantern Studio", "Windows, macOS")), "Sunset"),
                ("Nintendo", "Harbour Kart", "Nintendo Switch", "Harbour"),
            ),
            "The first one looks great!",
            GAME,
        ),
    ),
    (
        "Workshop, guide and profile",
        SCENE,
        lambda f: three(
            f,
            "My boats, a guide for the last chapter, and me on Steam.",
            (
                ("Steam", "Wooden boats", DOT.join(("fjordwalks", "Workshop", "The Silent Fjord")), "Harbour"),
                ("Steam", "Every lamp in chapter six", DOT.join(("owencole", "Guide", "The Silent Fjord")), "Blue hour"),
                ("Steam", "julesplays", "Profile", "Sunset", True),
            ),
            "Added you!",
        ),
    ),
    (
        "Mods and packs",
        SCENE,
        lambda f: three(
            f,
            "These are the ones I use.",
            (
                ("Modrinth", "Clear Water", DOT.join(("Minecraft mod", "Fabric, NeoForge")), "Fjord", True),
                ("Modrinth", "Calm Seas", DOT.join(("Minecraft modpack", "Fabric")), "Northern lights", True),
                ("itch.io", "Lamp Editor", DOT.join(("liv-makes", "Windows, macOS, Linux")), "Sunset"),
            ),
            "Thanks! I’ll install them tonight.",
        ),
    ),
    ("Screenshot", DIRECT, screenshot),
]

made = {}
for t, theme in enumerate(("dark", "light")):
    section = clone(page, node(8816), True)
    section.update(
        name=f"→ Chat and voice · Game previews · {theme} · #222",
        width=2344,
        height=48 + 960 * len(rows),
    )
    section["transform"] = [1, 0, 0, 1, 2524 * t, 0]
    for i, (name, base, change) in enumerate(rows):
        for c, size in enumerate(("desktop", "compact")):
            f = clone(section, made["dark", i, c] if t else approved[f"{base} · {size}"])
            light(f) if t else change(f)
            f["name"] = f"{name} · {size}" + (" · light" if t else "")
            f["transform"] = [1, 0, 0, 1, 1544 if c else 48, 48 + 960 * i]
            made[theme, i, c] = f

for (theme, i, c), f in made.items():
    link(f, made[theme, (i - 1) % len(rows), c], "ArrowLeft")
    link(f, made[theme, (i + 1) % len(rows), c], "ArrowRight")
    link(f, made[theme, i, 1 - c], "ArrowUp" if c else "ArrowDown")
    link(f, made["light" if theme == "dark" else "dark", i, c], "T")
page["flows"] = [
    {
        "name": "Game previews" + (" · compact" if c else "") + (" · light" if t else ""),
        "start": made["light" if t else "dark", 0, c]["id"],
    }
    for t in (0, 1)
    for c in (0, 1)
]
save()
for f in made.values():
    print(f["id"], f["name"])
