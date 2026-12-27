"""Draft what members see when Sideband stops an app, on its own page. Run with python3 -B.

Every scene starts from the approved Krillion and card frames (#246, #89).
People, servers and posts are samples.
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

page = new_page("Drafts · App stopped (#239)")
sections, frames, actions = [], {}, []
# Approved frames: the Krillion room, and #general with a card.
ROOM = {False: 687232, True: 689275}
CHAT = {False: 688729, True: 703460}
ICON, RECAP = 688796, 688803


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


def drop(parent, child):
    parent["children"].remove(child["id"])
    for item in list(walk(child)):
        del nodes[str(item["id"])]


def section(title, w, h):
    s = clone(page, node(8816), True)
    s.update(name="→ " + title + " · #239", width=w, height=h)
    sections.append(s)
    return s


def copy_frame(s, key, compact, src, title):
    f = frames[key, compact] = clone(s, node(src))
    f["name"] = title
    for item in walk(f):
        item.pop("interactions", None)
    return f


def light(item):
    """Use the approved light values. The app's own picture keeps its colours."""
    if item["name"] in ("Depth view", "Krillion icon", "Servers"):
        return
    if item.get("characters") == "3":
        item.pop("bound", None)
        item["fills"][0]["color"] = rgb("ffffff")
    if item.get("characters") in ("85", "100"):
        item["fills"][0]["color"] = rgb("5f4699" if item["characters"] == "85" else "7a5600")
    for name, variable in list(item.get("bound", {}).items()):
        token = next((t for t in LIGHT if colors[t][0] == variable), None)
        if token and item.get(name + "s"):
            del item["bound"][name]
            item[name + "s"][0]["color"] = rgb(LIGHT[token])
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


def button(p, title, x, y, w, primary=False):
    b = box(p, title, x, y, w, 36, "Coral" if primary else "Raised", 8)
    if not primary:
        edge(b)
    txt(b, title, 0, 8, w, 5, "On coral" if primary else "Ink", "center")
    return b


# What Sideband says, and its buttons with where they lead.
STATES = {
    "time": (
        "Krillion stopped on this computer",
        "It took too long to answer. Everything shared in it is safe.",
        (("Start again", "running"),),
    ),
    "memory": (
        "Krillion stopped on this computer",
        "It used too much memory. Everything shared in it is safe.",
        (("Start again", "running"),),
    ),
    "again": (
        "Krillion stopped again",
        "It still takes too long. Owen added it and can look for an update.",
        (("Start again", "running"), ("Message Owen", None)),
    ),
    "cannot": (
        "Apps can’t run on this computer",
        "Sideband can’t keep apps separate from everything else here, so it doesn’t run any. Chat and voice still work as usual.",
        (("Try again", "running"),),
    ),
}


def bar(p, key, y):
    """Sideband's own words above the app's last picture."""
    title, body, buttons = STATES[key]
    widths = [round(measure(name, 5) + 36) for name, _ in buttons]
    room_for_text = p["width"] - 32 - sum(widths) - 8 * len(widths) - 12
    lines = wrap(body, 6, room_for_text)
    h = 52 + 20 * lines
    b = box(p, title, 0, y, p["width"], h, "Panel")
    txt(b, title, 16, 14, room_for_text, 5, "Ink")
    txt(b, body, 16, 36, room_for_text, 6, "Secondary", lines=lines)
    box(b, "Divider", 0, h - 1, p["width"], 1, "Edge")
    x = p["width"] - 16
    for i in reversed(range(len(buttons))):
        name, target = buttons[i]
        # The last button is the way forward, so it stands out.
        x -= widths[i]
        control = button(b, name, x, (h - 37) / 2, widths[i], i == len(buttons) - 1)
        if target:
            go(control, target)
        x -= 8
    return h


def message_alone(p, key):
    """For an app that has no picture to keep."""
    title, body, buttons = STATES[key]
    w = 420
    lines = wrap(body, 4, w)
    h = 48 + 20 + 28 + 8 + 24 * lines + 20 + 36
    m = box(p, title, (p["width"] - w) / 2, (p["height"] - h) / 2, w, h, None)
    at(clone(m, node(ICON)), w / 2 - 24, 0, 48 / node(ICON)["width"])
    txt(m, title, 0, 68, w, 3, "Ink", "center")
    txt(m, body, 0, 104, w, 4, "Secondary", "center", lines)
    name, target = buttons[0]
    bw = round(measure(name, 5) + 36)
    go(button(m, name, (w - bw) / 2, h - 36, bw), target)


