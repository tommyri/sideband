"""Draft grouped cards and Follow on their own page. Run with python3 -B.

The chat frames start from the approved poster scene (#89), the settings from
Save and apply (#169), and the webhook list from Preview a card (#89). Series,
films, people and addresses are samples.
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
    part,
    save,
    walk,
)

approved = {
    f["name"]: f
    for p in doc["pages"]
    for s in kids(node(p))
    if s["name"] in ("Poster in a card · #89", "Preview a card · #89", "Save and apply · #169")
    for f in kids(s)
}
art = next(n for n in nodes.values() if n.get("name") == "Bergen · Northern lights")
people = {"Mina": 290284, "Owen": 290339, "Jules": 290275}
page = new_page("Drafts · Group and follow (#238)")
sections, frames, actions, cut = [], {}, [], []


def at(item, x, y, scale=1):
    item["transform"] = [scale, 0, 0, scale, x, y]
    return item


def edge(item, token="Edge"):
    ink(item, token, "stroke")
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
    """Use the approved light values. Pictures keep their own colours."""
    if item["name"] == "Poster":
        return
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


def button(p, title, x, y, w, kind="plain", h=36):
    fill, color = {
        "plain": ("Raised", "Ink"),
        "on": ("Voice tint", "Mint"),
    }[kind]
    b = box(p, title, x, y, w, h, fill, 8)
    if kind == "plain":
        edge(b)
    txt(b, title, 0, (h - 20) / 2, w, 5, color, "center")
    return b


# Cards ----------------------------------------------------------------------


def poster(p, x, y, w, h):
    slot = box(p, "Poster", x, y, w, h, "Rail", 8)
    scale = h / 270
    at(clone(slot, art), (w - 480 * scale) / 2, 0, scale)
    txt(slot, "THE LAST", 0, 12, w, 7, "Ink", "center")
    txt(slot, "FERRY", 0, 26, w, 5, "Ink", "center")


def site_button(p, title, host, x, y):
    lead = 14 + measure(title, 5)
    w = round(lead + 10 + measure(host, 7) + 22)
    b = edge(box(p, title + " · " + host, x, y, w, 36, "Raised", 8))
    txt(b, title, 14, 8, lead - 10, 5, "Ink")
    txt(b, host, lead + 6, 9, w - lead - 26, 7, "Muted")
    txt(b, "↗", w - 23, 8, 16, 6, "Secondary", "center")


FERRY = "The harbour has closed for the winter, and someone has to keep the light on."


def written(card, what, x, y, w, compact):
    """The part of the card its author wrote. Returns the y below it."""
    title, note, body, picture = what
    top, bottom = y, y
    if picture:
        size = (84, 126) if compact else (100, 150)
        poster(card, x, y, *size)
        x, w, bottom = x + size[0] + 16, w - size[0] - 16, y + size[1]
    txt(card, title, x, y, w, 3, "Ink")
    txt(card, note, x, y + 30, w, 6)
    y += 50
    if body:
        y += 8
        n = wrap(body, 4, w)
        txt(card, body, x, y, w, 4, "Ink", lines=n)
        y += 24 * n + 16
        site_button(card, "Open in Jellyfin", "jellyfin.example.org", x, y)
        y += 36
    return max(y, bottom, top) + 14


def listed(card, count, lines, shown, x, y, w, compact, key):
    """What Sideband adds to a group: the count, then one line for each post."""
    txt(card, count, x, y, w, 5, "Ink")
    y += 26
    for line in lines[:shown]:
        txt(card, line, x, y, w, 6)
        y += 22
    total = int(count.split()[0])
    if shown > 3:
        if total > shown:
            txt(card, f"and {total - shown} more", x, y, w, 6, "Muted")
            y += 22
        go(txt(card, "Show less", x, y + 4, 120, 5, "Mint"), ("group", compact))
        y += 24
    elif total > shown:
        go(txt(card, f"Show all {total}", x, y + 4, 120, 5, "Mint"), ("open", compact))
        y += 24
    return y + 12


def strip(card, topic, y, state, compact):
    """Sideband's own row. Authors choose the topic's name and nothing else."""
    w = card["width"]
    box(card, "Divider", 1, y, w - 2, 1, "Edge")
    says, title, kind = {
        "new": ("Get notified about " + topic, "Follow", "plain"),
        "on": ("You’ll be notified about " + topic, "✓  Following", "on"),
        "muted": ("Night Shift is muted, so you won’t be notified.", "✓  Following", "on"),
        "failed": ("Couldn’t follow. Nothing changed.", "Try again", "plain"),
    }[state]
    bw = 108 if kind == "on" or state == "failed" else 80
    tall = 58 if state == "muted" else 48
    color = "Alert" if state == "failed" else "Secondary"
    txt(card, says, 16, y + (9 if state == "muted" else 14), w - bw - 40, 6, color)
    if state == "muted":
        go(txt(card, "Change in Settings", 16, y + 29, 180, 5, "Mint"), ("topics", compact))
    b = button(card, title, w - bw - 8, y + (tall - 32) / 2, bw, kind, 32)
    go(b, ("following" if state in ("new", "failed") else "group", compact))
    return y + tall


def draw_card(p, body, x, y, w, compact):
    what, group, topic, state = body
    c = edge(box(p, "Card", x, y, w, 100, "Panel", 12))
    bottom = written(c, what, 16, 16, w - 32, compact)
    if group:
        bottom = listed(c, *group, 16, bottom, w - 32, compact, state)
    c["height"] = strip(c, topic, bottom + 2, state, compact) if topic else bottom + 2
    return c


ferry = ("The Last Ferry", "Season 2", FERRY, True)
low = [
    "1  ·  Low water",
    "2  ·  The spare key",
    "3  ·  Fog signal",
    "4  ·  What the tide left",
    "5  ·  Northbound",
    "6  ·  A light on the wharf",
    "7  ·  Two short, one long",
    "8  ·  The winter timetable",
    "9  ·  Ice in the harbour",
    "10  ·  Last crossing",
]
skies = [f"{n}  ·  {t}" for n, t in enumerate(("First snow", "Dark by four", "The green hour"), 1)]
archive = [f"{1 + i // 10} × {1 + i % 10:02}  ·  Evening news" for i in range(20)]


def season(state="new", shown=3):
    return ferry, ("10 new episodes", low, shown), "The Last Ferry", state


# Conversations --------------------------------------------------------------


def message(p, row, compact):
    who, time, body = row
    x = 20 if compact else 24
    g = box(p, "Message from " + who, 0, 0, p["width"], 1, None)
    left = x + 50 + measure(who, 5) + 10
    txt(g, who, x + 50, 0, left - x - 50, 5, "Ink")
    if who in people:
        src = node(people[who])
        at(clone(g, src), x, 0, 38 / src["width"])
        txt(g, time, left + 2, 1, 60, 7, "Muted")
        txt(g, body, x + 50, 22, p["width"] - x - 70, 4, "Ink")
        g["height"] = 46
        return g
    icon = box(g, who + " icon", x, 0, 38, 38, "Avatar lilac", 10)
    txt(icon, who[0], 0, 9, 38, 5, "On coral", "center")
    tag = box(g, "APP", left, 1, 36, 18, "Raised", 4)
    txt(tag, "APP", 0, 0, 36, 7, "Secondary", "center")
    txt(g, time, left + 46, 1, 60, 7, "Muted")
    c = draw_card(g, body, x + 50, 26, 446 if compact else 520, compact)
    g["height"] = 26 + c["height"]
    return g


ask = ("Owen", "19:02", "Anything new to watch tonight?")
yes = ("Jules", "19:16", "Finally! After dinner?")
single = (
    ("The Quiet Harbour", "Film  ·  2024", None, False),
    None,
    None,
    "new",
)
two = [
    ("Jellyfin", "19:05", single),
    ("Jellyfin", "19:15", (("The Last Ferry", "Season 2", None, False), ("10 new episodes", low, 3), "The Last Ferry", "on")),
    ("Jellyfin", "19:17", (("Northern Skies", "Season 1", None, False), ("6 new episodes", skies, 3), "Northern Skies", "new")),
]
news = (("Evening news", "Archive", None, False), ("214 new episodes", archive, 20), "Evening news", "new")
scenes = {
    "group": ("Ten episodes, one card", [ask, ("Jellyfin", "19:15", season()), yes]),
    "open": ("All ten episodes", [("Jellyfin", "19:15", season(shown=10))]),
    "following": ("Following", [ask, ("Jellyfin", "19:15", season("on")), yes]),
    "two": ("Two seasons and a film", two),
    "light": ("Following · light", [ask, ("Jellyfin", "19:15", season("on")), yes]),
    "muted": ("Following in a muted server", [ask, ("Jellyfin", "19:15", season("muted")), yes]),
    "failed": ("Couldn’t follow", [ask, ("Jellyfin", "19:15", season("failed")), yes]),
    "large": ("A very large import", [("Jellyfin", "02:40", news)]),
}
# Taller than a small window. The reader has scrolled to the end.
SCROLLED = {("open", True), ("two", True), ("large", True)}


def conversation(s, key, compact, row):
    name, rows = scenes[key]
    size = "compact" if compact else "desktop"
    f = frames[key, compact] = clone(s, approved["Poster · " + size])
    at(f, 1544 if compact else 48, 48 + 960 * row)
    f["name"] = f"{name} · {size}"
    history = next(n for n in walk(f) if n["name"] == "Messages")
    for child in kids(history):
        for item in list(walk(child)):
            del nodes[str(item["id"])]
    history["children"] = []
    if compact and len(rows) > 1 and rows[-1] == yes:
        rows = rows[:-1]
    drawn = [message(history, r, compact) for r in rows]
    bottom = history["height"] - 14
    for m in reversed(drawn):
        bottom -= m["height"]
        at(m, 0, bottom)
        bottom -= 14 if compact else 22
    cards = [m for m, r in zip(drawn, rows) if r[0] not in people]
    if cards[0]["transform"][5] < 4 and (key, compact) not in SCROLLED:
        cut.append((key, compact, cards[0]["transform"][5]))
    if key == "light":
        light(f)


def shelf(title, keys):
    s = section(title, 2344, 48 + 960 * len(keys))
    for i, key in enumerate(keys):
        for compact in (False, True):
            conversation(s, key, compact, i)


shelf("Chat and voice · Group and follow", ("group", "open", "following", "two", "light"))
shelf("Chat and voice · Group and follow, other states", ("muted", "failed", "large"))


# Topics in notification settings ----------------------------------------------

settings = section("Settings · Topics you follow", 2344, 48 + 960 * 3)
follows = (("The Last Ferry", "Jellyfin in #general"), ("Backups", "Home server in #general"), ("New maps", "Map club in #maps"))


def topics(key, title, rows, compact, i, gone=None):
    size = "compact" if compact else "desktop"
    f = frames[key, compact] = clone(settings, approved["Notifications · Saved settings · " + size])
    at(f, 1544 if compact else 48, 48 + 960 * i)
    f["name"] = f"{title} · {size}"
    pane = next(n for n in walk(f) if n["name"] == "Preferences")
    foot = 430 if compact else 584
    for child in kids(pane):
        if 60 < child["transform"][5] < foot:
            pane["children"].remove(child["id"])
            for item in list(walk(child)):
                del nodes[str(item["id"])]
    w = pane["width"] - 48
    y = 72
    if not compact:
        # The rows above scroll out of view in a small window.
        txt(pane, "Night Shift", 24, y, w, 3, "Ink")
        txt(pane, "Mute this server", 24, y + 42, 400, 5, "Ink")
        txt(pane, "No alerts from Night Shift, whatever you follow.", 24, y + 64, 500, 6)
        switch = box(pane, "Mute this server", 24 + w - 42, y + 51, 42, 24, "Edge", 12)
        box(switch, "Switch thumb", 3, 3, 18, 18, "Ink", 9)
        box(pane, "Divider", 24, y + 102, w, 1, "Edge")
        txt(pane, "#general", 24, y + 126, 300, 5, "Ink")
        level = edge(box(pane, "Notifications for general", 24 + w - 184, y + 118, 184, 36, "Panel", 8))
        txt(level, "Mentions only", 12, 8, 130, 5, "Ink")
        txt(level, "⌄", 152, 6, 20, 5, "Secondary", "center")
        box(pane, "Divider", 24, y + 172, w, 1, "Edge")
        y += 196
    txt(pane, "Topics you follow", 24, y, w, 3, "Ink")
    if not rows:
        about = "You don’t follow anything in Night Shift yet. Choose Follow on a card in chat."
        txt(pane, about, 24, y + 32, w, 6, lines=wrap(about, 6, w))
        return
    about = "A new post counts as a mention, for you only. Nobody else can see this list."
    n = wrap(about, 6, w)
    txt(pane, about, 24, y + 32, w, 6, lines=n)
    y += 46 + 20 * n
    for name, where in rows:
        off = name == gone
        txt(pane, name, 24, y + 8, w - 130, 5, "Muted" if off else "Ink")
        txt(pane, "Not following" if off else where, 24, y + 29, w - 130, 7, "Muted")
        b = button(pane, "Follow" if off else "Unfollow", 24 + w - 96, y + 11, 96, h=34)
        if name == follows[0][0]:
            go(b, ("topics" if off else "gone", compact))
        y += 58
        if (name, where) != rows[-1]:
            box(pane, "Divider", 24, y - 1, w, 1, "Edge")


for compact in (False, True):
    topics("topics", "Topics you follow", follows, compact, 0)
    topics("gone", "Unfollowed", follows, compact, 1, "The Last Ferry")
    topics("none", "No topics yet", (), compact, 2)


# A waiting group in webhook settings --------------------------------------------

admin = section("Server administration · A group is waiting", 1536, 48 + 960)
f = frames["waiting", False] = clone(admin, approved["Webhooks · desktop"])
at(f, 48, 48)
f["name"] = "A group is waiting · desktop"
editor = next(n for n in walk(f) if any(c["name"] == "Webhook history" for c in kids(n)))
for child in kids(editor):
    if child["transform"][5] >= 350:
        child["transform"][5] += 72
row = box(editor, "Waiting", 28, 358, 744, 54, "Panel", 8)
txt(row, "The Last Ferry  ·  Season 2", 14, 8, 400, 5, "Ink")
txt(row, "7 posts so far. They go out as one card at 19:15, or later if more arrive.", 14, 29, 560, 7)
go(button(row, "Post now", 640, 10, 92, h=34), ("group", False))


# Interaction plan -------------------------------------------------------------

plans = section("Interaction plan · Group and follow", 1520, 1080)
plan = frames["plan", False] = box(plans, "One card, and only what you care about", 40, 40, 1440, 1000, "Canvas")
txt(plan, "INTERACTION PLAN     /     GROUP AND FOLLOW     /     DRAFT", 52, 40, 840, 7, "Mint")
txt(plan, "One card, and only what you care about", 52, 76, 1200, 1, "Ink")
lead = "The sender says which posts belong together and what they are about. Members choose what to hear about."
txt(plan, lead, 52, 132, 1200, 4)
rules = [
    (
        "Wait for quiet, then post once",
        "A group is posted ten minutes after its last post. The sender can choose 1 to 30 minutes. It never waits more than an hour. A post without a group goes out at once, like today.",
        "group",
    ),
    (
        "The author’s card, Sideband’s list",
        "The top comes from the newest post in the group. Sideband adds the count and one line for each post, in order. Three lines show, then Show all. After 20 lines, only the number is shown.",
        "open",
    ),
    (
        "Nothing twice, nothing lost",
        "A post with an ID that was already used is ignored. A waiting group survives a restart. Posts that arrive after the card is out start a new group.",
        "two",
    ),
    (
        "Follow belongs to Sideband",
        "The strip under a card is never part of what an author wrote. They only give the topic its name. Groups and topics are separate: episodes group by season, and people follow the series.",
        "following",
    ),
    (
        "A followed post counts as a mention",
        "It gets a badge and an alert, for that member only. A group alerts once, when its card is posted. A channel set to None, a muted server and Do not disturb still win, and the strip says so.",
        "muted",
    ),
    (
        "Your follows are private",
        "They are kept on the server and work on all your devices. Nobody sees them in Sideband, and the sender isn’t told. Losing access to the channel stops the alerts.",
        "topics",
    ),
    (
        "Easy to stop",
        "Choose Following on any card about the topic, or Unfollow in Settings. Both save at once. The row stays until you leave, so a slip is easy to undo.",
        "gone",
    ),
    (
        "Managers can see what is waiting",
        "Webhook settings show each waiting group and when it goes out. Post now sends it early. Revoking the webhook drops it.",
        "waiting",
    ),
]
for i, (title, body, key) in enumerate(rules):
    x, y = 52 + 680 * (i % 2), 186 + 184 * (i // 2)
    box(plan, "Divider", x, y, 630, 1, "Edge")
    txt(plan, title, x, y + 16, 480, 3, "Ink")
    go(txt(plan, "See it ↗", x + 479, y + 19, 149, 5, "Mint", "right"), (key, False))
    txt(plan, body, x, y + 52, 620, 4, "Secondary", lines=wrap(body, 4, 620))
keys = "←  →   Browse          ↓  Compact          ↑  Desktop          Esc   Back to this page"
txt(plan, keys, 52, 944, 900, 5)

order = [*scenes, "topics", "gone", "none"]
for i, key in enumerate(order):
    for compact in (False, True):
        f = frames[key, compact]
        go(f, (order[i - 1], compact), "ArrowLeft")
        go(f, (order[(i + 1) % len(order)], compact), "ArrowRight")
        go(f, (key, not compact), "ArrowUp" if compact else "ArrowDown")
for (key, _), f in list(frames.items()):
    if key != "plan":
        go(f, ("plan", False), "Escape")

assert not cut, cut
y = 0
for s in sections:
    at(s, 0, y)
    y += s["height"] + 150
for control, dest, key in actions:
    link(control, frames[dest], key)
for title, key in (
    ("Group and follow", ("group", False)),
    ("Group and follow · compact", ("group", True)),
    ("Topics you follow", ("topics", False)),
    ("A group is waiting", ("waiting", False)),
    ("How it works", ("plan", False)),
):
    page["flows"].append({"name": title, "start": frames[key]["id"], "description": frames[key]["name"]})
save()
for f in frames.values():
    print(f["id"], f["name"])
