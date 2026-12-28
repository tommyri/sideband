"""Draft how apps draw in their four places, on its own page. Run with python3 -B.

One sample app, Pip, is shown in the channel list, in chat, beside chat and in
its own room. A price chart and the approved Krillion ocean (#246) are the other
scenes. People, servers, prices and posts are samples.
"""

from math import cos, pi, sin
from random import Random

from display_settings import LIGHT, rgb
from voice_figcraft import (
    box,
    clone,
    colors,
    ink,
    kids,
    label,
    link,
    new_page,
    node,
    nodes,
    part,
    save,
    walk,
)
from welcome_art import path

page = new_page("Drafts · Apps draw anything (#244)")
sections, frames, actions = [], {}, []
people = {"Mina": 290284, "Owen": 290339, "Jules": 290275, "Alex": 290442, "Noah": 247777}
# Approved frames and controls.
SIDE, CHANNELS_BUTTON = 688914, 703494
HASH, CLOSE, EXPAND = 688732, 247720, 258613
ADD, GIF, EMOJI, SEND = 650231, 688769, 650239, 650245
SEARCH, MEMBERS, SETTINGS = 687257, 687251, 687240
# The approved profile card: the frame it's in, for desktop and compact.
PROFILE = {False: 793101, True: 795346}
CROWD = ("Amira", "Ben", "Cleo", "Dina", "Eli", "Freya", "Gus", "Hana", "Ivo", "Kai", "Lena", "Milo", "Nora", "Otto", "Pia")
OWN = ("Pip’s room", "Price chart", "Pip icon", "Power icon", "Krillion icon", "Ocean", "Servers", "Campfire scene", "Card table scene", "Campfire icon")


def at(item, x, y, scale=1):
    item["transform"] = [scale, 0, 0, scale, x, y]
    return item


def copy(p, key, x, y, w):
    return at(clone(p, node(key)), x, y, w / node(key)["width"])


def edge(item, token="Edge", weight=1):
    ink(item, token, "stroke")
    item["stroke"] = {"weight": weight, "align": "inside"}
    return item


def txt(p, t, x, y, w, style=6, color="Secondary", align="left", lines=1):
    return label(p, t, x, y, w, style, color, lines, align)


def go(src, target, key=None):
    actions.append((src, target, key))
    return src


def drop(parent, child):
    parent["children"].remove(child["id"])
    for item in list(walk(child)):
        del nodes[str(item["id"])]


def pigment(item, color, opacity=1):
    item.pop("bound", None)
    item["fills"] = [
        {"type": "solid", "visible": True, "opacity": opacity, "blend": "normal", "color": rgb(color)}
    ]
    return item


def paint(p, name, color, *loops, opacity=1):
    return pigment(
        path(lambda k, parent: clone(parent, node(k)), at, p, name, loops), color, opacity
    )


def disc(p, name, color, x, y, r, opacity=1):
    d = at(clone(p, node(43845)), x - r, y - r)
    d.update(name=name, width=2 * r, height=2 * r)
    return pigment(d, color, opacity)


def rect(x, y, w, h):
    return [(x, y), (x + w, y), (x + w, y + h), (x, y + h)]


def oval(x, y, rx, ry, start=0, end=2 * pi, tilt=0, n=40):
    whole = end - start >= 2 * pi
    points = []
    for i in range(n if whole else n + 1):
        a = start + (end - start) * i / n
        px, py = rx * cos(a), ry * sin(a)
        points.append((x + px * cos(tilt) - py * sin(tilt), y + px * sin(tilt) + py * cos(tilt)))
    return points


SIZES = {1: 36, 2: 24, 3: 19, 4: 16, 5: 14, 6: 13, 7: 12}


def measure(t, style):
    """Close enough to Inter to lay out rows and count lines."""
    wide = {**dict.fromkeys(" iljI.,:;'’|!·", 0.28), **dict.fromkeys("ftr-()/", 0.38)}
    wide.update(dict.fromkeys("mwMW", 0.86))
    total = sum(wide.get(c, 0.67 if c.isupper() else 0.57) for c in t)
    return total * SIZES[style] * (1.05 if style in (1, 2, 3, 5) else 1)


def wrap(t, style, w):
    lines, room = 1, w
    for word in t.split():
        need = measure(word + " ", style)
        if need > room:
            lines, room = lines + 1, w
        room -= need
    return lines


def button(p, title, x, y, primary=False, w=None):
    w = w or round(measure(title, 5) + 36)
    b = box(p, title, x, y, w, 36, "Coral" if primary else "Raised", 8)
    if not primary:
        edge(b)
    txt(b, title, 0, 8, w, 5, "On coral" if primary else "Ink", "center")
    return b


# Pip --------------------------------------------------------------------------

NIGHT = {"wall": "3b335c", "wall2": "443b69", "floor": "7a5560", "floor2": "8a626a", "sky": "1b2350"}
FEATHER, DARK, BELLY, FACE = "7d6bb8", "5d4d95", "cfc3ee", "e9e2fb"


def owl(p, x, y, k, mood="hungry"):
    """A small round owl that stands on y."""
    def oo(name, color, dx, dy, rx, ry, tilt=0, opacity=1):
        return paint(p, name, color, oval(x + dx * k, y + dy * k, rx * k, ry * k, tilt=tilt), opacity=opacity)

    def poly(name, color, *points):
        return paint(p, name, color, [(x + a * k, y + b * k) for a, b in points])

    oo("Shadow", "1f1a33", 0, 2, 92, 11, opacity=0.35)
    for side in (-1, 1):
        for toe in (-15, 0, 15):
            oo("Foot", "f2a65a", side * 34 + toe, -4, 8, 8)
        poly("Ear", DARK, (side * 78, -226), (side * 26, -196), (side * 72, -158))
    oo("Body", FEATHER, 0, -106, 94, 104)
    oo("Belly", BELLY, 0, -72, 62, 64)
    for row, (count, dy) in enumerate(((4, -94), (3, -74), (4, -54), (3, -34))):
        for i in range(count):
            dx = (i - (count - 1) / 2) * 25
            paint(
                p, "Feather", "a996d8",
                oval(x + dx * k, y + dy * k, 9 * k, 8 * k, 0, pi, n=12)
                + oval(x + dx * k, y + (dy - 1) * k, 9 * k, 4 * k, 0, pi, n=12)[::-1],
            )
    for side in (-1, 1):
        oo("Wing", DARK, side * 84, -92, 24, 62, side * -0.2)
        oo("Face", FACE, side * 35, -148, 43, 43)
    for side in (-1, 1):
        if mood == "happy":
            paint(
                p, "Eye", "2a2342",
                oval(x + side * 35 * k, y - 140 * k, 22 * k, 22 * k, pi, 2 * pi, n=18)
                + oval(x + side * 35 * k, y - 138 * k, 15 * k, 16 * k, pi, 2 * pi, n=18)[::-1],
            )
            oo("Cheek", "f2a0b0", side * 62, -122, 11, 7)
            continue
        oo("Iris", "ffcf70", side * 35, -148, 28, 28)
        oo("Pupil", "2a2342", side * 35 + 3, -144, 18, 18)
        oo("Light", "ffffff", side * 35 + 9, -139, 5, 5)
        # Tired eyes are half closed.
        paint(p, "Eyelid", "b3a3dd", oval(x + side * 35 * k, y - 148 * k, 30 * k, 30 * k, pi + 0.16 * side, 2 * pi + 0.16 * side, n=20))
    poly("Beak", "f2a65a", (-12, -130), (12, -130), (0, -108))


def berries(p, x, y, k, full):
    """The bowl. Empty means nobody has fed Pip."""
    if full:
        for dx, dy, r in ((-22, -31, 11), (0, -36, 12), (22, -31, 11), (-10, -44, 10), (12, -46, 10)):
            disc(p, "Berry", "e0607e", x + dx * k, y + dy * k, r * k)
            disc(p, "Light", "ffb3c0", x + (dx - 3) * k, y + (dy - 3) * k, r * k * 0.28)
    paint(p, "Bowl", "4fb3a5", [(x - 44 * k, y - 27 * k), (x + 44 * k, y - 27 * k), (x + 29 * k, y), (x - 29 * k, y)])
    paint(p, "Rim", "7fd6c6", oval(x, y - 27 * k, 45 * k, 6 * k))
    if not full:
        paint(p, "Empty", "23495a", oval(x, y - 27 * k, 38 * k, 3.6 * k))


