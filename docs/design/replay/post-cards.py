"""Draft cards in posts from bots and webhooks on their own page. Run with python3 -B.

Every card is drawn by one function from a small description, in the way Sideband
will draw them: the author picks the content and Sideband decides how it looks.
People, posts and addresses are samples. The post format in the preview is an
illustration, not a decision.
"""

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

page = new_page("Drafts · Cards in posts (#89)")
sections, frames, actions, hidden = [], {}, [], []
people = {"Mina": 290284, "Owen": 290339, "Jules": 290275, "Alex": 290442, "Noah": 247777}
arts = {}
for item in list(nodes.values()):
    if item.get("name", "").startswith("Bergen · "):
        arts.setdefault(item["name"].removeprefix("Bergen · "), item)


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


def section(title, w, h):
    s = clone(page, node(8816), True)
    s.update(name="→ " + title + " · #89", width=w, height=h)
    sections.append(s)
    return s


def light(item):
    """Use the approved light values. Pictures keep their own colours."""
    for field, variable in list(item.get("bound", {}).items()):
        token = next((t for t in LIGHT if colors[t][0] == variable), None)
        if token and item.get(field + "s"):
            del item["bound"][field]
            item[field + "s"][0]["color"] = rgb(LIGHT[token])
    for child in kids(item):
        light(child)


# Text sizes ----------------------------------------------------------------

SIZES = {1: 36, 2: 24, 3: 19, 4: 16, 5: 14, 6: 13, 7: 12}
HEIGHTS = {1: 45, 2: 32, 3: 26, 4: 24, 5: 20, 6: 20, 7: 18}


def measure(t, style):
    """Close enough to Inter to lay out rows and count lines."""
    total = 0
    for c in t:
        total += (
            0.28
            if c in " iljI.,:;'’|!·"
            else 0.38
            if c in "ftr-()/"
            else 0.86
            if c in "mwMW"
            else 0.67
            if c.isupper()
            else 0.57
        )
    return total * SIZES[style] * (1.05 if style in (1, 2, 3, 5) else 1)


def wrap(t, style, w):
    lines, room = 1, w
    for word in t.split():
        need = measure(word + " ", style)
        if need > room:
            lines, room = lines + 1, w
        room -= need
    return lines


# Cards ----------------------------------------------------------------------


def art(p, name, x, y, w, h, radius):
    f = box(p, "Picture · " + name, x, y, w, h, "Rail", radius)
    scale = max(w / 480, h / 270)
    at(clone(f, arts[name]), (w - 480 * scale) / 2, (h - 270 * scale) / 2, scale)
    return f


def button(p, title, x, y, w, kind="plain", h=36):
    b = box(p, title, x, y, w, h, "Coral" if kind == "main" else "Raised", 8)
    if kind != "main":
        edge(b)
    txt(b, title, 0, (h - 20) / 2, w, 5, "On coral" if kind == "main" else "Ink", "center")
    if kind == "off":
        b["opacity"] = 0.5
    return b


def link_width(title, host):
    return round(14 + measure(title, 5) + 10 + measure(host, 7) + 22)


def link_button(p, title, host, x, y):
    w = link_width(title, host)
    b = edge(box(p, title + " · " + host, x, y, w, 36, "Raised", 8))
    lead = 14 + measure(title, 5)
    txt(b, title, 14, 8, lead - 10, 5, "Ink")
    txt(b, host, lead + 6, 9, w - lead - 26, 7, "Muted")
    txt(b, "↗", w - 23, 8, 16, 6, "Secondary", "center")
    return b


def picture(card, name, x, y, w, h, radius, state, compact):
    small = w < 200
    if state in ("shown", "focus"):
        return art(card, name, x, y, w, h, radius)
    slot = box(card, "Picture", x, y, w, h, "Rail", radius)
    if state == "loading":
        if small:
            txt(slot, "Loading…", 0, h / 2 - 9, w, 7, "Muted", "center")
        else:
            txt(slot, "Loading picture…", 0, h / 2 - 10, w, 6, "Muted", "center")
            go(slot, ("event", compact))
    elif small:
        txt(slot, "No picture", 0, h / 2 - 20, w, 7, "Secondary", "center")
        go(txt(slot, "Try again", 0, h / 2, w, 7, "Mint", "center"), ("loading", compact))
    else:
        txt(slot, "Picture unavailable", 16, h / 2 - 22, w - 160, 5, "Ink")
        txt(slot, "Everything else in the card still works.", 16, h / 2 + 2, w - 160, 6)
        go(button(slot, "Try again", w - 120, h / 2 - 18, 104), ("loading", compact))
    return slot


