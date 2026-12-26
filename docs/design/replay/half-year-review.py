"""Draw the half-year review for review. Run with python3 -B.

The review tells January to June as one night over the city from Your stats:
dusk on the first scene, sunrise on the last. All numbers are made up and fit
the 2027 page in your-stats-screen.py. The plan and the reasons are in
docs/plan/notes/usage-stats.md.
"""

import math

from voice_figcraft import box, clone, doc, ink, kids, label, link, new_page, node, nodes, part, save, walk

page = new_page("Drafts · Half-year review")


def frame(name):
    return next(n for n in nodes.values() if n["name"] == name and n["type"] == "frame")


AVATARS = {"Mina": 668073, "Jules": 668090, "Owen": 668112, "Alex": 667989}
LETTERS = {"Freya": "Avatar sand", "Ravi": "Avatar lilac"}
ARROW, HASH = 668120, 668080
TOWER, LIT, MOON, GROUND, NEON = "#0f1428", "#ffd58a", "#ffd9a0", "#0a0d1c", "#83dcc0"
MONTHS = "Jan Feb Mar Apr May Jun".split()
HOURS = [38, 44, 51, 36, 29, 22]
PEOPLE = [("Mina", "128 h 40 min"), ("Owen", "97 h 5 min"), ("Jules", "74 h 15 min"), ("Freya", "41 h 20 min"), ("Ravi", "27 h 30 min")]
WEEK = [
    {18: 1, 20: 1},
    {19: 2, 20: 3, 21: 1},
    {19: 1, 20: 2, 21: 1},
    {18: 1, 20: 2, 21: 2, 22: 1},
    {20: 2, 21: 4, 22: 4, 23: 4, 24: 3, 25: 1},
    {15: 1, 20: 3, 21: 4, 22: 4, 23: 4, 24: 3, 25: 2, 26: 1},
    {14: 1, 15: 2, 16: 1, 19: 1},
]
DAYS = "Mon Tue Wed Thu Fri Sat Sun".split()
# From dusk, through the darkest scenes in the middle, to sunrise.
SKIES = {
    "Cover": ("#2b2553", "#7d4471", "#ef9270"),
    "Time": ("#1e1f49", "#50305f", "#b15c70"),
    "People": ("#171a3c", "#3b2b57", "#7f4868"),
    "Week": ("#121632", "#2a2650", "#573d69"),
    "Night": ("#0b1028", "#171c40", "#2e2f60"),
    "Room": ("#0a0f26", "#161b3e", "#33305f"),
    "Chat": ("#0c122c", "#1b2450", "#3a3f74"),
    "Emoji": ("#0f1533", "#232a5a", "#4c4780"),
    "Shares": ("#141b3f", "#343264", "#6a4f86"),
    "You": ("#1b244e", "#4b3f74", "#a0648a"),
    "End": ("#27376f", "#8a5c8c", "#f5a987"),
}
ORDER = list(SKIES)


def rgb(value):
    r, g, b = (int(value[i : i + 2], 16) / 255 for i in (1, 3, 5))
    return {"r": r, "g": g, "b": b, "a": 1}


def paint(item, value, opacity=1):
    """Art colors. They are the same in the light theme, like the covers."""
    item.pop("bound", None)
    item["fills"] = [{"type": "solid", "color": rgb(value), "opacity": opacity, "visible": True, "blend": "normal"}]
    return item


def mix(a, b, part_):
    """`part_` of color a over color b, so that nothing shines through."""
    return "#" + "".join(f"{round(int(a[i:i + 2], 16) * part_ + int(b[i:i + 2], 16) * (1 - part_)):02x}" for i in (1, 3, 5))


def fade(item, stops):
    item.pop("bound", None)
    item["fills"] = [
        {
            "type": "gradient", "kind": "linear", "opacity": 1, "visible": True, "blend": "normal",
            "stops": [{"color": {**rgb(c), "a": a}, "position": p} for c, a, p in stops],
            "from": [0, 0], "to": [0, 1], "width": [1, 0],
        }
    ]
    return item


def shape(parent, name, x, y, w, h, color, opacity=1, r=0):
    return paint(box(parent, name, x, y, w, h, "Ink", r), color, opacity)


def edge(item, color="#ffffff", opacity=0.16, weight=1):
    ink(item, "Ink", "stroke")
    item["bound"].pop("stroke")
    item["strokes"][0].update(color=rgb(color), opacity=opacity)
    item["stroke"] = {"weight": weight, "align": "inside"}
    return item