def attic(p, w, h, k, mood, full=None, seed=7, bowl=(150, 26), left=0.5):
    """Pip's room. It fills any size, and the owl stands on the rug."""
    s = p
    rng = Random(seed)
    ground = h - 112 * k
    pigment(s, NIGHT["wall"])
    for i in range(round(w / (74 * k)) + 1):
        if i % 2:
            paint(s, "Wall", NIGHT["wall2"], rect(i * 74 * k, 0, 74 * k, ground))
    # A round window with the night outside.
    wx, wy, r = w * left - 178 * k, ground - 232 * k, 74 * k
    if h < 230:
        wx, wy, r = w * left - 170 * k, ground - 150 * k, 58 * k
    disc(s, "Window frame", "a9795f", wx, wy, r + 9 * k)
    disc(s, "Night sky", NIGHT["sky"], wx, wy, r)
    disc(s, "Moon", "ffe9b8", wx + r * 0.32, wy - r * 0.3, r * 0.27)
    disc(s, "Moon", NIGHT["sky"], wx + r * 0.21, wy - r * 0.36, r * 0.22)
    for _ in range(9):
        a, d = rng.uniform(0, 2 * pi), rng.uniform(0.25, 0.85) * r
        disc(s, "Star", "f4f0ff", wx + d * cos(a), wy - abs(d * sin(a)) * 0.8, rng.uniform(1, 2.2) * k, 0.85)
    paint(s, "Hills", "2d3b6e", oval(wx, wy, r, r, 0.25, pi - 0.25, n=24))
    paint(s, "Hills", "24305c", oval(wx, wy, r, r, 0.6, pi - 0.6, n=20))
    paint(s, "Window bar", "a9795f", rect(wx - 2.5 * k, wy - r, 5 * k, 2 * r))
    paint(s, "Window bar", "a9795f", rect(wx - r, wy - 2.5 * k, 2 * r, 5 * k))
    # A shelf with books and a plant.
    sx, sy = w * left + 104 * k, ground - (196 if h >= 230 else 128) * k
    paint(s, "Shelf", "a9795f", rect(sx, sy, 164 * k, 8 * k))
    bx = sx + 10 * k
    for color, bw, bh in (("e68b78", 14, 46), ("4fb3a5", 18, 54), ("ffcf70", 12, 42), ("8fb7e8", 16, 50), ("d38ab8", 13, 45)):
        paint(s, "Book", color, rect(bx, sy - bh * k, bw * k, bh * k))
        bx += (bw + 2) * k
    px = sx + 130 * k
    for tilt in (-0.7, -0.25, 0.25, 0.7):
        paint(s, "Leaf", "6fc49a", oval(px + 24 * sin(tilt) * k, sy - 26 * k - 22 * cos(tilt) * k, 8 * k, 22 * k, tilt=tilt, n=20))
    paint(s, "Pot", "e68b78", [(px - 15 * k, sy - 24 * k), (px + 15 * k, sy - 24 * k), (px + 11 * k, sy), (px - 11 * k, sy)])
    # Lights on a string.
    n = max(6, round(w / (64 * k)))
    string = [(w * i / (n * 4), 16 * k + 15 * k * abs(sin(pi * i / 4 / 2))) for i in range(n * 4 + 1)]
    paint(s, "String", "241f3b", string + [(a, b + 1.6 * k) for a, b in reversed(string)])
    for i in range(1, n):
        lx = w * i / n
        ly = 16 * k + 15 * k * abs(sin(pi * i / 2)) + 8 * k
        disc(s, "Glow", "ffcf70", lx, ly, 15 * k, 0.16)
        disc(s, "Bulb", ("ffdf9f", "ffb59f", "bfe8dc")[i % 3], lx, ly, 5 * k)
    paint(s, "Floor", NIGHT["floor"], rect(0, ground, w, h - ground))
    for i in range(1, 4):
        paint(s, "Board", NIGHT["floor2"], rect(0, ground + i * 28 * k, w, 2 * k), opacity=0.7)
    paint(s, "Skirting", "56486f", rect(0, ground - 9 * k, w, 9 * k))
    cx, foot = w * left, ground + 48 * k
    paint(s, "Rug", "4b7f9a", oval(cx, foot + 6 * k, 208 * k, 36 * k))
    paint(s, "Rug", "72a9bd", oval(cx, foot + 6 * k, 184 * k, 29 * k))
    paint(s, "Rug", "4b7f9a", oval(cx, foot + 6 * k, 162 * k, 23 * k))
    owl(s, cx, foot, k, mood)
    if full is None:
        full = mood == "happy"
    berries(s, cx + bowl[0] * k, foot + bowl[1] * k, k, full)
    return cx, foot


def pip_icon(p, x, y, size):
    k = size / 38
    icon = pigment(box(p, "Pip icon", x, y, size, size, None, 10 * k), NIGHT["wall2"])
    owl(icon, size / 2, size * 1.06, 0.165 * k)
    return icon


def power_icon(p, x, y, size):
    k = size / 38
    icon = pigment(box(p, "Power icon", x, y, size, size, None, 10 * k), "1f4d4a")
    bolt = [(21, 6), (10, 21), (18, 21), (16, 32), (28, 16), (20, 16)]
    paint(icon, "Bolt", "ffcf70", [(a * k, b * k) for a, b in bolt])
    return icon


# People inside a scene ----------------------------------------------------------


def plate(p, x, y, t, note=None, token="Secondary"):
    """Sideband puts names on a quiet plate, so they can be read on any picture."""
    w = max(measure(t, 5), measure(note, 7) if note else 0) + 22
    h = 42 if note else 26
    b = box(p, t + " · name", x - w / 2, y, w, h, "Rail", 7)
    b["opacity"] = 0.9
    txt(b, t, 0, 3, w, 5, "Ink", "center")
    if note:
        txt(b, note, 0, 21, w, 7, token, "center")
    return b


def avatar(p, name, x, y, size):
    """A picture, or an initial on one of Sideband's four avatar colours."""
    if name in people:
        return copy(p, people[name], x, y, size)
    a = clone(p, node(people["Noah"]))
    a["name"] = name
    ink(a, "Avatar " + ("clay", "sage", "lilac", "sand")[CROWD.index(name) % 4])
    t = kids(a)[0]
    t.update(name=name[0], characters=name[0])
    ink(t, "On coral")
    return at(a, x, y, size / 36)


def person(p, name, x, y, size=52, talks=False, note=None, plain=False):
    if talks:
        ink(disc(p, "Talking", "8ce5cb", x, y, size / 2 + 9, 1), "Mint")["opacity"] = 0.24
    avatar(p, name, x - size / 2, y - size / 2, size)
    r = size / 2 + 3
    edge(box(p, "Talking ring" if talks else "Ring", x - r, y - r, 2 * r, 2 * r, None, r), "Mint" if talks else "Ink", 3 if talks else 2)
    if not plain:
        plate(p, x, y + size / 2 + 9, "You" if name == "Alex" else name, note, "Mint")


# The price chart ------------------------------------------------------------------

PRICES = (62, 48, 31, 29, 33, 47, 78, 121, 138, 116, 92, 81, 74, 70, 76, 95, 132, 167, 171, 149, 118, 96, 80, 68)


def chart(p, w, h, about=None):
    s = pigment(p, "12343a")
    left, right, top, base = 46, 16, 26, h - 32
    high = lambda v: base - (base - top) * v / 180
    for v in (0, 60, 120, 180):
        paint(s, "Grid", "d5f2ea", rect(left, high(v), w - left - right, 1), opacity=0.14)
        t = txt(s, str(v), 4, high(v) - 9, 34, 7, "Secondary", "right")
        pigment(t, "b9d3d1")
    step = (w - left - right) / 24
    paint(s, "Cheapest", "8ce5cb", rect(left + 2 * step, top - 6, 3 * step, base - top + 6), opacity=0.14)
    for i, v in enumerate(PRICES):
        color = "7fe0c0" if v < 50 else "ffcf70" if v < 120 else "ff8f7a"
        pigment(box(s, f"{i:02}:00 · {v} øre", left + i * step + 2, high(v), step - 4, base - high(v), None, min(4, step / 4)), color)
    if about is not None:
        x, v = left + about * step, PRICES[about]
        mark = edge(box(s, "Pointed at", x, high(v) - 2, step, base - high(v) + 4, None, 5), "Ink", 2)
        plate(s, x + step / 2, max(4, high(v) - 48), f"{v} øre", f"{about:02}:00")
        assert mark["height"] > 0
    for i in (0, 6, 12, 18):
        pigment(txt(s, f"{i:02}:00", left + i * step - 2, base + 7, 50, 7), "b9d3d1")
    return s


# Sideband around the app --------------------------------------------------------------


def drop_marks(item):
    for child in walk(item):
        child.pop("interactions", None)
    return item


def channels(f, selected, hungry=True):
    side = drop_marks(clone(f, node(SIDE)))
    rows = part(part(side, "Night Shift · Channels"), "Scrollable channels")
    krillion = part(rows, "Krillion")
    general = part(rows, "general")
    if selected != "general":
        general.pop("fills", None)
        general.get("bound", {}).pop("fill", None)
        ink(part(general, "general"), "Secondary")
    lines = {
        "Pip": (pip_icon, "Hungry" if hungry else "Full and happy", "Secondary"),
        "Power": (power_icon, "Cheapest from 02 to 05", "Secondary"),
    }
    y = 502
    for name, (icon, line, token) in lines.items():
        row = clone(rows, krillion, True)
        row["name"] = name
        at(row, 8, y)
        icon(row, 12, 6, 20)
        t = clone(row, part(krillion, "Krillion"))
        t.update(name=name, characters=name)
        if name.lower() == selected:
            ink(row, "Hover")
            ink(t, "Ink")
        elif name == "Pip":
            go(row, "room")
        # The app writes this line. It is plain text, in Sideband's own type.
        txt(rows, line, 46, y + 34, 196, 6, "Secondary")
        if name == "Pip" and hungry:
            box(row, "Something is waiting", 220, 12, 8, 8, "Coral", 4)
        y += 66
    return side


def header(p, w, compact, title, icon=None, tools=(SETTINGS, MEMBERS, SEARCH)):
    h = box(p, "Conversation header", 0, 0, w, 60, "Canvas")
    x = 18
    if compact:
        clone(h, node(CHANNELS_BUTTON))
        x = 54
    if icon:
        icon(h, x, 19, 24)
    else:
        copy(h, HASH, x, 19, 24)
    txt(h, title, x + 32, 17, 200, 3, "Ink")
    box(h, "Divider", 0, 59, w, 1, "Edge")
    for i, key in enumerate(tools):
        at(clone(h, node(key)), w - 50 - i * 44, 11)
    return h