def draw(card, parts, x, y, w, state, compact, top=False):
    """Place a column of elements and return the y below them."""
    for i, (kind, *value) in enumerate(parts):
        if kind == "wide":
            name, about = value
            if state == "off":
                row = box(card, "Picture not loaded", x, y, w, 44, "Rail", 8)
                txt(row, about, 14, 12, w - 140, 6)
                go(txt(row, "Show picture", w - 112, 12, 98, 5, "Mint", "right"), ("event", compact))
                y += 44 + 12
                continue
            bleed = top and i == 0
            pw = card["width"] - 2 if bleed else w
            # Small windows get a lower picture, so one post never fills the chat.
            h = 132 if compact else round(pw * 0.4)
            left, high = (1, 1) if bleed else (x, y)
            slot = picture(card, name, left, high, pw, h, 8, state, compact)
            if bleed:
                slot["corners"]["radii"] = [11, 11, 0, 0]
            y = 1 + h + 14 if bleed else y + h + 12
        elif kind == "beside":
            name, inner = value
            size = 84 if compact else 92
            picture(card, name, x, y, size, size, 8, state, compact)
            bottom = draw(card, inner, x + size + 16, y, w - size - 16, state, compact)
            y = max(y + size + 12, bottom)
        elif kind == "facts":
            step = w / len(value)
            for n, (name, amount) in enumerate(value):
                txt(card, name, x + n * step, y, step - 8, 7, "Muted")
                txt(card, amount, x + n * step, y + 18, step - 8, 5, "Ink")
            y += 38 + 12
        elif kind == "links":
            y += 4
            left = x
            for title, host in value:
                need = link_width(title, host)
                if left > x and left + need > x + w:
                    left, y = x, y + 44
                b = link_button(card, title, host, left, y)
                if state == "focus" and (title, host) == value[0]:
                    edge(b, "Focus", 2)
                left += need + 8
            y += 36 + 12
        elif kind == "more":
            open_ = value[0]
            b = txt(card, "Show less" if open_ else "Show more", x, y - 4, 100, 5, "Mint")
            go(b, ("long" if open_ else "longer", compact))
            y += 20 + 8
        else:
            style, color, gap = {
                "title": (3, "Ink", 4),
                "note": (6, "Secondary", 8),
                "text": (4, "Ink", 12),
                "fallback": (4, "Ink", 12),
            }[kind]
            n = wrap(value[0], style, w)
            txt(card, value[0], x, y, w, style, color, lines=n)
            y += HEIGHTS[style] * n + gap
    return y


def draw_card(p, parts, x, y, w, compact=False, state="shown"):
    c = edge(box(p, "Card", x, y, w, 100, "Panel", 12))
    c["height"] = draw(c, parts, 16, 16, w - 32, state, compact, True) + 4
    return c


def tile(p, name, x, y, tone, size=38):
    """Apps have square corners and people are round, so they never look alike."""
    t = box(p, name + " icon", x, y, size, size, tone, 10 * size / 38)
    txt(t, name[0], 0, (size - 20) / 2, size, 5, "On coral", "center")
    return t


def tag(p, title, x, y, token="Raised", color="Secondary"):
    w = round(measure(title, 7) + 12)
    b = box(p, title, x, y, w, 18, token, 4)
    txt(b, title, 0, 0, w, 7, color, "center")
    return w


tones = {
    "Jellyfin": "Avatar lilac",
    "What’s on": "Avatar sand",
    "New music": "Avatar clay",
    "Home server": "Avatar sage",
    "Reminders": "Avatar sand",
}

