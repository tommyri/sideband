"""Draw the year in review for review. Run with python3 -B.

The year is a night train through the seasons: snow on the first scene, New
Year on the last. All numbers are made up. They continue the 2027 page in
your-stats-screen.py to the end of December. The plan and the reasons are in
docs/plan/notes/usage-stats.md.
"""

import math
from datetime import date, timedelta

from voice_figcraft import add, box, clone, ink, kids, label, link, new_page, node, nodes, part, save, walk

page = new_page("Drafts · Year in review")


def frame(name):
    return next(n for n in nodes.values() if n["name"] == name and n["type"] == "frame")


AVATARS = {"Mina": 668073, "Jules": 668090, "Owen": 668112, "Alex": 667989}
LETTERS = {"Freya": "Avatar sand", "Ravi": "Avatar lilac"}
ARROW, HASH = 668120, 668080
LIT, MOON, GROUND, NEON = "#ffd58a", "#ffe3b3", "#0a0d1c", "#83dcc0"
TRAIN, ROOF, STRIPE, WHEEL, PAPER, PRINT = "#df5f52", "#39233f", "#ffe6c7", "#11142a", "#fff1d9", "#2a2036"
MONTHS = "Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec".split()
HOURS = [38, 44, 51, 36, 29, 22, 14, 33, 41, 46.7, 44, 33.3]
assert round(sum(HOURS)) == 432
MOST = "Mina Mina Mina Owen Mina Jules Freya Mina Owen Mina Mina Owen".split()
assert MOST.count("Mina") == 7
ROOMS = [("Green Room", "Night Shift", 290), ("Backstage", "Night Shift", 74), ("Lobby", "Friday Games", 41), ("Study hall", "Norwegian CS", 27)]
assert sum(hours for *_, hours in ROOMS) == 432

# Sky from top to bottom, then the far mountains, the hills and the snow on them.
SCENES = {
    "Cover": ("#1b2350", "#44457c", "#cf8fa3", "#4b5089", "#8794c6", "#dfe6f7"),
    "Time": ("#17234c", "#35508a", "#8fb2d0", "#4a6399", "#a3b7da", "#eef3fb"),
    "People": ("#1f2855", "#5b4a80", "#e3a0a8", "#5a5288", "#4c7a72", "#e8c6d4"),
    "Days": ("#090e24", "#101838", "#2a3363", "#161d42", "#0f2a37", None),
    "Night": ("#0b1230", "#1a2856", "#465a92", "#22305f", "#143243", None),
    "Rooms": ("#10283f", "#1d5264", "#8cc6ae", "#28596a", "#2c6e5c", None),
    "Talk": ("#2a2350", "#7f466b", "#f0a068", "#6b3f68", "#56524f", None),
    "Chat": ("#291e44", "#713b55", "#dc8857", "#5f3553", "#8a4b3c", None),
    "Emoji": ("#221a40", "#55325d", "#bb6a64", "#45294f", "#6d3f43", None),
    "Shares": ("#0f152d", "#232a4d", "#484b71", "#1f2546", "#2b2f49", None),
    "You": ("#131a3d", "#303566", "#7a6b9d", "#353b6d", "#6f7cae", "#d5dcf1"),
    "End": ("#0a0f2c", "#1d2254", "#5c4180", "#262a5c", "#5a669b", "#cdd5ee"),
}
ORDER = list(SCENES)


def rgb(value):
    r, g, b = (int(value[i : i + 2], 16) / 255 for i in (1, 3, 5))
    return {"r": r, "g": g, "b": b, "a": 1}


def paint(item, value, opacity=1):
    """Art colors. They are the same in the light theme, like the covers."""
    item.pop("bound", None)
    item["fills"] = [{"type": "solid", "color": rgb(value), "opacity": opacity, "visible": True, "blend": "normal"}]
    return item


def mix(a, b, share):
    """`share` of color a over color b, so that nothing shines through."""
    return "#" + "".join(f"{round(int(a[i:i + 2], 16) * share + int(b[i:i + 2], 16) * (1 - share)):02x}" for i in (1, 3, 5))


def fade(item, stops):
    item.pop("bound", None)
    item["fills"] = [
        {
            "type": "gradient", "kind": "linear", "opacity": 1, "visible": True, "blend": "normal",
            "stops": [{"color": rgb(c), "position": p} for c, p in stops],
            "from": [0, 0], "to": [0, 1], "width": [1, 0],
        }
    ]
    return item


def shape(parent, name, x, y, w, h, color, opacity=1, r=0):
    return paint(box(parent, name, x, y, w, h, "Ink", r), color, opacity)


def dot(parent, name, x, y, d, color, opacity=1):
    return shape(parent, name, x - d / 2, y - d / 2, d, d, color, opacity, d / 2)


def area(parent, name, points, color, opacity=1):
    """A filled outline with straight sides, such as a mountain."""
    x0, y0 = min(x for x, _ in points), min(y for _, y in points)
    n = len(points)
    item = {
        "name": name, "type": "vector", "blend": "normal",
        "width": max(x for x, _ in points) - x0, "height": max(y for _, y in points) - y0,
        "network": {
            "vertices": [{"x": x - x0, "y": y - y0, "radius": 0} for x, y in points],
            "segments": [{"a": i, "b": (i + 1) % n, "ta": [0, 0], "tb": [0, 0]} for i in range(n)],
            "regions": [{"loops": [list(range(n))], "winding": "nonZero"}],
        },
    }
    return paint(add(parent, item, x0, y0), color, opacity)


def bar(parent, name, x1, y1, x2, y2, width, color, opacity=1):
    """A straight line as a turned rectangle."""
    length = math.hypot(x2 - x1, y2 - y1)
    c, s = (x2 - x1) / length, (y2 - y1) / length
    item = shape(parent, name, 0, 0, length, width, color, opacity, width / 2)
    item["transform"] = [c, s, -s, c, x1 + s * width / 2, y1 - c * width / 2]
    return item


def edge(item, color="#ffffff", opacity=0.16, weight=1):
    ink(item, "Ink", "stroke")
    item["bound"].pop("stroke")
    item["strokes"][0].update(color=rgb(color), opacity=opacity)
    item["stroke"] = {"weight": weight, "align": "inside"}
    return item


def words(parent, text, x, y, w, style=4, soft=False, align="left", lines=1, color="#f2f5f6"):
    item = label(parent, text, x, y, w, style, "Ink", lines, align)
    return paint(item, color, 0.85 if soft else 1)


def big(parent, text, x, y, w, size, lines=1, align="left", color="#f2f5f6"):
    """The one loud line of a scene."""
    item = words(parent, text, x, y, w, 1, align=align, color=color)
    item["style"].pop("style_id", None)
    item.pop("styles", None)
    item["style"]["font_size"] = size
    item["style"]["line_height"]["value"] = round(size * 1.12)
    item["height"] = round(size * 1.12) * lines
    return item