def words(parent, text, x, y, w, style=4, soft=False, align="left", lines=1, color="#f2f5f6"):
    item = label(parent, text, x, y, w, style, "Ink", lines, align)
    return paint(item, color, 0.82 if soft else 1)


def big(parent, text, x, y, w, size, lines=1, align="left", color="#f2f5f6"):
    """The one loud line of a scene."""
    item = words(parent, text, x, y, w, 1, align=align, color=color)
    item["style"].pop("style_id", None)
    item.pop("styles", None)
    item["style"]["font_size"] = size
    item["style"]["line_height"]["value"] = round(size * 1.12)
    item["height"] = round(size * 1.12) * lines
    return item


def icon(parent, source, x, y, size, turn=0, color="Ink"):
    item = clone(parent, node(source))
    k = size / 24
    c, s = k * math.cos(math.radians(turn)), k * math.sin(math.radians(turn))
    item["transform"] = [c, s, -s, c, x + size / 2 - 12 * c + 12 * s, y + size / 2 - 12 * s - 12 * c]
    for child in walk(item):
        if child.get("strokes"):
            ink(child, color, "stroke")
    return item


def avatar(parent, name, x, y, size):
    if name in AVATARS:
        item = clone(parent, node(AVATARS[name]))
        item["transform"] = [size / 100, 0, 0, size / 100, x, y]
        return item
    item = box(parent, name, x, y, size, size, LETTERS[name], size / 2)
    text = big(item, name[0], 0, size * 0.22, size, size * 0.5, align="center", color="#1b1a24")
    text["name"] = "Letter"
    return item


def button(parent, name, x, y, w, h=40, color="Raised", tone="Ink"):
    item = box(parent, name, x, y, w, h, color, 8)
    label(item, name, 0, (h - 20) / 2, w, 5, tone, align="center")
    return item


def tower(parent, name, x, base, columns, rows, lit, ww=4, wh=9, gap=3, pitch=13, wall=TOWER, light=LIT):
    """Windows light from the ground up. `lit` is a count or a set."""
    w, h = columns * ww + (columns + 1) * gap, rows * pitch + gap + 2
    item = shape(parent, name, x, base - h, w, h, wall)
    item["corners"]["radii"] = [3, 3, 0, 0]
    for k in range(lit) if isinstance(lit, int) else sorted(lit):
        r, c = divmod(k, columns)
        shape(item, "Window", gap + c * (ww + gap), h - (r + 1) * pitch, ww, wh, light, 1, 1)
    return item


