"""Draft Follow under a plain text post on its own page. Run with python3 -B.

Every frame starts from the approved grouped card scene (#238). People, servers
and posts are samples.
"""

from display_settings import LIGHT, rgb
from voice_figcraft import (
    box,
    clone,
    colors,
    doc,
    ink,
    kids,
    label,
    link,
    new_page,
    node,
    nodes,
    save,
    walk,
)

approved = {
    f["name"]: f
    for p in doc["pages"]
    for s in kids(node(p))
    if s["name"] == "Group and follow · #238"
    for f in kids(s)
}
people = {"Mina": 290284, "Owen": 290339, "Jules": 290275}
page = new_page("Drafts · Follow without a card (#238)")
sections, frames, actions = [], {}, []


def at(item, x, y, scale=1):
    item["transform"] = [scale, 0, 0, scale, x, y]
    return item


def edge(item):
    ink(item, "Edge", "stroke")
    item["stroke"] = {"weight": 1, "align": "inside"}
    return item


def txt(p, t, x, y, w, style=6, color="Secondary", align="left", lines=1):
    return label(p, t, x, y, w, style, color, lines, align)


def go(src, target, key=None):
    actions.append((src, target, key))
    return src


def section(title, w, h):
    s = clone(page, node(8816), True)
    s.update(name="→ " + title + " · #238", width=w, height=h)
    sections.append(s)
    return s


def light(item):
    """Use the approved light values."""
    for name, variable in list(item.get("bound", {}).items()):
        token = next((t for t in LIGHT if colors[t][0] == variable), None)
        if token and item.get(name + "s"):
            del item["bound"][name]
            item[name + "s"][0]["color"] = rgb(LIGHT[token])
    if item.get("characters") == "3":
        item.pop("bound", None)
        item["fills"][0]["color"] = rgb("ffffff")
    for child in kids(item):
        light(child)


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


TOPIC = "Backups"
STATES = {
    "new": ("Get notified about " + TOPIC, "Follow", 80),
    "on": ("You’ll be notified about " + TOPIC, "✓  Following", 108),
    "muted": ("Night Shift is muted, so you won’t be notified.", "✓  Following", 108),
    "failed": ("Couldn’t follow. Nothing changed.", "Try again", 108),
}


def follow_row(p, x, y, state, compact):
    """The row from a card, in a box of its own and as wide as a card."""
    says, title, bw = STATES[state]
    w, h = 446 if compact else 520, 58 if state == "muted" else 48
    row = edge(box(p, "Follow " + TOPIC, x, y, w, h, "Panel", 12))
    color = "Alert" if state == "failed" else "Secondary"
    txt(row, says, 16, 9 if state == "muted" else 14, w - bw - 40, 6, color)
    if state == "muted":
        txt(row, "Change in Settings", 16, 29, 180, 5, "Mint")
    on = state in ("on", "muted")
    b = box(row, title, w - bw - 8, (h - 32) / 2, bw, 32, "Voice tint" if on else "Raised", 8)
    if not on:
        edge(b)
    txt(b, title, 0, 6, bw, 5, "Mint" if on else "Ink", "center")
    go(b, ("new" if on else "following", compact))
    return h


def message(p, row, compact):
    who, time, *posts = row
    x = 20 if compact else 24
    g = box(p, "Message from " + who, 0, 0, p["width"], 1, None)
    left = x + 50 + measure(who, 5) + 10
    txt(g, who, x + 50, 0, left - x - 50, 5, "Ink")
    if who in people:
        src = node(people[who])
        at(clone(g, src), x, 0, 38 / src["width"])
        txt(g, time, left + 2, 1, 60, 7, "Muted")
    else:
        icon = box(g, who + " icon", x, 0, 38, 38, "Avatar lilac", 10)
        txt(icon, who[0], 0, 9, 38, 5, "On coral", "center")
        tag = box(g, "APP", left, 1, 36, 18, "Raised", 4)
        txt(tag, "APP", 0, 0, 36, 7, "Secondary", "center")
        txt(g, time, left + 46, 1, 60, 7, "Muted")
    y, w = 22, p["width"] - x - 74
    for post, state in posts:
        n = wrap(post, 4, w)
        txt(g, post, x + 50, y, w, 4, "Ink", lines=n)
        y += 24 * n
        if state:
            y += 8 + follow_row(g, x + 50, y + 8, state, compact)
        y += 6
    g["height"] = y - 6
    return g


ask = ("Mina", "06:58", ("Is there room for the photos from Saturday?", None))
yes = ("Owen", "07:20", ("Plenty. Send them over.", None))
DONE = "The backup is done. It took 12 minutes, and there is 1.2 TB left."