def composer(p, w, h, hint, gif=True):
    field = edge(box(p, "Composer", 12, h - 66, w - 24, 52, "Canvas", 12))
    copy(field, ADD, 4, 8, 36)
    txt(field, hint, 48, 16, w - 230, 6, "Muted")
    if gif:
        at(clone(field, node(GIF)), w - 24 - 128, 8)
    copy(field, EMOJI, w - 24 - 84, 8, 36)
    copy(field, SEND, w - 24 - 42, 8, 36)


def say(p, y, who, time, body, x=24):
    copy(p, people[who], x, y, 38)
    txt(p, who, x + 50, y, 60, 5, "Ink")
    txt(p, time, x + 58 + measure(who, 5), y + 1, 60, 7, "Muted")
    lines = wrap(body, 4, p["width"] - x - 66)
    txt(p, body, x + 50, y + 22, p["width"] - x - 66, 4, "Ink", lines=lines)
    return y + 22 + 24 * lines + 20


def by_app(p, y, name, icon, time, x=24):
    icon(p, x, y, 38)
    txt(p, name, x + 50, y, 80, 5, "Ink")
    tx = x + 58 + measure(name, 5)
    tag = box(p, "APP", tx, y + 1, 34, 18, "Raised", 4)
    txt(tag, "APP", 0, 0, 34, 7, "Secondary", "center")
    txt(p, time, tx + 44, y + 1, 60, 7, "Muted")


def pip_card(p, x, y, w, fed=False, failed=False):
    c = edge(box(p, "Card from Pip", x, y, w, 252, "Panel", 12))
    scene = box(c, "Pip’s room", 1, 1, w - 2, 164, None)
    scene["corners"]["radii"] = [11, 11, 0, 0]
    attic(scene, w - 2, 164, 0.52, "happy" if fed else "hungry")
    txt(c, "Pip is full and happy" if fed else "Pip is hungry", 16, 180, w - 150, 3, "Ink")
    note = "You fed Pip just now." if fed else "Nobody has fed Pip since 08:12."
    if failed:
        note = "That didn’t go through. Try again."
    txt(c, note, 16, 210, w - 150, 6, "Alert" if failed else "Secondary")
    if not fed:
        go(button(c, "Feed Pip", w - 16 - 100, 192, True, 100), "chat fed")
    return 252


def chart_card(p, x, y, w, h=190, about=None):
    c = edge(box(p, "Card from Power", x, y, w, h + 88, "Panel", 12))
    scene = box(c, "Price chart", 1, 1, w - 2, h, None)
    scene["corners"]["radii"] = [11, 11, 0, 0]
    chart(scene, w - 2, h, about)
    txt(c, "Cheapest from 02 to 05", 16, h + 16, w - 150, 3, "Ink")
    txt(c, "Tomorrow, in øre for each kWh.", 16, h + 46, w - 150, 6)
    button(c, "See the week", w - 16 - 122, h + 28, w=122)
    return h + 88


def beside(f, x, h, compact, mood="hungry"):
    """The panel on the right. Members, search and room chat open in the same place."""
    w = 386
    panel = box(f, "Pip · Beside chat", x, 0, w, h, "Panel")
    pip_icon(panel, 16, 18, 24)
    txt(panel, "Pip", 48, 17, 120, 3, "Ink")
    grow = box(panel, "Open Pip’s room", w - 92, 12, 36, 36, None, 8)
    at(clone(grow, node(EXPAND)), 6, 6)
    go(grow, "room")
    copy(panel, CLOSE, w - 48, 12, 36)
    box(panel, "Divider", 0, 59, w, 1, "Edge")
    high = 236 if compact else 330
    scene = box(panel, "Pip’s room", 0, 60, w, high, None)
    attic(scene, w, high, 0.66 if compact else 0.86, mood)
    y = 60 + high + 18
    fed = mood == "happy"
    txt(panel, "Pip is full and happy" if fed else "Pip is hungry", 16, y, w - 32, 3, "Ink")
    txt(panel, "You fed Pip just now." if fed else "Nobody has fed Pip since 08:12.", 16, y + 30, w - 32, 6)
    b = button(panel, "Feed Pip", 16, y + 62, not fed, 173)
    if not fed:
        go(b, "beside fed")
    button(panel, "Play", 197, y + 62, w=173)
    y += 122
    box(panel, "Divider", 16, y, w - 32, 1, "Edge")
    txt(panel, "Today", 16, y + 14, 200, 5, "Ink")
    y += 44
    log = [("Mina", "Fed Pip", "08:12"), ("Jules", "Played with a ball", "07:40"), ("Owen", "Said good night", "00:31")]
    if fed:
        log = [("Alex", "Fed Pip", "Now")] + log
    for who, what, when in log:
        if y > h - 40:
            break
        copy(panel, people[who], 16, y, 28)
        txt(panel, "You" if who == "Alex" else who, 54, y + 4, 50, 5, "Ink")
        txt(panel, what, 106, y + 4, 190, 6)
        txt(panel, when, w - 76, y + 4, 60, 6, "Muted", "right")
        y += 42
    box(panel, "Divider", 0, 0, 1, h, "Edge")
    return panel


def frame(s, key, compact, y, title):
    w, h = (760, 600) if compact else (1440, 900)
    f = frames[key, compact] = box(s, f"{title} · {'compact' if compact else 'desktop'}", 1544 if compact else 48, y, w, h, "Canvas")
    return f, w, h


def chat_and_pip(s, key, compact, y, title):
    f, w, h = frame(s, key, compact, y, title)
    fed = "fed" in key
    left = 0 if compact else 322
    pane = box(f, "Conversation", left, 0, w - left - 386, h, "Canvas")
    pw = pane["width"]
    header(pane, pw, compact, "general", tools=() if compact else (SETTINGS, MEMBERS, SEARCH))
    if compact:
        rows = [("Jules", "18:52", "Did anyone feed Pip?"), ("Noah", "18:54", "I thought Mina did."), ("Mina", "18:55", "This morning. It’s someone else’s turn!")]
        top = 208
    else:
        rows = [("Owen", "18:40", "Voice at eight?"), ("Noah", "18:41", "Yes. Bringing snacks."), ("Jules", "18:52", "Did anyone feed Pip?")]
        rows += [("Noah", "18:54", "I thought Mina did."), ("Mina", "18:55", "This morning. It’s someone else’s turn!")]
        top = 440
    top += 48 if compact else 0
    for who, time, body in rows:
        top = say(pane, top, who, time, body, 16 if compact else 24)
    composer(pane, pw, h, "Message #general", not compact)
    beside(f, w - 386, h, compact, "happy" if fed else "hungry")
    if not compact:
        channels(f, "general", not fed)
    if key.endswith("light"):
        light(f)
    return f


def chat_cards(s, key, compact, y, title):
    f, w, h = frame(s, key, compact, y, title)
    fed = "fed" in key
    failed = key == "chat failed"
    about = 8 if key == "details" else None
    left = 0 if compact else 322
    pane = box(f, "Conversation", left, 0, w - left, h, "Canvas")
    pw = pane["width"]
    header(pane, pw, compact, "general")
    x = 20 if compact else 24
    cw = 446 if compact else 520
    if compact and about is not None:
        by_app(pane, 82, "Power", power_icon, "13:05", x)
        top = 110 + chart_card(pane, x + 50, 110, cw, 178, about) + 22
        say(pane, top, "Owen", "13:20", "Dishwasher at two, then.", x)
    elif compact:
        by_app(pane, 82, "Pip", pip_icon, "18:30", x)
        top = 82 + 28 + pip_card(pane, x + 50, 110, cw, fed, failed) + 22
        top = say(pane, top, "Jules", "18:52", "Someone feed the owl, please.", x)
        say(pane, top, "Noah", "18:53", "On it.", x)
    else:
        by_app(pane, 84, "Power", power_icon, "13:05", x)
        top = 112 + chart_card(pane, x + 50, 112, cw, about=about) + 22
        top = say(pane, top, "Owen", "13:20", "Dishwasher at two, then.", x)
        by_app(pane, top, "Pip", pip_icon, "18:30", x)
        top += 28 + pip_card(pane, x + 50, top + 28, cw, fed, failed) + 22
        say(pane, top, "Jules", "18:52", "Someone feed the owl, please.", x)
    composer(pane, pw, h, "Message #general")
    if not compact:
        channels(f, "general", not fed)
    if key.endswith("light"):
        light(f)
    return f


def chart_small(s, key, compact, y, title):
    """Only for compact screens, where both cards don't fit at once."""
    f, w, h = frame(s, key, True, y, title)
    header(f, w, True, "general")
    by_app(f, 82, "Power", power_icon, "13:05", 20)
    top = 110 + chart_card(f, 70, 110, 446, 178) + 22
    say(f, top, "Owen", "13:20", "Dishwasher at two, then.", 20)
    composer(f, w, h, "Message #general")
    return f


def tabs(p, x, y, names, on, targets):
    """Sideband's own tabs. The app gives the words."""
    widths = [round(measure(n, 5) + 40) for n in names]
    t = edge(box(p, "Tabs", x, y, sum(widths) + 6, 38, "Rail", 8))
    tx = 3
    for name, tw, target in zip(names, widths, targets):
        chosen = name == on
        b = box(t, name + (" · selected" if chosen else ""), tx, 3, tw, 32, "Hover" if chosen else None, 6)
        txt(b, name, 0, 6, tw, 5, "Ink" if chosen else "Secondary", "center")
        if target and not chosen:
            go(b, target)
        tx += tw
    return t


def ring(p, x, y, w, h, r):
    """Two colours, so that it shows on any picture."""
    out = edge(box(p, "Focus ring · outside", x - 5, y - 5, w + 10, h + 10, None, r + 5), "Canvas", 2)
    edge(box(p, "Focus ring", x - 3, y - 3, w + 6, h + 6, None, r + 3), "Focus", 3)
    return out


