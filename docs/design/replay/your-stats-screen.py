"""Draw the Your stats screen for review. Run with python3 -B.

Home gets a Your stats button. The screen shows one month or one year across
all servers. All numbers belong to a made-up October 2027. The plan and the
reasons are in docs/plan/notes/usage-stats.md.
"""

import math
from calendar import monthrange, weekday

from voice_figcraft import box, clone, colors, ink, kids, label, link, new_page, node, nodes, part, save, walk

page = new_page("Drafts · Your stats screen")
HOME = {"desktop": 601820, "compact": 623446}
AVATARS = {"Mina": 668073, "Jules": 668090, "Owen": 668112, "Alex": 667989}
LETTERS = {"Freya": "Avatar sand", "Ravi": "Avatar lilac", "Studio": "Avatar lilac"}
ARROW, USERS, GEAR, HASH, DOWN = 668120, 668017, 668059, 668080, 227540
NIGHT = (("#141a35", 0), ("#352a52", 0.72), ("#74466a", 1))
TOWER, LIT, MOON = "#0f1428", "#ffd58a", "#ffd9a0"

# Minutes with friends for each day of October 2027.
OCTOBER = {
    1: 185, 2: 240, 3: 60, 5: 95, 6: 50, 8: 210, 9: 145, 12: 75, 13: 45, 14: 90, 15: 265,
    16: 400, 17: 80, 18: 35, 19: 110, 20: 65, 21: 55, 23: 190, 26: 40, 29: 150, 30: 205,
}
assert sum(OCTOBER.values()) == 46 * 60 + 30 and len(OCTOBER) == 21
YEAR = [38, 44, 51, 36, 29, 22, 14, 33, 41, 46.7]
NOVEMBER = {
    2: 18, 3: 9, 5: 31, 6: 44, 7: 52, 8: 12, 10: 22, 11: 8, 13: 61, 14: 78, 15: 20, 17: 15,
    18: 26, 20: 49, 21: 66, 22: 11, 24: 19, 25: 7, 27: 38, 28: 26,
}
assert sum(NOVEMBER.values()) == 612
DATA = {
    "month": {
        "people": [
            ("Mina", 31 * 60 + 5, "6 h 20 min just the two of you"),
            ("Owen", 24 * 60 + 40, "2 h 15 min just the two of you"),
            ("Jules", 17 * 60 + 15, "1 h 50 min just the two of you"),
            ("Freya", 9 * 60 + 20, "Always with others"),
            ("Ravi", 6 * 60 + 45, "35 min just the two of you"),
        ],
        "everyone": 14,
        "talking": (38, "9 h 35 min", "15 h 40 min"),
        "moments": [
            ("Longest night", "6 h 40 min", "Saturday 16 October, until 03:40"),
            ("Fullest room", "9 people", "Green Room, Friday 15 October"),
            ("Best streak", "10 days in a row", "12–21 October"),
            ("Home room", "Green Room", "31 h 20 min in Night Shift"),
            ("Longest speech", "4 min 12 s", "Tuesday 19 October, in Green Room"),
            ("Last one out", "7 times", "And first to arrive 4 times"),
        ],
        "counts": (("Messages", "1,284", "On 27 days"), ("Words", "9,870", "About 20 pages of a book"), ("Replies", "212", "58 with Jules")),
        "emoji": (84, 41, 30, 12),
        "loved": "general · 12 October · 11 reactions",
        "pairs": (46, 39, 58),
        "shares": (("Shared", "5 h 20 min", "Up to 6 watching"), ("Watched", "12 h 45 min", "On 11 days"), ("Favourite channel", "Mina", "8 h 10 min watched")),
    },
    "year": {
        "people": [
            ("Mina", 221 * 60 + 10, "38 h 5 min just the two of you"),
            ("Owen", 168 * 60 + 35, "14 h 40 min just the two of you"),
            ("Jules", 126 * 60 + 20, "11 h 25 min just the two of you"),
            ("Freya", 71 * 60 + 45, "2 h 10 min just the two of you"),
            ("Ravi", 48 * 60 + 5, "3 h 55 min just the two of you"),
        ],
        "everyone": 31,
        "talking": (41, "88 h 20 min", "127 h 5 min"),
        "moments": [
            ("Longest night", "7 h 55 min", "Saturday 13 March, until 04:20"),
            ("Fullest room", "14 people", "Green Room, Friday 1 January"),
            ("Best streak", "23 days in a row", "2–24 March"),
            ("Home room", "Green Room", "241 h in Night Shift"),
            ("Longest speech", "6 min 3 s", "Thursday 18 February, in Backstage"),
            ("Last one out", "58 times", "And first to arrive 41 times"),
        ],
        "counts": (("Messages", "11,940", "On 271 days"), ("Words", "92,300", "About 185 pages of a book"), ("Replies", "1,906", "512 with Jules")),
        "emoji": (702, 390, 288, 95),
        "loved": "music · 6 August · 19 reactions",
        "pairs": (401, 356, 512),
        "shares": (("Shared", "48 h 10 min", "Up to 11 watching"), ("Watched", "121 h 30 min", "On 96 days"), ("Favourite channel", "Mina", "74 h 5 min watched")),
    },
}
DAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]