def icon(parent, source, x, y, size, turn=0, color=None):
    item = clone(parent, node(source))
    k = size / 24
    c, s = k * math.cos(math.radians(turn)), k * math.sin(math.radians(turn))
    item["transform"] = [c, s, -s, c, x + size / 2 - 12 * c + 12 * s, y + size / 2 - 12 * s - 12 * c]
    for child in walk(item):
        if child.get("strokes"):
            ink(child, "Ink", "stroke")
            if color:
                child["bound"].pop("stroke")
                child["strokes"][0]["color"] = rgb(color)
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


def wheels(parent, xs, base, d):
    for x in xs:
        dot(parent, "Wheel", x, base - d / 2, d, WHEEL)
        dot(parent, "Hub", x, base - d / 2, d * 0.36, "#6b6f8f")


def carriage(parent, name, x, base, w, h, columns=0, rows=1, lit=0, wheel=None):
    """A carriage on the rails. `lit` windows count from the bottom left."""
    d = wheel or max(8, h * 0.2)
    top = base - h - d * 0.55
    item = box(parent, name, x, top, w, h + d * 0.55, None)
    wheels(item, (w * 0.18, w * 0.82) if w < 160 else (w * 0.08, w * 0.08 + d * 1.2, w * 0.92 - d * 1.2, w * 0.92), h + d * 0.55, d)
    shape(item, "Body", 0, h * 0.06, w, h * 0.94, TRAIN, 1, min(8, h * 0.1))
    shape(item, "Roof", w * 0.02, 0, w * 0.96, h * 0.12, ROOF, 1, h * 0.06)
    shape(item, "Stripe", 0, h * 0.86, w, max(2, h * 0.035), STRIPE)
    if columns:
        gap = w * 0.24 / (columns + 1)
        ww = w * 0.76 / columns
        space = h * 0.64 / rows
        for k in range(columns * rows):
            r, c = divmod(k, columns)
            shape(item, "Window", gap + c * (ww + gap), h * 0.82 - (r + 1) * space + space * 0.1, ww, space * 0.76, LIT if k < lit else ROOF, 1, min(3, ww * 0.2))
    return item


def engine(parent, x, base, h):
    """The front of the train. It goes to the right."""
    w, d = h * 1.9, max(8, h * 0.24)
    top = base - h - d * 0.55
    item = box(parent, "Engine", x, top, w, h + d * 0.55, None)
    wheels(item, (w * 0.18, w * 0.4, w * 0.74), h + d * 0.55, d)
    area(item, "Body", [(0, h * 0.06), (w * 0.66, h * 0.06), (w * 0.86, h * 0.42), (w, h * 0.62), (w, h), (0, h)], TRAIN)
    shape(item, "Roof", 0, 0, w * 0.68, h * 0.12, ROOF, 1, h * 0.06)
    area(item, "Front window", [(w * 0.5, h * 0.2), (w * 0.66, h * 0.2), (w * 0.79, h * 0.46), (w * 0.5, h * 0.46)], LIT)
    shape(item, "Window", w * 0.1, h * 0.2, w * 0.3, h * 0.27, LIT, 1, 2)
    shape(item, "Stripe", 0, h * 0.8, w, max(2, h * 0.05), STRIPE)
    dot(item, "Lamp", w * 0.95, h * 0.7, h * 0.12, "#fff6dc")
    return item


class Stage:
    """One scene beside the server rail."""

    def __init__(self, group, name, scene, size, x, train=True):
        self.compact = c = size == "compact"
        self.at = ORDER.index(scene)
        self.w, self.h = (696, 600) if c else (1216, 800)
        self.left, self.base = (24, 600 - 72) if c else (56, 800 - 88)
        home = frame(f"Home · Your stats · {size}")
        self.frame = clone(group, home, True)
        self.frame.update(name=f"Year · {name} · {size}", transform=[1, 0, 0, 1, x, 40])
        clone(self.frame, part(home, "Servers"))
        s = self.sky = box(self.frame, "Scene", 64, 0, self.w, self.h, "Panel")
        self.colors = SCENES[scene]
        a, b, d = self.colors[:3]
        end = self.base / self.h
        fade(s, [(a, 0), (b, end * 0.6), (d, end), (d, 1)])
        if scene in ("Days", "Night", "You", "End", "Shares"):
            self.stars(14 if scene == "Days" else 40)
        self.land()
        shape(s, "Embankment", 0, self.base, self.w, self.h - self.base, GROUND)
        shape(s, "Rail", 0, self.base, self.w, 3, "#6b6f8f")
        if train:
            self.train()
        self.controls()

    def clear(self, x, y):
        """The text has a clear sky."""
        return not (x < (430 if self.compact else 600) and y < (230 if self.compact else 380))

    def stars(self, count):
        for i in range(count):
            x, y = (i * 197 + 61) % (self.w - 40) + 20, (i * 83 + 17) % int(self.base * 0.55) + 60
            if self.clear(x, y):
                dot(self.sky, "Star", x, y, 2 if i % 3 else 3, "#ffffff", 0.3 if i % 2 else 0.55)

    def ridge(self, heights, step, shift, low):
        """Corners of a ridge from left to right."""
        points, i = [(-20, self.base)], 0
        while (x := -20 + i * step - shift) < self.w + step:
            points.append((max(-20, min(self.w + 20, x)), self.base - low - heights[(i + self.at * 3) % len(heights)]))
            i += 1
        return points + [(self.w + 20, self.base)]

    def land(self):
        """Mountains and hills go by. The season paints them."""
        far, hill, snow = self.colors[3:]
        k = 0.62 if self.compact else 1
        land = box(self.sky, "Land", 0, 0, self.w, self.base, None)
        peaks = [90 * k, 190 * k, 110 * k, 230 * k, 130 * k, 170 * k, 80 * k, 250 * k, 140 * k]
        points = self.ridge(peaks, 128 * k, 40 * k, 40 * k)
        area(land, "Mountains", points, far)
        # The month names stand in front of the mountains there.
        if snow and self.at != 1:
            for before, top, after in zip(points[1:], points[2:], points[3:]):
                if top[1] < min(before[1], after[1]) and 0 < top[0] < self.w:
                    t = 0.3
                    l = (top[0] + (before[0] - top[0]) * t, top[1] + (before[1] - top[1]) * t)
                    r = (top[0] + (after[0] - top[0]) * t, top[1] + (after[1] - top[1]) * t)
                    area(land, "Snow", [top, r, (top[0] + (r[0] - top[0]) * 0.3, r[1] - 6 * k), (top[0], max(l[1], r[1])), (top[0] + (l[0] - top[0]) * 0.4, l[1] - 8 * k), l], snow, 0.75)
        rolling = [40 * k, 62 * k, 70 * k, 52 * k, 30 * k, 44 * k, 78 * k, 84 * k, 60 * k]
        area(land, "Hills", self.ridge(rolling, 90 * k, 10, 14 * k), hill)
        self.trees(land, k)
        if snow:
            count = 60
            for i in range(count):
                x, y = (i * 211 + 37) % self.w, (i * 127 + 71) % int(self.base - 60) + 50
                # Nor over the month names.
                if self.clear(x, y) and not (self.at == 1 and self.base * 0.6 < y < self.base * 0.8):
                    dot(land, "Blossom" if self.at == 2 else "Snowflake", x, y, 3 + i % 3, "#f6b9cb" if self.at == 2 else "#ffffff", 0.7 if i % 2 else 0.4)
        if self.at in (7, 8):
            for i in range(36):
                x, y = (i * 211 + 37) % self.w, (i * 127 + 71) % int(self.base - 60) + 50
                if self.clear(x, y):
                    bar(land, "Leaf", x, y, x + 7, y + 4 - i % 9, 4, ("#f0a04b", "#d9603f", "#f3c667")[i % 3], 0.8)

    def trees(self, land, k):
        hill = self.colors[4]
        tone = mix(hill, "#0c1a2a", 0.52)
        for i in range(26):
            x = (i * 149 + 23 + self.at * 61) % self.w
            tall = (34 + (i * 13) % 26) * k
            y = self.base - (4 + (i * 7) % 18) * k
            if self.at in (6, 7, 8):
                shape(land, "Trunk", x - 1.5 * k, y - tall * 0.5, 3 * k, tall * 0.5, "#38242f")
                dot(land, "Tree", x, y - tall * 0.68, tall * 0.62, ("#c9703a", "#a94a38", "#d99a45")[i % 3] if self.at > 6 else mix("#7d8a4a", tone, 0.5))
            else:
                area(land, "Tree", [(x, y - tall), (x + tall * 0.26, y), (x - tall * 0.26, y)], tone)

    def train(self):
        """The small train gets further with every scene."""
        h = 26 if self.compact else 36
        front = (self.w - (330 if self.compact else 420)) * self.at / 11 + (180 if self.compact else 250)
        wide = h * 2
        t = box(self.sky, "Train", 0, 0, self.w, self.base, None)
        engine(t, front, self.base, h)
        for i in range(3):
            carriage(t, "Carriage", front - (i + 1) * (wide + 3), self.base, wide, h, 4, 1, 4)

    def controls(self):
        s, c = self.sky, self.compact
        close = box(s, "Close", self.w - self.left - 36 + (6 if c else 0), 12 if c else 14, 36, 36, None, 8)
        for turn in (45, -45):
            cross = shape(close, "Cross", 0, 0, 16, 2, "#f2f5f6", 1, 1)
            k, z = math.cos(math.radians(turn)), math.sin(math.radians(turn))
            cross["transform"] = [k, z, -z, k, 18 - 8 * k + z, 18 - 8 * z - k]
        n, gap = len(ORDER), 6
        wide = (self.w - 2 * self.left - 52 - gap * (n - 1)) / n
        steps = box(s, "Scenes", self.left, 20 if c else 22, self.w - 2 * self.left - 52, 20, None)
        for i in range(n):
            shape(steps, f"Scene {i + 1}", i * (wide + gap), 8, wide, 4, "#ffffff", 1 if i <= self.at else 0.3, 2)
        y, right = self.base + (16 if c else 24), self.w - self.left
        name = "Start" if self.at == 0 else "Done" if self.at == n - 1 else "Next"
        button(s, name, right - 112, y, 112, color="Coral", tone="On coral")
        if self.at:
            back = box(s, "Back", right - 112 - 12 - 40, y, 40, 40, "Raised", 8)
            icon(back, ARROW, 11, 11, 18, 180)

    def say(self, kicker, headline, lines, width=None, size=None):
        c = self.compact
        w = width or (self.w - 2 * self.left if c else 520)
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
            shape(self.sky, "Lit window", self.left, y + 4, 9, 11, LIT, 1, 2)
        words(self.sky, text, self.left + (17 if window else 0), y, self.w * 0.6, 6, soft=True)