def room(s, key, compact, y, title):
    f, w, h = frame(s, key, compact, y, title)
    left = 0 if compact else 322
    pane = box(f, "Pip", left, 0, w - left, h, "Canvas")
    pw = pane["width"]
    header(pane, pw, compact, "Pip", pip_icon)
    dock = box(pane, "Show beside chat", pw - 50 - 3 * 44, 11, 38, 38, None, 8)
    pane_icon = edge(box(dock, "Panel", 9, 10, 20, 18, None, 3), "Secondary", 1.8)
    box(pane_icon, "Side", 12, 0, 1.8, 18, "Secondary")
    go(dock, "beside")
    diary = key == "diary"
    fed = "fed" in key
    bar = box(pane, "Pip’s controls", 0, 60, pw, 62, "Canvas")
    box(bar, "Divider", 0, 61, pw, 1, "Edge")
    tabs(bar, 16, 12, ("Attic", "Diary"), "Diary" if diary else "Attic", ("room", "diary"))
    play = button(bar, "Play", pw - 16 - 72, 13, w=72)
    waits = key == "sending"
    feed = button(bar, "Feed Pip", play["transform"][4] - 108, 13, not fed, 100)
    if waits:
        go(busy(feed), "room fed")
    elif not fed:
        go(feed, "sending" if key == "room" else "room fed")
    note, token = "You fed Pip just now" if fed else "Last fed at 08:12 by Mina", "Secondary"
    if key == "failed":
        note, token = "That didn’t go through. Try again.", "Alert"
    elif key == "second fed":
        note = "Owen fed Pip just before you"
    txt(bar, note, feed["transform"][4] - 236, 21, 220, 6, token, "right")
    if diary:
        table(pane, 122, pw, h - 122, compact)
    else:
        sh = h - 122
        scene = box(pane, "Pip’s room", 0, 122, pw, sh, None)
        k = 1.05 if compact else 1.6
        cx, foot = attic(scene, pw, sh, k, "happy" if fed else "hungry", bowl=(88, 30) if key.startswith("crowd") else (150, 26))
        if key.startswith("crowd"):
            crowd(scene, cx, foot, k, compact, key == "crowd name")
            spots = ()
        else:
            spots = SPOTS
        size = 48 if compact else 60
        for name, dx, dy, talks in spots:
            person(scene, name, cx + dx * k, foot + dy * k - size * 0.9, size, talks)
            if name == "Mina" and key == "room":
                go(kids(scene)[-3], "profile")
        if key == "keys":
            bx, by = cx + 150 * k, foot + 26 * k
            ring(scene, bx - 52 * k, by - 42 * k, 104 * k, 50 * k, 12)
            plate(scene, bx, by - 42 * k - (54 if compact else 56), "Berry bowl", "Feed Pip")
    if not compact:
        channels(f, "pip", not fed)
    if key == "profile":
        # The approved card and its dimmed background, unchanged.
        src = node(PROFILE[compact])
        for name in ("Backdrop", "Mina · member actions"):
            shown = drop_marks(clone(f, part(src, name)))
        go(part(shown, "Close member actions"), "room")
    if key.endswith("light"):
        light(f)
    return f


SPOTS = (("Mina", -272, 8, False), ("Owen", -196, 46, True), ("Jules", 240, 0, False), ("Alex", 316, 34, False))


def busy(b):
    """The button keeps its place and size, and can't be pressed twice."""
    word = kids(b)[0]
    word["transform"][4] += 9
    spin = oval(18, 18, 6.5, 6.5, -pi / 2, pi, n=18) + oval(18, 18, 4.5, 4.5, -pi / 2, pi, n=18)[::-1]
    ink(paint(b, "Sending", "ffffff", spin), "On coral")
    b["opacity"] = 0.7
    return b


def crowd(p, cx, foot, k, compact, point):
    """Twenty people. Sideband hides the names that would cover something else."""
    size = 36 if compact else 44
    edge_x = p["width"] / 2 - (24 if compact else 38)
    inner = 162 * k
    gap = (edge_x - inner) / 4
    rows = (foot - (68 if compact else 82), foot + (8 if compact else 24))
    order = ["Mina", "Amira", "Ben", "Owen", "Cleo", "Dina", "Eli", "Freya", "Gus", "Hana"]
    order += ["Jules", "Ivo", "Kai", "Lena", "Noah", "Milo", "Nora", "Alex", "Otto", "Pia"]
    spots = {}
    for i, name in enumerate(order):
        side, row, column = -1 if i < 10 else 1, i % 10 // 5, i % 5
        x = cx + side * (inner + gap * column)
        spots[name] = (x, rows[row] + (6 if column % 2 else 0))
    taken = [(x - size / 2 - 3, y - size / 2 - 3, x + size / 2 + 3, y + size / 2 + 3) for x, y in spots.values()]
    bowl = (cx + 43 * k, foot - 14 * k, cx + 133 * k, foot + 32 * k)
    # Nobody stands on something you can press.
    assert all(a > bowl[2] or c < bowl[0] or b > bowl[3] or d < bowl[1] for a, b, c, d in taken)
    taken.append(bowl)
    for name, (x, y) in spots.items():
        person(p, name, x, y, size, name in ("Owen", "Freya"), plain=True)
    shown = set()
    for name in sorted(order, key=lambda n: (n not in ("Alex", "Owen", "Freya"), order.index(n))):
        x, y = spots[name]
        title = "You" if name == "Alex" else name
        half = (measure(title, 5) + 22) / 2
        spot = (x - half, y + size / 2 + 6, x + half, y + size / 2 + 32)
        clear = all(spot[2] < a or spot[0] > c or spot[3] < b or spot[1] > d for a, b, c, d in taken)
        clear = clear and spot[0] > 2 and spot[2] < p["width"] - 2
        if clear or name in ("Alex", "Owen", "Freya"):
            plate(p, x, spot[1], title)
            taken.append(spot)
            shown.add(name)
    if point:
        x, y = spots["Lena"]
        edge(box(p, "Pointed at", x - size / 2 - 5, y - size / 2 - 5, size + 10, size + 10, None, size), "Ink", 3)
        if "Lena" not in shown:
            plate(p, x, y - size / 2 - 36, "Lena")


def table(p, y, w, h, compact):
    area = box(p, "Diary", 0, y, w, h, "Canvas")
    inner = min(w - 48, 860)
    x = 24
    txt(area, "Latest", x, 22, 300, 3, "Ink")
    txt(area, "Pip has eaten every day this month.", x, 50, 500, 6)
    cols = (0, inner * 0.2, inner * 0.46, inner * 0.84)
    heads = ("When", "Who", "What", "Berries")
    t = edge(box(area, "Table", x, 86, inner, 44 + 48 * (7 if not compact else 6), "Panel", 10))
    for c, name in zip(cols, heads):
        last = name == "Berries"
        txt(t, name, (c + 16) if not last else 0, 12, inner - 16 if last else 160, 6, "Secondary", "right" if last else "left")
    log = (
        ("Today 08:12", "Mina", "Breakfast", 5),
        ("Today 07:40", "Jules", "Played with a ball", 0),
        ("Today 00:31", "Owen", "Said good night", 0),
        ("Yesterday 19:05", "Noah", "Dinner", 4),
        ("Yesterday 09:20", "Alex", "Breakfast", 5),
        ("Saturday 20:14", "Owen", "Dinner, and a story", 6),
        ("Saturday 10:02", "Mina", "Breakfast", 3),
    )
    for i, (when, who, what, n) in enumerate(log[: 6 if compact else 7]):
        ry = 44 + 48 * i
        box(t, "Divider", 0, ry, inner, 1, "Edge")
        txt(t, when, cols[0] + 16, ry + 14, inner * 0.2, 6)
        copy(t, people[who], cols[1] + 16, ry + 10, 28)
        txt(t, "You" if who == "Alex" else who, cols[1] + 54, ry + 14, 90, 5, "Ink")
        txt(t, what, cols[2] + 16, ry + 14, inner * 0.36, 6, "Ink")
        txt(t, str(n) if n else "–", 0, ry + 14, inner - 16, 6, "Ink" if n else "Muted", "right")


def light(item):
    """Use the approved light values. An app's own picture keeps its colours."""
    if item["name"] in OWN:
        return
    if item.get("characters") == "3":
        item.pop("bound", None)
        item["fills"][0]["color"] = rgb("ffffff")
    for name, variable in list(item.get("bound", {}).items()):
        token = next((t for t in LIGHT if colors[t][0] == variable), None)
        if token and item.get(name + "s"):
            del item["bound"][name]
            item[name + "s"][0]["color"] = rgb(LIGHT[token])
    for child in kids(item):
        light(child)


def section(title, w, h):
    s = clone(page, node(8816), True)
    s.update(name="→ " + title + " · #244", width=w, height=h)
    sections.append(s)
    return s


# Voice rooms: an app the whole room sits in ---------------------------------------------

# Approved frames: people in Green Room, and the tools above a shared screen (#181, #185).
VOICE = {False: 240889, True: 244655}
WATCH = {False: 270884, True: 278709}
FULL_SCREEN = 271206
FRIENDS = ("Mina", "Owen", "Jules", "Alex")
SEATS = ((-212, -62), (212, -62), (-352, 34), (352, 34), (-212, 142), (212, 142))
STANDING = ((-318, -136), (318, -136), (-118, -168), (118, -168), (-458, -72), (458, -72))