def hm(minutes):
    h, m = divmod(round(minutes), 60)
    return f"{h} h {m} min" if h and m else f"{h} h" if h else f"{m} min"


def rgb(value):
    r, g, b = (int(value[i : i + 2], 16) / 255 for i in (1, 3, 5))
    return {"r": r, "g": g, "b": b, "a": 1}


def paint(item, value, opacity=1):
    """Art colors. They are the same in the light theme, like the covers."""
    item.pop("bound", None)
    item["fills"] = [
        {"type": "solid", "color": rgb(value), "opacity": opacity, "visible": True, "blend": "normal"}
    ]
    return item


def card(parent, name, x, y, w, h, color="Panel", r=10):
    item = ink(box(parent, name, x, y, w, h, color, r), "Edge", "stroke")
    item["stroke"] = {"weight": 1, "align": "inside"}
    return item


def icon(parent, source, x, y, size=18, color="Secondary"):
    item = clone(parent, node(source))
    item["transform"] = [size / 24, 0, 0, size / 24, x, y]
    for child in walk(item):
        if child.get("strokes"):
            ink(child, color, "stroke")
    return item


def turned(parent, name, source, x, y, size, degrees):
    """An icon rotated about its middle, such as an arrow pointing left."""
    item = icon(parent, source, 0, 0, size, "Ink")
    c, s = math.cos(math.radians(degrees)), math.sin(math.radians(degrees))
    k = size / 24
    item["transform"] = [k * c, k * s, -k * s, k * c, x + size / 2 * (1 - c + s), y + size / 2 * (1 - s - c)]
    item["name"] = name
    return item


def bars(parent, x, y, color="Ink"):
    for i, h in enumerate((8, 14, 11)):
        box(parent, "Bar", x + i * 6, y + 16 - h, 3, h, color, 1.5)


def avatar(parent, name, x, y, size):
    if name in AVATARS:
        item = clone(parent, node(AVATARS[name]))
        item["transform"] = [size / 100, 0, 0, size / 100, x, y]
        return item
    item = box(parent, name, x, y, size, size, LETTERS[name], size / 2)
    label(item, name[0], 0, (size - 20) / 2, size, 5, "On coral", align="center")
    return item


def button(parent, name, x, y, w, h=36, color="Raised", tone="Ink"):
    item = box(parent, name, x, y, w, h, color, 8)
    label(item, name, 0, (h - 20) / 2, w, 5, tone, align="center")
    return item