class Stage:
    """One scene beside the server rail."""

    def __init__(self, group, name, scene, size, x):
        self.compact = c = size == "compact"
        self.at = ORDER.index(scene)
        self.w, self.h = (696, 600) if c else (1216, 800)
        self.left, self.base = (24, 600 - 72) if c else (56, 800 - 88)
        home = frame(f"Home · Your stats · {size}")
        self.frame = clone(group, home, True)
        self.frame.update(name=f"Review · {name} · {size}", transform=[1, 0, 0, 1, x, 40])
        clone(self.frame, part(home, "Servers"))
        s = self.sky = box(self.frame, "Scene", 64, 0, self.w, self.h, "Panel")
        a, b, d = SKIES[scene]
        end = self.base / self.h
        fade(s, [(a, 1, 0), (b, 1, end * 0.62), (d, 1, end), (d, 1, 1)])
        self.stars()
        self.moon()
        self.city()
        shape(s, "Street", 0, self.base, self.w, self.h - self.base, GROUND)
        self.controls(scene)

    def stars(self):
        night = 1 - abs(self.at - 5) / 5
        for i in range(round(12 + 40 * night)):
            x, y = (i * 197 + 61) % (self.w - 40) + 20, (i * 83 + 17) % int(self.base * 0.6) + 60
            # The text has a clear sky.
            if x < (420 if self.compact else 560) and y < (220 if self.compact else 380):
                continue
            size = 2 if i % 3 else 3
            shape(self.sky, "Star", x, y, size, size, "#ffffff", (0.35 if i % 2 else 0.6) * (0.4 + 0.6 * night), size / 2)

    def moon(self):
        """It rises on the first scenes and sets on the last."""
        if self.at in (0, 4, 10):
            return
        size = 40 if self.compact else 56
        t = self.at / 10
        x = self.w * (0.6 + 0.33 * t)
        y = self.base * (0.30 - 0.20 * math.sin(math.pi * t)) + 26
        shape(self.sky, "Moon", x, y, size, size, MOON, 1, size / 2)

    def city(self):
        """The same skyline on every scene. More of it is lit towards midnight."""
        lights = 0.05 if self.at in (9, 10) else 0.12 + 0.05 * min(self.at, 5)
        back = box(self.sky, "City", 0, 0, self.w, self.base, None)
        _, middle, low = SKIES[ORDER[self.at]]
        wall, light = mix(TOWER, mix(middle, low, 0.5), 0.6), mix(LIT, TOWER, 0.66)
        heights = (3, 7, 5, 9, 4, 10, 6, 3, 8, 5, 11, 4, 7, 9, 3, 6, 10, 5, 8, 4, 6, 11, 3)
        x, i = -6, 0
        while x < self.w:
            columns = 3 + (i * 5) % 4
            rows = round(heights[i % 23] * (0.66 if self.compact else 1))
            lit = {k for k in range(columns * rows) if ((k * 37 + i * 53) % 100) / 100 < lights}
            t = tower(back, "Building", x, self.base, columns, rows, lit, wall=wall, light=light)
            x += t["width"] + 3 + (i * 11) % 9
            i += 1

    def controls(self, scene):
        s, c = self.sky, self.compact
        close = box(s, "Close", self.w - self.left - 36 + (6 if c else 0), 12 if c else 14, 36, 36, None, 8)
        for turn in (45, -45):
            bar = shape(close, "Cross", 0, 0, 16, 2, "#f2f5f6", 1, 1)
            k, z = math.cos(math.radians(turn)), math.sin(math.radians(turn))
            bar["transform"] = [k, z, -z, k, 18 - 8 * k + z, 18 - 8 * z - k]
        n, gap = len(ORDER), 6
        wide = (self.w - 2 * self.left - 52 - gap * (n - 1)) / n
        steps = box(s, "Scenes", self.left, 20 if c else 22, self.w - 2 * self.left - 52, 20, None)
        for i in range(n):
            shape(steps, f"Scene {i + 1}", i * (wide + gap), 8, wide, 4, "#ffffff", 1 if i <= self.at else 0.3, 2)
        y = self.base + (16 if c else 24)
        right = self.w - self.left
        if self.at == 0:
            button(s, "Start", right - 112, y, 112, color="Coral", tone="On coral")
            return
        if self.at == n - 1:
            button(s, "Done", right - 112, y, 112, color="Coral", tone="On coral")
        else:
            button(s, "Next", right - 112, y, 112, color="Coral", tone="On coral")
        back = box(s, "Back", right - 112 - 12 - 40, y, 40, 40, "Raised", 8)
        icon(back, ARROW, 11, 11, 18, 180)

    def say(self, kicker, headline, lines, width=None, size=None):
        c = self.compact
        w = width or (self.w - 2 * self.left if c else 470)
        size = size or (40 if c else 64)
        y = 62 if c else 104
        words(self.sky, kicker, self.left, y, w, 4)
        rows = headline.count("\n") + 1
        y += 26 if c else 34
        big(self.sky, headline, self.left, y, w, size, rows)
        y += round(size * 1.12) * rows + (8 if c else 16)
        for text in lines:
            words(self.sky, text, self.left, y, w, 4, soft=True)
            y += 24 if c else 28
        return y

    def note(self, text, window=False):
        y = self.base + (26 if self.compact else 34)
        if window:
            shape(self.sky, "Lit window", self.left, y + 5, 5, 9, LIT, 1, 1)
        words(self.sky, text, self.left + (13 if window else 0), y, self.w * 0.6, 6, soft=True)


def cover(group, size, x, name="Cover", title="Your first half\nof 2027", span="January to June, across all your servers.", warn=None):
    s = Stage(group, name, "Cover", size, x)
    c = s.compact
    d = 190 if c else 300
    sun = shape(s.sky, "Setting sun", s.w * (0.62 if c else 0.6), s.base - d * 0.72, d, d, "#ffc58c", 1, d / 2)
    # Behind the city.
    order = s.sky["children"]
    order.remove(sun["id"])
    order.insert(order.index(part(s.sky, "City")["id"]), sun["id"])
    y = s.say("Half-year review", title, [span, "Only you can see this."], 560 if not c else None)
    if warn:
        words(s.sky, warn, s.left, y + 12, 560, 5, color="#ffd0c4")
    s.note("Left and Right to move, Escape to leave")
    return s.frame