def cover(group, size, x, name="Cover", title="Your 2027", lines=("January to December, across all your servers.", "Only you can see this."), warn=None, sign="January"):
    """The train waits at the first station."""
    s = Stage(group, name, "Cover", size, x, False)
    c = s.compact
    y = s.say("Year in review", title, lines, None if c else 620, 48 if c else 84)
    if warn:
        words(s.sky, warn, s.left, y + 12, 600, 5, color="#ffd9cf")
    h, wide = (74, 150) if c else (122, 250)
    front = s.w - (190 if c else 330)
    # A lamp and the station sign.
    for post in ((0.55, 0.9) if c else (0.5, 0.86)):
        px = s.w * post
        tall = h * 2.0
        shape(s.sky, "Lamp post", px - 2, s.base - tall, 4, tall, ROOF)
        dot(s.sky, "Glow", px, s.base - tall, h * 0.9, LIT, 0.16)
        dot(s.sky, "Lamp", px, s.base - tall, h * 0.2, LIT)
    sw, sh = (128, 40) if c else (210, 62)
    sx = s.w * (0.55 + 0.9 if c else 0.5 + 0.86) / 2 - sw / 2
    sy = s.base - h * 1.9
    for leg in (0.12, 0.88):
        shape(s.sky, "Post", sx + sw * leg - 2, sy + sh, 4, s.base - sy - sh, ROOF)
    board = edge(shape(s.sky, "Station sign", sx, sy, sw, sh, "#16204a", 1, 6), "#ffffff", 0.9, 2)
    big(board, sign, 0, sh / 2 - (22 if c else 34) * 0.56, sw, 22 if c else 34, align="center")
    train = box(s.sky, "Train", 0, 0, s.w, s.base, None)
    train["clip"] = True
    engine(train, front, s.base, h)
    for i in range(5):
        carriage(train, "Carriage", front - (i + 1) * (wide + 6), s.base, wide, h, 5, 1, 5)
    s.note("Left and Right to move, Escape to leave")
    return s.frame


def time(group, size, x, name="Time with friends", extra=None):
    """One carriage for each month."""
    s = Stage(group, name, "Time", size, x, False)
    c = s.compact
    s.say("Time with friends", "432 h", [extra or "18 days without a break", "Most of it in March"])
    gap = 3 if c else 6
    wide = (s.w - 2 * s.left - 11 * gap) / 12
    h = 104 if c else 176
    train = box(s.sky, "Train", 0, 0, s.w, s.base, None)
    for i, hours in enumerate(HOURS):
        x0 = s.left + i * (wide + gap)
        t = carriage(train, MONTHS[i], x0, s.base, wide, h, 3, 5, math.ceil(hours / 4), wheel=12 if c else 18)
        top = t["transform"][5]
        words(train, MONTHS[i], x0 - 10, top - 24, wide + 20, 5, align="center")
        if i == 2:
            tag = shape(train, "Most", x0 + wide / 2 - 26, top - 54, 52, 26, LIT, 1, 13)
            words(tag, "51 h", 0, 3, 52, 5, align="center", color=PRINT)
    s.note("One lit window is 4 hours", True)
    return s.frame