def period(parent, right, y, view, title, step_w, pick_w):
    """Previous and next around the period, then Month or Year."""
    group = card(parent, "Month or year", right - pick_w, y, pick_w, 40, r=10)
    half = (pick_w - 8) / 2
    for i, word in enumerate(("Month", "Year")):
        on = (view == "year") == (i == 1)
        tab = box(group, word, 4 + i * half, 4, half, 32, "Raised" if on else None, 7)
        label(tab, word, 0, 6, half, 5, "Ink" if on else "Secondary", align="center")
    step = card(parent, "Period", right - pick_w - 12 - step_w, y, step_w, 40, r=10)
    turned(step, "Previous", DOWN, 11, 11, 18, 90)
    label(step, title, 40, 10, step_w - 80, 5, "Ink", align="center")
    turned(step, "Next", DOWN, step_w - 29, 11, 18, -90)["opacity"] = 0.4 if title in ("October 2027", "Oct 2027", "2027") else 1
    return right - pick_w - 12 - step_w - 12


def night(parent, x, y, w, h, clear):
    panel = box(parent, "Night sky", x, y, w, h, "Panel", 12)
    panel.pop("bound")
    panel["fills"] = [
        {
            "type": "gradient", "kind": "linear", "opacity": 1, "visible": True, "blend": "normal",
            "stops": [{"color": rgb(c), "position": p} for c, p in NIGHT],
            "from": [0, 0], "to": [0, 1], "width": [1, 0],
        }
    ]
    for i in range(26):
        sx, sy = (i * 197 + 61) % int(w - 40) + 20, (i * 83 + 17) % int(h * 0.5) + 14
        if sx < clear and sy > 14:
            continue
        size = 2 if i % 3 else 3
        paint(box(panel, "Star", sx, sy, size, size, "Ink", size / 2), "#ffffff", 0.5 if i % 2 else 0.8)
    return panel


def skyline(panel, x, base, w, values, unit, columns, ticks, best=None, dim=None, pitch=13):
    """One tower for each value. Every window is `unit`; a part of one counts."""
    slot = w / len(values)
    ww, gap = (4 if columns == 2 else 6), 3
    wh = pitch - gap - (pitch > 10)
    tower = columns * ww + (columns + 1) * gap
    tops = {}
    for i, value in enumerate(values):
        left = x + i * slot + (slot - tower) / 2
        if i in ticks:
            text = label(panel, ticks[i], left + tower / 2 - 30, base + 8, 60, 7, "Secondary", align="center")
            ink(text, "Ink")["opacity"] = 0.8
        if not value:
            continue
        lit = math.ceil(value / unit)
        rows = math.ceil(lit / columns)
        height = rows * pitch + gap + 2
        t = paint(box(panel, f"Tower {i + 1}", left, base - height, tower, height, "Rail"), TOWER)
        t["corners"]["radii"] = [3, 3, 0, 0]
        for k in range(lit):
            r, c = divmod(k, columns)
            window = box(t, "Window", gap + c * (ww + gap), height - (r + 1) * pitch, ww, wh, "Ink", 1)
            paint(window, LIT)
        if dim is not None and i != dim:
            t["opacity"] = 0.45
        tops[i] = (left + tower / 2, base - height)
        if best and i == best[0]:
            text = label(panel, best[1], left + tower / 2 - 50, base - height - 24, 100, 5, "Ink", align="center")
            text["name"] = "Tallest tower"
    line = paint(box(panel, "Street", x, base, w, 1, "Ink"), "#ffffff", 0.35)
    line["name"] = "Street"
    return tops


def key(panel, text, x, y):
    paint(box(panel, "Lit window", x, y + 5, 5, 9, "Ink", 1), LIT)
    ink(label(panel, text, x + 13, y, 230), "Ink")["opacity"] = 0.8