def time(group, size, x):
    s = Stage(group, "Time with friends", "Time", size, x)
    c = s.compact
    s.say("Time with friends", "220 h", ["More than 9 days without a break", "On 128 days, 23 of them in a row"])
    ww, wh, gap, pitch = (8, 11, 4, 15) if c else (13, 20, 6, 26)
    wide = 4 * ww + 5 * gap
    left, slot = (s.w - s.left - 6 * 68, 68) if c else (1160 - 6 * 108, 108)
    for i, hours in enumerate(HOURS):
        x0 = left + i * slot + (slot - wide) / 2
        t = tower(s.sky, MONTHS[i], x0, s.base, 4, math.ceil(hours / 4), hours, ww, wh, gap, pitch)
        words(s.sky, MONTHS[i], x0 - 20, t["transform"][5] - 26, wide + 40, 5, align="center")
    s.note("One lit window is 1 hour", True)
    return s.frame


def people(group, size, x):
    """The house where the lights are on. The best friend has the big window."""
    s = Stage(group, "Your people", "People", size, x)
    c = s.compact
    s.say("Your people", "Mina", ["128 h 40 min together", "31 h of it just the two of you", "And 19 others came by"])
    cell, tall, gap = (118, 118, 12) if c else (178, 208, 18)
    w, h = 3 * cell + 4 * gap, 2 * tall + 3 * gap + 6
    house = shape(s.sky, "House", s.w - s.left - w, s.base - h, w, h, TOWER)
    house["corners"]["radii"] = [6, 6, 0, 0]
    places = [(0, 0, 2), (2, 0, 1), (0, 1, 1), (1, 1, 1), (2, 1, 1)]
    for (name, time_), (column, row, span) in zip(PEOPLE, places):
        wide = span * cell + (span - 1) * gap
        win = shape(house, name, gap + column * (cell + gap), gap + row * (tall + gap), wide, tall, LIT, 1, 4)
        d = (64 if c else 116) if span == 2 else (48 if c else 88)
        if span == 2:
            avatar(win, name, 14 if c else 28, (tall - d) / 2, d)
            left = (14 if c else 28) + d + (12 if c else 22)
            words(win, name, left, tall / 2 - 26, wide - left, 3, color="#231c10")
            words(win, time_, left, tall / 2 + 2, wide - left, 5, color="#231c10")
        else:
            avatar(win, name, (wide - d) / 2, 10 if c else 24, d)
            words(win, name, 0, tall - (52 if c else 74), wide, 5, align="center", color="#231c10")
            words(win, time_, 0, tall - (32 if c else 52), wide, 6, align="center", color="#231c10")
    return s.frame


def week(group, size, x):
    s = Stage(group, "Your week", "Week", size, x)
    c = s.compact
    s.say("Your week", "Friday and\nSaturday", ["Mostly between 21:00 and 00:00"])
    ww, wh, gap = (13, 26, 5) if c else (18, 40, 7)
    names = 34 if c else 44
    w, h = names + 24 * (ww + gap) + gap, 7 * (wh + gap) + gap
    block = shape(s.sky, "Week", s.w - s.left - w, s.base - h - 26, w, h + 26, TOWER)
    block["corners"]["radii"] = [6, 6, 0, 0]
    for r, hours in enumerate(WEEK):
        words(block, DAYS[r], 10 if c else 14, gap + r * (wh + gap) + wh / 2 - 9, 30, 7, soft=True)
        for column in range(24):
            amount = hours.get(column + 6, 0)
            shape(block, f"{DAYS[r]} {(column + 6) % 24:02}", names + gap + column * (ww + gap), gap + r * (wh + gap), ww, wh, LIT if amount else "#ffffff", (0.07, 0.3, 0.52, 0.76, 1)[amount], 2)
    for column in (0, 6, 12, 18):
        words(block, f"{(column + 6) % 24:02}:00", names + gap + column * (ww + gap), h + 1, 50, 7, soft=True)
    s.note("Brighter windows, more time with friends", True)
    return s.frame


