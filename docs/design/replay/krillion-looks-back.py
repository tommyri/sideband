"""Draft Krillion's week, trophies and look-alikes on their own page. Run with python3 -B.

They build on the approved day (#246) and use its scores for dives 159 and 160.
The other days, and every trophy except Jules's wryneck, are samples. The real
depths are Titanic, Challenger Deep and the Kola borehole.
"""

from math import cos, pi, sin

from display_settings import rgb
from voice_figcraft import box, clone, ink, kids, label, link, new_page, node, nodes, part, save, walk
from welcome_art import path

page = new_page("Drafts · Krillion looks back (#246)")
sections, frames, actions = [], {}, []
people = {"Mina": 290284, "Owen": 290339, "Jules": 290275, "Alex": 290442, "Noah": 247777}
# Approved frames: the catch, the sealed morning and the recap in chat.
CATCH, SEALED, RECAP = 687783, 686780, 688729
CATCH_COMPACT = 689811
DAYS = ("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun")
# Points for each day. None is a missed dive.
WEEK = {
    "Mina": (240, 190, 170, 300, 310, 265, 335),
    "Owen": (310, 205, 280, 130, 240, 205, 190),
    "Jules": (160, 215, 225, 445, 300, 255, 325),
    "Alex": (290, 265, None, 175, 215, 205, 245),
    "Noah": (145, 180, 375, 240, 190, 160, 215),
}
MARKS = ((3800, "Titanic"), (10935, "Challenger Deep"), (12262, "The deepest hole ever drilled"))
ALIKE = (
    ("Owen", 7, "Jason and Lucia, Sparrow, Lasagna"),
    ("Mina", 3, "Oslo, Pancake, Violin"),
    ("Noah", 2, "Penguin, Cheddar"),
    ("Jules", 0, "Never the same answer"),
)
TROPHIES = (
    ("Wryneck", "Name a living bird smaller than a chicken", "Jules", 160),
    ("Saola", "Name an animal with horns", "Mina", 157),
    ("Gjetost", "Name a cheese", "Owen", 152),
    ("Tuvalu", "Name an island country", "Jules", 149),
    ("Theremin", "Name a musical instrument", "Noah", 144),
    ("Cloudberry", "Name a berry", "Alex", 141),
    ("Ferrule", "Name a part of a pencil", "Jules", 138),
    ("Umbra", "Name a part of an eclipse", "Mina", 133),
    ("Aglet", "Name a part of a shoe", "Noah", 127),
    ("Quipu", "Name a way to keep records", "Jules", 121),
)
GOLD = ("fff0c2", "ffdf94", "ffcf70", "eeb552", "d99a3c", "c98a32")
reachable = {0}
for _ in range(7):
    reachable = {a + b for a in reachable for b in (0, 10, 30, 85, 100)}
assert all(d is None or d in reachable for days in WEEK.values() for d in days)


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
    return pigment(path(lambda k, parent: clone(parent, node(k)), at, p, name, loops), color, opacity)


def disc(p, name, color, x, y, r, opacity=1):
    d = at(clone(p, node(43845)), x - r, y - r)
    d.update(name=name, width=2 * r, height=2 * r)
    return pigment(d, color, opacity)


def face(p, name, x, y, size):
    disc(p, "Backing", "0c1d30", x + size / 2, y + size / 2, size / 2 + 2)
    return copy(p, people[name], x, y, size)


def ring(p, x, y, r, token="Coral"):
    d = box(p, "Ring", x - r, y - r, 2 * r, 2 * r, None, r)
    return edge(d, token, 2)


def button(p, title, x, y, w, primary=False, token=None):
    b = box(p, title, x, y, w, 36, token or ("Coral" if primary else "Raised"), 8)
    if not primary and not token:
        edge(b)
    txt(b, title, 0, 8, w, 5, "On coral" if primary else "Ink", "center")
    return b


def metres(points):
    return f"{points * 10:,} m"