def hero(f, x, y, w, compact, view, dim=None):
    h = 364 if compact else 344
    panel = night(f, x, y, w, h, w if compact else 400)
    if view == "month":
        head = ("Time with friends", "46 h 30 min", "5 h 20 min more than September", "On 21 days")
        days = [OCTOBER.get(d, 0) for d in range(1, 32)]
        chart = (days, 15, 2, {i: str(i + 1) for i in (0, 7, 14, 21, 28)}, (15, "6 h 40 min"))
        window = "One lit window is 15 minutes"
        alone = "3 h 10 min alone in a room isn’t counted"
    elif view == "year":
        head = ("Time with friends", "354 h 40 min", "Almost 15 days without a break", "On 214 days")
        months = "Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec".split()
        chart = ((YEAR + [0, 0]), 1, 4, dict(enumerate(months)), (2, "51 h"))
        window = "One lit window is 1 hour"
        alone = "22 h 50 min alone in a room isn’t counted"
    elif view == "chat":
        head = ("Messages", "612", "71 more than October", "On 20 days")
        days = [NOVEMBER.get(d, 0) for d in range(1, 31)]
        chart = (days, 4, 2, {i: str(i + 1) for i in (0, 7, 14, 21, 28)}, None)
        window = "One lit window is 4 messages"
        alone = "Voice is counted from 25 December 2026"
    else:
        moon(panel, w - 110, 44, 56)
        paint(box(panel, "Street", 28, h - 52, w - 56, 1, "Ink"), "#ffffff", 0.35)
        label(panel, "The lights are still out", 28, 28, w - 56, 2, "Ink")
        ink(label(panel, "Join a voice room or write a message, and your stats show up here.", 28, 68, min(w - 220, 420), 6, "Ink", 2), "Ink")["opacity"] = 0.8
        button(panel, "Back to your servers", 28, 124, 184, 40, "Coral", "On coral")
        return panel, {}
    values, unit, columns, ticks, best = chart
    label(panel, head[0], 28, 24, 300, 5, "Ink")
    label(panel, head[1], 28, 48, 300, 1, "Ink")
    if compact:
        moon(panel, w - 78, 24, 44)
        for i, text in enumerate(head[2:]):
            ink(label(panel, text, 28, 96 + i * 20, 270), "Ink")["opacity"] = 0.8
        key(panel, window, w - 28 - 264, 96)
        ink(label(panel, alone, w - 28 - 264, 116, 264), "Ink")["opacity"] = 0.8
        tops = skyline(panel, 28, h - 40, w - 56, values, unit, columns, ticks, best, dim, 10)
    else:
        moon(panel, w - 96, 28, 52)
        for i, text in enumerate((head[2], head[3])):
            ink(label(panel, text, 28, 100 + i * 22, 270), "Ink")["opacity"] = 0.8
        ink(label(panel, alone, 28, h - 74, 280), "Ink")["opacity"] = 0.8
        key(panel, window, 28, h - 48)
        tops = skyline(panel, 326, h - 48, w - 326 - 28, values, unit, columns, ticks, best, dim)
    return panel, tops


def moon(panel, x, y, size):
    paint(box(panel, "Moon", x, y, size, size, "Ink", size / 2), MOON)


def people(f, x, y, w, data):
    label(f, "Your people", x, y, w, 3, "Ink")
    y += 40
    rows = data["people"]
    most = rows[0][1]
    track = w - 52 - 250 - 104
    for i, (name, minutes, note) in enumerate(rows):
        row = box(f, name, x, y, w, 60, None)
        avatar(row, name, 0, 12, 36)
        label(row, name, 52, 10, 240, 5, "Ink")
        label(row, note, 52, 30, 240)
        box(row, "Together", 302, 26, max(8, track * minutes / most), 8, "Mint", 4)
        label(row, hm(minutes), w - 100, 20, 100, 5, "Ink", align="right")
        if i < len(rows) - 1:
            box(row, "Divider", 52, 59, w - 52, 1, "Edge")
        y += 60
    label(f, f"Show all {data['everyone']} people", x + 52, y + 12, 200, 5, "Mint")
    return y + 32