season = [
    ("title", "The Last Ferry"),
    ("note", "Season 2   ·   8 episodes"),
    ("text", "The harbour has closed for the winter, and someone has to keep the light on."),
    ("links", ("Open in Jellyfin", "jellyfin.example.org")),
]
event = [
    ("wide", "Blue hour", "Wooden houses on the wharf at blue hour"),
    ("title", "Music on the wharf"),
    ("note", "Saturday at 20:00   ·   Bergenhus Fortress"),
    ("text", "Doors open at 19:00. Bring something warm."),
    ("links", ("Get tickets", "wharf.example"), ("Open map", "maps.example")),
]
album = [
    (
        "beside",
        "Northern lights",
        [
            ("title", "Harbour Lights"),
            ("note", "North Pier   ·   10 tracks"),
            ("links", ("Listen", "northpier.example")),
        ],
    )
]
backup = [
    ("title", "The backup is done"),
    ("facts", ("Took", "12 minutes"), ("Size", "48 GB"), ("Free space", "1.2 TB")),
]
story = [
    ("title", "What changed this week"),
    ("text", "The media shelf has a new disk, so there is room for about 400 more films."),
    ("text", "Subtitles now load for the older shows too. If one is out of step, tell Mina."),
    ("text", "The server restarts on Sunday at 06:00. It should be back within ten minutes."),
]
rest = [
    ("text", "Next up is the photo shelf. Send Mina anything you don’t want moved."),
    ("text", "Thanks to Owen for the disk, and to Noah for finding out why it was so loud."),
]
poll = [
    ("title", "Film for Saturday"),
    ("fallback", "Northern Skies, The Silent Fjord or Last Ferry Home? Reply with your pick."),
]
dentist = [
    ("title", "Dentist tomorrow"),
    ("note", "Tuesday at 09:15"),
    ("text", "You asked me to remind you the day before."),
]


# Conversations --------------------------------------------------------------


def said(who, time, body, about=None):
    return "person", who, time, body, about


def posted(who, time, card, test=False):
    return "app", who, time, card, test


def message(p, row, compact, state):
    kind, who, time, body, extra = row
    x = 20 if compact else 24
    g = box(p, "Message from " + who, 0, 0, p["width"], 1, None)
    if kind == "person":
        copy(g, people[who], x, 0, 38)
        name = measure(who, 5)
        txt(g, who, x + 50, 0, name + 10, 5, "Ink")
        txt(g, time, x + 50 + name + 12, 1, 60, 7, "Muted")
        top = 22
        if extra:
            txt(g, "↳   " + extra, x + 50, top, p["width"] - x - 70, 6, "Muted")
            top += 22
        txt(g, body, x + 50, top, p["width"] - x - 70, 4, "Ink")
        g["height"] = top + 24
        return g
    tile(g, who, x, 0, tones[who])
    left = x + 50 + measure(who, 5) + 10
    txt(g, who, x + 50, 0, left - x - 50, 5, "Ink")
    left += tag(g, "APP", left, 1) + 8
    if extra:
        left += tag(g, "TEST", left, 1, "Voice tint", "Mint") + 8
    txt(g, time, left + 2, 1, 60, 7, "Muted")
    w = 446 if compact else 520
    c = draw_card(g, body, x + 50, 26, w, compact, state)
    g["height"] = 26 + c["height"]
    if state == "focus":
        address = "https://wharf.example/tickets/saturday"
        wide = round(measure(address, 7)) + 24
        tip = edge(box(g, "Full address", x + 66, g["height"] + 4, wide, 30, "Raised", 6))
        txt(tip, address, 0, 6, wide, 7, "Ink", "center")
        g["height"] += 36
    return g