def night(group, size, x):
    """The moon goes from the first hello to the last goodbye."""
    s = Stage(group, "Longest night", "Night", size, x)
    c = s.compact
    s.say("Your longest night", "7 h 55 min", ["Saturday 13 March", "With Mina, Owen, Jules and 5 others"])
    left, right = (300, 640) if c else (580, 1130)
    middle, radius = (left + right) / 2, (right - left) / 2
    ground, high = s.base - (172 if c else 226), 160 if c else 300
    for i in range(41):
        a = math.pi * (1 - i / 40)
        d = 3 if i % 5 else 7
        shape(s.sky, "Hour" if d == 7 else "Path", middle + radius * math.cos(a) - d / 2, ground - high * math.sin(a) - d / 2, d, d, "#ffffff", 0.9 if d == 7 else 0.4, d / 2)
    d = 64 if c else 120
    shape(s.sky, "Glow", middle - d * 0.75, ground - high - d * 0.75, d * 1.5, d * 1.5, MOON, 0.12, d)
    shape(s.sky, "Moon", middle - d / 2, ground - high - d / 2, d, d, MOON, 1, d / 2)
    for at, clock, what in ((left, "20:15", "First hello"), (right, "04:20", "Last goodbye")):
        words(s.sky, clock, at - 60, ground + 12, 120, 3, align="center")
        words(s.sky, what, at - 60, ground + 38, 120, 6, soft=True, align="center")
    return s.frame


def room(group, size, x):
    s = Stage(group, "Home room", "Room", size, x)
    c = s.compact
    s.say("Your home room", "138 h", ["In Green Room, on Night Shift", "At most 14 people at once, on Friday 1 January"])
    w, h = (330, 112) if c else (540, 176)
    x0, base = s.w - s.left - w - (10 if c else 20), s.base - (110 if c else 200)
    columns = 22 if c else 36
    body = tower(s.sky, "Home", x0 + (w - columns * 11 - 4) / 2, s.base, columns, 7 if c else 14, {k for k in range(columns * (7 if c else 14)) if (k * 29) % 100 < 24}, 7, 9, 4, 13)
    top = body["transform"][5]
    for post in (0.2, 0.8):
        shape(s.sky, "Post", x0 + w * post, top - 22, 6, 24, TOWER)
    for grow, opacity in ((26, 0.05), (14, 0.08)):
        shape(s.sky, "Glow", x0 - grow, top - 20 - h - grow, w + 2 * grow, h + 2 * grow, NEON, opacity, 20 + grow)
    sign = edge(shape(s.sky, "Sign", x0, top - 20 - h, w, h, "#0d1a26", 1, 18), NEON, 1, 4)
    big(sign, "Green Room", 0, h / 2 - (40 if c else 62) * 0.56, w, 40 if c else 62, align="center", color="#c9fff0")
    return s.frame


def chat(group, size, x):
    s = Stage(group, "Chat", "Chat", size, x)
    c = s.compact
    s.say("You wrote", "7,180\nmessages", ["43,800 words, about 88 pages of a book"])
    w = 330 if c else 460
    cards = [
        ("Most loved message", "general · 14 May · 17 reactions", None, 0),
        ("Biggest fan", "Mina, with 240 reactions to you", "Mina", 1),
        ("Reply buddy", "Jules, 301 replies between you", "Jules", 0),
    ]
    y = 226 if c else 196
    tall = 72 if c else 96
    for title, text, who, side in cards:
        x0 = s.w - s.left - w - (0 if side else (28 if c else 90))
        card = edge(shape(s.sky, title, x0, y, w, tall, "#151b3a", 0.94, 18))
        card["corners"]["radii"] = [18, 18, 4, 18] if side else [18, 18, 18, 4]
        left = 18 if c else 24
        if who:
            size_ = 40 if c else 52
            avatar(card, who, left, (tall - size_) / 2, size_)
            left += size_ + 16
        words(card, title, left, tall / 2 - 22, w - left, 6, soft=True)
        if not who:
            icon(card, HASH, left - 1, tall / 2 + 1, 16)
        words(card, text, left + (0 if who else 20), tall / 2 - 1, w - left - (0 if who else 104), 5)
        if not who:
            button(card, "Open", w - (84 if c else 96), (tall - 36) / 2, 68 if c else 76, 36)
        y += tall + (14 if c else 28)
    return s.frame