def week(f, x, y, w, chat=False):
    """Weekday by hour from 06:00, so that a night stays in one piece."""
    label(f, "Your week", x, y, w, 3, "Ink")
    label(f, "Mostly Friday and Saturday, 21 to 00", x, y + 28, w)
    y += 62
    heat = [[0] * 24 for _ in range(7)]
    source, year, month = (NOVEMBER, 2026, 11) if chat else (OCTOBER, 2027, 10)
    assert max(source) <= monthrange(year, month)[1]
    for day, value in source.items():
        row = weekday(year, month, day)
        start = 21 if row in (4, 5) else 20
        if value < 60:
            start = 19 + day % 3
        if row == 6:
            start = 15
        minutes = value * 2.2 if chat else value
        hour = start
        while minutes > 0:
            heat[row][(hour - 6) % 24] += min(60, minutes)
            minutes -= 60
            hour += 1
    top = max(map(max, heat))
    cell = (w - 40) / 24
    for r, line in enumerate(heat):
        label(f, DAYS[r], x, y + r * 20 - 1, 34, 7)
        for c, value in enumerate(line):
            item = box(f, f"{DAYS[r]} {(c + 6) % 24:02}", x + 40 + c * cell, y + r * 20, cell - 2, 18, "Raised", 3)
            if value:
                step = min(4, math.ceil(4 * value / top))
                over = box(item, "Time", 0, 0, cell - 2, 18, "Mint", 3)
                over["opacity"] = (0.28, 0.5, 0.75, 1)[step - 1]
    y += 144
    for c in (0, 6, 12, 18):
        label(f, f"{(c + 6) % 24:02}:00", x + 40 + c * cell, y, 50, 7)
    return y + 18


def talking(f, x, y, w, data):
    label(f, "Talking", x, y, w, 3, "Ink")
    y += 38
    share, mine, others = data["talking"]
    you = (w - 2) * share / 100
    box(f, "You", x, y, you, 12, "Mint", 6)["corners"]["radii"] = [6, 2, 2, 6]
    box(f, "Others", x + you + 2, y, w - 2 - you, 12, "Edge", 6)["corners"]["radii"] = [2, 6, 6, 2]
    label(f, f"You {share}%", x, y + 20, 160, 5, "Ink")
    label(f, mine, x, y + 40, 160)
    label(f, f"Everyone you heard {100 - share}%", x + w - 200, y + 20, 200, 5, "Ink", align="right")
    label(f, others, x + w - 200, y + 40, 200, align="right")
    return y + 60


def figures(f, x, y, w, items, columns):
    """Name, value and detail. The value is the loud part."""
    slot = w / columns
    for i, (name, value, note) in enumerate(items):
        r, c = divmod(i, columns)
        group = box(f, name, x + c * slot, y + r * 100, slot - 20, 80, None)
        label(group, name, 0, 0, slot - 20)
        label(group, value, 0, 22, slot - 20, 2, "Ink")
        label(group, note, 0, 56, slot - 20)
    return y + math.ceil(len(items) / columns) * 100 - 24


def heading(f, title, x, y, w):
    box(f, "Divider", x, y, w, 1, "Edge")
    label(f, title, x, y + 28, w, 3, "Ink")
    return y + 72


def reactions(f, x, y, w, counts):
    label(f, "Your reactions", x, y, w)
    for i, (emoji, count) in enumerate(zip("🔥😂👍🎉", counts)):
        chip = box(f, f"{emoji} {count}", x + i * 82, y + 28, 74, 36, "Raised", 8)
        label(chip, emoji, 12, 6, 26, 4, "Ink")
        label(chip, str(count), 40, 8, 30, 5, "Ink")
    return y + 64


def loved(f, x, y, w, where):
    item = card(f, "Most loved message", x, y, w, 76)
    label(item, "Most loved message", 18, 16, w - 150)
    icon(item, HASH, 17, 40, 16)
    label(item, where, 38, 38, w - 150, 5, "Ink")
    button(item, "Open", w - 98, 20, 80)
    return y + 76