def gem(p, word, x, y, r):
    """Every answer cuts its own gem: the letters decide its corners."""
    disc(p, "Glow", "ffcf70", x, y, r * 1.5, 0.05)
    disc(p, "Glow", "ffcf70", x, y, r * 1.22, 0.08)
    codes = [ord(c) for c in word.lower()]
    n = 6 + len(word) % 4
    outer = []
    for i in range(n):
        reach = r * (0.80 + 0.2 * (codes[i % len(codes)] % 7) / 6)
        a = -pi / 2 + 2 * pi * i / n
        outer.append((x + reach * cos(a), y + reach * sin(a)))
    inner = [(x + (a - x) * 0.5 - r * 0.06, y + (b - y) * 0.5 - r * 0.08) for a, b in outer]
    for i in range(n):
        j = (i + 1) % n
        shade = GOLD[min(5, round(5 * (0.5 - 0.5 * cos(2 * pi * (i + 0.5) / n + 0.7))))]
        paint(p, "Facet", shade, [outer[i], outer[j], inner[j], inner[i]])
    paint(p, "Face", GOLD[0], inner)
    disc(p, "Spark", "ffffff", x - r * 0.32, y - r * 0.42, max(1.5, r * 0.07))


# The bar on top ---------------------------------------------------------------


def bar(s, w, title, sub, current, k, arrows=True, fix=False):
    head = box(s, "Heading", 16, 16, 172, 62, "Rail", 8)
    txt(head, title, 14, 6, 112, 3, "Ink")
    txt(head, sub, 14, 34, 150, 6)
    if arrows:
        txt(head, "‹", 118, 5, 18, 3, "Ink", "center")
        txt(head, "›", 142, 5, 18, 3, "Muted", "center")
    tabs(s, current, k)
    if fix:
        b = box(s, "Fix my dive", 468, 16, 98, 36, "Rail", 8)
        txt(b, "Fix my dive", 0, 8, 98, 5, "Ink", "center")
    b = box(s, "Open Krillion", w - 158, 16, 142, 36, "Rail", 8)
    txt(b, "Open Krillion ↗", 0, 8, 142, 5, "Ink", "center")


def tabs(s, current, k):
    names = (("Depth", 58, None), ("Catch", 58, "catch"), ("Week", 56, "week"), ("Trophies", 78, "trophies"))
    b = edge(box(s, "Views", 204, 16, 256, 36, "Rail", 8))
    x = 3
    for name, w, target in names:
        t = box(b, name, x, 3, w, 30, "Hover" if name == current else None, 6)
        txt(t, name, 0, 5, w, 5, "Ink" if name == current else "Secondary", "center")
        if target and name != current:
            go(t, target + k)
        x += w


# The week -----------------------------------------------------------------------


def swell(w, y, h, phase, height):
    top = [(i * w / 40, y + height * sin(i / 40 * 11 + phase)) for i in range(41)]
    return top + [(w, h), (0, h)]


def sea(p, w, h, surface, scale, rock=True, sky=("7db9cf", "9bc9d3", "b9d9d6", "dadeca", "fbe3bd")):
    """The scale follows the real sea, so the bottom is Challenger Deep."""
    bottom = surface + 10935 * scale
    for i, color in enumerate(sky):
        pigment(box(p, "Sky", 0, i * surface / 5, w, surface / 5 + (8 if i == 4 else 1), None), color)
    disc(p, "Sun", "ffdf9f", w * 0.66, surface - 18, 34)
    water = ("3f9ea6", "2b8597", "1f6b85", "19566f", "15435c", "10324a", "0d2539", "0a1a2b", "081422", "060f1b")
    for i, color in enumerate(water):
        y = surface + (bottom - surface) * i / len(water)
        paint(p, "Water", color, swell(w, y, h, i * 1.7, 4 if i else 2))
    if rock and bottom < h:
        # The sea floor has a trench, and below it is rock.
        line = [(0, bottom - 60), (w * 0.12, bottom - 48), (w * 0.22, bottom - 56), (w * 0.30, bottom - 8)]
        line += [(w * 0.36, bottom), (w * 0.92, bottom), (w, bottom - 22), (w, h), (0, h)]
        paint(p, "Rock", "2a2230", line)
        for i, (a, b) in enumerate(((0.05, 24), (0.2, 44), (0.47, 30), (0.66, 48), (0.83, 26), (0.95, 46))):
            disc(p, "Stone", "3a3040", w * a, bottom + b, 5 + i % 3 * 2)
    return bottom