def shorter(stage, h):
    """Draws the same picture in the room that the bar leaves."""
    k = (stage["height"] - h) / stage["height"]
    moved = {}
    for item in kids(stage):
        t, name = item["transform"], item["name"]
        high = item["height"] * t[3]
        if name in ("Dive heading", "Depth and Catch", "Open Krillion"):
            t[5] += h
        elif name == "Key":
            pass
        elif name.endswith(" · label"):
            # A name stays right below its avatar.
            t[5] += moved["Alex" if name.startswith("You") else name.split(" · ")[0]]
        elif item["type"] == "vector":
            t[3] *= k
            t[5] = h + t[5] * k
        elif name in ("Line", "Your lane") or name.startswith("Round ") or name == "Sky":
            item["height"] *= k
            t[5] = h + t[5] * k
        else:
            by = h + (t[5] + high / 2) * k - high / 2 - t[5]
            t[5] += by
            moved[name] = by


def room(s, key, compact, y, title):
    size = "compact" if compact else "desktop"
    f = copy_frame(s, key, compact, ROOM[compact], f"{title} · {size}")
    at(f, 1544 if compact else 48, y)
    place = part(f, "Krillion")
    stage = part(place, "Depth view")
    if key == "running":
        return f
    if key == "cannot":
        drop(place, stage)
        message_alone(box(place, "Krillion’s place", 0, 60, place["width"], place["height"] - 60, "Canvas"), key)
    else:
        # The last picture stays, but nothing in it can be pressed.
        h = bar(place, key.removesuffix(" light"), 60)
        shorter(stage, h)
        box(stage, "Faded", 0, 0, stage["width"], stage["height"], "Rail")["opacity"] = 0.42
    if key.endswith("light"):
        light(f)
    return f


def stopped_card(p, x, y, w):
    """The card keeps its last picture. Sideband adds its own row below it."""
    src = node(RECAP)
    card = edge(box(p, "Krillion · Recap · stopped", x, y, w, src["height"] + 56, "Panel", 12))
    view = clone(card, src)
    at(view, 0, 0, w / src["width"])
    view["opacity"] = 0.62
    view.pop("strokes", None)
    view.pop("stroke", None)
    view.get("bound", {}).pop("stroke", None)
    for item in walk(view):
        item.pop("interactions", None)
    top = src["height"] * w / src["width"]
    card["height"] = top + 56
    box(card, "Divider", 0, top, w, 1, "Edge")
    txt(card, "Krillion stopped on this computer", 16, top + 18, w - 150, 6, "Secondary")
    go(button(card, "Start again", w - 120, top + 10, 110), "card running")
    return card


def chat(s, key, compact, y, title):
    size = "compact" if compact else "desktop"
    f = copy_frame(s, key, compact, CHAT[compact], f"{title} · {size}")
    at(f, 1544 if compact else 48, y)
    stopped = key != "card running"
    talk = part(f, "Conversation")
    if not compact:
        view = part(talk, "#general · Messages")
        if stopped:
            # Everything above the card moves up to make room for the row.
            for item in kids(view):
                t = item["transform"]
                if t[5] < 620:
                    t[5] -= 56
            old = part(view, "Krillion · Recap")
            drop(view, old)
            stopped_card(view, 74, 286, 520)
    else:
        view = part(talk, "Messages")
        for child in kids(view):
            if child["name"] in ("Message from Owen", "Message from Jules", "Message from Jellyfin"):
                drop(view, child)
        w = 446
        high = node(RECAP)["height"] * w / node(RECAP)["width"] + (56 if stopped else 0)
        top = 346 - 20 - high
        at(clone(view, node(ICON)), 20, top - 28)
        txt(view, "Krillion", 70, top - 28, 60, 5, "Ink")
        tag = box(view, "APP", 130, top - 27, 34, 18, "Raised", 4)
        txt(tag, "APP", 0, 0, 34, 7, "Secondary", "center")
        txt(view, "21:48", 174, top - 27, 60, 7, "Muted")
        if stopped:
            stopped_card(view, 70, top, w)
        else:
            at(clone(view, node(RECAP)), 70, top, w / node(RECAP)["width"])
        mina = part(view, "Message from Mina")
        for item in walk(mina):
            if item.get("characters") == "19:08":
                item["characters"] = item["name"] = "21:50"
            elif item.get("characters", "").startswith("I’m in."):
                item["characters"] = item["name"] = "Two krillions in one day! See you all tomorrow."
                item["width"] = 640
    if key.endswith("light"):
        light(f)
    return f