def pairs(f, x, y, w, counts):
    fan, cheer, replies = counts
    rows = (
        ("Biggest fan", "Mina", f"{fan} reactions to you"),
        ("You cheer most for", "Owen", f"{cheer} reactions"),
        ("Reply buddy", "Jules", f"{replies} replies between you"),
    )
    for i, (name, who, note) in enumerate(rows):
        row = box(f, name, x, y + i * 44, w, 44, None)
        label(row, name, 0, 12, 140)
        avatar(row, who, 148, 10, 24)
        label(row, who, 182, 12, 70, 5, "Ink")
        label(row, note, w - 170, 12, 170, align="right")
        if i < 2:
            box(row, "Divider", 0, 43, w, 1, "Edge")
    return y + 132


def screen(group, name, size, x, y, view="month", off=False, damaged=False, profiles=False, dim=None):
    compact = size == "compact"
    width, height = (760, 600) if compact else (1280, 800)
    left, w = (84, 656) if compact else (120, 1104)
    f = clone(group, node(HOME[size]), True)
    f.update(name=f"{name} · {size}", transform=[1, 0, 0, 1, x, y])
    rail = clone(f, part(node(HOME[size]), "Servers"))
    title = {"month": "October 2027", "year": "2027", "chat": "November 2026", "empty": ""}[view]
    if compact and view != "year":
        title = title[:3] + title[-5:]
    if compact:
        back = box(f, "Home", left, 18, 36, 36, "Raised", 8)
        turned(back, "Back", ARROW, 9, 9, 18, 180)
        label(f, "Your stats", left + 48, 20, 140, 2, "Ink")
        end = left + w
        if title:
            end = period(f, end, 16, view, title, 168, 128)
        y = 72
    else:
        bar = box(f, "Your stats toolbar", 64, 0, 1216, 64, "Canvas")
        box(bar, "Divider", 0, 63, 1216, 1, "Edge")
        back = box(bar, "Home", 44, 14, 96, 36, None, 8)
        turned(back, "Back", ARROW, 12, 9, 18, 180)
        label(back, "Home", 40, 8, 50, 5, "Ink")
        settings = box(bar, "Stats settings", 1160 - 134, 14, 134, 36, None, 8)
        icon(settings, GEAR, 2, 9)
        label(settings, "Stats settings", 28, 8, 106, 5, "Ink", align="right")
        label(f, "Your stats", left, 88, 300, 1, "Ink")
        label(f, "Across all your servers. Only you can see this.", left, 135, 420)
        end = left + w
        if title:
            end = period(f, end, 101, view, title, 212, 144)
        y = 180
    if profiles:
        wide = 64 if compact else 124
        pick = card(f, "Profile", end - wide, 16 if compact else 101, wide, 40)
        avatar(pick, "Alex", 10, 8, 24)
        if not compact:
            label(pick, "Alex", 44, 10, 50, 5, "Ink")
        icon(pick, DOWN, wide - 26, 12, 16)
    if off or damaged:
        note = card(f, "Notice", left, y, w, 56)
        text = "Recording is off. Nothing new is added." if off else "Couldn’t read some of your stats. These numbers may be too low."
        label(note, text, 18, 18, w - 180, 6, "Secondary" if off else "Alert")
        act = "Open settings" if off else "Try again"
        button(note, act, w - 140, 10, 128)
        y += 72
    panel, tops = hero(f, left, y, w, compact, view, dim)
    if dim is not None:
        cx, top = tops[dim]
        tip = card(f, "Tooltip", left + cx - 226, y + top + 6, 208, 84, "Raised", 8)
        label(tip, "Saturday 16 October", 14, 10, 180, 5, "Ink")
        label(tip, "6 h 40 min with friends", 14, 32, 180)
        label(tip, "20 min alone", 14, 52, 180)
    y += panel["height"] + 36
    if view == "empty":
        f["height"] = height
        return f
    voice = view != "chat"
    data = DATA["year" if view == "year" else "month"]
    if compact:
        if voice:
            y = people(f, left, y, w, data) + 36
        y = week(f, left, y, w, not voice) + 36
        if voice:
            y = talking(f, left, y, w, data) + 36
            y = heading(f, "Moments", left, y, w)
            y = figures(f, left, y, w, data["moments"], 2) + 32
        y = chat(f, left, y, w, compact, voice, data)
    else:
        side = left + 680
        if voice:
            a = people(f, left, y, 632, data)
            b = talking(f, side, week(f, side, y, 424) + 32, 424, data)
            y = heading(f, "Moments", left, max(a, b) + 40, w)
            y = figures(f, left, y, w, data["moments"], 3) + 32
            y = chat(f, left, y, w, compact, voice, data)
        else:
            week(f, left, y, 632, True)
            label(f, "Chat", side, y, 424, 3, "Ink")
            y = early_chat(f, side, y + 40, 424) + 32
            box(f, "Divider", left, y, w, 1, "Edge")
            y = figures(f, left, y + 28, w, EARLY, 3) + 12
    if voice:
        y = heading(f, "Screen sharing", left, y, w)
        y = figures(f, left, y, w, data["shares"], 3) + 16
        label(f, "Voice is counted from 25 December 2026, and messages from when you joined each server.", left, y, w, 7, "Muted")
        y += 18
    f["height"] = max(height, y + 40)
    for item in kids(rail):
        if item["name"] == "Settings":
            item["transform"][5] += f["height"] - height
    rail["height"] = f["height"]
    return f