def people(group, size, x):
    """Who was there most, month by month, in the windows of one carriage."""
    s = Stage(group, "Your people", "People", size, x, False)
    c = s.compact
    s.say("Your people", "Mina", ["268 h together, 46 h just the two of you", "Most with you in 7 of 12 months"])
    cell, gap = (60, 10) if c else (106, 16)
    w, tall = 6 * cell + 7 * gap, cell + (20 if c else 26)
    h = 2 * tall + 3 * gap + (26 if c else 44)
    x0 = s.w - s.left - w
    d = 22 if c else 36
    top = s.base - h - d * 0.55
    wheels(s.sky, [x0 + w * k for k in (0.07, 0.16, 0.84, 0.93)], s.base, d)
    body = shape(s.sky, "Carriage", x0, top, w, h, TRAIN, 1, 14)
    shape(s.sky, "Roof", x0 + 10, top - (10 if c else 16), w - 20, 14 if c else 22, ROOF, 1, 8)
    shape(body, "Stripe", 0, h - (16 if c else 26), w, 3 if c else 5, STRIPE)
    for i, name in enumerate(MOST):
        r, col = divmod(i, 6)
        win = shape(body, f"{MONTHS[i]} {name}", gap + col * (cell + gap), gap + (4 if c else 8) + r * (tall + gap), cell, tall, LIT, 1, 6)
        a = cell * 0.68
        avatar(win, name, (cell - a) / 2, 6 if c else 12, a)
        words(win, MONTHS[i], 0, tall - (20 if c else 28), cell, 7 if c else 5, align="center", color=PRINT)
    # The other faces need a name too.
    y = s.base + (26 if c else 34)
    words(s.sky, "Then Owen, 203 h, and Jules, 155 h. 29 more came by.", s.left, y, s.w * 0.62, 6, soft=True)
    return s.frame


def days(group, size, x):
    """The year as a band of stars. Every star is a day with friends."""
    s = Stage(group, "Your days", "Days", size, x)
    c = s.compact
    s.say("Your days", "259 days", ["With friends. Every star is one of them."])
    left, right = s.left + 6, s.w - s.left - 6
    top = 256 if c else 352
    step, row = (right - left) / 52, 15 if c else 24
    first = date(2027, 1, 1)
    offset = first.weekday()

    def place(day):
        week, weekday = divmod((day - first).days + offset, 7)
        bend = math.sin(week / 52 * math.pi * 1.6 + 0.5) * (18 if c else 46)
        return left + week * step, top + weekday * row - bend

    sky, count = box(s.sky, "Days", 0, 0, s.w, s.base, None), 0
    streak = [date(2027, 3, 2) + timedelta(i) for i in range(23)]
    for a, b in zip(streak, streak[1:]):
        # A new week starts at the top again.
        if b.weekday():
            bar(sky, "In a row", *place(a), *place(b), 1.5, NEON, 0.55)
    chosen = sorted((date(2027, 1, 1) + timedelta(i) for i in range(365)), key=lambda d: (d not in streak, (d.toordinal() * 7919 % 1000) / 1000 * (0.62 if d.weekday() in (4, 5) else 1) + (0.25 if d.month in (6, 7) else 0)))
    with_friends = set(chosen[:259]) | {date(2027, 11, 27)}
    while len(with_friends) > 259:
        with_friends.discard(next(d for d in reversed(chosen[:259]) if d != date(2027, 11, 27) and d in with_friends))
    for i in range(365):
        day = first + timedelta(i)
        px, py = place(day)
        if day in with_friends:
            count += 1
            much = (day.toordinal() * 31 % 7) / 7 + (0.5 if day.weekday() in (4, 5) else 0)
            size_ = (3 + 3 * min(1, much)) * (0.8 if c else 1.25)
            dot(sky, day.isoformat(), px, py, size_, NEON if day in streak else "#fff3d6", 1 if day in streak else 0.65 + 0.35 * min(1, much))
        else:
            dot(sky, day.isoformat(), px, py, 2, "#ffffff", 0.16)
    assert count == 259
    for m in range(12):
        px, _ = place(date(2027, m + 1, 8))
        words(sky, MONTHS[m], px - 20, top + 7 * row + (14 if c else 34), 40, 7, soft=True, align="center")
    px, py = place(date(2027, 11, 27))
    dot(sky, "Glow", px, py, 30 if c else 44, LIT, 0.22)
    dot(sky, "Biggest day", px, py, 12 if c else 17, LIT)
    words(sky, "Saturday 27 November", px - 220, top - (56 if c else 84), 260, 5, align="right")
    words(sky, "Your biggest day, 9 h 5 min", px - 220, top - (36 if c else 62), 260, 6, soft=True, align="right")
    bar(sky, "Pointer", px, top - (14 if c else 36), px, py - (10 if c else 16), 1.5, "#ffffff", 0.5)
    px, _ = place(date(2027, 3, 13))
    words(sky, "23 days in a row", px - 80, top - (38 if c else 74), 180, 6, align="center", color="#b7f3df")
    return s.frame


def night(group, size, x):
    """The train crosses the valley from the first hello to the last goodbye."""
    s = Stage(group, "Longest night", "Night", size, x, False)
    c = s.compact
    s.say("Your longest night", "8 h 40 min", ["Saturday 27 November", "With Mina, Owen, Jules and 6 others"])
    d = 90 if c else 170
    mx, my = s.w * 0.8, 120 if c else 190
    dot(s.sky, "Glow", mx, my, d * 1.5, MOON, 0.12)
    dot(s.sky, "Moon", mx, my, d, MOON)
    deck = s.base - (106 if c else 170)
    stone = "#0f1734"
    bridge = box(s.sky, "Bridge", 0, 0, s.w, s.base, None)
    shape(bridge, "Deck", 0, deck, s.w, 12 if c else 18, stone)
    shape(bridge, "Rail", 0, deck, s.w, 2, "#7f8bb8")
    n = 9
    span = (s.w - 2 * s.left) / n
    for i in range(n + 1):
        px = s.left + i * span
        t = 10 if c else 18
        shape(bridge, "Pillar", px - t / 2, deck, t, s.base - deck, stone)
        if i < n:
            area(bridge, "Arch", [(px, deck + 10), (px + span, deck + 10), (px + span, deck + span * 0.42), (px + span * 0.86, deck + span * 0.26), (px + span / 2, deck + span * 0.18), (px + span * 0.14, deck + span * 0.26), (px, deck + span * 0.42)], stone)
    h, wide = (58, 82) if c else (92, 132)
    front = s.w - s.left - h * 2.3
    engine(s.sky, front, deck, h)
    for i, who in enumerate(("Mina", "Owen", "Jules", "Alex")):
        t = carriage(s.sky, who, front - (i + 1) * (wide + 5), deck, wide, h)
        a = h * 0.62
        win = shape(t, "Window", (wide - a * 1.5) / 2, h * 0.17, a * 1.5, a, LIT, 1, 5)
        avatar(win, who, a * 0.25 + a * 0.06, a * 0.06, a * 0.88)
    y = s.base + (12 if c else 22)
    for at, clock, what in ((s.left, "19:50", "First hello"), (s.left + (120 if c else 170), "04:30", "Last goodbye")):
        words(s.sky, clock, at, y, 120, 3)
        words(s.sky, what, at, y + 26, 120, 6, soft=True)
    arrow = icon(s.sky, ARROW, s.left + (78 if c else 108), y + 4, 18, 0)
    arrow["name"] = "To"
    return s.frame