def pine(p, x, y, high, color):
    w = high * 0.42
    loops = []
    for i in range(4):
        top, half = y - high + high * 0.2 * i, w / 2 * (0.42 + 0.2 * i)
        loops.append([(x, top), (x + half, top + high * 0.34), (x - half, top + high * 0.34)])
    paint(p, "Trunk", "1a1626", rect(x - high * 0.03, y - high * 0.12, high * 0.06, high * 0.12))
    for loop in loops:
        paint(p, "Pine", color, loop)


def fire(p, x, y, k):
    for rx, light in ((250, 0.07), (180, 0.09), (110, 0.13)):
        paint(p, "Glow", "ffb25e", oval(x, y - 6 * k, rx * k, rx * 0.42 * k, n=72), opacity=light)
    for i in range(11):
        a = 2 * pi * i / 11
        paint(p, "Stone", "6d6a80" if i % 2 else "57546b", oval(x + 58 * k * cos(a), y + 17 * k * sin(a), 14 * k, 9 * k))
    for tilt in (-0.32, 0.32):
        paint(p, "Log", "8a5a44", oval(x, y - 6 * k, 46 * k, 8 * k, tilt=tilt))
    flame = ((0, -118), (14, -84), (30, -92), (38, -54), (34, -20), (16, -2), (-16, -2), (-34, -20), (-38, -52), (-26, -78), (-14, -68))
    for name, color, size in (("Flame", "f2694f", 1), ("Flame", "ff9d5c", 0.74), ("Flame", "ffd27a", 0.46)):
        paint(p, name, color, [(x + a * k * size, y - 2 * k + b * k * size) for a, b in flame])
    for dx, dy, size in ((-22, -138, 2.6), (12, -156, 2), (30, -128, 2.4), (-6, -182, 1.8), (22, -196, 1.5)):
        disc(p, "Spark", "ffd27a", x + dx * k, y + dy * k, size * k, 0.9)


def camp(p, w, h, k, kx, base, seats=6, sheet=False):
    """A clearing at night. Returns where the fire is."""
    rng = Random(31)
    pigment(p, "171b3a")
    sky = ("171b3a", "1f2350", "2d2c60", "44386e", "654a78", "8d5f7c")
    line = base - 118 * k
    for i, color in enumerate(sky):
        paint(p, "Sky", color, rect(0, line * i / 6, w, line / 6 + 2))
    for _ in range(46 if w > 500 else 14):
        disc(p, "Star", "f7efd8", rng.uniform(6, w - 6), rng.uniform(6, line * 0.62), rng.uniform(0.7, 1.9) * max(k, 0.5), rng.uniform(0.5, 1))
    moon = (w * 0.83, line * 0.3, 34 * k)
    disc(p, "Moon", "fdf0c4", *moon)
    disc(p, "Moon", "f3e0a6", moon[0] - 9 * k, moon[1] + 6 * k, 6 * k)
    disc(p, "Moon", "f3e0a6", moon[0] + 11 * k, moon[1] - 8 * k, 4 * k)
    paint(p, "Hills", "4b4170", [(0, line - 40 * k), (w * 0.16, line - 118 * k), (w * 0.3, line - 52 * k), (w * 0.47, line - 104 * k)]
          + [(w * 0.66, line - 34 * k), (w * 0.84, line - 96 * k), (w, line - 30 * k), (w, line + 20), (0, line + 20)])
    n = max(8, round(w / (54 * k)))
    for i in range(n + 1):
        x = w * i / n + rng.uniform(-12, 12) * k
        far = abs(x - w / 2) / (w / 2)
        pine(p, x, line + 14 * k, (84 + 74 * far + rng.uniform(0, 26)) * k, "2a2c55")
    paint(p, "Ground", "2b3350", rect(0, line, w, h - line))
    paint(p, "Clearing", "3a4159", oval(w / 2, base + 26 * k, 560 * kx, 196 * k, n=110))
    paint(p, "Clearing", "4a4a5f", oval(w / 2, base + 26 * k, 400 * kx, 136 * k, n=90))
    for side, far in ((-1, 0.94), (-1, 0.8), (1, 0.95), (1, 0.82)):
        pine(p, w / 2 + side * w / 2 * far, line + (74 if far > 0.9 else 36) * k, (250 if far > 0.9 else 190) * k, "1c2142")
    # A tent, a little to the left.
    tx, ty = w / 2 - 430 * kx, base - 62 * k
    if seats <= 6 and not sheet:
        paint(p, "Tent", "d9775f", [(tx - 78 * k, ty), (tx, ty - 104 * k), (tx + 78 * k, ty)])
        paint(p, "Tent", "b85d50", [(tx + 12 * k, ty), (tx, ty - 104 * k), (tx + 78 * k, ty)])
        paint(p, "Tent light", "ffd27a", [(tx - 24 * k, ty), (tx - 2 * k, ty - 66 * k), (tx + 12 * k, ty)])
    for dx, dy in SEATS:
        sx, sy = w / 2 + dx * kx, base + dy * k
        paint(p, "Shadow", "1b1f38", oval(sx, sy + 32 * k, 56 * k, 14 * k), opacity=0.5)
        paint(p, "Stump", "7a4f42", [(sx - 44 * k, sy + 4 * k), (sx + 44 * k, sy + 4 * k), (sx + 48 * k, sy + 32 * k), (sx - 48 * k, sy + 32 * k)])
        paint(p, "Stump", "b98465", oval(sx, sy + 4 * k, 44 * k, 13 * k))
        paint(p, "Stump", "9c6b54", oval(sx, sy + 4 * k, 26 * k, 7.5 * k))
    if not sheet:
        fire(p, w / 2, base, k)
    return w / 2, base


def names(p, spots, size, keep, blocked=(), muted=()):
    """Names go below people. One hides if it would cover someone or something you can press."""
    taken = [(x - size / 2 - 3, y - size / 2 - 3, x + size / 2 + 3, y + size / 2 + 3) for x, y in spots.values()]
    taken += blocked
    for name in sorted(spots, key=lambda n: n not in keep):
        x, y = spots[name]
        title = "You" if name == "Alex" else name
        half = (measure(title, 5) + 22) / 2 + (9 if name in muted else 0)
        spot = (x - half, y + size / 2 + 5, x + half, y + size / 2 + 31)
        clear = all(spot[2] < a or spot[0] > c or spot[3] < b or spot[1] > d for a, b, c, d in taken)
        if name in keep or clear and spot[0] > 2 and spot[2] < p["width"] - 2 and spot[3] < p["height"]:
            b = plate(p, x, spot[1], title)
            if name in muted:
                b["width"] += 18
                b["transform"][4] -= 9
                copy(b, 241169, b["width"] - 25, 5, 16)
            taken.append(spot)


def around(p, w, h, compact, who, talks=("Mina",), sheet=False):
    """Seats belong to the author. Sideband fills them in the order people sit down."""
    k, kx = (0.56, 0.78) if compact else (1, 1)
    base = h * (0.62 if compact else 0.66)
    if sheet:
        base = h * (0.7 if compact else 0.7)
    cx, base = camp(p, w, h, k, kx, base, len(who), sheet)
    if sheet:
        # A screen is a place in the scene. Sideband shows the shared picture there,
        # above everything else in the window, so nothing may overlap it.
        sw = 260 if compact else 528
        sh = sw * 9 / 16
        sy = 10 if compact else 30
        clear = sy + sh + 6 * k
        for side in (-1, 1):
            paint(p, "Pole", "8a5a44", rect(cx + side * (sw / 2 + 12 * k) - 4 * k, sy - 4, 8 * k, sh + 60 * k))
        box(p, "Sheet", cx - sw / 2 - 6 * k, sy - 6 * k, sw + 12 * k, sh + 12 * k, "Ink", 4)
        film = box(p, "Mina’s screen", cx - sw / 2, sy, sw, sh, "Rail", 0)
        at(clone(film, node(FULL_SCREEN)), 0, 0, sw / node(FULL_SCREEN)["width"])
        fire(p, cx, base + 34 * k, 0.62 * k)
    size = (38 if len(who) > 6 else 44) if compact else (60 if len(who) > 6 else 72)
    spots = {}
    for i, name in enumerate(who):
        dx, dy = (SEATS + STANDING)[i]
        dx = max(-w / 2 + size / 2 + 14, min(w / 2 - size / 2 - 14, dx * kx))
        spots[name] = (cx + dx, base + dy * k + 8 * k - size / 2 if i < 6 else base + dy * k)
    if sheet:
        assert min(y for _, y in spots.values()) - size / 2 - 9 > clear + 4
    for name in sorted(who, key=lambda n: spots[n][1]):
        person(p, name, *spots[name], size, name in talks, plain=True)
    flames = (cx - 40 * k, base - 110 * k, cx + 40 * k, base + 14 * k)
    names(p, spots, size, ("Alex",) + tuple(talks), () if sheet else (flames,), ("Jules",))


def card_table(p, w, h):
    pigment(p, "2b2440")
    paint(p, "Lamp light", "ffcf70", [(w / 2 - 8, 0), (w / 2 + 8, 0), (w * 0.86, h), (w * 0.14, h)], opacity=0.16)
    paint(p, "Table", "5a3b3a", oval(w / 2, h * 0.68, w * 0.43, h * 0.27))
    paint(p, "Table", "2f7d68", oval(w / 2, h * 0.65, w * 0.38, h * 0.22))
    for i, color in enumerate(("f6f1e4", "ff9d88", "f6f1e4")):
        x = w / 2 + (i - 1) * w * 0.13
        paint(p, "Card", color, rect(x - w * 0.045, h * 0.52, w * 0.09, h * 0.24))