def early_chat(f, x, y, w):
    """What a month from before voice was recorded has besides messages."""
    y = loved(f, x, y, w, "music · 14 November · 7 reactions") + 8
    return pairs(f, x, y, w, (19, 14, 41))


EARLY = (
    ("Words", "4,310", "About 9 pages of a book"),
    ("Replies", "96", "41 with Jules"),
    ("Links, files and GIFs", "58", "Mostly links"),
)


def chat(f, x, y, w, compact, voice, data):
    y = heading(f, "Chat", x, y, w)
    counts = data["counts"]
    if compact and not voice:
        return early_chat(f, x, figures(f, x, y, w, EARLY, 3) + 24, w) + 12
    if compact:
        y = figures(f, x, y, w, counts, 3) + 12
        y = reactions(f, x, y, w, data["emoji"]) + 24
        y = loved(f, x, y, w, data["loved"]) + 8
        return pairs(f, x, y, w, data["pairs"]) + 32
    a = reactions(f, x, figures(f, x, y, 632, counts, 3) + 16, 632, data["emoji"])
    b = pairs(f, x + 680, loved(f, x + 680, y - 44, 424, data["loved"]) + 8, 424, data["pairs"])
    return max(a, b) + 36


def home(group, size, x, y):
    f = clone(group, node(HOME[size]))
    f.update(name=f"Home · Your stats · {size}", transform=[1, 0, 0, 1, x, y])
    if size == "compact":
        item = card(f, "Your stats", 450, 16, 40, 40)
        bars(item, 13, 12)
    else:
        bar = part(f, "Home toolbar")
        item = box(bar, "Your stats", 898, 14, 116, 36, None, 8)
        bars(item, 6, 10, "Secondary")
        label(item, "Your stats", 33, 8, 80, 5, "Ink")
    return f


def privacy(group, size, x, y):
    # By name: your-stats.py gives the frame a new ID each time.
    f = clone(group, next(n for n in nodes.values() if n["name"] == f"Stats · On · {size}" and n["type"] == "frame"))
    f.update(name=f"Privacy · Open your stats · {size}", transform=[1, 0, 0, 1, x, y])
    pane = part(part(f, "Settings"), "Privacy settings")
    title = part(pane, "Your stats")
    button(pane, "Open your stats", title["transform"][4] + title["width"] - 140, title["transform"][5] - 5, 140)
    return f