question = said("Owen", "19:02", "Anything new to watch tonight?")
coming = said("Noah", "17:44", "Who’s coming on Saturday?")
scenes = {
    "season": (
        "New season",
        [
            question,
            posted("Jellyfin", "19:05", season),
            said("Jules", "19:06", "Finally! After dinner?", "Jellyfin   Season 2 of The Last Ferry is ready"),
            said("Mina", "19:08", "I’m in. Green Room at eight."),
        ],
        "shown",
    ),
    "event": ("Picture on top", [posted("What’s on", "17:40", event), coming], "shown"),
    "small": (
        "Small picture and facts",
        [
            posted("New music", "09:12", album),
            posted("Home server", "09:30", backup),
            said("Owen", "09:41", "That album is perfect for the ferry."),
        ],
        "shown",
    ),
    "dm": (
        "Direct message from a bot",
        [
            said("Alex", "14:20", "Remind me about the dentist the day before."),
            posted("Reminders", "18:00", dentist),
        ],
        "shown",
    ),
    "test": ("Test post", [question, posted("Jellyfin", "19:05", season, True)], "shown"),
    "loading": ("Loading picture", [posted("What’s on", "17:40", event), coming], "loading"),
    "failed": (
        "Picture unavailable",
        [posted("New music", "09:12", album), posted("What’s on", "17:40", event), coming],
        "failed",
    ),
    "off": ("Previews off", [posted("What’s on", "17:40", event), coming], "off"),
    "focus": ("Keyboard focus", [posted("What’s on", "17:40", event)], "focus"),
    "long": (
        "Long card",
        [posted("Home server", "08:00", story + [("more", False)]), said("Mina", "08:12", "Nice, thank you!")],
        "shown",
    ),
    "longer": (
        "Long card opened",
        [
            posted("Home server", "08:00", story + rest + [("more", True)]),
            said("Mina", "08:12", "Nice, thank you!"),
        ],
        "shown",
    ),
    "newer": (
        "Something this Sideband can’t draw yet",
        [posted("What’s on", "12:00", poll), said("Jules", "12:03", "The Silent Fjord!")],
        "shown",
    ),
}
refs = {False: 650197, True: 650557}


def conversation(s, key, compact, x, y, title=None):
    name, rows, state = scenes[key]
    ref = node(refs[compact])
    f = at(clone(s, ref, True), x, y)
    f["name"] = (title or name) + (" · compact" if compact else " · desktop")
    for child in kids(ref):
        if child["name"] != "Conversation":
            clone(f, child)
            continue
        pane = clone(f, child, True)
        header = clone(pane, part(child, "Conversation header"))
        composer = clone(pane, part(child, "Composer"))
        if key == "dm":
            for item in kids(header):
                if item["name"] == "Hash":
                    hx = item["transform"][4]
                    header["children"].remove(item["id"])
                    tile(header, "Reminders", hx, 18, tones["Reminders"], 24)
                elif item["name"] == "general":
                    item.update(name="Reminders", characters="Reminders")
            for item in kids(composer):
                if item["name"] == "Message #general":
                    item.update(name="Message Reminders", characters="Message Reminders")
        top = header["height"]
        room = composer["transform"][5] - top
        history = box(pane, "Messages", 0, top, pane["width"], room, None)
        gap = 14 if compact else 22
        drawn = [message(history, r, compact, state) for r in rows]
        bottom = room - 14
        for m in reversed(drawn):
            bottom -= m["height"]
            at(m, 0, bottom)
            bottom -= gap
        # Older messages may scroll out at the top. The last card may not.
        first = [m for m, r in zip(drawn, rows) if r[0] == "app"][-1]["transform"][5]
        if first < 4 and key != "longer":
            hidden.append((key, compact, first))
    return f


def shelf(title, keys, only=()):
    """One row for each scene, with desktop and compact side by side."""
    s = section(title, 2344, 48 + 960 * len(keys))
    for i, key in enumerate(keys):
        for compact in (False, True):
            if key in only and compact != only[key]:
                continue
            frames[key, compact] = conversation(s, key, compact, 1544 if compact else 48, 48 + 960 * i)
    return s


main = ["season", "event", "small", "dm"]
states = ["loading", "failed", "off", "focus", "long", "longer", "newer"]
shown = shelf("Chat and voice · Cards in chat", main, {"dm": True})
shown["height"] += 960
# The post that arrives from the test button.
frames["test", False] = conversation(shown, "test", False, 48, 48 + 960 * 3)
for compact in (False, True):
    f = conversation(shown, "event", compact, 1544 if compact else 48, 48 + 960 * 4, "Picture on top · light")
    light(f)
    for item in walk(f):
        if item.get("characters") == "3":
            item.pop("bound", None)
            item["fills"][0]["color"] = rgb("ffffff")
    frames["light", compact] = f
shelf("Chat and voice · Card states", states)


# Preview in webhook settings --------------------------------------------------