def rooms(group, size, x):
    """The rooms as stations on one line."""
    s = Stage(group, "Home station", "Rooms", size, x)
    c = s.compact
    s.say("Your home station", "Green Room", ["290 h on Night Shift", "At most 14 people at once, on 1 January"])
    w, h = (400, 268) if c else (590, 420)
    x0, y0 = s.w - s.left - w, s.base - h - (44 if c else 90)
    for leg in (0.12, 0.88):
        shape(s.sky, "Post", x0 + w * leg - 4, y0 + h, 8, s.base - y0 - h, "#0b1c2a")
    board = edge(shape(s.sky, "Line map", x0, y0, w, h, "#0d2030", 1, 14), "#ffffff", 0.2, 2)
    points = [(0.19, 0.21), (0.19, 0.47), (0.33, 0.67), (0.33, 0.87)]
    at = [(px * w * 0.8, py * h) for px, py in points]
    thick = 8 if c else 12
    for (ax, ay), (bx, by) in zip(at, at[1:]):
        bar(board, "Line", ax, ay, bx, by, thick, NEON)
    for i, ((name, server, hours), (px, py)) in enumerate(zip(ROOMS, at)):
        d = (52 if c else 84) if i == 0 else (22 if c else 32) - i * 2
        if i == 0:
            dot(board, "Glow", px, py, d * 1.5, NEON, 0.16)
        dot(board, "Station", px, py, d, NEON)
        dot(board, "Middle", px, py, d - (12 if c else 18) if i == 0 else d - 8, "#f2f5f6")
        left = px + (42 if c else 66) if i == 0 else px + (24 if c else 36)
        words(board, name, left, py - (22 if c else 24), w * 0.5, 3 if i == 0 else 5)
        words(board, server, left, py + (2 if c else 4), w * 0.5, 6, soft=True)
        words(board, f"{hours} h", w - 100 - (18 if c else 28), py - 12, 100, 3 if i == 0 else 5, align="right")
    return s.frame


def talk(group, size, x):
    """Two ridges: everyone's voices behind, the member's own in front."""
    s = Stage(group, "Talking", "Talk", size, x)
    c = s.compact
    s.say("You talked for", "107 h", ["4 of every 10 minutes of talk were yours", "Longest without a pause: 6 min 3 s, in Backstage"])
    left, right = s.w * (0.36 if c else 0.4), s.w - s.left
    step = (right - left) / 12
    k = (260 if c else 430) / 51
    floor = s.base - (52 if c else 70)
    art = box(s.sky, "Voices", 0, 0, s.w, s.base, None)
    order = s.sky["children"]
    order.remove(art["id"])
    order.insert(order.index(part(s.sky, "Embankment")["id"]), art["id"])
    for name, share, color in (("Everyone you heard", 1, "#4a2f5e"), ("You", 0.41, "#ffb27a")):
        points = [(left - step * 0.8, s.base), (left - step * 0.3, floor)]
        for i, hours in enumerate(HOURS):
            top = floor - hours * k * share
            points += [(left + (i + 0.5) * step, top), (left + (i + 1) * step, floor - min(hours, HOURS[(i + 1) % 12]) * k * share * 0.45)]
        points[-1] = (right + step * 0.3, floor)
        points.append((min(s.w, right + step * 0.8), s.base))
        area(art, name, points, color)
    for i in range(12):
        words(art, MONTHS[i], left + i * step - 6, floor + 4, step + 12, 7, align="center", color=PRINT)
    y = s.base + (26 if c else 34)
    dx = s.left
    for name, color, wide in (("You", "#ffb27a", 60), ("Everyone you heard, 154 h", "#8d63ad", 200)):
        dot(s.sky, "Key", dx + 5, y + 9, 10, color)
        words(s.sky, name, dx + 18, y, wide, 6, soft=True)
        dx += wide
    return s.frame


def turned(item, degrees):
    """Turn an item about its middle."""
    x, y = item["transform"][4:]
    w, h = item["width"], item["height"]
    c, s = math.cos(math.radians(degrees)), math.sin(math.radians(degrees))
    item["transform"] = [c, s, -s, c, x + w / 2 - c * w / 2 + s * h / 2, y + h / 2 - s * w / 2 - c * h / 2]
    return item


def chat(group, size, x):
    """Three postcards."""
    s = Stage(group, "Chat", "Chat", size, x)
    c = s.compact
    s.say("You wrote", "14,620\nmessages", ["113,000 words, about 226 pages of a book"])
    w, h = (304, 92) if c else (430, 142)
    cards = [("Most loved message", "music · 6 August", "19 reactions", None, -2.5), ("Biggest fan", "Mina", "486 reactions to you", "Mina", 2), ("Reply buddy", "Jules", "634 replies between you", "Jules", -1.5)]
    y = 192 if c else 104
    for i, (title, text, more, who, turn) in enumerate(cards):
        x0 = s.w - s.left - w - ((8, 44, 14) if c else (30, 130, 50))[i]
        card = shape(s.sky, title, x0, y, w, h, PAPER, 1, 5)
        pad = 14 if c else 22
        words(card, title, pad, pad - 3, w * 0.6, 6, color="#6a5560")
        if not who:
            icon(card, HASH, pad - 1, h / 2 - (10 if c else 12), 18, color=PRINT)
        words(card, text, pad + (0 if who else 21), h / 2 - (12 if c else 14), w * 0.6, 5 if c else 3, color=PRINT)
        words(card, more, pad, h / 2 + (12 if c else 18), w * 0.62, 6, color="#4a3a48")
        side = 52 if c else 84
        if who:
            stamp = edge(shape(card, "Stamp", w - side - pad, pad, side, side * 1.12, "#ffffff", 1, 2), "#c9a98c", 1, 2)
            avatar(stamp, who, side * 0.12, side * 0.18, side * 0.76)
        else:
            button(card, "Open", w - (76 if c else 84) - pad, (h - 36) / 2, 76 if c else 84, 36)
        turned(card, turn)
        y += h + (12 if c else 30)
    return s.frame