def inside(f, name):
    return next(i for i in walk(f) if i["name"] == name and i["type"] == "frame")


def flow(size, top):
    w = 1440 if size == "desktop" else 760
    group = clone(page, node(223405), True)
    group.update(name=f"→ Join a server · Your stats · {size}", transform=[1, 0, 0, 1, 0, top])
    x = 40
    made = []

    def put(draw, *args, **extra):
        nonlocal x
        made.append(draw(group, *args, size, x, 40, **extra) if draw is screen else draw(group, size, x, 40))
        x += made[-1]["width"] + 60
        return made[-1]

    start = put(home)
    month = put(screen, "Your stats · Month")
    year = put(screen, "Your stats · Year", view="year")
    day = put(screen, "Your stats · One day", dim=15)
    early = put(screen, "Your stats · Before voice", view="chat")
    empty = put(screen, "Your stats · Nothing yet", view="empty")
    off = put(screen, "Your stats · Recording off", off=True)
    two = put(screen, "Your stats · Two profiles", profiles=True)
    broken = put(screen, "Your stats · Couldn’t read", damaged=True)
    settings = put(privacy)
    link(inside(start, "Your stats"), month)
    link(inside(settings, "Open your stats"), month)
    for f in (month, year, day, early, empty, off, two, broken):
        link(inside(f, "Home"), start)
        link(f, start, "Escape")
        if f is not empty:
            link(inside(f, "Year"), year)
            link(inside(f, "Month"), month)
        if size == "desktop":
            link(inside(f, "Stats settings"), settings)
    link(inside(month, "Tower 16"), day)
    link(inside(day, "Night sky"), month)
    link(inside(month, "Previous"), early)
    link(inside(early, "Next"), month)
    link(inside(empty, "Back to your servers"), start)
    link(inside(off, "Open settings"), settings)
    link(inside(broken, "Try again"), month)
    group.update(width=x - 20, height=max(f["height"] for f in made) + 80)
    page["flows"].append({"name": f"Your stats screen · {size}", "start": start["id"]})
    return group["height"]


down = flow("desktop", 0) + 160
down += flow("compact", down) + 160

plan = clone(page, node(223405), True)
plan.update(name="→ Interaction plan · Your stats screen", width=1880, height=640, transform=[1, 0, 0, 1, 0, down])
boards = {
    "One screen above your servers": [
        ("Getting there", "Your stats on Home, or Open your stats in Settings → Privacy. Home, Escape and the Sideband mark lead back. Settings closes when it opens the screen. Voice goes on meanwhile."),
        ("Which period", "Opens on the latest month with something in it. Previous and Next step through months or years and stop at the first and last with stats. Left and Right do the same."),
        ("The skyline", "One tower for each day or month. A lit window is 15 minutes, 1 hour or more, chosen so the tallest tower fits. Hover or focus a tower for its numbers. Screen readers get a table."),
        ("Several profiles", "The profile picker shows only when there is more than one profile with stats. The other choices stay."),
    ],
    "Only what there is": [
        ("Leave out, don’t show zero", "A part without anything behind it isn’t drawn. A month from before voice was recorded leads with messages and says when voice starts."),
        ("Not counted as time with friends", "Time alone in a room is told apart. Time in two rooms at once, from two computers, counts once."),
        ("Most loved message", "Only its place is saved, never the text. Open goes to it in its channel. Without a connection to that server, or if the message is gone, the row is left out."),
        ("Off, empty or damaged", "With recording off the earlier numbers stay, with a way to Settings. A month that can’t be read is named as a gap, with Try again."),
    ],
}
for i, (head, rows) in enumerate(boards.items()):
    board = clone(plan, node(227317))
    board.update(name=head, transform=[1, 0, 0, 1, 40 + i * 900, 40])
    texts = [c for c in kids(board) if c["type"] == "text"]
    for item, words in zip(texts, [head] + [t for row in rows for t in row]):
        item.update(name=words, characters=words)
save()