admin = section("Server administration · Preview a card", 2344, 48 + 960 * 6)
# The line number, or None where a long line wraps.
SOURCE = (
    (1, "{"),
    (2, '  "content": "Season 2 of The Last'),
    (None, '    Ferry is ready",'),
    (3, '  "card": ['),
    (4, '    {"title": "The Last Ferry"},'),
    (5, '    {"note": "Season 2 · 8 episodes"},'),
    (6, '    {"text": "The harbour has closed'),
    (None, "      for the winter, and someone"),
    (None, '      has to keep the light on."},'),
    (7, '    {"link": "Open in Jellyfin",'),
    (8, '     "to": "https://jellyfin.exam…"}'),
    (9, "  ]"),
    (10, "}"),
)


def dialog(key, title, compact, x, y):
    """The approved administration window with the Webhooks section selected."""
    ref = node(684325 if compact else 684273)
    f = frames[key, compact] = at(clone(admin, ref, True), x, y)
    f["name"] = title + (" · compact" if compact else " · desktop")
    window = kids(ref)[0]
    w = clone(f, window, True)
    for child in kids(window):
        name = child["name"]
        if name == "Editor":
            editor = clone(w, child, True)
            continue
        c = clone(w, child)
        if name in ("Server settings", "Webhooks") and not compact:
            on = name == "Webhooks"
            if on:
                ink(c, "Voice tint")
            else:
                c.pop("fills", None)
                c.get("bound", {}).pop("fill", None)
            ink(kids(c)[0], "Mint" if on else "Secondary")
        elif name == "Server settings":
            word = part(c, "Server settings")
            word.update(name="Webhooks", characters="Webhooks")
            c["name"] = "Webhooks"
    return editor


def field(p, title, value, x, y, w, choose=False):
    txt(p, title, x, y, w, 5, "Ink")
    b = edge(box(p, title, x, y + 26, w, 40, "Panel", 8))
    txt(b, value, 12, 10, w - 44, 5, "Ink" if choose else "Muted")
    if choose:
        copy(b, 684344, w - 32, 10, 20)


def webhook_list():
    e = dialog("list", "Webhooks", False, 48, 48)
    txt(e, "Webhooks", 28, 22, 744, 2, "Ink")
    about = "Let integrations post to a text channel. Anyone with the URL can post, so keep it private."
    txt(e, about, 28, 62, 744, 6)
    field(e, "Name", "For example Build notifications", 28, 102, 300)
    field(e, "Text channel", "#general", 344, 102, 248, True)
    button(e, "Create webhook", 608, 128, 164, "main", 40)
    box(e, "Divider", 28, 196, 744, 1, "Edge")
    txt(e, "Webhook history", 28, 220, 300, 3, "Ink")
    button(e, "Refresh", 680, 214, 92)
    for x, head in ((28, "Name"), (250, "Channel"), (380, "Status")):
        txt(e, head, x, 266, 120, 7, "Muted")
    rows = (
        ("Jellyfin", "By Mina   ·   12 December", "#general", True),
        ("Home server", "By Mina   ·   3 December", "#general", True),
        ("Old weather bot", "By Owen   ·   8 November", "#maps", False),
    )
    for i, (name, by, channel, active) in enumerate(rows):
        y = 292 + i * 66
        box(e, "Divider", 28, y, 744, 1, "Edge")
        txt(e, name, 28, y + 13, 214, 5, "Ink")
        txt(e, by, 28, y + 34, 214, 7, "Muted")
        txt(e, channel, 250, y + 23, 120, 6)
        txt(e, "Active" if active else "Revoked", 380, y + 23, 100, 6, "Mint" if active else "Muted")
        if active:
            b = button(e, "Preview a card", 528, y + 15, 144)
            if i == 0:
                go(b, ("ready", False))
            button(e, "Revoke", 680, y + 15, 92)


def editor_box(p, x, y, w, h, problem):
    b = edge(box(p, "Post", x, y, w, h, "Rail", 8), "Alert" if problem else "Edge")
    for i, (number, line) in enumerate(SOURCE):
        wrong = problem and number == 8
        if wrong:
            line = line.replace("https", "http")
            box(b, "Line 8", 1, 12 + i * 21, w - 2, 21, "Rose tint")
        if number:
            txt(b, str(number), 6, 13 + i * 21, 20, 7, "Alert" if wrong else "Muted", "right")
        indent = len(line) - len(line.lstrip())
        t = txt(b, line.lstrip(), 36 + 7 * indent, 13 + i * 21, w - 40, 7, "Ink")
        t["style"].update(font_family="Menlo", font_style="Regular", font_size=11.5)
        t["style"].pop("style_id", None)
        t.pop("styles", None)
    return b