SCENES = [
    ("time", room, "Took too long"),
    ("memory", room, "Used too much memory"),
    ("again", room, "Stopped again"),
    ("cannot", room, "Can’t run here"),
    ("card", chat, "A card in chat stopped"),
    ("time light", room, "Took too long · light"),
    ("card light", chat, "A card in chat stopped · light"),
]
AFTER = [("running", room, "Started again"), ("card running", chat, "Card started again")]

shelf = section("Chat and voice · App stopped", 2352, 48 + 960 * (len(SCENES) + len(AFTER)))
for i, (key, draw, title) in enumerate(SCENES + AFTER):
    for compact in (False, True):
        draw(shelf, key, compact, 48 + 960 * i, title)

# Interaction plan -------------------------------------------------------------

plans = section("Interaction plan · App stopped", 1520, 860)
plan = frames["plan", False] = box(plans, "An app stops, Sideband doesn’t", 40, 40, 1440, 780, "Canvas")
txt(plan, "INTERACTION PLAN     /     APP STOPPED     /     DRAFT", 52, 40, 840, 7, "Mint")
txt(plan, "An app stops, Sideband doesn’t", 52, 76, 1200, 1, "Ink")
txt(plan, "Sideband stops an app that takes too long or too much memory. Only that app stops, and only on this computer.", 52, 132, 1300, 4)
RULES = [
    (
        "The last picture stays",
        "It fades and can’t be pressed, but the scores are still there to read. An app that never drew anything shows the message alone. The chat beside it belongs to Sideband and keeps working.",
        "time",
    ),
    (
        "Say why, in one sentence",
        "The reason is time, memory or a fault in the app: “Something in it went wrong.” There are no error codes. Authors get the details in the tools for building apps.",
        "memory",
    ),
    (
        "It never starts by itself",
        "Start again starts the app everywhere on this computer. It takes a moment, so there is no waiting screen. If it can’t start, the message comes back. Leaving the channel or restarting Sideband also gives it a new chance.",
        "running",
    ),
    (
        "The second time, point to a person",
        "After two stops within ten minutes, the message names who added the app. Message Owen opens a direct message and sends nothing. If you added it yourself, or that person has left, only Start again is shown.",
        "again",
    ),
    (
        "A card says it in one row",
        "The card keeps its picture and gets a row of Sideband’s own. What you are reading stays where it is on the screen. Several cards from one app start together.",
        "card",
    ),
    (
        "No protection, no apps",
        "If Sideband can’t keep app code separate, no app runs at all. On Windows with an old WebView2, the message adds: “Update Microsoft Edge WebView2, then restart Sideband.”",
        "cannot",
    ),
]
for i, (title, body, key) in enumerate(RULES):
    x, y = 52 + 680 * (i % 2), 186 + 160 * (i // 2)
    box(plan, "Divider", x, y, 630, 1, "Edge")
    txt(plan, title, x, y + 16, 480, 3, "Ink")
    go(txt(plan, "See it ↗", x + 479, y + 19, 149, 5, "Mint", "right"), (key, False))
    txt(plan, body, x, y + 52, 620, 4, "Secondary", lines=wrap(body, 4, 620))
box(plan, "Divider", 52, 666, 1310, 1, "Edge")
txt(plan, "Keyboard and screen readers", 52, 682, 480, 5, "Ink")
txt(plan, "The message is read out once, without taking focus. If focus was inside the app, it moves to the first button. What you were typing stays.", 52, 704, 1310, 6)
keys = "←  →   Browse          ↓  Compact          ↑  Desktop          Esc   Back to this page"
txt(plan, keys, 52, 740, 900, 5)

order = [key for key, *_ in SCENES]
for i, key in enumerate(order + ["running", "card running"]):
    for compact in (False, True):
        f = frames[key, compact]
        if key in order:
            go(f, (order[i - 1], compact), "ArrowLeft")
            go(f, (order[(i + 1) % len(order)], compact), "ArrowRight")
        go(f, (key, not compact), "ArrowUp" if compact else "ArrowDown")
        go(f, ("plan", False), "Escape")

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
    ("App stopped", ("time", False)),
    ("App stopped · compact", ("time", True)),
    ("App stopped · how it works", ("plan", False)),
):
    page["flows"].append({"name": title, "start": frames[key]["id"], "description": frames[key]["name"]})
save()
for f in frames.values():
    print(f["id"], f["name"])