def week(s, w, h, k, days, sealed=False, strip=True, small=False):
    surface, floor = (112, h) if small else (124, 586 if sealed else 636)
    scale = (330 if small else 378 if sealed else 420) / 10935
    ocean = box(s, "Week", 0, 0, w, floor, None)
    pigment(ocean, "060f1b")
    bottom = sea(ocean, w, floor, surface, scale)
    for depth, name in MARKS[:2]:
        y = surface + depth * scale
        box(ocean, "Depth line", 0, y, w, 1, "Ink")["opacity"] = 0.16
        tag = box(ocean, name, 12, y - 42, 128, 38, None)
        txt(tag, name, 0, 0, 128, 7, "Ink")
        txt(tag, f"{depth:,} m", 0, 17, 128, 7, "Secondary")
    left, right = 136, w - 8
    step = (right - left) / 5
    shown = days - 1 if sealed else days
    for i, (name, points) in enumerate(WEEK.items()):
        x = left + step * (i + 0.5)
        you = name == "Alex"
        if you:
            lane = box(ocean, "Your lane", x - step / 2 + 4, surface + 4, step - 8, floor - surface, "Ink", 10)
            lane["opacity"] = 0.06
        disc(ocean, "Float", "ff766d" if you else "f2f5f6", x, surface - 1, 5)
        total = 0
        for d in range(shown):
            value = points[d]
            if name == "Noah" and d == 3 and days == 4:
                continue
            y = surface + total * 10 * scale
            if value is None:
                disc(ocean, "Missed", "f2f5f6", x, y + 1, 4)
                continue
            total += value
            tall = value * 10 * scale
            pigment(box(ocean, f"{DAYS[d]} · {metres(value)}", x - 4, y + 2, 8, tall - 3, None, 4), "ffcf70" if d == days - 1 else "4fd0e8")
            if you and not small:
                txt(ocean, DAYS[d], x + 10, y + tall / 2 - 8, 34, 7, "Ink")
        y = surface + total * 10 * scale
        if sealed and name in ("Mina", "Owen", "Jules"):
            # Everyone may know who has dived, but not how deep.
            for j in range(3):
                box(ocean, "Sealed", x - 2, y + 3 + j * 8, 4, 4, "Ink", 2)["opacity"] = 0.6
            y += 44
        size = 36 if small else 40
        # The middle of the picture is the exact depth.
        y -= 2 + size / 2
        face(ocean, name, x - size / 2, y + 2, size)
        ring(ocean, x, y + 2 + size / 2, size / 2 + 3, "Coral" if you else "Ink")
        plate = box(ocean, name + " · label", x - 40, y + size + 8, 80, 40, "Rail", 8)
        plate["opacity"] = 0.9
        txt(plate, "You" if you else name, 0, 2, 80, 7, "Coral" if you else "Secondary", "center")
        txt(plate, metres(total), 0, 18, 80, 5, "Ink", "center")
    bar(s, w, "This week", "Monday to Sunday", "Week", k)
    if strip:
        alike(s, 0, floor, w, h - floor, k, sealed)