def shown_card(p, x, y, w, h, problem):
    b = edge(box(p, "Card as members see it", x, y, w, h, "Canvas", 8))
    if problem:
        txt(b, "This is the last version that worked.", 14, 12, w - 28, 6)
    g = box(b, "Message from Jellyfin", 0, 44 if problem else 16, w, h - 50, None)
    if problem:
        g["opacity"] = 0.5
    tile(g, "Jellyfin", 14, 0, tones["Jellyfin"])
    left = 64 + measure("Jellyfin", 5) + 10
    txt(g, "Jellyfin", 64, 0, 90, 5, "Ink")
    left += tag(g, "APP", left, 1) + 10
    txt(g, "Now", left, 1, 50, 7, "Muted")
    draw_card(g, season, 64, 26, min(w - 78, 520))
    return b


def notice(e, key, x, y, w, compact):
    """The line beside the buttons. It always says whether anything was sent."""
    words = {
        "ready": ("Nothing is sent while you edit.", "Secondary"),
        "problem": ("Line 8: a link button needs an address that starts with https.", "Alert"),
        "sent": ("Test sent to #general.", "Mint"),
        "unsure": ("The connection dropped. The test may have been sent.", "Alert"),
    }
    title, color = words[key]
    n = wrap(title, 6, w)
    txt(e, title, x, y, w, 6, color, lines=n)
    if key in ("sent", "unsure"):
        go(txt(e, "Open #general", x, y + 20 * n + 4, 120, 5, "Mint"), ("test", False))


def preview(key, title, compact, x, y, tab="Post"):
    e = dialog((key, tab) if compact else key, title, compact, x, y)
    back = go(box(e, "Back to Webhooks", 28, 14 if compact else 18, 110, 24, None), ("list", False))
    txt(back, "‹  Webhooks", 0, 2, 110, 5, "Mint")
    problem = key == "problem"
    blocked = "off" if problem else "plain"
    if compact:
        txt(e, "Preview a card", 28, 38, 400, 2, "Ink")
        tabs = edge(box(e, "Post or card", 532, 32, 152, 40, "Rail", 8))
        for i, name in enumerate(("Post", "Card")):
            t = box(tabs, name, 4 + i * 72, 4, 72, 32, "Raised" if name == tab else None, 6)
            txt(t, name, 0, 6, 72, 5, "Ink" if name == tab else "Secondary", "center")
            if name != tab:
                go(t, ((key, name), True))
        (editor_box if tab == "Post" else shown_card)(e, 28, 86, 656, 310, problem)
        notice(e, key, 28, 422, 420, True)
        button(e, "Send a test to #general", 480, 414, 204, blocked)
        return
    txt(e, "Preview a card", 28, 46, 744, 2, "Ink")
    txt(e, "Paste a post to see it the way members will. Only you can see this.", 28, 82, 744, 6)
    txt(e, "Post", 28, 122, 60, 5, "Ink")
    txt(e, "Use an example", 190, 122, 142, 5, "Mint", "right")
    editor_box(e, 28, 150, 316, 436, problem)
    txt(e, "Card", 356, 122, 60, 5, "Ink")
    themes = edge(box(e, "Dark or light", 652, 114, 120, 30, "Rail", 8))
    shade = "Light" if key == "bright" else "Dark"
    for i, name in enumerate(("Dark", "Light")):
        t = box(themes, name, 3 + i * 57, 3, 57, 24, "Raised" if name == shade else None, 6)
        txt(t, name, 0, 3, 57, 7, "Ink" if name == shade else "Secondary", "center")
        if name != shade and key in ("ready", "bright"):
            go(t, ("bright" if name == "Light" else "ready", False))
    c = shown_card(e, 356, 150, 416, 436, problem)
    if key == "bright":
        light(c)
    notice(e, "ready" if key == "bright" else key, 28, 612, 400, False)
    button(e, "Copy post", 452, 614, 108, blocked)
    send = button(e, "Send a test to #general", 568, 614, 204, blocked)
    if key in ("ready", "bright"):
        go(send, ("sent", False))