def camp_icon(p, x, y, size):
    k = size / 38
    icon = pigment(box(p, "Campfire icon", x, y, size, size, None, 10 * k), "2d2c60")
    flame = ((0, -26), (4, -18), (8, -20), (11, -10), (8, 0), (-8, 0), (-11, -10), (-7, -17), (-3, -15))
    for color, f in (("f2694f", 1), ("ffd27a", 0.5)):
        paint(icon, "Flame", color, [((19 + a * f) * k, (31 + b * f) * k) for a, b in flame])
    paint(icon, "Log", "b98465", rect(8 * k, 30.5 * k, 22 * k, 3.4 * k))
    return icon


def voice_side(f, who, app=None, here=False):
    """The approved channel list, with one line for the app everyone is in."""
    side = drop_marks(clone(f, part(node(VOICE[False]), "Server rail and channels")))
    rows = part(part(side, "Night Shift · Channels"), "Scrollable channels")
    for name in ("Mina", "Owen"):
        row = part(rows, name)
        for extra in ("LIVE", "Watch"):
            if not (name == "Mina" and app and app[0] == "film"):
                drop(row, part(row, extra))
    count = part(part(rows, "Green Room"), "4")
    count.update(name=str(len(who)), characters=str(len(who)))
    added = 0
    extra = [n for n in who if n not in FRIENDS]
    below = [i for i in kids(rows) if i["transform"][5] >= 316]
    for name in extra:
        row = clone(rows, part(rows, "Alex"))
        row["name"] = name
        at(row, 23, 316 + 32 * added)
        drop(row, kids(row)[0])
        t = part(row, "Alex")
        t.update(name=name, characters=name)
        if name == "Freya":
            ink(t, "Mint")
        avatar(row, name, 8, 4, 23)
        added += 1
    if app:
        # The app comes first, like the picture above the people.
        for item in kids(rows):
            if 188 <= item["transform"][5] and item not in below:
                item["transform"][5] += 36
        row = box(rows, "Campfire", 23, 188, 225, 32, None, 8)
        app[1](row, 8, 5, 22)
        txt(row, app[2], 40, 6, 100, 6, "Ink" if here else "Secondary")
        go(txt(row, "You’re here" if here else "Sit down", 120, 7, 96, 7, "Mint", "right"), "campfire")
    for item in below:
        item["transform"][5] += 32 * added + (36 if app else 0)
    return side


def voice_frame(s, key, compact, y, title, who=FRIENDS, chosen=False):
    """The approved room, with a button for apps beside screen sharing."""
    f, w, h = frame(s, key, compact, y, title)
    src = node(VOICE[compact])
    pane = drop_marks(clone(f, part(src, "Conversation")))
    for item in kids(pane):
        if "Speaking" in item["name"] or "Listening" in item["name"]:
            for child in kids(item):
                if child["name"] == "LIVE":
                    drop(item, child)
    head = part(pane, "Conversation header")
    for item in kids(head):
        if item.get("characters") == "4":
            item.update(name=str(len(who)), characters=str(len(who)))
    tools = part(pane, "Room controls")
    step = 52 if compact else 61
    tools["width"] += step
    tools["transform"][4] -= step / 2
    for name in ("More", "Leave voice"):
        part(tools, name)["transform"][4] += step
    more = part(tools, "Share screen")
    b = box(tools, "Do something together", more["transform"][4] + step, 8, 40, 40, "Voice tint" if chosen else "Panel", 8)
    # Three shapes: the sign for anything an app can be.
    token = "Mint" if chosen else "Ink"
    for loop in ([(20, 10.5), (25.4, 19), (14.6, 19)],):
        mark = path(lambda k, parent: clone(parent, node(k)), at, b, "Triangle", [loop + loop[:1]], outline=True)
        ink(mark, token, "stroke")
    edge(box(b, "Square", 11, 21.5, 8, 8, None, 1.5), token, 1.8)
    edge(box(b, "Circle", 21.4, 21.2, 8.6, 8.6, None, 4.3), token, 1.8)
    if chosen:
        go(b, "offered")
    if compact:
        drop_marks(clone(f, part(src, "Voice bar")))
    return f, pane, tools


def people_tiles(pane, compact, top, high):
    """The approved tiles in one row, below the app."""
    names_ = ("Mina · Speaking", "Owen · Listening", "Jules · Listening", "Alex · Listening")
    side = 14 if compact else 22
    gap = 10 if compact else 14
    w = (pane["width"] - 2 * side - 3 * gap) / 4
    for i, name in enumerate(names_):
        tile = part(pane, name)
        old_w, old_h = tile["width"], tile["height"]
        at(tile, side + i * (w + gap), top)
        tile.update(width=w, height=high)
        for item in kids(tile):
            t = item["transform"]
            size = item["width"] * t[0]
            if item["name"] in ("Voice halo", name.split(" · ")[0]) and item["type"] == "frame":
                scale = 0.62 if compact else 0.8
                t[0] *= scale
                t[3] *= scale
                t[4], t[5] = (w - size * scale) / 2, high / 2 - size * scale / 2 - (10 if compact else 14)
            elif item["name"] == "MicOff":
                t[4], t[5] = w - 34, high - 36
            else:
                t[5] = high - 36
                if item["type"] == "text":
                    item["width"] = w - t[4] - 10


def tools_above(pane, compact, icon, title, note, actions_):
    """The approved tools above a shared picture, now for an app."""
    src = part(node(WATCH[compact]), "Conversation")
    for name in ("Stop watching", "Fullscreen", "Pop out", "Cinema"):
        item = drop_marks(clone(pane, part(src, name)))
        if name == "Stop watching":
            item["name"] = "Step out"
            go(item, "offered")
    x = 14 if compact else 20
    icon(pane, x, 72, 24)
    txt(pane, title, x + 34, 74, 100, 5, "Ink")
    x += 34 + measure(title, 5) + 12
    if not compact:
        txt(pane, note, x, 74, 240, 6)
        x += measure(note, 6) + 16
    for name in actions_:
        b = button(pane, name, x, 66)
        x += b["width"] + 8


def sit(s, key, compact, y, title):
    who = FRIENDS
    if key == "circle":
        who = FRIENDS + ("Noah", "Amira", "Ben", "Freya", "Kai", "Lena", "Otto", "Pia")
    film, pip = key == "film", key == "cushions"
    f, pane, tools = voice_frame(s, key, compact, y, title, who)
    for item in kids(pane):
        if "Speaking" in item["name"] or "Listening" in item["name"]:
            drop(pane, item)
    side, top = (12, 110) if compact else (18, 110)
    w, h = pane["width"] - 2 * side, (468 if compact else 804) - top
    scene = box(pane, "Pip’s room" if pip else "Campfire scene", side, top, w, h, None, 10)
    if pip:
        tools_above(pane, compact, pip_icon, "Pip", "Hungry", ("Feed Pip",))
        k = 0.8 if compact else 1.5
        cx, foot = attic(scene, w, h, k, "hungry")
        size = 44 if compact else 72
        spots = {}
        for name, dx, dy in (("Mina", -196, 6), ("Owen", -290, 30), ("Jules", 232, 6), ("Alex", 306, 30)):
            x, by = cx + dx * k * (1.15 if compact else 1), foot + dy * k
            paint(scene, "Cushion", "e68b78" if name in ("Mina", "Alex") else "ffcf70", oval(x, by - 6 * k, 44 * k, 13 * k))
            spots[name] = (x, by - 10 * k - size / 2)
            person(scene, name, *spots[name], size, name == "Mina", plain=True)
        names(scene, spots, size, tuple(FRIENDS), (), ("Jules",))
    else:
        tools_above(pane, compact, camp_icon, "Campfire", "Movie night" if film else "Lit 42 minutes ago", ("Add a log",))
        around(scene, w, h, compact, who, ("Mina", "Freya") if key == "circle" else ("Mina",), film)
        if key == "campfire":
            go(kids(tools)[2], "film")
    if not compact:
        app = ("film" if film else "", pip_icon if pip else camp_icon, "Pip" if pip else "Campfire")
        voice_side(f, who, app, True)
    if key.endswith("light"):
        light(f)
    return f


def choose(s, key, compact, y, title):
    f, pane, tools = voice_frame(s, key, compact, y, title, chosen=True)
    w, row = (420, 84) if not compact else (380, 76)
    h = 58 + 3 * row + 44
    cx = tools["transform"][4] + 0.58 * tools["width"]
    menu = edge(box(pane, "Do something together · menu", min(cx - w / 2, pane["width"] - w - 14), tools["transform"][5] - h - 10, w, h, "Raised", 12))
    txt(menu, "Do something together", 18, 18, 300, 3, "Ink")
    things = (
        ("Campfire", "Six seats and a movie screen."),
        ("Pip", "Hungry. Last fed at 08:12."),
        ("Card table", "Any card game, for up to eight."),
    )
    for i, (name, note) in enumerate(things):
        ry = 56 + i * row
        b = box(menu, name, 8, ry, w - 16, row - 4, "Hover" if i == 0 else None, 10)
        tw, th = (112, 63) if not compact else (100, 56)
        pic = box(b, "Pip’s room" if name == "Pip" else name + " scene", 9, (row - 4 - th) / 2, tw, th, None, 7)
        if name == "Campfire":
            camp(pic, tw, th, 0.17, 0.16, th * 0.68)
        elif name == "Pip":
            attic(pic, tw, th, 0.2, "hungry")
        else:
            card_table(pic, tw, th)
        txt(b, name, tw + 24, row / 2 - 24, 200, 5, "Ink")
        txt(b, note, tw + 24, row / 2 - 2, w - tw - 56, 6)
        if name == "Campfire":
            go(b, "campfire")
        elif name == "Pip":
            go(b, "cushions")
    txt(menu, "Everyone here sees it. Each person chooses to join.", 18, h - 32, w - 30, 7)
    if not compact:
        voice_side(f, FRIENDS)
    return f