def emoji(group, size, x):
    """Fireworks. The size follows how often each was used."""
    s = Stage(group, "Emoji", "Emoji", size, x)
    c = s.compact
    s.say("Your emoji", "🔥 412 times", ["You cheer most for Owen: 210 reactions"])
    k = 0.52 if c else 1
    x0, y0 = (300, 190) if c else (560, 90)
    bursts = [("🔥", 412, 330, 220, 150, "#ffb46b"), ("😂", 236, 90, 320, 84, "#ffe08a"), ("👍", 171, 560, 350, 72, "#8fd0ff"), ("🎉", 58, 90, 120, 54, "#ff9ec4")]
    for text, count, cx, cy, d, color in bursts:
        cx, cy, d = x0 + cx * k * (1.12 if c else 1), y0 + cy * k, d * (0.6 if c else 1)
        for ring, dots in ((0.82, 14), (1.06, 14)):
            for i in range(dots):
                a = 2 * math.pi * (i + (ring > 1) / 2) / dots
                # The count stands below.
                if abs(a - math.pi / 2) < 0.6:
                    continue
                size_ = (5 if ring < 1 else 3) * (0.7 if c else 1)
                shape(s.sky, "Spark", cx + d * ring * math.cos(a) - size_ / 2, cy + d * ring * math.sin(a) - size_ / 2, size_, size_, color, 0.95 if ring < 1 else 0.6, size_ / 2)
        face = big(s.sky, text, cx - d, cy - d * 0.56, d * 2, d, align="center")
        face["name"] = text
        words(s.sky, str(count), cx - 40, cy + d * 0.62, 80, 5, align="center")
    return s.frame


def shares(group, size, x):
    s = Stage(group, "Screen sharing", "Shares", size, x)
    c = s.compact
    s.say("Screen sharing", "72 h\nwatched", ["And 27 h of your own screen,", "for up to 11 at once"])
    w, h = (360, 210) if c else (600, 350)
    x0, y0 = s.w - s.left - w, s.base - h - (72 if c else 130)
    for post in (0.14, 0.86):
        shape(s.sky, "Post", x0 + w * post - 5, y0 + h, 10, s.base - y0 - h, TOWER)
    shape(s.sky, "Glow", x0 - 18, y0 - 18, w + 36, h + 36, "#cfe3ff", 0.08, 24)
    screen = edge(shape(s.sky, "Big screen", x0, y0, w, h, "#dfeaff", 1, 8), TOWER, 1, 8)
    d = 76 if c else 128
    avatar(screen, "Mina", (w - d) / 2, h * 0.18, d)
    words(screen, "You watched Mina most", 0, h * 0.18 + d + (12 if c else 20), w, 3, align="center", color="#1a2140")
    words(screen, "44 h 10 min", 0, h * 0.18 + d + (38 if c else 48), w, 4, align="center", color="#1a2140")
    for i in range(11):
        r = (18 if c else 28) + (i * 7) % 5
        cx = x0 + (i + 0.5) * w / 11
        shape(s.sky, "Head", cx - r / 2, s.base - r * 1.5, r, r, "#070a16", 1, r / 2)
        body = shape(s.sky, "Shoulders", cx - r, s.base - r * 0.55, 2 * r, r * 0.6, "#070a16", 1)
        body["corners"]["radii"] = [r * 0.5, r * 0.5, 0, 0]
    return s.frame


def you(group, size, x):
    """One window left. It's always the member's own, whatever the type."""
    s = Stage(group, "What you are", "You", size, x)
    c = s.compact
    s.say("If the city had a name for you", "Last one out", ["You turned off the lights 37 times,", "on 3 of every 10 evenings", "Also a bit of a night owl"])
    columns, rows = (13, 15) if c else (15, 19)
    ww, wh, gap, pitch = (9, 13, 5, 18) if c else (14, 18, 7, 25)
    w = columns * ww + (columns + 1) * gap
    x0 = s.w - s.left - w - (30 if c else 90)
    t = tower(s.sky, "Your tower", x0, s.base, columns, rows, set(), ww, wh, gap, pitch)
    # The big window takes the place of 7 by 6 small ones, or 7 by 5.
    tall = 5 if c else 6
    side = (columns - 7) // 2
    for k in range(columns * rows):
        r, col = divmod(k, columns)
        if side <= col < side + 7 and rows - 2 - tall <= r < rows - 2:
            continue
        shape(t, "Dark window", gap + col * (ww + gap), t["height"] - (r + 1) * pitch, ww, wh, "#ffffff", 0.06, 1)
    d, e = 7 * ww + 6 * gap, tall * pitch - (pitch - wh)
    wx, wy = gap + side * (ww + gap), t["height"] - (rows - 2) * pitch
    for grow, opacity in ((22, 0.10), (11, 0.16)):
        shape(t, "Glow", wx - grow, wy - grow, d + 2 * grow, e + 2 * grow, LIT, opacity, 8 + grow)
    win = shape(t, "Your window", wx, wy, d, e, LIT, 1, 4)
    a = min(d, e) * 0.72
    avatar(win, "Alex", (d - a) / 2, (e - a) / 2, a)
    return s.frame