def emoji(group, size, x):
    """Stickers on a suitcase. A bigger sticker was used more."""
    s = Stage(group, "Emoji", "Emoji", size, x)
    c = s.compact
    s.say("Your emoji", "🔥 861 times", ["You cheer most for Owen: 431 reactions"])
    w, h = (370, 236) if c else (590, 392)
    x0, y0 = s.w - s.left - w - (0 if c else 20), s.base - h - (22 if c else 32)
    hw, hh = w * 0.26, 26 if c else 42
    handle = edge(shape(s.sky, "Handle", x0 + (w - hw) / 2, y0 - hh + 8, hw, hh + 10, "#000000", 0, 12), "#3b2330", 1, 7 if c else 11)
    handle["fills"] = []
    case = shape(s.sky, "Suitcase", x0, y0, w, h, "#a5563f", 1, 20 if c else 30)
    for bx in (0.1, 0.87):
        shape(case, "Strap", w * bx, 0, w * 0.035, h, "#5f2f2c")
    for cx, cy in ((0, 0), (1, 0), (0, 1), (1, 1)):
        k = 34 if c else 54
        corner = shape(case, "Corner", cx * (w - k), cy * (h - k), k, k, "#5f2f2c")
        corner["corners"]["radii"] = [[20 if c else 30, 0, k, 0], [0, 20 if c else 30, 0, k], [0, k, 0, 20 if c else 30], [k, 0, 20 if c else 30, 0]][cx + 2 * cy]
    case["clip"] = True
    for text, count, cx, cy, d, color, turn in (("🔥", 861, 0.35, 0.5, 0.74, "#fff1d9", -6), ("😂", 474, 0.66, 0.31, 0.46, "#ffd9c2", 5), ("👍", 349, 0.62, 0.77, 0.38, "#cfe9ff", -4), ("🎉", 171, 0.81, 0.64, 0.28, "#e3d5ff", 8)):
        d *= h
        round_ = edge(shape(case, text, cx * w - d / 2, cy * h - d / 2, d, d, color, 1, d / 2), "#ffffff", 1, 3 if c else 5)
        big(round_, text, 0, d * 0.13, d, d * 0.44, align="center")
        words(round_, str(count), 0, d * 0.66, d, 7 if d < 80 else 5 if d < 200 else 3, align="center", color=PRINT)
        turned(round_, turn)
    # The train passes in front.
    small = part(s.sky, "Train")["id"]
    s.sky["children"].remove(small)
    s.sky["children"].append(small)
    return s.frame


def shares(group, size, x):
    """The cinema carriage."""
    s = Stage(group, "Screen sharing", "Shares", size, x, False)
    c = s.compact
    s.say("Screen sharing", "148 h\nwatched", ["And 59 h of your own screen,", "for up to 11 at once"])
    w, h = (400, 268) if c else (690, 440)
    x0, d = s.w - s.left - w, 24 if c else 40
    top = s.base - h - d * 0.55
    shape(s.sky, "Coupling", x0 - 60, s.base - d * 1.4, 60, 6, WHEEL)
    wheels(s.sky, [x0 + w * k for k in (0.07, 0.16, 0.84, 0.93)], s.base, d)
    body = shape(s.sky, "Cinema carriage", x0, top, w, h, TRAIN, 1, 16)
    shape(s.sky, "Roof", x0 + 12, top - (12 if c else 18), w - 24, 18 if c else 26, ROOF, 1, 9)
    shape(body, "Stripe", 0, h - (16 if c else 26), w, 3 if c else 5, STRIPE)
    m = 14 if c else 24
    ih = h - m - (26 if c else 44)
    inside_ = shape(body, "Inside", m, m, w - 2 * m, ih, "#171a34", 1, 8)
    iw = w - 2 * m
    sw, sh = iw * 0.62, ih * 0.68
    shape(inside_, "Glow", (iw - sw) / 2 - 14, ih * 0.07 - 14, sw + 28, sh + 28, "#cfe3ff", 0.1, 20)
    screen = shape(inside_, "Big screen", (iw - sw) / 2, ih * 0.07, sw, sh, "#dfeaff", 1, 6)
    a = 56 if c else 112
    avatar(screen, "Mina", (sw - a) / 2, sh * 0.1, a)
    words(screen, "You watched Mina most", 0, sh * 0.1 + a + (8 if c else 18), sw, 5 if c else 3, align="center", color="#1a2140")
    words(screen, "90 h", 0, sh * 0.1 + a + (28 if c else 46), sw, 5 if c else 4, align="center", color="#1a2140")
    for i in range(11):
        r = (15 if c else 26) + (i * 7) % 4
        cx = (i + 0.5) * iw / 11
        dot(inside_, "Head", cx, ih - r * 1.05, r, "#070a16")
        seat = shape(inside_, "Seat", cx - r * 0.85, ih - r * 0.62, r * 1.7, r * 0.62, "#8f3540")
        seat["corners"]["radii"] = [r * 0.3, r * 0.3, 0, 0]
    return s.frame


def ticket(parent, x, y, w, h, title, lines, who, c, foot="2027"):
    """A ticket with a stub. The round cuts show what is behind it."""
    t = shape(parent, "Ticket", x, y, w, h, PAPER, 1, 12)
    stub = w * 0.74
    for i in range(int(h / 14)):
        shape(t, "Perforation", stub - 1, 8 + i * 14, 2, 7, "#c9a98c")
    return t, stub


def you(group, size, x):
    s = Stage(group, "What you are", "You", size, x)
    c = s.compact
    s.say("Your ticket says", "Last one out", ["You turned off the lights 82 times,", "on 3 of every 10 evenings", "In July it said Night owl"])
    w, h = (430, 206) if c else (640, 300)
    x0, y0 = s.w - s.left - w - (4 if c else 16), s.base - h - (52 if c else 104)
    t, stub = ticket(s.sky, x0, y0, w, h, "", (), "Alex", c)
    pad = 20 if c else 32
    a = 54 if c else 84
    avatar(t, "Alex", pad, pad, a)
    words(t, "Passenger", pad + a + 14, pad + (4 if c else 14), 200, 6, color="#6a5560")
    words(t, "Alex", pad + a + 14, pad + (24 if c else 36), 200, 3, color=PRINT)
    big(t, "Last one out", pad, pad + a + (10 if c else 22), stub - pad, 34 if c else 52, color=PRINT)
    facts = (("Lights out", "82 times"), ("Latest", "05:35"), ("Also", "Night owl"))
    for i, (name, value) in enumerate(facts):
        fx = pad + i * (stub - pad) / 3
        words(t, name, fx, h - pad - (38 if c else 44), 110, 7, color="#6a5560")
        words(t, value, fx, h - pad - (20 if c else 24), 130, 5, color=PRINT)
    side = w - stub
    big(t, "20\n27", stub, h / 2 - (40 if c else 60), side, 36 if c else 54, 2, align="center", color=TRAIN)
    sky = mix(s.colors[1], s.colors[2], 0.7)
    for cy in (0, h):
        dot(t, "Cut", stub, cy, 22 if c else 32, sky)
    t["clip"] = True
    turned(t, -3)
    return s.frame


FACTS = [("With friends", "432 h"), ("Most with", "Mina"), ("Longest night", "8 h 40 min"), ("Home room", "Green Room"), ("Messages", "14,620"), ("Most used", "🔥 861")]