def offered(s, key, compact, y, title):
    """What the others see: a tile, never a switch they didn't ask for."""
    f, pane, tools = voice_frame(s, key, compact, y, title)
    side, top = (14, 74) if compact else (22, 82)
    w = pane["width"] - 2 * side
    high = 220 if compact else 420
    tile = box(pane, "Campfire scene", side, top, w, high, None, 12)
    k, kx = (0.31, 0.6) if compact else (0.62, 0.86)
    # The still picture from the app's file. The app itself hasn't started here.
    camp(tile, w, high, k, kx, high * (0.49 if compact else 0.53))
    bar = box(tile, "Campfire · invitation", 0, high - (56 if compact else 68), w, 56 if compact else 68, "Panel")
    camp_icon(bar, 14, (bar["height"] - 32) / 2, 32)
    txt(bar, "Mina lit a campfire", 58, bar["height"] / 2 - 20, 300, 5, "Ink")
    txt(bar, "Mina and Owen are there. Four seats left.", 58, bar["height"] / 2, 320, 6)
    for i, name in enumerate(("Mina", "Owen")):
        avatar(bar, name, w - 14 - 104 - 80 + i * 32, bar["height"] / 2 - 14, 28)
    go(button(bar, "Sit down", w - 14 - 104, (bar["height"] - 36) / 2, True, 104), "campfire")
    people_tiles(pane, compact, top + high + (10 if compact else 14), (464 if compact else 798) - top - high - (10 if compact else 14))
    if not compact:
        voice_side(f, FRIENDS, ("", camp_icon, "Campfire"))
    return f


SCENES = [
    ("beside", chat_and_pip, "Beside chat"),
    ("beside fed", chat_and_pip, "Beside chat · fed"),
    ("chat", chat_cards, "Cards in chat"),
    ("chat fed", chat_cards, "Cards in chat · fed"),
    ("room", room, "A room of its own"),
    ("room fed", room, "A room of its own · fed"),
    ("keys", room, "Reached by keyboard"),
    ("diary", room, "Tabs and a table"),
    ("sending", room, "Pressed, on its way"),
    ("failed", room, "Didn’t go through"),
    ("second fed", room, "Someone was first"),
    ("chat failed", chat_cards, "Cards in chat · didn’t go through"),
    ("crowd", room, "Twenty people"),
    ("crowd name", room, "Twenty people · pointed at"),
    ("details", chat_cards, "Details in a chart"),
    ("profile", room, "Profile from an avatar"),
    ("beside light", chat_and_pip, "Beside chat · light"),
    ("room light", room, "A room of its own · light"),
]
TOGETHER = [
    ("choose", choose, "Do something together"),
    ("offered", offered, "Mina lit a campfire"),
    ("campfire", sit, "Around the campfire"),
    ("film", sit, "Movie night"),
    ("circle", sit, "More people than seats"),
    ("cushions", sit, "Another app, same room"),
    ("campfire light", sit, "Around the campfire · light"),
]
shelf = section("Chat and voice · Apps outside voice", 2352, 48 + 960 * (len(SCENES) + 1))
for i, (key, draw, title) in enumerate(SCENES):
    for compact in (False, True):
        draw(shelf, key, compact, 48 + 960 * i, title)
chart_small(shelf, "chart", True, 48 + 960 * len(SCENES), "A chart in chat")

shelf = section("Chat and voice · Apps in voice rooms", 2352, 48 + 960 * len(TOGETHER))
for i, (key, draw, title) in enumerate(TOGETHER):
    for compact in (False, True):
        draw(shelf, key, compact, 48 + 960 * i, title)

# How a scene behaves ----------------------------------------------------------------

plans = section("Interaction plan · Apps draw anything", 5984, 1180)
plan = frames["plan", False] = box(plans, "An app draws, Sideband looks after it", 40, 40, 1440, 1100, "Canvas")
txt(plan, "INTERACTION PLAN     /     APPS DRAW ANYTHING     /     DRAFT", 52, 40, 840, 7, "Mint")
txt(plan, "An app draws, Sideband looks after it", 52, 76, 1200, 1, "Ink")
txt(plan, "The author decides how a scene looks. Sideband draws it, puts people in it and makes sure everyone can use it.", 52, 132, 1300, 4)
RULES = [
    ("One app, up to five places", "A line below its name, a card in chat, a panel beside chat, a room, and a voice room. The author picks which ones. The same data is behind all of them, so feeding Pip in one place shows in the others.", "room"),
    ("The panel stays while you move around", "It follows you between channels on the same server and is still there after a restart. It shares its place with Members, search and room chat: opening one of those covers the app, and closing it brings the app back.", "beside"),
    ("Buttons are Sideband’s, scenes are the author’s", "Buttons, tabs, tables and forms look like the rest of Sideband. Inside a scene any colour and shape is allowed. A scene never leaves its frame, so it can’t cover or imitate Sideband.", "diary"),
    ("Everything you can press has a name", "The name and what it does show when you point at it or reach it with Tab. The arrow keys move between things in a scene, Enter presses and Escape leaves the scene.", "keys"),
    ("People are drawn by Sideband", "An app says where someone goes. Sideband adds the avatar, the name and the same green ring as in voice rooms when they talk. The app never gets the picture, and it isn’t told who is talking.", "room"),
    ("The card shows how things are now", "When someone feeds Pip, the card changes for everyone and the button goes away. A card doesn’t mark a channel as unread again, and it keeps its height so the chat doesn’t jump.", "chat fed"),
    ("A scene keeps its colours in light mode", "Sideband around it follows your theme. An author may add a second set of colours for light mode, but doesn’t have to.", "room light"),
    ("The line in the list is one short text", "Up to 40 characters, with no colours. A coral dot means the app is waiting for something from you, and only when the author says so.", "beside"),
]