def alike(s, x, y, w, h, k, sealed=False, small=False):
    """The more you think alike, the more the pictures overlap."""
    p = box(s, "Who thinks like you", x, y, w, h, "Rail")
    box(p, "Divider", 0, 0, w, 1, "Edge")
    if sealed:
        line = edge(box(p, "Today’s dives are sealed", 16, 16, w - 32, 56, "Raised", 8))
        lock(line, 14, 16, 22)
        txt(line, "Today isn’t counted yet", 48, 7, 360, 5, "Ink")
        txt(line, "Add your dive to see how far everyone is now", 48, 29, 400, 6)
        go(button(line, "Add my dive", w - 32 - 132, 10, 120, True), "week" + k)
        y0 = 88
    else:
        y0 = 16
    txt(p, "Who thinks like you", 16, y0, 300, 3, "Ink")
    txt(p, "Same answers as yours this week", w - 316, y0 + 4, 300, 6, align="right")
    top = y0 + 36
    if small:
        cards = [(16 + (i % 2) * (w - 24) / 2, top + (i // 2) * 128, (w - 40) / 2, 116) for i in range(4)]
    else:
        cw = (w - 32 - 36) / 4
        cards = [(16 + i * (cw + 12), top, cw, h - top - 16) for i in range(4)]
    before = {"Owen": (3, "Norway, Tea, Lion")} if sealed else {}
    for (name, count, words), (cx, cy, cw, ch) in zip(ALIKE, cards):
        count, words = before.get(name, (count, words))
        c = edge(box(p, name, cx, cy, cw, ch, "Panel", 8))
        short = ch < 116
        size = 34 if short else 40
        apart = size + 14 - (size * 0.9) * min(count, 7) / 7 if count else size + 18
        start = 14
        copy(c, people["Alex"], start, 12, size)
        face(c, name, start + apart, 12, size)
        txt(c, str(count), cw - 54, 10, 40, 2, "Ink" if count else "Muted", "right")
        ty = 12 + size + 8
        txt(c, name, 14, ty, cw - 28, 5, "Ink")
        txt(c, words, 14, ty + 22, cw - 20, 7, lines=1 if short else 2)
    return p


def lock(p, x, y, size, color="Mint"):
    s = size / 24
    wrap = box(p, "Locked", x, y, size, size, None)
    edge(box(wrap, "Shackle", 7 * s, 3 * s, 10 * s, 13 * s, None, 5 * s), color, 1.8 * s)
    box(wrap, "Body", 4 * s, 11 * s, 16 * s, 11 * s, color, 3 * s)
    return wrap


# The trophy wall -----------------------------------------------------------------


def trophies(s, w, h, k, empty=False):
    wall = box(s, "Trophies", 0, 0, w, h, None)
    pigment(wall, "081422")
    for i, color in enumerate(("0f2c44", "0c2338", "0a1c2f", "091829")):
        paint(wall, "Water", color, swell(w, 40 + i * h * 0.22, h, i * 1.9, 7))
    if empty:
        for dx, dy, r in ((-86, 10, 20), (0, -14, 30), (88, 12, 18)):
            d = disc(wall, "Empty place", "ffcf70", w / 2 + dx, h * 0.38 + dy, r, 0.08)
            edge(d, "Muted", 1.5)
        txt(wall, "Waiting for the first one", 0, h * 0.38 + 58, w, 2, "Ink", "center")
        txt(wall, "When someone gets one in a krillion, it’s kept here with their name.", 40, h * 0.38 + 100, w - 80, 4, align="center")
        bar(s, w, "Trophies", "None yet", "Trophies", k, arrows=False)
        return
    word, prompt, who, dive = TROPHIES[0]
    hero = box(wall, word, 16, 94, w - 32, 164, "Rail", 12)
    hero["opacity"] = 0.96
    edge(hero)
    gem(hero, word, 98, 82, 52)
    txt(hero, "NEWEST", 194, 20, 200, 7, "Muted")
    txt(hero, word, 194, 38, 250, 1, "Ink")
    txt(hero, prompt, 194, 86, 290, 6)
    face(hero, who, 194, 116, 26)
    txt(hero, f"{who} · dive {dive}", 230, 119, 200, 5, "Ink")
    # Who has found how many.
    found = {n: sum(t[2] == n for t in TROPHIES) for n in people}
    fx = w - 32 - 196
    for i, (name, n) in enumerate(sorted(found.items(), key=lambda t: -t[1])):
        fy = 14 + i * 28
        copy(hero, people[name], fx, fy, 22)
        txt(hero, "You" if name == "Alex" else name, fx + 32, fy + 1, 60, 6, "Coral" if name == "Alex" else "Ink")
        for j in range(n):
            x, y = fx + 100 + j * 20, fy + 11
            paint(hero, "Krillion", "ffcf70", [(x, y - 7), (x + 7, y), (x, y + 7), (x - 7, y)])
    cols = 3
    cw, ch, gap = (w - 32 - 2 * 12) / cols, 178, 12
    for i, (word, prompt, who, dive) in enumerate(TROPHIES[1:]):
        x, y = 16 + (i % cols) * (cw + gap), 270 + (i // cols) * (ch + gap)
        if y > h:
            break
        c = edge(box(wall, word, x, y, cw, ch, "Rail", 10))
        gem(c, word, 46, 48, 24)
        face(c, who, cw - 40, 14, 26)
        txt(c, word, 16, 88, cw - 32, 3, "Ink")
        txt(c, prompt, 16, 116, cw - 28, 7, lines=2)
        txt(c, f"{'You' if who == 'Alex' else who} · dive {dive}", 16, 152, cw - 32, 7, "Muted")
    bar(s, w, "Trophies", f"{len(TROPHIES)} since dive {TROPHIES[-1][3]}", "Trophies", k, arrows=False)


# Sunday's recap --------------------------------------------------------------------


def recap(c):
    w = c["width"]
    for child in kids(c):
        drop(c, child)
    c["height"] = 266
    art = box(c, "The week", 1, 1, w - 2, 176, None, 11)
    scale = 118 / 19250
    pigment(art, "2a2230")
    bottom = sea(art, w - 2, 176, 22, scale, sky=("33436b", "4b5480", "7a6a8c", "b98487", "e8a583"))
    y = 22 + 12262 * scale
    box(art, "Depth line", 0, y, w, 1, "Ink")["opacity"] = 0.25
    txt(art, "Deepest hole ever drilled", 12, y + 2, 170, 7, "Ink")
    txt(art, "Challenger Deep", 12, bottom - 19, 130, 7, "Ink")
    for i, (name, points) in enumerate(WEEK.items()):
        x = 196 + i * 70
        total = 0
        for value in points:
            if value is None:
                continue
            tall = value * 10 * scale
            pigment(box(art, "Day", x - 2.5, 22 + total * 10 * scale + 1, 5, tall - 1.5, None, 2.5), "4fd0e8")
            total += value
        cy = 22 + total * 10 * scale
        face(art, name, x - 13, cy - 13, 26)
        ring(art, x, cy, 15, "Coral" if name == "Alex" else "Ink")
    sums = {n: sum(d or 0 for d in days) for n, days in WEEK.items()}
    best, second = sorted(sums, key=sums.get)[::-1][:2]
    assert best == "Jules" and sums[best] == 1925, sums
    txt(c, f"{best} won the week", 16, 188, w - 32, 3, "Ink")
    txt(c, f"{metres(sums[best])} in seven dives, {metres(sums[best] - sums[second])} ahead of {second}.", 16, 220, w - 150)
    go(button(c, "See the week", w - 128, 214, 112), "week")


# Pages -----------------------------------------------------------------------------


def scene(s, key, title, x, y, source):
    f = frames[key] = clone(s, node(source))
    f["name"] = title
    at(f, x, y)
    pane = next((c for c in kids(f) if c["name"] == "Krillion"), None)
    for parent in (pane, f):
        for child in kids(parent) if parent else ():
            if child["name"] in ("Shade", "Add your dive"):
                drop(parent, child)
    return f, pane


def stage(pane):
    old = next(c for c in kids(pane) if c["name"] in ("Catch", "Depth view"))
    w, h = old["width"], old["height"]
    drop(pane, old)
    return box(pane, "App", 0, 60, w, h, "Rail"), w, h


def section(title, w, h):
    s = clone(page, node(8816), True)
    s.update(name="→ " + title + " · #246", width=w, height=h)
    sections.append(s)
    return s


desk = section("Chat and voice · Krillion looks back", 48 + 1488 * 3, 48 + 948 * 2)
spots = [(48 + 1488 * i, 48 + 948 * j) for j in range(2) for i in range(3)]
_, pane = scene(desk, "catch", "The catch, with two more views · desktop", *spots[0], CATCH)
s = next(c for c in kids(pane) if c["name"] == "Catch")
drop(s, part(s, "Depth and Catch"))
tabs(s, "Catch", "")
b = box(s, "Fix my dive", 468, 16, 98, 36, "Rail", 8)
txt(b, "Fix my dive", 0, 8, 98, 5, "Ink", "center")
_, pane = scene(desk, "week", "The week on Thursday · desktop", *spots[1], CATCH)
s, w, h = stage(pane)
week(s, w, h, "", 4)
_, pane = scene(desk, "sealed", "The week before you dive · desktop", *spots[2], SEALED)
s, w, h = stage(pane)
week(s, w, h, "", 4, sealed=True)
_, pane = scene(desk, "trophies", "Trophies · desktop", *spots[3], CATCH)
s, w, h = stage(pane)
trophies(s, w, h, "")
_, pane = scene(desk, "empty", "No trophies yet · desktop", *spots[4], CATCH)
s, w, h = stage(pane)
trophies(s, w, h, "", empty=True)
f, _ = scene(desk, "sunday", "Sunday · Recap in general · desktop", *spots[5], RECAP)
recap(next(n for n in walk(f) if n["name"] == "Krillion · Recap"))
for n in walk(f):
    if n.get("characters") == "Two krillions in one day! See you all tomorrow.":
        n["characters"] = n["name"] = "Beaten by a wryneck. See you all tomorrow."
    if n.get("characters") == "Just got my dive in. Round six!":
        n["characters"] = n["name"] = "Just got my last dive in!"

small = section("Chat and voice · Krillion looks back on compact screens", 48 + 808 * 3, 696)
spots = [(48 + 808 * i, 48) for i in range(3)]
_, pane = scene(small, "week-c", "The week · compact", *spots[0], CATCH_COMPACT)
s, w, h = stage(pane)
week(s, w, h, "-c", 4, strip=False, small=True)
_, pane = scene(small, "alike-c", "The week, scrolled down · compact", *spots[1], CATCH_COMPACT)
s, w, h = stage(pane)
week(s, w, h, "-c", 4, strip=False, small=True)
alike(s, 0, h - 318, w, 318, "-c", small=True)
_, pane = scene(small, "trophies-c", "Trophies · compact", *spots[2], CATCH_COMPACT)
s, w, h = stage(pane)
trophies(s, w, h, "-c")

plans = section("Interaction plan · Krillion looks back", 1536, 936)
plan = frames["plan"] = box(plans, "Looking back at earlier dives", 48, 48, 1440, 840, "Canvas")
txt(plan, "INTERACTION PLAN     /     KRILLION LOOKS BACK     /     DRAFT", 52, 40, 840, 7, "Mint")
txt(plan, "Looking back at earlier dives", 52, 80, 940, 1, "Ink")
for i, (title, body, key) in enumerate(
    (
        (
            "Only what has opened",
            "An app can look back at earlier rounds, but only at what each member may see. Until you’ve dived, today isn’t in the week, trophies or look-alikes. You only see who has dived.",
            "sealed",
        ),
        (
            "The week is one long dive",
            "Each day continues where the last one ended, on the scale of the real sea. Today is gold. A missed day adds nothing. A tie has two winners.",
            "week",
        ),
        (
            "Every answer cuts its own gem",
            "The letters decide the shape, so the same word always gives the same gem. Anyone can open a trophy to see that day’s dive.",
            "trophies",
        ),
        (
            "The closer, the more alike",
            "Pictures move together for every answer you share. Capitals, spaces and accents don’t matter. You only see how others compare with you.",
            "week",
        ),
        (
            "Sunday’s recap is the week",
            "It replaces that day’s recap, so there is still only one post a day. Like the others it comes when everyone’s in, or when the day closes.",
            "sunday",
        ),
        (
            "A fix counts everywhere",
            "When someone corrects a dive, the week, the trophies and the look-alikes follow. Nothing is saved twice, so they can’t disagree.",
            "catch",
        ),
    )
):
    x, y = 52 + 680 * (i % 2), 162 + 150 * (i // 2)
    box(plan, "Divider", x, y, 630, 1, "Edge")
    txt(plan, title, x, y + 16, 480, 3, "Ink")
    go(txt(plan, "See scene ↗", x + 479, y + 19, 149, 5, "Mint", "right"), key)
    txt(plan, body, x, y + 50, 620, 4, "Secondary", lines=3)
box(plan, "Divider", 52, 624, 1310, 1, "Edge")
txt(plan, "To decide", 52, 642, 480, 3, "Ink")
for i, question in enumerate(
    (
        "When does a week start? Drawn: on Monday.",
        "Does every day count? Drawn: yes, and a missed day adds nothing.",
        "Two posts on Sunday? Drawn: no, the week replaces the day.",
        "Who sees look-alikes? Drawn: you only see your own.",
    )
):
    x, y = 52 + 680 * (i % 2), 684 + 40 * (i // 2)
    txt(plan, "?", x, y, 20, 4, "Coral")
    txt(plan, question, x + 24, y, 630, 4, "Ink")

y = 0
for s in sections:
    at(s, 0, y)
    y += s["height"] + 150
for src, target, key in actions:
    if target in frames:
        link(src, frames[target], key)
for chain in (("catch", "week", "sealed", "trophies", "empty", "sunday"), ("week-c", "alike-c", "trophies-c")):
    for a, b in zip(chain, chain[1:]):
        link(frames[a], frames[b], "ArrowRight")
        link(frames[b], frames[a], "ArrowLeft")
for name, key in (("Krillion looks back", "catch"), ("Krillion looks back · compact", "week-c")):
    page["flows"].append({"name": name, "start": frames[key]["id"], "description": frames[key]["name"]})
assert all(
    str(a["dest"]) in nodes
    for f in frames.values()
    for n in walk(f)
    for e in n.get("interactions", [])
    for a in e["actions"]
)
for key, f in frames.items():
    print(f["id"], key)
save()
