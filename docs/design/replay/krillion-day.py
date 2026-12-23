"""Draft a day of Krillion in Sideband on its own page. Run with python3 -B.

An app for one daily game, listed under Apps. It has a depth view in the middle
and an Answers panel that stays sealed until the reader has added a result. The prompts, scoring and
Alex's dive follow real screenshots of dive 160. Everyone else is a sample, and
so is a krillion being worth 100 points.
"""

from math import sin
from random import Random

from voice_figcraft import (
    box,
    clone,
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

page = new_page("Drafts · Krillion day (#246)")
sections, frames, actions = [], {}, []
people = {"Mina": 290284, "Owen": 290339, "Jules": 290275, "Alex": 290442, "Noah": 247777}
DIVE = "Dive 160"
PROMPTS = (
    "Name a dessert with a one-word name",
    "Name a fictional couple",
    "Name a publicly traded company",
    "Name a living bird smaller than a chicken",
    "Name a TV show where the main character is a teenager",
    "Name something that has layers",
    "Name one of the world’s 100 most populous cities",
)
# The answer and points for each round. A round without an answer scores 0.
catches = {
    "Mina": (("Pavlova", 30), ("Shrek and Fiona", 30), ("Adyen", 85), ("Robin", 30))
    + (("Skam", 85), ("Onion", 10), ("Lagos", 30)),
    "Owen": (("Brownie", 10), ("Jason and Lucia", 30), ("Apple", 10), ("Sparrow", 30))
    + (("Euphoria", 30), ("Lasagna", 10), ("Tokyo", 10)),
    "Jules": (("Clafoutis", 85), ("Wall-E and Eve", 30), ("Nel", 85), ("Wryneck", 100))
    + (("Daria", 30), ("Sediment", 85), ("Dhaka", 30)),
    "Alex": ((None, 0), ("Jason and Lucia", 30), ("Zaptec", 85), ("Sparrow", 30))
    + (("Hannah Montana", 10), ("Lasagna", 10), ("Tokyo", 10)),
    "Noah": (("Tiramisu", 10), ("Ross and Rachel", 30), ("Spotify", 30), ("Wren", 30))
    + (("Heartstopper", 30), ("Plywood", 100), ("Delhi", 10)),
}
scores = {name: sum(points for _, points in rounds) for name, rounds in catches.items()}
assert scores["Alex"] == 175
today = {"name": DIVE, "catches": catches, "scores": scores, "closed": False}
# The day before, which Alex missed. Only the points matter for the depth view.
missed = {
    name: tuple((("Quokka" if name == "Noah" and i == 1 else f"Answer {i + 1}"), n) for i, n in enumerate(points))
    for name, points in {
        "Mina": (10, 30, 30, 10, 30, 30, 30),
        "Owen": (85, 30, 10, 85, 10, 30, 30),
        "Jules": (30, 30, 10, 30, 85, 30, 10),
        "Alex": (0,) * 7,
        "Noah": (30, 85, 30, 30, 85, 30, 85),
    }.items()
}
yesterday = {
    "name": "Dive 159",
    "catches": missed,
    "scores": {name: sum(n for _, n in rounds) for name, rounds in missed.items()},
    "closed": True,
}
# The sea floor sits just below the deepest dive, so small groups stay readable.
FLOOR = 500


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


def pigment(item, color, opacity=1):
    item.pop("bound", None)
    rgba = dict(zip("rgb", (int(color[i : i + 2], 16) / 255 for i in (0, 2, 4))), a=1)
    item["fills"] = [
        {"type": "solid", "visible": True, "opacity": opacity, "blend": "normal", "color": rgba}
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


def face(p, who, x, y, surface):
    """A small avatar that overlaps its neighbour with a gap between them."""
    box(p, "Gap", x - 2, y - 2, 26, 26, surface, 13)
    return copy(p, people[who], x, y, 22)


def button(p, title, x, y, w, primary=False, h=36):
    b = box(p, title, x, y, w, h, "Coral" if primary else "Raised", 8)
    if not primary:
        edge(b)
    txt(b, title, 0, (h - 20) / 2, w, 5, "On coral" if primary else "Ink", "center")
    return b


def lock(p, x, y, size, color="Secondary", open_=False):
    s = size / 24
    wrap = box(p, "Unlocked" if open_ else "Locked", x, y, size, size, None)
    shackle = box(wrap, "Shackle", (11 if open_ else 7) * s, 3 * s, 10 * s, 13 * s, None, 5 * s)
    edge(shackle, color, 1.8 * s)
    box(wrap, "Body", 4 * s, 11 * s, 16 * s, 11 * s, color, 3 * s)
    return wrap


# Depth view ---------------------------------------------------------------


def mix(a, b, t):
    return "".join(
        f"{round(int(a[i : i + 2], 16) * (1 - t) + int(b[i : i + 2], 16) * t):02x}"
        for i in (0, 2, 4)
    )


def ramp(stops, t):
    t = min(max(t, 0), 0.9999) * (len(stops) - 1)
    return mix(stops[int(t)], stops[int(t) + 1], t % 1)


def swell(w, y, bottom, phase, height):
    n = max(24, round(w / 14))
    top = [
        (w * i / n, y + height * sin(i * w / n / 58 + phase) + height * 0.5 * sin(i * w / n / 23))
        for i in range(n + 1)
    ]
    return top + [(w, bottom), (0, bottom)]


WATER = ("3f9ea6", "277f93", "1b607d", "174866", "12324d", "0d2238", "0a1828")


def ocean(p, w, h, surface, seed=214, evening=False):
    """Layered paper sea, in the same flat style as the server's artwork."""
    rng = Random(seed)
    sky = ("26304f", "7a5673", "e68b78") if evening else ("7db9cf", "b9d9d6", "fbe3bd")
    for i in range(9):
        paint(p, "Sky", ramp(sky, i / 8), rect(0, surface * i / 9, w, surface / 9 + 12))
    disc(p, "Sun", "ffdf9f", w * 0.61, surface * (0.9 if evening else 0.6), surface * 0.23)
    paint(
        p,
        "Islands",
        "594770" if evening else "6f9fae",
        [(0, surface * 0.8), (w * 0.09, surface * 0.62), (w * 0.2, surface * 0.86)]
        + [(w * 0.3, surface * 0.78), (w * 0.42, surface + 6), (0, surface + 6)],
    )
    layers = 15 if h > 300 else 7
    for i in range(layers):
        y = surface + (h - surface) * i / layers
        paint(p, "Water", ramp(WATER, i / layers), swell(w, y, h, i * 1.7, 2.5 if i == 0 else 5))
    if h > 300:
        for x, spread in ((0.16, 60), (0.44, 96), (0.71, 70)):
            paint(
                p,
                "Light",
                "d8fff2",
                [
                    (w * x, surface + 5),
                    (w * x + 26, surface + 5),
                    (w * x + 26 - spread, surface + (h - surface) * 0.52),
                    (w * x - 40 - spread, surface + (h - surface) * 0.52),
                ],
                opacity=0.06,
            )
    floor = h * 0.055
    paint(p, "Far reef", "0e2236", swell(w, h - floor * 1.7, h, 2, floor * 0.42))
    paint(p, "Sea floor", "081320", swell(w, h - floor, h, 0.6, floor * 0.25))
    if h > 300:
        for _ in range(9):
            x, top = rng.uniform(12, w - 12), rng.uniform(38, 96)
            stem = [(x + 5 * sin(j / 1.7), h - 18 - top * j / 7) for j in range(8)]
            paint(
                p,
                "Kelp",
                "123a42",
                stem + [(a + 3.5 * (1 - j / 8), b) for j, (a, b) in reversed(list(enumerate(stem)))],
            )
        for _ in range(26):
            x, y = rng.uniform(20, w - 20), rng.uniform(surface + (h - surface) * 0.68, h - 60)
            s = rng.uniform(0.7, 1.25)
            body = [(0, 2), (4, 0), (9, 1), (13, 5), (12, 8), (10, 5), (5, 4)]
            paint(p, "Krill", "f29a86", [(x + a * s, y + b * s) for a, b in body], opacity=0.45)
        for _ in range(16):
            x, y = rng.uniform(20, w - 20), rng.uniform(surface + 30, h - 100)
            disc(p, "Bubble", "d8fff2", x, y, rng.uniform(1, 2.8), 0.22)


TIERS = {10: "c4d2dc", 30: "4fd0e8", 85: "b79bff", 100: "ffcf70"}


def gem(p, x, y, r, glow=False):
    if glow:
        disc(p, "Glow", TIERS[100], x, y, r * 2, 0.25)
    return paint(p, "Krillion", TIERS[100], [(x, y - r), (x + r, y), (x, y + r), (x - r, y)])


def rope(p, x, name, depth, width, dive=today):
    """One stretch for each round. Its length is the points that round scored."""
    total = 0
    for i, (answer, points) in enumerate(dive["catches"][name]):
        if not points:
            continue
        top, bottom = depth(total), depth(total + points)
        total += points
        stretch = box(
            p, f"Round {i + 1} · {answer}", x - width / 2, top + 1, width, bottom - top - 2, None, width / 2
        )
        pigment(stretch, TIERS[points])
        if points == 100:
            gem(p, x, (top + bottom) / 2, width * 1.5, True)


def ring(p, x, y, r, token):
    return edge(box(p, "Ring", x - r, y - r, 2 * r, 2 * r, None, r), token, 2)


def plate(p, x, y, w, name, detail, you, depth=None):
    h = 56 if depth else 40
    b = box(p, name + " · label", x - w / 2, y, w, h, "Rail", 8)
    b["opacity"] = 0.88
    txt(b, name, 0, 2, w, 7, "Coral" if you else "Secondary", "center")
    txt(b, detail, 0, 18, w, 5, "Ink", "center")
    if depth:
        txt(b, depth, 0, 36, w, 7, "Secondary", "center")
    return b


def views(p, x, y, w, catch, linked=True):
    """Switches the middle of the room between the dive and its answers."""
    t = edge(box(p, "Depth and Catch", x, y, w, 36, "Rail", 8))
    half = w / 2 - 3
    for i, (name, on) in enumerate((("Depth", not catch), ("Catch", catch))):
        b = box(t, name + (" · selected" if on else ""), 3 + i * half, 3, half, 30, "Hover" if on else None, 6)
        txt(b, name, 0, 5, half, 5, "Ink" if on else "Secondary", "center")
        if not on and linked:
            go(b, "catch" if name == "Catch" else "open")
    return t


def heading(p, done, dive=today):
    """Names the dive and steps back to earlier ones, which are open to everyone."""
    head = box(p, "Dive heading", 16, 16, 172, 62, "Rail", 12)
    txt(head, dive["name"], 14, 6, 94, 3, "Ink")
    count = f"Closed · {len(done)} of 5 dived" if dive["closed"] else f"{len(done)} of 5 have dived"
    txt(head, count, 14, 34, 150, 6, "Secondary")
    back = txt(head, "‹", 112, 5, 24, 3, "Ink", "center")
    ahead = txt(head, "›", 138, 5, 24, 3, "Ink" if dive["closed"] else "Muted", "center")
    back["name"], ahead["name"] = "Previous dive", "Next dive"
    if dive["closed"]:
        go(ahead, "morning")
    else:
        go(back, "yesterday")
    return head


def stage(p, y, w, h, done, revealed, add="add", dive=today):
    """done lists who has dived. Before the reader dives, no depth is drawn."""
    s = box(p, "Depth view", 0, y, w, h, "Rail")
    narrow = w < 500
    surface = 196 if h > 700 else 148
    ocean(s, w, h, surface)
    size = 36 if narrow else 48
    # The avatar hangs below the end of its line, so leave room for it.
    floor = h - (118 if h > 700 else 100)
    depth = lambda score: surface + 14 + (floor - surface - 14) * score / FLOOR
    heading(s, done, dive)["opacity"] = 0.9
    if not narrow and revealed:
        toggle = views(s, 204, 16, 172, False, not dive["closed"])
        if h < 700:
            go(kids(toggle)[1], "catch-c")
        play = box(s, "Open Krillion", w - 158, 16, 142, 36, "Rail", 8)
        play["opacity"] = 0.9
        txt(play, "Open Krillion ↗", 0, 8, 142, 5, "Ink", "center")
    left = 26 if narrow else 78
    step = (w - left - (20 if narrow else 48)) / 5
    if revealed and not narrow:
        for mark in (0, 100, 200, 300, 400):
            py = depth(mark)
            box(s, "Depth line", 70, py, w - 70, 1, "Ink")["opacity"] = 0.09
            txt(s, f"{mark * 10:,} m", 8, py - 9, 54, 7, "Secondary", "right")
    for i, (name, score) in enumerate(dive["scores"].items()):
        x = left + step * (i + 0.5)
        you = name == "Alex"
        title = "You" if you else name
        if revealed and name in done:
            end = depth(score)
            if you:
                lane = box(s, "Your lane", x - step / 2 + 5, surface + 8, step - 10, h, "Ink", 10)
                lane["opacity"] = 0.07
            box(s, "Line", x - 0.75, surface - 4, 1.5, end - surface + 6, "Ink")["opacity"] = 0.5
            box(s, "Float", x - 7, surface - 8, 14, 9, "Coral" if you else "Ink", 4)
            rope(s, x, name, depth, 5 if h < 700 else 7, dive)
            middle = end + size / 2 + 4
            copy(s, people[name], x - size / 2, middle - size / 2, size)
            ring(s, x, middle, size / 2 + 3, "Coral" if you else "Ink")
            if h > 700:
                plate(s, x, middle + size / 2 + 8, 74, title, str(score), you, f"{score * 10:,} m")
            else:
                plate(s, x, middle + size / 2 + 6, 56 if narrow else 74, title, str(score), you)
            continue
        waiting = name not in done
        if not waiting:
            # A line that disappears. The server has not sent where it ends.
            box(s, "Line", x - 0.75, surface, 1.5, 190, "Ink")["opacity"] = 0.45
        if waiting:
            disc(s, "Backing", "16232e", x, surface - 6, size / 2)
        a = copy(s, people[name], x - size / 2, surface - size / 2 - 6, size)
        if waiting and not you:
            a["opacity"] = 0.6
        if you:
            ring(s, x, surface - 6, size / 2 + 4, "Coral")
        note = ("Missed" if dive["closed"] else "Not yet") if waiting else "Dived"
        plate(s, x, surface + size / 2 + 4, 62 if narrow else 78, title, note, you)
    if revealed:
        if narrow:
            return s
        key = box(s, "Key", 16, h - 40, 314, 28, "Rail", 8)
        key["opacity"] = 0.88
        for i, (points, color) in enumerate(TIERS.items()):
            kx = 14 + i * 46
            if points == 100:
                gem(key, kx + 3, 14, 6)
                txt(key, "Krillion", kx + 14, 5, 60, 7)
            else:
                pigment(box(key, str(points), kx, 7, 5, 14, None, 2.5), color)
                txt(key, str(points), kx + 11, 5, 30, 7)
        txt(key, "Longer = rarer", 220, 5, 88, 7, "Muted")
        return s
    # Murk covers everything below the surface until the reader has dived.
    top = surface + (96 if h > 700 else 72)
    for i in range(7):
        paint(
            s,
            "Murk",
            "0a1828",
            swell(w, top + i * (20 if h > 700 else 11), h, i * 2.1, 6),
            opacity=0.42,
        )
    cy = top + (178 if h > 700 else 94)
    txt(s, "Three friends are already down there", 0, cy, w, 2 if h > 700 else 3, "Ink", "center")
    txt(
        s,
        "Add your dive to see how deep they went and open today’s answers.",
        0,
        cy + (42 if h > 700 else 32),
        w,
        4 if h > 700 else 6,
        "Secondary",
        "center",
    )
    by = cy + (92 if h > 700 else 66)
    button(s, "Play today’s dive ↗", w / 2 - 178, by, 172, True)
    go(button(s, "Add my dive", w / 2 + 6, by, 172), add)
    return s


# Answers panel ------------------------------------------------------------


def say(p, y, who, time, body, about=None, dive=today):
    copy(p, people[who], 16, y, 34)
    txt(p, who, 60, y - 2, 60, 5, "Ink")
    txt(p, time, 110, y - 1, 60, 7, "Muted")
    y += 21
    if about:
        # Replying from the Catch keeps the answer with the message.
        owner, i = about
        answer, points = dive["catches"][owner][i]
        chip = edge(box(p, f"Round {i + 1} · {answer}", 60, y + 3, 298, 44, "Raised", 8))
        face(chip, owner, 10, 11, "Raised")
        txt(chip, f"Round {i + 1}", 42, 4, 200, 7, "Secondary")
        txt(chip, answer, 42, 20, 200, 5, "Ink")
        pigment(txt(chip, str(points), 250, 12, 36, 5, "Ink", "right"), TIERS[points])
        y += 53
    txt(p, body, 60, y, p["width"] - 76, 4, "Ink")
    return y + 24


def answers(p, x, h, sealed, compact=False, dive=today):
    w = 386
    panel = box(p, "Answers", x, 0, w, h, "Panel")
    box(panel, "Divider", 0, 0, 1, h, "Edge")
    tabs = edge(box(panel, "Chat and answers", 16, 11, 290, 38, "Canvas", 8))
    chat = box(tabs, "Chat", 3, 3, 141, 32, None, 6)
    txt(chat, "Chat", 0, 6, 141, 5, "Secondary", "center")
    now = box(tabs, "Answers · selected", 146, 3, 141, 32, "Hover", 6)
    lock(now, 26, 8, 16, "Ink" if sealed else "Mint", not sealed)
    txt(now, "Answers", 49, 6, 80, 5, "Ink")
    copy(panel, 247720, w - 48, 12, 36)
    box(panel, "Divider", 0, 59, w, 1, "Edge")
    field = edge(box(panel, "Composer", 12, h - 66, w - 24, 52, "Canvas", 12))
    if sealed:
        for i, (a, b) in enumerate(((96, 212), (70, 262), (110, 178))):
            sy = 88 + i * 74
            for shape in (
                box(panel, "Placeholder", 16, sy, 34, 34, "Raised", 17),
                box(panel, "Placeholder", 60, sy + 2, a, 10, "Raised", 5),
                box(panel, "Placeholder", 60, sy + 22, b, 12, "Raised", 6),
            ):
                shape["opacity"] = 0.75 - i * 0.2
        mid = 330 if not compact else 296
        badge = edge(box(panel, "Sealed", w / 2 - 30, mid, 60, 60, "Raised", 30))
        lock(badge, 17, 16, 26, "Ink")
        txt(panel, "Answers are sealed", 24, mid + 76, w - 48, 3, "Ink", "center")
        txt(
            panel,
            "Mina, Owen and Jules are comparing answers. Add your dive to read along.",
            44,
            mid + 108,
            w - 88,
            6,
            "Secondary",
            "center",
            2,
        )
        txt(field, "Add your dive to reply", 16, 16, 300, 6, "Muted")
        return panel
    note = box(panel, "Who can read this", 12, 70, w - 24, 44, "Voice tint", 8)
    y = 134
    if dive["closed"]:
        txt(note, "This dive has closed. Everyone can read it.", 14, 12, 334, 6, "Ink")
        y = say(panel, y, "Noah", "09:02", "85 for a quokka!", ("Noah", 1), dive) + 22
        y = say(panel, y, "Owen", "09:20", "Of course you know what a quokka is.") + 22
        y = say(panel, y, "Jules", "17:45", "Best dive you’ve had, Noah.") + 22
    else:
        for i, who in enumerate(("Mina", "Owen", "Jules", "Alex")):
            face(note, who, 10 + i * 17, 11, "Voice tint")
        txt(note, "Only the four who have dived", 94, 12, 256, 6, "Ink")
    if not compact and not dive["closed"]:
        y = say(panel, y, "Mina", "08:14", "85 for Skam. I’ll take it.", ("Mina", 4)) + 22
        y = say(panel, y, "Owen", "08:42", "I said Apple. We don’t talk about it.") + 22
    if not dive["closed"]:
        y = say(panel, y, "Jules", "11:07", "There it is! One in a krillion.", ("Jules", 3)) + 22
        y = say(panel, y, "Mina", "11:09", "What even is a wryneck?") + 22
        say(panel, y, "Alex", "12:33", "This one saved my whole dive.", ("Alex", 2))
    txt(field, "Reply about " + dive["name"].lower(), 48, 16, 240, 6, "Muted")
    copy(field, 650231, 4, 8, 36)
    copy(field, 650239, w - 24 - 84, 8, 36)
    copy(field, 650245, w - 24 - 42, 8, 36)
    return panel


# Catch view ---------------------------------------------------------------


def catch(p, y, w, h, done):
    """Every answer by round, in the same lanes as the depth view."""
    s = box(p, "Catch", 0, y, w, h, "Rail")
    pigment(s, "0c1d30")
    for i in range(6):
        cy = h * (0.2 + i * 0.15)
        paint(s, "Water", ramp(("10273d", "0d2136", "0a1828"), i / 5), swell(w, cy, h, i * 1.9, 6))
    heading(s, done)
    toggle = views(s, 204, 16, 172, True)
    if h < 700:
        go(kids(toggle)[0], "open-c")
    play = box(s, "Open Krillion", w - 158, 16, 142, 36, "Rail", 8)
    txt(play, "Open Krillion ↗", 0, 8, 142, 5, "Ink", "center")
    left = 16
    step = (w - 32) / 5
    top, tall = 174, 93
    mine = left + step * 3
    lane = box(s, "Your lane", mine + 3, 88, step - 6, h - 88, "Ink", 10)
    lane["opacity"] = 0.06
    for i, name in enumerate(catches):
        x = left + step * (i + 0.5)
        you, dived = name == "Alex", name in done
        a = copy(s, people[name], x - 18, 94, 36)
        if you:
            ring(s, x, 112, 21, "Coral")
        if not dived:
            a["opacity"] = 0.6
        text = f"{'You' if you else name} · {scores[name]}" if dived else name
        txt(s, text, x - step / 2, 137, step, 5, "Ink" if dived else "Secondary", "center")
    for i, prompt in enumerate(PROMPTS):
        ry = top + i * tall
        if ry > h:
            break
        box(s, "Divider", 16, ry, w - 32, 1, "Ink")["opacity"] = 0.12
        txt(s, str(i + 1), 24, ry + 9, 16, 6, "Muted")
        txt(s, prompt, 42, ry + 9, w - 70, 6, "Secondary")
        for j, name in enumerate(catches):
            x = left + step * j
            if name not in done:
                if i == 0:
                    txt(s, "Not yet", x, ry + 38, step, 6, "Muted", "center")
                continue
            answer, points = catches[name][i]
            if not answer:
                txt(s, "No answer", x, ry + 38, step, 6, "Muted", "center")
                txt(s, "0", x, ry + 60, step, 7, "Muted", "center")
                continue
            same = name != "Alex" and answer == catches["Alex"][i][0]
            if same:
                pill = edge(box(s, "Same as you", x + 4, ry + 32, step - 8, 52, "Voice tint", 8))
                pill["opacity"] = 0.9
            txt(s, answer, x, ry + 38, step, 5, "Ink", "center")
            score = txt(s, f"{points} · Same as you" if same else str(points), x, ry + 60, step, 7, "Ink", "center")
            pigment(score, TIERS[points])
            if points == 100:
                gem(s, x + step / 2 - 20, ry + 69, 5)
    return s


# Workspace shell ----------------------------------------------------------


def app_icon(p, x, y, size):
    k = size / 38
    icon = box(p, "Krillion icon", x, y, size, size, None, 10 * k)
    pigment(icon, "174866")
    krill = [(8, 14), (18, 8), (28, 13), (31, 23), (25, 30), (26, 22), (18, 17)]
    paint(icon, "Krill", "ff9d88", [(a * k, b * k) for a, b in krill])
    disc(icon, "Eye", "ffffff", 14 * k, 14 * k, 1.6 * k)
    return icon


def channels(f, done, selected):
    side = clone(f, node(650371), True)
    for child in kids(node(650371)):
        if child["name"] == "Account and voice":
            clone(side, node(247569))
        elif child["name"] == "Night Shift · Channels":
            menu = clone(side, child, True)
            for item in kids(child):
                if item["name"] == "Scrollable channels":
                    rows = clone(menu, item, True)
                    rows["height"] = 764
                else:
                    clone(menu, item)
        else:
            clone(side, child)
    for key, y in (
        (650413, 8),
        (650418, 46),
        (650424, 94),
        (650425, 108),
        (650426, 134),
        (650433, 170),
        (650460, 206),
        (650467, 238),
        (650474, 274),
        (650480, 310),
        (650487, 342),
    ):
        row = clone(rows, node(key))
        at(row, row["transform"][4], y)
        if key == 650433:
            for child in kids(row):
                if child["name"] == "2":
                    row["children"].remove(child["id"])
                    del nodes[str(child["id"])]
                elif child["name"] == "Green Room":
                    ink(child, "Secondary")
        if key == 650433 or (key == 650426 and selected != "general"):
            row.pop("fills", None)
            row.get("bound", {}).pop("fill", None)
            if key == 650426:
                ink(part(row, "general"), "Secondary")
    # Every app has its place here, below the channels.
    at(clone(rows, node(650424)), 16, 390)
    apps = at(clone(rows, node(650425)), 18, 404)
    apps.update(name="APPS", characters="APPS")
    row = clone(rows, node(650467), True)
    row["name"] = "Krillion"
    at(row, 8, 430)
    app_icon(row, 12, 6, 20)
    name = clone(row, node(650473))
    name.update(name="Krillion", characters="Krillion")
    if selected == "krillion":
        ink(row, "Hover")
        ink(name, "Ink")
    # The line below says what is happening inside, as a voice room lists its people.
    live = box(rows, "Krillion · today", 22, 464, 226, 30, None)
    for i, who in enumerate(done):
        face(live, who, 8 + i * 15, 4, "Panel")
    everyone = len(done) == 5
    txt(
        live,
        "Everyone’s in" if everyone else f"{len(done)} of 5 dived",
        18 + len(done) * 15 + 8,
        5,
        120,
        6,
        "Mint" if everyone else "Secondary",
    )
    return side


def header(p, w, compact, panel=True):
    ref = node(650590 if compact else 650199)
    h = clone(p, ref, True)
    h["width"] = w
    ink(h, "Canvas")
    for child in kids(ref):
        if child["name"] == "Channels":
            clone(h, child)
    app_icon(h, 54 if compact else 18, 19, 24)
    txt(h, "Krillion", 86 if compact else 50, 17, 166, 3, "Ink")
    box(h, "Divider", 0, 59, w, 1, "Edge")
    keys = {"settings": 650613, "members": 650602, "search": 650608}
    if compact and panel and w < 500:
        keys = {}
    for i, key in enumerate(keys.values()):
        copy(h, key, w - 50 - i * 44, 11, 38)
    if keys:
        chat = box(h, "Chat and answers", w - 50 - 3 * 44, 11, 38, 38, "Voice tint" if panel else None, 8)
        icon = copy(chat, 650419, 9, 9, 20)
        if not panel:
            for line in kids(icon):
                ink(line, "Secondary", "stroke")
            go(chat, "answers-c")
    return h


def desktop(s, key, title, x, y, done, revealed, sealed, caught=False):
    f = frames[key] = box(s, title, x, y, 1440, 900, "Canvas")
    pane = box(f, "Krillion", 322, 0, 732, 900, "Canvas")
    header(pane, 732, False)
    if caught:
        catch(pane, 60, 732, 840, done)
    else:
        stage(pane, 60, 732, 840, done, revealed)
    answers(f, 1054, 900, sealed)
    channels(f, done, "krillion")
    return f, pane


def small(s, key, title, x, y, done, revealed, sealed=None, caught=False):
    f = frames[key] = box(s, title, x, y, 760, 600, "Canvas")
    w = 760 if sealed is None else 374
    pane = box(f, "Krillion", 0, 0, w, 600, "Canvas")
    header(pane, w, True, sealed is not None)
    if caught:
        catch(pane, 60, w, 540, done)
    else:
        stage(pane, 60, w, 540, done, revealed, "add-c")
    if sealed is not None:
        shown = answers(f, 374, 600, sealed, True)
        go(kids(shown)[2], "open-c")
    return f


def thumb(p, x, y, title, log):
    """A small stand-in for a pasted Krillion screenshot."""
    t = edge(box(p, title, x, y, 126, 84, "Canvas", 8))
    pigment(box(t, "Picture", 1, 1, 124, 82, None, 7), "14242f")
    if log:
        for i, (_, points) in enumerate(catches["Alex"]):
            box(t, "Answer", 12, 9 + i * 10, 26 + (i * 17) % 30, 3, "Ink", 1)["opacity"] = 0.7
            if points:
                pigment(box(t, "Points", 104, 9 + i * 10, 10, 3, None, 1), TIERS[points])
    else:
        txt(t, "175", 10, 4, 60, 3, "Ink")
        hill = [(10 + i * 5.3, 70 - 34 * (sin(i / 20 * 3.14159) ** 2)) for i in range(21)]
        paint(t, "Players", "2f7f93", hill + [(116, 72), (10, 72)])
        box(t, "You", 36, 46, 2, 26, "Coral")
    return t


def add_result(pane, compact=False):
    """Compact windows put the screenshots beside the rounds instead of above."""
    wide, tall = (760, 540) if compact else (732, 840)
    shade = box(pane, "Shade", 0, 60, wide, tall, "Rail")
    shade["opacity"] = 0.62
    w, h = (696, 494) if compact else (480, 612)
    top = 76 if compact else 142
    d = edge(box(pane, "Add your dive", (wide - w) / 2, top, w, h, "Panel", 12))
    back = "morning-c" if compact else "morning"
    txt(d, "Add your dive", 24, 20, 300, 3, "Ink")
    go(copy(d, 247720, w - 50, 14, 36), back)
    txt(d, "Paste your two screenshots, or the result Krillion copies.", 24, 50, w - 48)
    x, y, wr = (184, 88, w - 208) if compact else (24, 188, w - 48)
    if compact:
        thumb(d, 24, 88, "Result screenshot", False)
        thumb(d, 24, 184, "Catch screenshot", True)
        more = edge(box(d, "Paste or choose another", 24, 280, 126, 71, "Canvas", 8))
    else:
        thumb(d, 24, 84, "Result screenshot", False)
        thumb(d, 160, 84, "Catch screenshot", True)
        more = edge(box(d, "Paste or choose another", 296, 84, 160, 84, "Canvas", 8))
    mid = more["height"] / 2
    txt(more, "Paste another", 0, mid - 21, more["width"], 5, "Ink", "center")
    txt(more, "or choose a file", 0, mid + 1, more["width"], 6, "Secondary", "center")
    txt(d, "CHECK YOUR ROUNDS", x, y, 300, 7, "Muted")
    rows = edge(box(d, "Rounds", x, y + 24, wr, 239, "Raised", 8))
    for i, (answer, points) in enumerate(catches["Alex"]):
        ry = 1 + i * 34
        if i:
            box(rows, "Divider", 1, ry, wr - 2, 1, "Edge")
        txt(rows, str(i + 1), 14, ry + 8, 16, 6, "Muted")
        txt(rows, answer or "No answer", 38, ry + 7, 240, 5, "Ink" if answer else "Muted")
        if points:
            length = points * 0.9
            stretch = box(rows, "Points", wr - 66 - length, ry + 14, length, 6, None, 3)
            pigment(stretch, TIERS[points])
        txt(rows, str(points), wr - 54, ry + 7, 40, 5, "Ink" if points else "Muted", "right")
    y += 278
    txt(d, "Rounds match the score", x, y, 220, 6, "Mint")
    txt(d, f"{DIVE}   ·   175", w - 224, y - 3, 200, 4, "Ink", "right")
    txt(d, "Everyone who has dived will see your score and answers.", x, y + 27, wr)
    box(d, "Divider", 0, h - 74, w, 1, "Edge")
    txt(d, "Enter it by hand", 24, h - 47, 130, 5, "Mint")
    go(button(d, "Cancel", w - 246, h - 56, 84), back)
    go(button(d, "Share dive", w - 150, h - 56, 126, True), "open-c" if compact else "open")


def recap(p, x, y, w):
    c = edge(box(p, "Krillion · Recap", x, y, w, 266, "Panel", 12))
    art = box(c, "Depth view", 1, 1, w - 2, 176, None, 11)
    ocean(art, w - 2, 176, 40, evening=True)
    for i, (name, score) in enumerate(scores.items()):
        cx, cy = 60 + i * (w - 120) / 4, 46 + 88 * score / FLOOR
        rope(art, cx, name, lambda v: 40 + (cy - 55) * v / score, 4)
        copy(art, people[name], cx - 15, cy - 15, 30)
        ring(art, cx, cy, 17, "Coral" if name == "Alex" else "Ink")
        txt(art, str(score), cx - 30, cy + 18, 60, 7, "Ink", "center")
    txt(c, "Everyone’s in for dive 160", 16, 188, w - 32, 3, "Ink")
    txt(c, "Jules went deepest. Noah got a krillion in round six.", 16, 220, w - 150)
    go(button(c, "Open dive", w - 118, 214, 102), "open")


def general(s, key, title, x, y):
    f = frames[key] = box(s, title, x, y, 1440, 900, "Canvas")
    ref = node(650198)
    pane = clone(f, ref, True)
    for child in kids(ref):
        if child["name"] != "#general · Messages":
            clone(pane, child)
    body = box(pane, "#general · Messages", 0, 60, 1118, 774, None)

    def row(y, who, time, text):
        copy(body, people[who], 24, y, 38)
        txt(body, who, 74, y, 60, 5, "Ink")
        txt(body, time, 128, y + 1, 66, 7, "Muted")
        txt(body, text, 74, y + 22, 900, 4, "Ink")

    row(182, "Owen", "21:30", "Anyone up for a round later?")
    row(248, "Noah", "21:48", "Just got my dive in. Round six!")
    app_icon(body, 24, 314, 38)
    txt(body, "Krillion", 74, 314, 60, 5, "Ink")
    tag = box(body, "APP", 134, 315, 34, 18, "Raised", 4)
    txt(tag, "APP", 0, 0, 34, 7, "Secondary", "center")
    txt(body, "21:48", 178, 315, 60, 7, "Muted")
    recap(body, 74, 342, 520)
    row(632, "Mina", "21:50", "Two krillions in one day! See you all tomorrow.")
    channels(f, list(scores), "general")
    return f


def section(title, w, h):
    s = clone(page, node(8816), True)
    s.update(name="→ " + title + " · #246", width=w, height=h)
    sections.append(s)
    return s


early = ["Mina", "Owen", "Jules"]
noon = early + ["Alex"]

day = section("Chat and voice · Krillion day", 48 + 1488 * 3, 48 + 948 * 2)
desktop(day, "morning", "Morning · Answers sealed · desktop", 48, 48, early, False, True)
_, pane = desktop(day, "add", "Add your dive · desktop", 1536, 48, early, False, True)
add_result(pane)
desktop(day, "open", "Noon · Answers open · desktop", 3024, 48, noon, True, False)
desktop(day, "catch", "Noon · The catch · desktop", 48, 996, noon, True, False, True)
f = frames["yesterday"] = box(day, "Morning · Yesterday’s dive is open · desktop", 3024, 996, 1440, 900, "Canvas")
pane = box(f, "Krillion", 322, 0, 732, 900, "Canvas")
header(pane, 732, False)
stage(pane, 60, 732, 840, ["Mina", "Owen", "Jules", "Noah"], True, dive=yesterday)
answers(f, 1054, 900, False, dive=yesterday)
channels(f, early, "krillion")
general(day, "evening", "Evening · Recap in general · desktop", 1536, 996)

compact = section("Chat and voice · Krillion on compact screens", 48 + 808 * 5, 696)
small(compact, "morning-c", "Morning · compact", 48, 48, early, False)
small(compact, "open-c", "Noon · Depth view · compact", 856, 48, noon, True)
small(compact, "answers-c", "Noon · Answers open · compact", 1664, 48, noon, True, False)
small(compact, "catch-c", "Noon · The catch · compact", 2472, 48, noon, True, None, True)
f = small(compact, "add-c", "Add your dive · compact", 3280, 48, early, False)
add_result(f, True)

plan_section = section("Interaction plan · Krillion day", 1536, 996)
plan = frames["plan"] = box(plan_section, "A sealed daily dive", 48, 48, 1440, 900, "Canvas")
txt(plan, "INTERACTION PLAN     /     KRILLION DAY     /     DRAFT", 52, 40, 840, 7, "Mint")
txt(plan, "A sealed daily dive", 52, 80, 940, 1, "Ink")
rules = (
    (
        "The app shows today",
        "Krillion sits under Apps, below the channels. The line under its name lists who has dived, as a voice room lists who is in it. Opening it shows the depth view with Answers beside it.",
        "morning",
    ),
    (
        "Nothing hidden is sent",
        "Until you dive or the dive closes, the server sends only who has dived. No role is an exception. A moderator can remove a reported answer unseen, but not read it. No preview, search or notification reveals it.",
        "morning",
    ),
    (
        "Paste, check, share",
        "Read the two screenshots on this device, then check that the rounds add up to the score. Every row can be corrected. The pictures are never uploaded, and the clipboard is never watched.",
        "add",
    ),
    (
        "Your result opens the rest",
        "Each round is a stretch of line as long as its points, so a rare answer is a visible drop. Your diver sinks round by round. With reduced motion it simply appears.",
        "open",
    ),
    (
        "Everyone answered the same prompts",
        "Catch lines up every answer by round. Select one to reply about it. Until the dive closes, only people who have dived can read or write in Answers. Then it opens to everyone.",
        "catch",
    ),
    (
        "One quiet recap",
        "Post a single recap when everyone is in or the dive closes, without a sound or a mention. Updates during the day change the app and add no messages.",
        "evening",
    ),
)
for i, (title, body, key) in enumerate(rules):
    x, y = 52 + 680 * (i % 2), 162 + 150 * (i // 2)
    box(plan, "Divider", x, y, 630, 1, "Edge")
    txt(plan, title, x, y + 16, 480, 3, "Ink")
    go(txt(plan, "See scene ↗", x + 479, y + 19, 149, 5, "Mint", "right"), key)
    txt(plan, body, x, y + 50, 620, 4, "Secondary", lines=3)
box(plan, "Divider", 52, 624, 1310, 1, "Edge")
txt(plan, "To decide", 52, 642, 480, 3, "Ink")
for i, question in enumerate(
    (
        "Does a dive close when Krillion resets or at the server’s midnight?",
        "Does the recap belong in #general, in Krillion or nowhere by default?",
        "Can a late dive still be added after it closes?",
        "Should a group in voice be able to reveal together?",
    )
):
    x, y = 52 + 680 * (i % 2), 684 + 40 * (i // 2)
    txt(plan, "?", x, y, 20, 4, "Coral")
    txt(plan, question, x + 24, y, 610, 4, "Ink")
txt(
    plan,
    "Alex’s dive and the prompts are from real screenshots. The others are samples, as are the 100 points for a krillion. The text from Copy result is still unchecked.",
    52,
    836,
    1200,
    6,
    "Muted",
)

y = 0
for s in sections:
    at(s, 0, y)
    y += s["height"] + 150
for src, target, key in actions:
    link(src, frames[target], key)
for a, b in (("morning", "add"), ("add", "open"), ("open", "catch"), ("catch", "evening"), ("evening", "yesterday")):
    link(frames[a], frames[b], "ArrowRight")
    link(frames[b], frames[a], "ArrowLeft")
for name, key in (("A day of Krillion", "morning"), ("A day of Krillion · compact", "morning-c")):
    page["flows"].append({"name": name, "start": frames[key]["id"], "description": frames[key]["name"]})
assert all(str(a["dest"]) in nodes for f in frames.values() for n in walk(f)
           for e in n.get("interactions", []) for a in e["actions"])
for s in sections:
    print(s["name"])
    for f in kids(s):
        print(" ", f["id"], f["name"])
save()