def rules(p, items):
    for i, (title, body, key) in enumerate(items):
        x, y = 52 + 680 * (i % 2), 190 + 178 * (i // 2)
        box(p, "Divider", x, y, 630, 1, "Edge")
        txt(p, title, x, y + 16, 500, 3, "Ink")
        go(txt(p, "See it ↗", x + 499, y + 19, 129, 5, "Mint", "right"), (key, False))
        txt(p, body, x, y + 52, 620, 4, lines=wrap(body, 4, 620))


rules(plan, RULES)
box(plan, "Divider", 52, 910, 1310, 1, "Edge")
txt(plan, "Screen readers", 52, 926, 480, 5, "Ink")
txt(plan, "A scene is read as a short summary from its author, then the things you can press, from left to right: “Pip’s attic. Pip is hungry and the bowl is empty. Mina, Owen, Jules and you are here. Berry bowl, Feed Pip, button.”", 52, 950, 1310, 6, lines=2)
txt(plan, "←  →   Browse          ↓  Compact          ↑  Desktop          Esc   Back to this page", 52, 1040, 900, 5)

care = frames["care", False] = box(plans, "What Sideband adds to every scene", 1528, 40, 1440, 1100, "Canvas")
txt(care, "INTERACTION PLAN     /     APPS DRAW ANYTHING     /     DRAFT", 52, 40, 840, 7, "Mint")
txt(care, "What Sideband adds to every scene", 52, 76, 1200, 1, "Ink")
txt(care, "The author writes none of this. It works the same in every app.", 52, 132, 1300, 4)


def example(i, title, body):
    x, y = 52 + 456 * (i % 3), 190 + 404 * (i // 3)
    b = edge(box(care, title, x, y, 424, 236, "Rail", 12))
    txt(care, title, x, y + 252, 424, 3, "Ink")
    txt(care, body, x, y + 284, 420, 6, lines=wrap(body, 6, 412))
    return b


def caption(p, t, x, w, y=206):
    txt(p, t, x, y, w, 7, "Secondary", "center")


b = example(0, "Pressing something", "Nothing extra at rest. Pointing at it shows its name. The keyboard adds a ring in two colours, which shows on any picture.")
for i, name in enumerate(("At rest", "Pointed at", "By keyboard")):
    scene = pigment(box(b, "Pip’s room", 12 + 135 * i, 14, 130, 186, None, 8), NIGHT["floor"])
    berries(scene, 65, 142, 1.05, False)
    if i:
        plate(scene, 65, 24, "Berry bowl", "Feed Pip")
    if i == 2:
        ring(scene, 15, 100, 100, 50, 10)
    caption(b, name, 12 + 135 * i, 130)

b = example(1, "People", "The ring and glow follow the voice room. Someone who has left the server stays as a grey circle with their name.")
scene = pigment(box(b, "Pip’s room", 12, 14, 400, 186, None, 8), NIGHT["wall"])
person(scene, "Mina", 70, 74, 60)
person(scene, "Owen", 200, 74, 60, True)
disc(scene, "Left the server", "56607a", 330, 74, 30)
txt(scene, "T", 300, 61, 60, 3, "Ink", "center")
edge(box(scene, "Ring", 297, 41, 66, 66, None, 33), "Ink", 2)["opacity"] = 0.4
plate(scene, 330, 113, "Theo")
for i, name in enumerate(("Here", "Talking", "Has left the server")):
    caption(b, name, 17 + 130 * i, 130)

b = example(2, "Words you can read", "If a colour is too close to what’s behind it, Sideband puts a plate below the words. The author sees a note about it while building.")
for i, name in enumerate(("What the author wrote", "What you see")):
    scene = pigment(box(b, "Price chart", 12 + 203 * i, 14, 197, 186, None, 8), "ffcf70")
    paint(scene, "Hill", "ffdf9f", oval(98, 190, 150, 80))
    if i:
        q = pigment(box(scene, "Plate", 33, 66, 131, 34, None, 8), "2a2342")
        q["opacity"] = 0.86
    pigment(txt(scene, "Summer record", 0, 73, 197, 5, "Ink", "center"), "fff3d6")
    caption(b, name, 12 + 203 * i, 197)

b = example(3, "Less movement", "The author says why something moves. With reduced motion it is in its new place at once, with a short fade. A trail still shows where it came from.")
for i, name in enumerate(("Usual", "Reduced motion")):
    scene = pigment(box(b, "Ocean", 12 + 203 * i, 14, 197, 186, None, 8), "174866")
    paint(scene, "Water", "1b607d", rect(0, 0, 197, 44))
    if i == 0:
        for j in range(3):
            copy(scene, people["Jules"], 80.5, 22 + 27 * j, 36)["opacity"] = 0.16 + 0.12 * j
    else:
        for j in range(8):
            paint(scene, "Trail", "ffffff", rect(97.5, 22 + 11 * j, 2, 5), opacity=0.55)
    person(scene, "Jules", 98.5, 122, 40)
    caption(b, name, 12 + 203 * i, 197)

b = example(4, "Something new in an older Sideband", "If an app uses a part that this version doesn’t know, its author’s words stand in its place. The rest of the scene looks as it should.")
scene = pigment(box(b, "Pip’s room", 12, 14, 400, 186, None, 8), NIGHT["wall"])
paint(scene, "Floor", NIGHT["floor"], rect(0, 150, 400, 36))
owl(scene, 110, 172, 0.62)
q = edge(box(scene, "In its place", 206, 70, 170, 42, "Panel", 8))
txt(q, "Pip’s song: Night train", 12, 11, 150, 6, "Ink")
caption(b, "A sound player, shown as words", 12, 400)

b = example(5, "Small windows", "The author picks the part that must always show. Sideband fits that part, and the background fills the rest. Names keep their size, so they stay readable.")
for x, sw, sh, k, size in ((12, 252, 186, 0.52, 36), (276, 136, 100, 0.28, 24)):
    scene = box(b, "Pip’s room", x, 14, sw, sh, None, 8)
    cx, foot = attic(scene, sw, sh, k, "hungry", seed=3)
    person(scene, "Mina", cx - (0.34 * sw), sh - 38 - size / 2, size)
caption(b, "Room", 12, 252)
caption(b, "Card", 276, 136, 120)

txt(care, "Too much to draw", 52, 1010, 220, 5, "Ink")
txt(care, "A scene can have 1,000 shapes. An app that sends new pictures too fast is slowed down, not stopped, and only what is on the screen is drawn.", 200, 1011, 1180, 6)

more = frames["more", False] = box(plans, "Presses, crowds and details", 3016, 40, 1440, 1100, "Canvas")
txt(more, "INTERACTION PLAN     /     APPS DRAW ANYTHING     /     DRAFT", 52, 40, 840, 7, "Mint")
txt(more, "Presses, crowds and details", 52, 76, 1200, 1, "Ink")
txt(more, "What happens when things are slow, busy or full. Every app gets this without asking for it.", 52, 132, 1300, 4)
rules(more, [
    ("A slow press shows that it’s on its way", "Nothing extra shows for the first 0.3 seconds. After that the button gets a turning ring and can’t be pressed again. The rest of the app still works. Something pressed inside a scene says “Sending…” below its name.", "sending"),
    ("A failed press says so, and is never sent later", "The words stand where the status was, so nothing moves. If the connection drops halfway, Sideband first checks whether the press counted. Trying again never counts twice.", "failed"),
    ("The server takes one press at a time", "If two people feed Pip at once, both get an answer and only the first one counts. The author writes the answer for the second.", "second fed"),
    ("A card has the same words in the same place", "The card keeps its height and its button. Only the person who pressed sees that it failed.", "chat failed"),
    ("Names make room in a crowd", "People move apart a little so nobody is hidden, and never onto something you can press. A name hides if it would cover something. You and anyone talking always keep theirs.", "crowd"),
    ("Pointing at someone shows the name", "The keyboard does the same. Screen readers hear every name, also the hidden ones, after the summary: “20 people are here.”", "crowd name"),
    ("Things can have details without being buttons", "Pointing at a bar shows what it stands for. With the keyboard, Tab reaches the chart and the arrow keys go from bar to bar. The author writes the words.", "details"),
    ("People in apps are real people", "Pressing someone opens their usual profile card, unless the author gave that press another job. Then the profile is in the right-click menu. The app isn’t told that you looked.", "profile"),
])
box(more, "Divider", 52, 910, 1310, 1, "Edge")
txt(more, "While you’re offline", 52, 926, 480, 5, "Ink")
txt(more, "The last picture stays and can still be explored. Sideband’s own message says that it’s reconnecting, and the app’s buttons are dimmed until it’s back.", 52, 950, 1310, 6)
txt(more, "←   What Sideband adds          Esc   Back to the first page", 52, 1040, 900, 5)

sitting = frames["sitting", False] = box(plans, "Sitting together", 4504, 40, 1440, 1100, "Canvas")
txt(sitting, "INTERACTION PLAN     /     APPS DRAW ANYTHING     /     DRAFT", 52, 40, 840, 7, "Mint")
txt(sitting, "Sitting together", 52, 76, 1200, 1, "Ink")
txt(sitting, "A voice room can be a place. The author draws the seats, and Sideband puts the people in them.", 52, 132, 1300, 4)
rules(sitting, [
    ("Anyone in the room can start something", "The new button beside screen sharing lists the server’s apps with seats. A room has one app at a time. Starting another asks first if someone is still sitting there.", "choose"),
    ("Nobody is moved into it", "The others get a tile with a still picture and a Sit down button, and keep seeing people as before. The app starts on your computer when you sit down. Stepping out doesn’t leave voice.", "offered"),
    ("The author draws seats, not people", "People get seats in the order they sit down, and keep them. The app learns how many seats are taken, not who sits where. A card game that must know asks for it when it’s installed.", "campfire"),
    ("When the seats are full, people stand behind", "The author can mark where. Otherwise they stand along the front. Names make room as in any crowd. Nobody is turned away, and the first free seat goes to the one who has waited longest.", "circle"),
    ("A scene can have a screen", "When someone shares theirs, it shows there for everyone sitting down. The app never gets the picture. It covers what’s behind it, so the author keeps seats clear of it. Press it to watch in full size. Without one, sharing works as today.", "film"),
    ("Any app can have seats", "Pip is the same app as in chat and in its own room. The author adds cushions and a line of code. The same tools as for a shared screen sit above it: Cinema, pop out, full screen and close.", "cushions"),
    ("Voice always comes first", "If an app is slow or stops, you’re back with the people and nobody drops out of voice. The microphone, deafen and leave buttons are Sideband’s and stay where they are.", "campfire"),
    ("It ends when the last person steps out", "What the app saved is still there next time. Whoever started it can end it for everyone, and so can a moderator.", "offered"),
])
box(sitting, "Divider", 52, 910, 1310, 1, "Edge")
txt(sitting, "Keyboard and screen readers", 52, 926, 480, 5, "Ink")
txt(sitting, "Sitting down is read once: “Campfire. You’re sitting with Mina, Owen and Jules.” After that, only people who sit down or step out are mentioned. The keys for the microphone work the same as before.", 52, 950, 1310, 6, lines=2)
txt(sitting, "←   Presses and crowds          Esc   Back to the first page", 52, 1040, 900, 5)
go(more, ("sitting", False), "ArrowRight")
go(sitting, ("more", False), "ArrowLeft")
go(sitting, ("plan", False), "Escape")

for order in ([key for key, *_ in SCENES], [key for key, *_ in TOGETHER]):
    for i, key in enumerate(order):
        for compact in (False, True):
            f = frames[key, compact]
            go(f, (order[i - 1], compact), "ArrowLeft")
            go(f, (order[(i + 1) % len(order)], compact), "ArrowRight")
            go(f, (key, not compact), "ArrowUp" if compact else "ArrowDown")
            go(f, ("plan", False), "Escape")
go(frames["chart", True], ("chat", True), "ArrowLeft")
go(frames["chart", True], ("plan", False), "Escape")
go(frames["plan", False], ("care", False), "ArrowRight")
go(frames["care", False], ("plan", False), "ArrowLeft")
go(frames["care", False], ("more", False), "ArrowRight")
go(frames["more", False], ("care", False), "ArrowLeft")
go(frames["more", False], ("plan", False), "Escape")
go(frames["care", False], ("plan", False), "Escape")

y = 0
for s in sections:
    at(s, 0, y)
    y += s["height"] + 150
compact_ids = {item["id"] for (_, c), f in frames.items() if c for item in walk(f)}
for control, dest, key in actions:
    if isinstance(dest, str):
        dest = (dest, control["id"] in compact_ids)
    link(control, frames[dest], key)
for title, key in (
    ("Apps draw anything", ("beside", False)),
    ("Apps draw anything · compact", ("beside", True)),
    ("Apps draw anything · how it works", ("plan", False)),
    ("Apps draw anything · presses and crowds", ("sending", False)),
    ("Apps in voice rooms", ("choose", False)),
    ("Apps in voice rooms · compact", ("choose", True)),
):
    page["flows"].append({"name": title, "start": frames[key]["id"], "description": frames[key]["name"]})
save()
for f in frames.values():
    print(f["id"], f["name"])