def end(group, size, x, name="Arrival", title="That was your 2027", kicker="Next stop, 2028", counting=False):
    """Fireworks over the city where the half-year review was told."""
    s = Stage(group, name, "End", size, x)
    c = s.compact
    k = 0.6 if c else 1
    sky = box(s.sky, "Fireworks", 0, 0, s.w, s.base, None)
    order = s.sky["children"]
    order.remove(sky["id"])
    order.insert(order.index(part(s.sky, "Land")["id"]), sky["id"])
    for cx, cy, d, color in ((0.66, 0.2, 74, "#ffb46b"), (0.82, 0.13, 100, "#ff9ec4"), (0.94, 0.3, 66, "#8fd0ff")):
        for ring, dots in ((0.45, 10), (0.75, 14), (1, 18)):
            for i in range(dots):
                a = 2 * math.pi * (i + ring) / dots
                dot(sky, "Spark", s.w * cx + d * k * ring * math.cos(a), s.base * cy + 30 + d * k * ring * math.sin(a), (5 - 2 * ring) * (0.8 if c else 1.1), color, 1.1 - ring * 0.5)
    y = s.say(kicker, title, [], s.w - 2 * s.left, 40 if c else 60)
    w, tall = s.w - 2 * s.left, 172 if c else 212
    card = edge(shape(s.sky, "In short", s.left, y + 8, w, tall, "#121735", 0.94, 14))
    for i, (fact, value) in enumerate(FACTS):
        r, col = divmod(i, 3)
        cx, cy = 24 + col * (w - 24) / 3, (20 if c else 28) + r * (72 if c else 88)
        words(card, fact, cx, cy, 200, 6, soft=True)
        words(card, value, cx, cy + 22, (w - 24) / 3 - 12, 2)
    y += 8 + tall + (16 if c else 24)
    button(s.sky, "Make a picture", s.left, y, 148)
    button(s.sky, "Open your stats", s.left + 160, y, 148)
    button(s.sky, "Watch again", s.left + 320, y, 124)
    if counting:
        s.note("Still counting. The last days are added by New Year.")
    return s.frame


def poster(parent, x, y, side, names=False, rooms_=False, me=True):
    """The picture itself. It is always 1080 by 1080."""
    k = side / 1080
    p = shape(parent, "Picture", x, y, side, side, "#1b2350", 1, 10)
    fade(p, [("#131a40", 0), ("#44457c", 0.5), ("#d08fa3", 0.8), ("#d08fa3", 1)])
    p["clip"] = True
    base = 930 * k
    peaks = [(-20, base), (0, 760 * k), (130 * k, 610 * k), (260 * k, 740 * k), (420 * k, 560 * k), (590 * k, 750 * k), (740 * k, 640 * k), (880 * k, 740 * k), (1000 * k, 590 * k), (1100 * k, 720 * k), (1100 * k, base)]
    area(p, "Mountains", peaks, "#4b5089")
    area(p, "Hills", [(-20, base), (-20, 830 * k), (180 * k, 790 * k), (420 * k, 840 * k), (700 * k, 780 * k), (900 * k, 820 * k), (1100 * k, 790 * k), (1100 * k, base)], "#8794c6")
    for i in range(40):
        dot(p, "Snowflake", (i * 211 + 37) % 1080 * k, (560 + (i * 127) % 360) * k, (5 + i % 4) * k, "#ffffff", 0.6)
    shape(p, "Ground", 0, base, side, side - base, GROUND)
    engine(p, 800 * k, base, 88 * k)
    for i in range(5):
        carriage(p, "Carriage", (800 - (i + 1) * 186) * k, base, 180 * k, 88 * k, 5, 1, 5)
    pad = 64 * k
    if me:
        avatar(p, "Alex", pad, pad, 84 * k)
        big(p, "Alex’s 2027", pad + 108 * k, pad + 16 * k, side, 46 * k)
    else:
        big(p, "2027", pad, pad + 16 * k, side, 46 * k)
    big(p, "432 h", pad, 184 * k, side, 150 * k)
    big(p, "with friends", pad, 346 * k, side, 46 * k)
    facts = [("Most with", "Mina") if names else ("Friends", "34"), ("Home room", "Green Room") if rooms_ else ("Longest night", "8 h 40 min"), ("I am", "Last one out")]
    for i, (name, value) in enumerate(facts):
        fx = pad + (0, 320, 650)[i] * k
        big(p, name, fx, 444 * k, 340 * k, 26 * k)
        big(p, value, fx, 480 * k, 380 * k, 44 * k)
    big(p, "Sideband", pad, 982 * k, side, 34 * k)
    return p


def picture(group, size, x, name="Picture", on=(), done=None):
    """What goes on the picture is the member's choice. Names start off."""
    compact = size == "compact"
    s = Stage(group, name, "End", size, x, False)
    c, sky = s.compact, s.sky
    for item in kids(sky)[:]:
        if item["name"] in ("Scenes", "Start", "Done", "Back", "Land", "Embankment", "Rail", "Star"):
            sky["children"].remove(item["id"])
            for child in list(walk(item)):
                nodes.pop(str(child["id"]))
    ink(sky, "Panel")
    words(sky, "Make a picture", s.left, 18 if c else 24, 400, 2 if c else 1)
    side = 456 if c else 624
    top = 76 if c else 104
    poster(sky, s.left, top, side, "Friends’ names" in on, "Room names" in on)
    x0 = s.left + side + (24 if c else 64)
    w = s.w - s.left - x0
    y = top
    words(sky, "Show", x0, y, w, 3)
    y += 36 if c else 44
    for text, more in (("Your name and photo", None), ("Friends’ names", "Ask them first" if not c else "Ask first"), ("Room names", None)):
        row = box(sky, text, x0, y, w, 40, None)
        chosen = text == "Your name and photo" or text in on
        check = box(row, "Checkbox", 0, 2, 20, 20, "Mint" if chosen else "Raised", 5)
        if chosen:
            bar(check, "Tick", 4.5, 10.5, 8.5, 14.5, 2, "#10161c")
            bar(check, "Tick", 8.5, 14.5, 15.5, 6, 2, "#10161c")
        else:
            ink(check, "Edge", "stroke")
            check["stroke"] = {"weight": 1, "align": "inside"}
        label(row, text, 30, 2, w - 30, 5, "Ink", 2 if c and len(text) > 14 else 1)
        if more:
            label(row, more, 30, 22, w - 30, 6, "Secondary")
        y += (52 if more or c else 40) + (4 if more and not c else 0)
    y += 8 if c else 12
    if c:
        button(sky, "Save picture…", x0, y, w, color="Coral", tone="On coral")
        button(sky, "Copy picture", x0, y + 52, w)
        y += 108
    else:
        button(sky, "Save picture…", x0, y, 148, color="Coral", tone="On coral")
        button(sky, "Copy picture", x0 + 160, y, 136)
        y += 60
    tone = "Secondary"
    text = "Made on this computer. Sideband doesn’t post it anywhere."
    if done == "copied":
        text, tone = "Copied. Paste it in a chat.", "Mint"
    if done == "failed":
        text, tone = "Couldn’t save the picture. Try another folder.", "Alert"
    label(sky, text, x0, y, w, 6, tone, 3 if c else 2)
    back = button(sky, "Back to the review", x0, top + side - 40, w if c else 164)
    back["name"] = "Back to the review"
    return s.frame