def end(group, size, x):
    s = Stage(group, "Sunrise", "End", size, x)
    c = s.compact
    d = 150 if c else 240
    sun = shape(s.sky, "Rising sun", s.w * 0.7, s.base - d * 0.62, d, d, "#ffe2ae", 1, d / 2)
    order = s.sky["children"]
    order.remove(sun["id"])
    order.insert(order.index(part(s.sky, "City")["id"]), sun["id"])
    y = s.say("Good morning", "That was your first half", [], s.w - 2 * s.left, 40 if c else 56)
    rows = [
        ("With friends", "220 h"), ("Most with", "Mina"), ("Longest night", "7 h 55 min"),
        ("Home room", "Green Room"), ("Messages", "7,180"), ("Most used", "🔥 412"),
    ]
    w = s.w - 2 * s.left
    tall = 172 if c else 212
    card = edge(shape(s.sky, "In short", s.left, y + 8, w, tall, "#151b3a", 0.88, 14))
    for i, (name, value) in enumerate(rows):
        r, col = divmod(i, 3)
        cx, cy = 24 + col * (w - 24) / 3, (20 if c else 28) + r * (72 if c else 88)
        words(card, name, cx, cy, 200, 6, soft=True)
        words(card, value, cx, cy + 22, (w - 24) / 3 - 12, 2)
    y += 8 + tall + (16 if c else 24)
    button(s.sky, "Open your stats", s.left, y, 148)
    button(s.sky, "Watch again", s.left + 160, y, 124)
    text = words(s.sky, "Numbers that look wrong? This is a first try before the year in review.", s.left, s.base + (16 if c else 24), 440, 6, soft=True)
    text["name"] = "First try"
    report = words(s.sky, "Report a problem", s.left, s.base + (36 if c else 44), 130, 5, color=NEON)
    report["name"] = "Report a problem"
    return s.frame


def moved(f, names, by):
    for item in kids(f):
        if item["name"] in names:
            item["transform"][5] += by


def invite(parent, x, y, w, compact, home):
    """The way in: on Home while it's July, later on the year in Your stats."""
    h = 84 if compact else 96
    card = box(parent, "Half-year review", x, y, w, h, "Panel", 12)
    fade(card, [(SKIES["Cover"][0], 1, 0), ("#5d3a68", 1, 0.6), ("#a85f70", 1, 1)])
    city = box(card, "City", 0, 0, w, h, None)
    at, i = w * 0.46, 0
    while at < w - (250 if home else 160):
        rows = 1 + (i * 7 + i * i) % 4
        t = tower(city, "Building", at, h, 3 + i % 3, rows, wall="#40264a", lit={k for k in range(5 * rows) if (k * 7 + i) % 3 == 0 and k < (3 + i % 3) * rows})
        at += t["width"] + 4 + (i * 5) % 7
        i += 1
    left = 20 if compact else 24
    words(card, "Your first half of 2027", left, h / 2 - 26, 300, 3)
    words(card, "January to June, told as one night", left, h / 2 + 2, 320, 6, soft=True)
    right = w - left
    button(card, "Watch", right - 96, (h - 40) / 2, 96, color="Coral", tone="On coral")
    if home:
        button(card, "Not now", right - 96 - 12 - 96, (h - 40) / 2, 96)
    return card


def home(group, size, x):
    compact = size == "compact"
    source = frame(f"Home · Your stats · {size}")
    f = clone(group, source)
    f.update(name=f"Home · Half-year review · {size}", transform=[1, 0, 0, 1, x, 40])
    top, w, left = (76, 656, 84) if compact else (176, 1104, 120)
    by = 84 + 12 if compact else 96 + 20
    for item in kids(f):
        if item["name"] not in ("Servers", "Home toolbar") and item["transform"][5] >= top:
            item["transform"][5] += by
    invite(f, left, top, w, compact, True)
    return f