webhook_list()
for i, (key, title) in enumerate(
    (
        ("ready", "Preview · Ready"),
        ("problem", "Preview · Something to fix"),
        ("sent", "Preview · Test sent"),
        ("unsure", "Preview · Not sure the test arrived"),
        ("bright", "Preview · In light"),
    )
):
    preview(key, title, False, 48, 48 + 960 * (i + 1))
for i, (key, title, tab) in enumerate(
    (
        ("ready", "Preview · Post", "Post"),
        ("ready", "Preview · Card", "Card"),
        ("problem", "Preview · Something to fix, post", "Post"),
        ("problem", "Preview · Something to fix, card", "Card"),
    )
):
    preview(key, title, True, 1544, 48 + 960 + 660 * i, tab)


# Interaction plan -------------------------------------------------------------

plans = section("Interaction plan · Cards in posts", 1520, 1080)
plan = frames["plan", False] = box(plans, "One card, drawn by Sideband", 40, 40, 1440, 1000, "Canvas")
txt(plan, "INTERACTION PLAN     /     CARDS IN POSTS     /     DRAFT", 52, 40, 840, 7, "Mint")
txt(plan, "One card, drawn by Sideband", 52, 76, 940, 1, "Ink")
lead = "Bots and webhooks choose the words, pictures and links. Sideband chooses how they look."
txt(plan, lead, 52, 132, 940, 4)
rules = [
    (
        "Five parts to build with",
        "Column, row, text, picture and link button. Text is a title, a line of detail or a paragraph. A picture is wide, or small beside text. Authors can’t set colours, fonts or sizes.",
        "season",
    ),
    (
        "The card replaces the plain text",
        "Every post also has plain text. It’s used in notifications, search and replies, and by screen readers before the card’s own content. Chat shows the card only, so nothing is said twice.",
        "season",
    ),
    (
        "Always clear who is talking",
        "Posts from bots and webhooks have a square icon and an APP tag. People are round. A webhook that calls itself Mina still can’t look like Mina.",
        "small",
    ),
    (
        "You see where a link goes",
        "Each link button shows its site, which Sideband fills in from the address. Pointing at it or reaching it with Tab shows the full address. Enter opens the browser.",
        "focus",
    ),
    (
        "Pictures come through the server",
        "The rules for link previews apply. Never fetch from a private address. A failed picture keeps its place and offers Try again. With previews off, show the author’s description and load it only on request.",
        "failed",
    ),
    (
        "Long cards fold",
        "Show six lines of text, then Show more. Only this reader’s view changes. A card over the limits is refused when it’s posted, with an error that says what to fix.",
        "long",
    ),
    (
        "Something newer than this Sideband",
        "Show the words the author wrote for that case. Never show an error or an empty space to members.",
        "newer",
    ),
    (
        "Preview is private",
        "Editing and previewing send nothing. Send a test posts once, marked TEST for everyone. If the connection drops, say so and don’t send again. A revoked webhook has no preview, and its old cards stay readable.",
        "ready",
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

order = ["season", "event", "light", "small", *states]
for i, key in enumerate(order):
    for compact in (False, True):
        f = frames[key, compact]
        go(f, (order[i - 1], compact), "ArrowLeft")
        go(f, (order[(i + 1) % len(order)], compact), "ArrowRight")
        go(f, (key, not compact), "ArrowUp" if compact else "ArrowDown")
for (key, _), f in list(frames.items()):
    if key != "plan":
        go(f, ("plan", False), "Escape")

assert not hidden, hidden
y = 0
for s in sections:
    at(s, 0, y)
    y += s["height"] + 150
for control, dest, key in actions:
    link(control, frames[dest], key)
for title, key in (
    ("Cards in posts", ("season", False)),
    ("Cards in posts · compact", ("season", True)),
    ("Preview a card", ("list", False)),
    ("A post with something to fix", ("problem", False)),
    ("Not sure the test arrived", ("unsure", False)),
    ("Direct message from a bot", ("dm", True)),
    ("How cards behave", ("plan", False)),
):
    page["flows"].append({"name": title, "start": frames[key]["id"], "description": frames[key]["name"]})
save()
for (key, compact), f in frames.items():
    print(f["id"], f["name"])