def invite(parent, x, y, w, compact, home):
    """The way in: on Home until February, later on the year in Your stats."""
    h = 84 if compact else 96
    card = box(parent, "Year in review", x, y, w, h, "Panel", 12)
    fade(card, [("#1b2350", 0), ("#4a4a80", 0.6), ("#b98199", 1)])
    card["clip"] = True
    k = h / 96
    art = box(card, "Train", 0, 0, w, h, None)
    left, right = w * 0.4, w - (240 if home or not compact else 240)
    area(art, "Mountains", [(left - 40, h), (left + 40, h * 0.5), (left + 110, h * 0.8), (left + 200, h * 0.34), (left + 290, h * 0.76), (left + 370, h * 0.45), (left + 470, h)] if not compact else [(left - 20, h), (left + 40, h * 0.55), (left + 80, h * 0.75), (left + 130, h * 0.42), (left + 190, h)], "#4b5089")
    for i in range(12 if compact else 24):
        dot(art, "Snowflake", left + (i * 197 + 31) % (right - left), 10 + (i * i * 23 + i * 17) % (h - 44), 3, "#ffffff", 0.6)
    size = 26 * k
    front = right - size * 2.4
    engine(art, front, h, size)
    for i in range(2 if compact else 5):
        carriage(art, "Carriage", front - (i + 1) * (size * 2 + 3), h, size * 2, size, 4, 1, 4)
    pad = 20 if compact else 24
    words(card, "Your 2027", pad, h / 2 - 26, 260, 3)
    words(card, "The whole year, as one train ride", pad, h / 2 + 2, 280, 6, soft=True)
    button(card, "Watch", w - pad - 96, (h - 40) / 2, 96, color="Coral", tone="On coral")
    name = "Not now" if home else "First half"
    button(card, name, w - pad - 96 - 12 - 96, (h - 40) / 2, 96)
    return card


def home(group, size, x):
    compact = size == "compact"
    f = clone(group, frame(f"Home · Your stats · {size}"))
    f.update(name=f"Home · Year in review · {size}", transform=[1, 0, 0, 1, x, 40])
    top, w, left = (76, 656, 84) if compact else (176, 1104, 120)
    by = 84 + 12 if compact else 96 + 20
    for item in kids(f):
        if item["name"] not in ("Servers", "Home toolbar") and item["transform"][5] >= top:
            item["transform"][5] += by
    invite(f, left, top, w, compact, True)
    return f


def inside(f, name):
    return next(i for i in walk(f) if i["name"] == name)


def year(group, size, x):
    """The half-year row makes room for the year. Its story stays, one button away."""
    compact = size == "compact"
    f = clone(group, frame(f"Your stats · Year with the review · {size}"))
    f.update(name=f"Your stats · Year with both reviews · {size}", transform=[1, 0, 0, 1, x, 40])
    old = part(f, "Half-year review")
    ox, oy = old["transform"][4:]
    f["children"].remove(old["id"])
    for child in list(walk(old)):
        nodes.pop(str(child["id"]))
    invite(f, ox, oy, 656 if compact else 1104, compact, False)
    return f


def flow(size, top):
    group = clone(page, node(223405), True)
    group.update(name=f"→ Join a server · Year in review · {size}", transform=[1, 0, 0, 1, 0, top])
    x, made = 40, []

    def put(draw, **extra):
        nonlocal x
        made.append(draw(group, size, x, **extra))
        x += made[-1]["width"] + 60
        return made[-1]

    start = put(home)
    scenes = [put(draw) for draw in (cover, time, people, days, night, rooms, talk, chat, emoji, shares, you, end)]
    plain = put(picture)
    names = put(picture, name="Picture with names", on=("Friends’ names", "Room names"))
    copied = put(picture, name="Picture copied", done="copied")
    failed = put(picture, name="Picture not saved", done="failed")
    stats = put(year)
    early = put(cover, name="Before New Year", lines=("January until today, across all your servers.", "Still counting. The last days are added by New Year."))
    early_end = put(end, name="Arrival before New Year", title="That was your 2027", kicker="Almost there", counting=True)
    late = put(cover, name="Joined in October", title="Your first\nthree months", lines=("October to December, across all your servers.", "Only you can see this."), sign="October")
    gaps = put(cover, name="Some stats unread", warn="Some of your stats couldn’t be read, so numbers may be too low.")
    again = put(time, name="A year to compare with", extra="38 h more than the year before")
    link(inside(start, "Watch"), scenes[0])
    link(inside(stats, "Watch"), scenes[0])
    link(inside(stats, "First half"), frame(f"Review · Cover · {size}"))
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
    for f in (scenes[-1], early_end):
        link(inside(f, "Done"), start)
        link(inside(f, "Make a picture"), plain)
        link(inside(f, "Watch again"), scenes[0])
        link(inside(f, "Open your stats"), stats)
    for f in (plain, names, copied, failed):
        link(inside(f, "Back to the review"), scenes[-1])
        link(inside(f, "Close"), start)
        link(f, scenes[-1], "Escape")
        link(inside(f, "Copy picture"), copied)
        link(inside(f, "Friends’ names"), plain if f is names else names)
        link(inside(f, "Room names"), plain if f is names else names)
    for f in (late, gaps, early):
        link(inside(f, "Start"), scenes[1])
        link(inside(f, "Close"), start)
    group.update(width=x - 20, height=max(f["height"] for f in made) + 80)
    page["flows"].append({"name": f"Year in review · {size}", "start": start["id"]})
    return group["height"]


down = flow("desktop", 0) + 160
down += flow("compact", down) + 160

plan = clone(page, node(223405), True)
plan.update(name="→ Interaction plan · Year in review", width=1880, height=640, transform=[1, 0, 0, 1, 0, down])
boards = {
    "When and how": [
        ("Mid-December, then the year page", "Opens on 15 December at 06:00 and keeps counting until the year’s last night is over. The row is on Home until February, or until Watch or Not now. After that it stays on that year in Your stats, with First half beside it."),
        ("One train ride through the year", "From snow to New Year. The small train gets further with every scene. Next, Back, the bars, Left and Right, Space and Escape work as in the half-year review."),
        ("Movement", "The land goes by, the sky fades and windows light up once. With reduced motion everything is in place at once. Nothing moves on by itself. No sound."),
        ("Enough for a scene", "The same limits as in July. Days needs 10 days with friends, talking needs an hour of your own. Fewer than three scenes in between, and there is no review."),
    ],
    "The picture and what is new": [
        ("A picture you choose to post", "1080 by 1080, made on this computer. Friends’ names and room names start off every time. Direct messages and groups are never on it. Save asks where. Copy is for pasting in a chat."),
        ("Without names", "The number of friends takes the place of Mina, and the longest night takes the place of the room. Facts that aren’t there are left out."),
        ("Compared with yourself", "From 2028 the time scene says how it went against the year before, but only if all of that year was recorded and there was more this time. Never against other people."),
        ("What you are", "The same types as in July, now over the whole year. If the half-year review said something else, the scene says so. The map shows up to four rooms."),
    ],
}
for i, (head, rows) in enumerate(boards.items()):
    board = clone(plan, node(227317))
    board.update(name=head, transform=[1, 0, 0, 1, 40 + i * 900, 40])
    texts = [c for c in kids(board) if c["type"] == "text"]
    for item, text in zip(texts, [head] + [t for row in rows for t in row]):
        item.update(name=text, characters=text)
save()
print(len(page["children"]))