def year(group, size, x):
    compact = size == "compact"
    f = clone(group, frame(f"Your stats · Year · {size}"))
    f.update(name=f"Your stats · Year with the review · {size}", transform=[1, 0, 0, 1, x, 40])
    top, w, left = (72, 656, 84) if compact else (180, 1104, 120)
    by = 84 + 16 if compact else 96 + 16
    for item in kids(f):
        if item["name"] != "Servers" and item["transform"][5] >= top:
            item["transform"][5] += by
    f["height"] += by
    rail = part(f, "Servers")
    rail["height"] += by
    part(rail, "Settings")["transform"][5] += by
    invite(f, left, top, w, compact, False)
    return f


def inside(f, name):
    return next(i for i in walk(f) if i["name"] == name)


def flow(size, top):
    group = clone(page, node(223405), True)
    group.update(name=f"→ Join a server · Half-year review · {size}", transform=[1, 0, 0, 1, 0, top])
    x, made = 40, []

    def put(draw, **extra):
        nonlocal x
        made.append(draw(group, size, x, **extra))
        x += made[-1]["width"] + 60
        return made[-1]

    start = put(home)
    scenes = [put(draw) for draw in (cover, time, people, week, night, room, chat, emoji, shares, you, end)]
    stats = put(year)
    late = put(cover, name="Joined in May", title="Your first\ntwo months", span="May and June, across all your servers.")
    gaps = put(cover, name="Some stats unread", warn="Some of your stats couldn’t be read, so numbers may be too low.")
    link(inside(start, "Watch"), scenes[0])
    link(inside(stats, "Watch"), scenes[0])
    link(inside(start, "Not now"), frame(f"Home · Your stats · {size}"))
    for i, f in enumerate(scenes):
        link(inside(f, "Close"), start)
        link(f, start, "Escape")
        for k in range(len(scenes)):
            if k != i:
                link(inside(f, f"Scene {k + 1}"), scenes[k])
        if i:
            link(inside(f, "Back"), scenes[i - 1])
            link(f, scenes[i - 1], "ArrowLeft")
        if i < len(scenes) - 1:
            link(inside(f, "Next" if i else "Start"), scenes[i + 1])
            link(f, scenes[i + 1], "ArrowRight")
    link(inside(scenes[-1], "Done"), start)
    link(inside(scenes[-1], "Watch again"), scenes[0])
    link(inside(scenes[-1], "Open your stats"), stats)
    for f in (late, gaps):
        link(inside(f, "Start"), scenes[1])
        link(inside(f, "Close"), start)
    group.update(width=x - 20, height=max(f["height"] for f in made) + 80)
    page["flows"].append({"name": f"Half-year review · {size}", "start": start["id"]})
    return group["height"]


down = flow("desktop", 0) + 160
down += flow("compact", down) + 160

plan = clone(page, node(223405), True)
plan.update(name="→ Interaction plan · Half-year review", width=1880, height=640, transform=[1, 0, 0, 1, 0, down])
boards = {
    "When and how": [
        ("July, then the year page", "Opens on 1 July at 06:00, when June’s last night is over. The row is on Home until August, or until Watch or Not now. After that it stays at the top of 2027 in Your stats."),
        ("One night over the city", "Dusk on the first scene, sunrise on the last. Nothing moves on by itself. Next, Back, the bars on top, Left and Right. Space is Next. Escape and Close go back to where it was opened."),
        ("Movement", "The sky fades from scene to scene, the moon moves on and windows light up once. With reduced motion everything is in place at once. No sound."),
        ("Voice goes on", "The servers stay on the left, and voice keeps its bar. The review is worked out on this computer and works offline."),
    ],
    "Only what there is": [
        ("Scenes without enough are skipped", "So are their bars. With fewer than three scenes in between there is no review, and no row on Home. Someone who only writes gets chat, emoji and what they are."),
        ("Late starters", "Someone who joined in May gets “Your first two months”. If some stats can’t be read, the first scene says so."),
        ("What you are", "Night owl, Early bird, Host, Last one out, Storyteller, Listener, Showrunner, Regular or Wordsmith. Simple rules, and always with the numbers behind it. If none fits clearly, the scene is skipped."),
        ("A first try", "The last scene has Report a problem, to find mistakes before the year in review. The report never includes stats. A picture to share waits for December."),
    ],
}
for i, (head, rows) in enumerate(boards.items()):
    board = clone(plan, node(227317))
    board.update(name=head, transform=[1, 0, 0, 1, 40 + i * 900, 40])
    texts = [c for c in kids(board) if c["type"] == "text"]
    for item, text in zip(texts, [head] + [t for row in rows for t in row]):
        item.update(name=text, characters=text)
save()