def night(state):
    return [ask, ("Home server", "07:04", (DONE, state)), yes]


several = [
    ask,
    (
        "Home server",
        "07:01",
        ("The backup has started.", None),
        ("The photo shelf is copied.", None),
        (DONE, "new"),
    ),
    yes,
]
scenes = {
    "new": ("Follow below plain text", night("new")),
    "following": ("Following below plain text", night("on")),
    "several": ("Three posts, one row", several),
    "light": ("Following below plain text · light", night("on")),
    "muted": ("Plain text in a muted server", night("muted")),
    "failed": ("Couldn’t follow below plain text", night("failed")),
}


def conversation(s, key, compact, row):
    name, rows = scenes[key]
    size = "compact" if compact else "desktop"
    f = frames[key, compact] = clone(s, approved["Ten episodes, one card · " + size])
    at(f, 1544 if compact else 48, 48 + 960 * row)
    f["name"] = f"{name} · {size}"
    history = next(n for n in walk(f) if n["name"] == "Messages")
    for child in kids(history):
        for item in list(walk(child)):
            del nodes[str(item["id"])]
    history["children"] = []
    bottom = history["height"] - 14
    for m in reversed([message(history, r, compact) for r in rows]):
        bottom -= m["height"]
        at(m, 0, bottom)
        bottom -= 14 if compact else 22
    assert bottom > 0, f["name"]
    if key == "light":
        light(f)


shelf = section("Chat and voice · Follow without a card", 2344, 48 + 960 * len(scenes))
for i, key in enumerate(scenes):
    for compact in (False, True):
        conversation(shelf, key, compact, i)


# Interaction plan -------------------------------------------------------------

plans = section("Interaction plan · Follow without a card", 1520, 700)
plan = frames["plan", False] = box(plans, "The same row, without the card", 40, 40, 1440, 620, "Canvas")
txt(plan, "INTERACTION PLAN     /     FOLLOW WITHOUT A CARD     /     DRAFT", 52, 40, 840, 7, "Mint")
txt(plan, "The same row, without the card", 52, 76, 1200, 1, "Ink")
txt(plan, "A bot that only writes text can name a topic too. Its posts look like any other message.", 52, 132, 1200, 4)
rules = [
    (
        "One row, the same everywhere",
        "The words, the button and what they do are the same as below a card. Here the row has its own box, as wide as a card, because there is no card to hold it.",
        "new",
    ),
    (
        "Below the message, above reactions",
        "The row comes after the text and any files or link previews. The text itself never changes, so it’s clear what the sender wrote and what Sideband added.",
        "following",
    ),
    (
        "Posts in a row share one",
        "When posts about the same topic stand together under one name, only the last one has the row. Another topic, another sender or a pause starts a new one.",
        "several",
    ),
    (
        "Quiet when it should be",
        "A muted server, a channel set to None and Do not disturb still win, and the row says so. Preview a card in webhook settings shows the row too, and there it does nothing.",
        "muted",
    ),
]
for i, (title, body, key) in enumerate(rules):
    x, y = 52 + 680 * (i % 2), 186 + 184 * (i // 2)
    box(plan, "Divider", x, y, 630, 1, "Edge")
    txt(plan, title, x, y + 16, 480, 3, "Ink")
    go(txt(plan, "See it ↗", x + 479, y + 19, 149, 5, "Mint", "right"), (key, False))
    txt(plan, body, x, y + 52, 620, 4, "Secondary", lines=wrap(body, 4, 620))
keys = "←  →   Browse          ↓  Compact          ↑  Desktop          Esc   Back to this page"
txt(plan, keys, 52, 564, 900, 5)

order = list(scenes)
for i, key in enumerate(order):
    for compact in (False, True):
        f = frames[key, compact]
        go(f, (order[i - 1], compact), "ArrowLeft")
        go(f, (order[(i + 1) % len(order)], compact), "ArrowRight")
        go(f, (key, not compact), "ArrowUp" if compact else "ArrowDown")
        go(f, ("plan", False), "Escape")

y = 0
for s in sections:
    at(s, 0, y)
    y += s["height"] + 150
for control, dest, key in actions:
    link(control, frames[dest], key)
for title, key in (
    ("Follow without a card", ("new", False)),
    ("Follow without a card · compact", ("new", True)),
    ("Follow without a card · how it works", ("plan", False)),
):
    page["flows"].append({"name": title, "start": frames[key]["id"], "description": frames[key]["name"]})
save()
for f in frames.values():
    print(f["id"], f["name"])
