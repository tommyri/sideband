"""Draw the interface changes of 2026-12-30: PRs 388, 389, 390, 392 and 395.

Run: python3 -B docs/design/replay/chat-first-windows.py

Redraws the everyday walkthrough on Chat and voice with room chat first and
Channels beside the conversation at 760 × 600. Adds the people view, the chat icon
in Channels, the New messages line and the 380 × 600 window, and restyles every
scrollbar and panel handle. Existing frames keep their IDs and the links to them.

The drawing functions come from everyday.py. A second run stops at the first check.
"""

from collections import defaultdict
from pathlib import Path

import voice_figcraft as figcraft
from voice_figcraft import box, clone, colors, doc, ink, kids, label, link, node, nodes, save, walk

pages = {node(i)["name"]: node(i) for i in doc["pages"]}
chat_page = pages["Chat and voice"]
assert not any(s["name"] == "People in voice" for s in kids(chat_page)), "Already drawn"

# Everything everyday.py defines between its setup and its first screen.
source = Path(__file__).with_name("everyday.py").read_text()
zoomed = 'place(box(f, "125% · 608 × 480 logical viewport", 0, 0, 608, 480, "Canvas"), 0, 0, 1.25)'
assert zoomed in source
source = source.replace(zoomed, "shell125(f)")
E = dict(vars(figcraft), frames={}, wires=[], sections={}, rows=defaultdict(int), defaultdict=defaultdict)
exec(source[source.index("icons = {") : source.index("groups = [")], E)
exec(source[source.index("def place(") : source.index("tours = [")], E)
E["icons"] |= {"LayoutGrid": 274358, "PanelsTopLeft": 277664}
place, art, icon, avatar, txt, rule, stroke, wire, control, to, message = (
    E[k]
    for k in "place art icon avatar txt rule stroke wire control to message".split()
)
frames, wires, LONG = E["frames"], E["wires"], E["LONG"]

RAIL, SIDE = 66, 220
DOCKED = RAIL + SIDE
BAR, HEAD = 64, 60
JOINED = ("people", "talking", "muted", "moved", "silent", "later", "bound", "listenOnly", "draftcall", "sent")
# The call dropped, so the list has no connected room, but the voice bar is still there.
DROPPED = ("offline", "retry", "failed", "sentWaiting", "sentRetry")
MIC_OFF = ("muted", "silent", "later", "listenOnly")


def remove(item):
    node(item["parent"])["children"].remove(item["id"])
    for child in list(walk(item)):
        del nodes[str(child["id"])]


def move(parent, item, x, y):
    node(item["parent"])["children"].remove(item["id"])
    parent["children"].append(item["id"])
    item["parent"] = parent["id"]
    item["transform"][4:] = [x, y]


def pill(p, name, x, y, w, h, color="Muted", opacity=1):
    it = box(p, name, x, y, w, h, color, min(w, h) / 2)
    it["fills"][0]["opacity"] = opacity
    return it


def scrollbar(p, x, y, h):
    """At rest: a 4 px pill in the middle of its own 10 px, and no track."""
    return pill(p, "Scroll thumb", x + 3, y, 4, h, opacity=0.55)


# --- Channels beside the conversation -------------------------------------------------

desktop_nav = E["nav"]
pointing = False


def nav(p, active, call=None, muted=False, quiet=False, side_width=256, height=900, bar=0):
    """The rail, Channels and the account, at another width and height."""
    before = len(p["children"])
    desktop_nav(p, active, call, muted, quiet)
    rail, side, account = [node(k) for k in p["children"][before:]]
    key, less = E["scenario"], 256 - side_width
    names = {it.get("characters"): it for it in kids(side)}
    you = names.get("Alex (you)")
    if you and key in MIC_OFF:
        icon(side, "MicOff", 212, you["transform"][5] + 1, 16, "Muted")
    if you and key in ("people", "talking"):
        wire(you, to("people" if key == "talking" else "talking"))
    if height == 900:
        return
    rail["height"], side["width"] = height - bar, side_width
    side["height"] = height - bar
    account["transform"][5] = height - bar - 68
    account["width"] -= less
    for it in kids(account):
        if it["transform"][4] > 180:
            it["transform"][4] -= less
    limit = height - bar - 76
    rows = [it for it in kids(side) if it["transform"][5] >= HEAD]
    # A connected room below the fold is scrolled into view.
    end = max(it["transform"][5] + it["height"] * abs(it["transform"][0]) for it in rows)
    scroll = max(0, end - limit) if call == LONG or active == "Backstage" or pointing else 0
    view = box(side, "Channel list", 0, HEAD, side_width, limit - HEAD, None)
    for it in rows:
        x, y = it["transform"][4:]
        move(view, it, x - less if x > 180 else x, y - HEAD - scroll)
        if it["type"] == "frame" and it["width"] > 200:
            it["width"] -= less
        for part in kids(it) if it["width"] > 150 and it["type"] == "frame" else []:
            if part["transform"][4] > 180:
                part["transform"][4] -= less
            elif part.get("characters") and part["width"] == 154:
                part["width"] -= less
    if end > limit:
        room = limit - HEAD - 8
        size = round(room * room / (end - HEAD))
        scrollbar(view, side_width - 11, 4 + round((room - size) * scroll / max(end - limit, 1)), size)
    for it in kids(side):
        x = it["transform"][4]
        if it["name"] == "PanelLeftClose":
            it["transform"][4] -= less
            wire(
                box(side, "Collapse Channels", side_width - 46, 12, 36, 36, None),
                to("collapsed" if E["mode"] == "compact" and key == "inCallChat" else None),
            )
        elif it["name"] == "Divider" and x > 200:
            it["transform"][4], it["height"] = side_width - 1, height - bar
        elif it["name"] == "Divider":
            it["width"] = side_width


def shell(f, active, call=None, muted=False, quiet=False):
    mode, w, h = E["mode"], f["width"], f["height"]
    if mode == "desktop":
        nav(f, active, call, muted, quiet)
        return box(f, "Workspace", 322, 0, w - 322, h, "Canvas")
    if mode == "narrow":
        return f
    nav(f, active, call, muted, quiet, SIDE, h, BAR if call or E["scenario"] in DROPPED else 0)
    return box(f, "Workspace", DOCKED, 0, w - DOCKED, h, "Canvas")


def shell125(f):
    view = place(box(f, "125% · 608 × 480 logical viewport", 0, 0, 608, 480, "Canvas"), 0, 0, 1.25)
    p = shell(view, "general", LONG)
    taller[p["id"]] = -18
    return p


def heading(p, title, symbol="Hash", right=True):
    """Only a window without Channels has the button that brings them back."""
    w, mode = p["width"], E["mode"]
    folded = mode == "narrow" or E["scenario"] == "collapsed"
    if folded:
        control(p, "Channels", 12, 12, 36, to("list" if mode == "narrow" else "inCallChat"), "secondary", "PanelLeftOpen")
    x = 62 if folded else 24
    icon(p, symbol, x, 20, 20, "Mint" if symbol == "Volume2" else "Secondary")
    if title != "Welcome":
        txt(p, "Night Shift", x + 30, 7, 100 if mode == "narrow" else 158, 7, "Muted")
    txt(p, title, x + 30, 17 if title == "Welcome" else 24, 120 if mode == "narrow" else 240, 3)
    if right:
        control(p, "Search", w - 102, 12, 36, to("search"), "quiet", "Search")
        control(p, "Members", w - 54, 12, 36, None, "quiet", "Users")
    rule(p, 0, HEAD - 1, w)


everyday_dock = E["dock"]


def dock(p, room, state="Listening", target="people"):
    """A small window runs the bar under Channels as well."""
    if E["mode"] in ("compact", "125%"):
        p = node(p["parent"])
    everyday_dock(p, room, state, target)
    bar = next(it for it in kids(p) if it["name"] == "Persistent call controls")
    for it in kids(bar):
        if it.get("characters") == "Hold Space to speak":
            remove(it)
        elif it.get("characters") and p["width"] < 400:
            it["characters"] = {"Green Room": "Green Ro…"}.get(it["characters"], it["characters"])
            it["width"] = p["width"] - 296
            if it["name"] != room:
                if E["scenario"] == "nkey":
                    it["characters"] = "Mic off · N…"
                else:
                    remove(it)
    if E["scenario"] == "nkey":
        # Too narrow to name the room beside it, so the button has its own line.
        for it in kids(bar)[1:]:
            it["transform"][5] += 48
        bar["transform"][5] -= 48
        bar["height"] += 48
        control(bar, "Set up key", 12, 12, 348, None)
    elif E["scenario"] == "later":
        control(bar, "Set up key", p["width"] - 244 - 116, 14, 108, to("binding"))


def composer(p, destination, value="", reply=False, disabled=False, target=None, focused=False, bottom=18):
    if p["width"] > 700 or E["scenario"] == "collapsed":
        return everyday_composer(p, destination, value, reply, disabled, target, focused, bottom)
    w = p["width"] - 32
    stacked = reply and w < 300
    h = (146 if stacked else 132) if reply else 58
    c = stroke(
        box(p, "Message " + destination, 16, p["height"] - bottom - h, w, h, "Panel", 12),
        "Focus" if focused else "Edge",
    )
    if reply:
        icon(c, "ArrowLeft", 14, 16, 16, "Mint")
        txt(c, "Replying to Mina", 40, 14, 112, 6, "Mint")
        txt(c, "Who can…" if stacked else "Who can bring a recorder?", 158, 14, w - 198, 6, "Secondary")
        icon(c, "X", w - 32, 16, 16)
        rule(c, 14, 44 if stacked else 48, w - 28)
    row = 120 if stacked else 90 if reply else 29
    icon(c, "CirclePlus", 14, row - 10, 20)
    txt(c, "Aa", 44, row - 10, 28, 5, "Secondary")
    txt(
        c,
        value or ("Message…" if w < 300 else "Message " + destination),
        14 if stacked else 78,
        52 if stacked else row - (24 if reply else 12),
        w - 28 if stacked else w - 166,
        4,
        "Ink" if value else "Muted",
    )
    icon(c, "Smile", w - 80, row - 10, 20)
    can_send = value and not disabled
    control(c, "Send", w - 50, row - 20, 40, to(target) if can_send else None, "primary" if can_send else "disabled", "SendHorizontal", 40)
    if not value:
        wire(c, to(target))
    elif can_send:
        wire(p, to(target), "Enter")
    return c


everyday_composer = E["composer"]
taller = defaultdict(int)


def wrapped(p, y, name, body, time, x=24, width=None):
    """A message whose text can wrap. Longer ones move what follows."""
    room = (width or p["width"] - x - 24) - 52
    lines, line = 1, 0
    for word in body.split():
        size = 7.75 * (len(word) + 1)
        if line and line + size - 7.75 > room:
            lines, line = lines + 1, 0
        line += size
    message(p, y + taller[p["id"]], name, body, time, x, width)
    text = node(p["children"][-1])
    text["height"] *= lines
    taller[p["id"]] += 24 * (lines - 1)


def overview(key, quiet=False):
    """Welcome in one column, as it stacks beside Channels."""
    if E["mode"] == "desktop":
        return everyday_overview(key, quiet)
    live, custom, first = key == "together", key == "publishedHome", key == "firstChat"
    p = shell(frames[key, E["mode"]], "Welcome", "Green Room" if live else None, quiet=quiet)
    heading(p, "Welcome", "House")
    view = box(p, "Welcome page", 0, HEAD, p["width"], p["height"] - HEAD - (BAR if live else 0), None)
    m, w = 24, p["width"] - 48
    if custom:
        txt(view, "Welcome to Night Shift", m, 20, w, 2)
        txt(view, "Bring a rough mix to tonight’s session or just listen in.", m, 60, w, 6, "Secondary")
        control(view, "Open #general", m, 96, 160, to("chat"), "primary")
        control(view, "#music", m + 168, 96, 116, to("music"))
        y = 160
    else:
        E["cover"](view, m, 18, w, 110)
        txt(view, "Night Shift", m, 142, 300, 2)
        control(view, "Server settings", m + w - 36, 142, 36, to("admin"), "quiet", "Settings")
        y = 194
    txt(view, "Recent chat", m, y, w, 3)
    for j, (channel, name, body, time) in enumerate(
        [
            ("general", "Mina", "Back around eight." if quiet else "I’m in Green Room now.", "19:44"),
            ("music", "Jules", "New mix is up for tonight.", "19:36"),
        ]
    ):
        r = box(view, channel, m, y + 36 + 58 * j, w, 50, None)
        if first:
            icon(r, "MessageSquare", 8, 12, 22)
        else:
            avatar(r, name, 0, 5, 36)
        icon(r, "Hash", 54, 4, 16)
        txt(r, channel, 74, 2, 130)
        if not first:
            txt(r, time, w - 64, 3, 62, 7, "Muted", "right")
        txt(r, "Say hello in #" + channel + "." if first else name + " · " + body, 54, 26, w - 54, 6, "Secondary")
        wire(r, to(("inCallMusic" if j else "inCallChat") if live else ("music" if j else "chat")))
    y += 162
    if not custom:
        control(view, "Open #general", m, y, 160, to("inCallChat" if live else "chat"), "primary", "ArrowRight", 40)
        y += 64
    txt(view, "In voice", m, y, w, 3)
    if quiet:
        icon(view, "Headphones", m, y + 38, 24)
        txt(view, "No one in voice yet", m + 40, y + 40, w - 40)
    else:
        icon(view, "AudioLines", m + w - 34, y + 2, 20, "Mint")
        for j, (room, people) in enumerate([("Green Room", ["Mina", "Owen"]), ("Backstage", ["Jules"])]):
            r = box(view, room, m, y + 36 + 58 * j, w, 50, None)
            for i, name in enumerate(people):
                avatar(r, name, i * 25, 7, 34)
            txt(r, room, 76, 2, w - 102, 5, "Mint")
            txt(r, "You, Mina and Owen" if live and not j else " and ".join(people), 76, 26, w - 80, 6, "Secondary")
            icon(r, "ArrowRight", w - 22, 15, 18, "Muted")
            wire(r, to(("switch" if j else "people") if live else ("backstage" if j else "room")))
    scrollbar(view, p["width"] - 11, 4, round(view["height"] * 0.7))
    if live:
        dock(p, "Green Room")
        return
    wire(p, to("overview" if quiet else "quiet"), "q")
    wire(p, to("overview" if first else "firstChat"), "n")
    wire(p, to("overview" if custom else "publishedHome"), "p")
    wire(p, to("dm"), "m")


everyday_overview = E["overview"]
everyday_conversation = E["conversation"]
everyday_room_chat = E["room_chat"]


def conversation(key):
    everyday_conversation(key)
    if E["mode"] == "compact" and key in ("search", "results"):
        # The panel slides over the conversation, which dims behind it.
        p = node(kids(frames[key, "compact"])[-1]["id"])
        panel = kids(p)[-1]
        veil = box(p, "Scrim", 0, 0, p["width"], p["height"], "Rail")
        veil["opacity"] = 0.6
        p["children"].remove(panel["id"])
        p["children"].append(panel["id"])


def room_chat(key):
    everyday_room_chat(key)
    if E["mode"] != "compact":
        return
    p = kids(frames[key, "compact"])[-1]
    if p["name"] != "Workspace":
        p = next(it for it in kids(frames[key, "compact"]) if it["name"] == "Workspace")
    join = next(it for it in kids(p) if it["name"] in ("Join voice", "Switch voice to Backstage"))
    if key == "switch":
        # The full words stay in the accessible name and the tooltip.
        join["width"], join["transform"][4] = 186, p["width"] - 300
        words = kids(join)[-1]
        words.update(characters="Switch voice to B…", width=150)
    else:
        join["width"], join["transform"][4] = 124, p["width"] - 238
        kids(join)[-1]["width"] = 88
    notice = next(it for it in kids(p) if it["name"] == "What joining does")
    words = kids(notice)[-1]
    if len(words["characters"]) > 60:
        words["height"] *= 2
        words["transform"][5] = 5


# --- Room chat first, people on request -----------------------------------------------


def people_button(p, x, shown, target):
    control(p, "People in voice", x, 12, 36, to(target), "active" if shown else "quiet", "LayoutGrid")


def room_transcript(p, last, sent, bottom):
    items = [
        ("Jules", "I’ll grab my headset.", "19:38"),
        ("Owen", "Are we meeting here?", "19:40"),
        (last, "Yes, I’m ready for a sound check.", "19:44"),
    ]
    if sent:
        items.append(("Alex", "Heading over in a minute!", "19:45"))
    E["transcript"](p, bottom - 68 * len(items) - 7, items)


STATE = {
    "muted": "Muted",
    "talking": "Speaking",
    "silent": "Silent",
    "later": "Silent",
    "bound": "PTT",
    "listenOnly": "Restricted",
}


def joined(key):
    """Joining shows the room's chat, with the draft that was there."""
    moved, draft = key == "moved", key in ("draftcall", "resume")
    room = "Backstage" if moved else "Green Room"
    p = shell(frames[key, E["mode"]], room, room)
    heading(p, room, "Volume2")
    w, h = p["width"], p["height"]
    people_button(p, w - 150, False, None if moved else "draftpeople" if draft else "grid")
    room_transcript(p, "Jules" if moved else "Mina", key == "sent", h - 160)
    composer(
        p,
        room,
        "Heading over in a minute!" if draft else "",
        target="sent" if draft else None,
        focused=key == "resume",
        bottom=82,
    )
    if key == "silent":
        prompt = stroke(box(p, "Set up push-to-talk", w - 400, h - BAR - 154, 384, 138, "Panel", 12))
        txt(prompt, "You joined with your mic off", 16, 16, 352, 3)
        txt(prompt, "Choose a push-to-talk key to speak.", 16, 48, 352, 6, "Secondary")
        control(prompt, "Set up key", 16, 86, 132, to("binding"), "primary")
        control(prompt, "Later", 156, 86, 92, to("later"))
    dock(p, room, STATE.get(key, "Listening"), key if key in ("moved", *STATE) and key not in ("muted", "talking") else "draftcall" if draft else "people")
    if key == "people":
        wire(p, to("switch"), "s")
        wire(p, to("together"), "w")
    if moved:
        wire(p, to("overview"), "Escape")


def tiles(p, x, y, sw, sh, stack):
    stage = box(p, "People", x, y, sw, sh, "Canvas")
    gap = 12
    for i, name in enumerate(["Mina", "Owen", "Alex"]):
        tw = sw - 32 if stack else (sw - 44) / 2
        th = (sh - 56) / 3 if stack else (sh - 44) / 2
        tx = 16 if stack else (sw - tw) / 2 if i == 2 else 16 + i * (tw + gap)
        ty = 16 + (i if stack else i // 2) * (th + gap)
        tile = place(clone(stage, node({"Mina": 241132, "Owen": 241151, "Alex": 241176}[name]), True), tx, ty)
        tile.update(width=tw, height=th, name=name + " · " + ("Listening" if i else "Speaking"))
        for k in ("strokes", "stroke"):
            tile.pop(k, None)
        tile.get("bound", {}).pop("stroke", None)
        a = round(min(th * 0.44, tw * 0.38, 116))
        if not i:
            stroke(tile, "Mint")["stroke"]["weight"] = 2
            glow = a * 1.72
            art(tile, 241133, (tw - glow) / 2, (th - glow) / 2 - 8, glow)
            icon(tile, "AudioLines", 14, th - 34, 18, "Mint")
        avatar(tile, name, (tw - a) / 2, (th - a) / 2 - 8, a)
        txt(tile, name + (" (you)" if i == 2 else ""), 14 if i else 40, th - 35, 134)


def grid(key):
    """The people take the place of the chat. In a wide window it opens beside them."""
    mode, draft = E["mode"], key in ("draftpeople", "resume")
    p = shell(frames[key, mode], "Green Room", "Green Room")
    back = "draftcall" if draft else "people"
    wide, split = mode == "desktop", 392 if key in ("roomopen", "resume") else 0
    main = box(p, "Room", 0, 0, p["width"] - split, p["height"] - BAR, "Canvas") if split else p
    w, h = main["width"], p["height"] - BAR
    heading(main, "Green Room", "Volume2")
    if wide:
        words = "Resume draft" if key == "draftpeople" else "Room chat"
        cw = 142 if draft and not split else 124
        toggled = {"grid": "roomopen", "roomopen": "grid", "draftpeople": "resume", "resume": "draftpeople"}[key]
        control(main, words, w - 110 - cw, 12, cw, to(toggled), "active" if split or draft else "secondary", "MessageSquare")
        people_button(main, w - 154 - cw, True, back)
    else:
        people_button(main, w - 150, True, back)
    tiles(main, 0, HEAD, w, h - HEAD, not wide)
    if split:
        r = box(p, "Room chat panel", w, 0, split, h, "Panel")
        box(r, "Divider", 0, 0, 1, h, "Edge")
        txt(r, "Room chat", 18, 17, 178, 3)
        control(r, "Close room chat", split - 52, 12, 36, to(toggled), "quiet", "X")
        rule(r, 0, HEAD - 1, split)
        room_transcript(r, "Mina", False, h - 142)
        c = stroke(box(r, "Message Green Room", 16, h - 120, split - 32, 104, "Canvas", 10), "Focus" if draft else "Edge")
        txt(c, "Heading over in a minute!" if draft else "Message Green Room", 14, 12, split - 60, 4, "Ink" if draft else "Muted")
        icon(c, "CirclePlus", 14, 64, 20)
        txt(c, "Aa", 48, 64, 28, 5, "Secondary")
        icon(c, "Smile", split - 170, 64, 20)
        control(c, "Send", split - 136, 54, 94, to("sent") if draft else None, "primary" if draft else "disabled", "SendHorizontal", 40)
        if draft:
            wire(p, to("sent"), "Enter")
    dock(p, "Green Room", "Listening", key)
    wire(p, to(toggled if split else back), "Escape")


def people(key):
    beside = E["mode"] == "desktop" and key in ("roomopen", "resume")
    (grid if beside or key in ("grid", "draftpeople") else joined)(key)


def hover(key):
    """The pointer is on Backstage, so its chat icon shows."""
    everyday_conversation("inCallChat" if key == "hover" else key)


def new_line(key):
    """Unread messages, and the same place once they were seen."""
    p = shell(frames[key, E["mode"]], "general")
    heading(p, "general")
    items = [
        ("Jules", "Did anyone find a way over the ridge?", "19:28"),
        ("Mina", "Made it just in time for sunset.", "19:32"),
        ("Owen", "That light! Can you show us the route?", "19:38"),
        ("Mina", "I’m in Green Room now.", "19:44"),
    ]
    y = p["height"] - 96 - 68
    for i, item in enumerate(reversed(items)):
        message(p, y, *item)
        if i == 1 and key == "newline":
            y -= 36
            line = box(p, "New messages", 24, y, p["width"] - 48, 26, None)
            box(line, "Line", 0, 0, line["width"], 1, "Coral")
            txt(line, "New messages", 0, 5, 120, 7)
        y -= 68
    composer(p, "#general", target="editor")
    f = frames[key, E["mode"]]
    if key == "newline":
        wire(f, to("seen"), "ArrowRight")
        waits.append(f)
    else:
        wire(f, to("newline"), "ArrowLeft")
    wire(p, to("overview"), "Escape")


def collapsed(key):
    f = frames[key, "compact"]
    rail = art(f, 488071, 0, 0, RAIL)
    rail["height"] = 600 - BAR
    wire(kids(rail)[2], to("together"))
    p = box(f, "Workspace", RAIL, 0, 760 - RAIL, 600, "Canvas")
    box(f, "Divider", RAIL, 0, 1, 600 - BAR, "Edge")
    heading(p, "general")
    E["transcript"](p, 90, [("Jules", "Did anyone find a way over the ridge?", "19:28"), ("Mina", "Made it just in time for sunset.", "19:32")])
    message(p, 236, "Owen", "That light! Can you show us the route?", "19:38")
    message(p, 304, "Mina", "I’m in Green Room now.", "19:44")
    composer(p, "#general", bottom=82)
    dock(p, "Green Room")
    wire(p, to("inCallChat"), "Escape")


# --- The narrowest window -------------------------------------------------------------


def field(p, title, value, x, y, w, h=42):
    if title:
        txt(p, title, x, y, w, 6, "Secondary")
        y += 24
    f = stroke(box(p, title or value, x, y, w, h, "Canvas", 8))
    txt(f, value, 12, 11, w - 24, 6, "Ink")
    return f


def narrow(key):
    f = frames[key, "narrow"]
    w, h = f["width"], f["height"]
    if key == "list":
        nav(f, "general", "Green Room", side_width=w - RAIL, height=h, bar=BAR)
        side, account = kids(f)[1:3]
        for it in walk(f):
            if it["name"] in ("general", "Green Room") and it["type"] == "frame":
                wires[:] = [i for i in wires if i[0] is not it]
                wire(it, to("nchat" if it["name"] == "general" else "nroom"))
            elif it["name"] in ("Settings", "Server administration") and it["type"] == "frame" and it["width"] > 24:
                wires[:] = [i for i in wires if i[0] is not it]
                wire(it, to("nsettings" if it["name"] == "Settings" else "nadmin"))
            elif it["name"] == "Mina" and it.get("characters"):
                live = box(node(it["parent"]), "LIVE", it["transform"][4] + 44, it["transform"][5] + 1, 38, 18, "Coral", 5)
                txt(live, "LIVE", 0, 0, 38, 7, "On coral", "center")
                watch = box(node(it["parent"]), "Watch Mina’s screen", 226, it["transform"][5] - 2, 56, 24, None)
                txt(watch, "Watch", 0, 2, 56, 6, "Mint", "right")
                wire(watch, to("nwatch"))
        for it in list(walk(f)):
            if it["name"] == "AudioLines":
                remove(it)
        dock(f, "Green Room", target="nroom")
    elif key == "nchat":
        heading(f, "general")
        E["transcript"](f, h - 160 - 143, [("Mina", "Who can bring a recorder?", "19:45"), ("Owen", "I can bring the spare batteries.", "19:46")])
        composer(f, "#general", bottom=82)
        dock(f, "Green Room", target="nroom")
    elif key == "nroom":
        heading(f, "Green Room", "Volume2")
        people_button(f, w - 150, False, "npeople")
        room_transcript(f, "Mina", False, h - 160)
        composer(f, "Green Room", bottom=82)
        dock(f, "Green Room", target="nroom")
        wire(f, to("nkey"), "k")
    elif key == "nkey":
        heading(f, "Green Room", "Volume2")
        people_button(f, w - 150, False, "npeople")
        room_transcript(f, "Mina", False, h - 208)
        composer(f, "Green Room", bottom=130)
        dock(f, "Green Room", "Silent", "nroom")
        wire(f, to("nroom"), "k")
    elif key == "npeople":
        heading(f, "Green Room", "Volume2")
        people_button(f, w - 150, True, "nroom")
        tiles(f, 0, HEAD, w, h - HEAD - BAR, True)
        dock(f, "Green Room", target="npeople")
    elif key == "nwatch":
        # The picture and the chat share the height.
        heading(f, "Green Room", "Volume2")
        txt(f, "Mina", 14, 72, 60)
        icon(f, "Volume2", 74, 73, 18, "Mint")
        control(f, "Cinema", w - 46, 64, 36, None, "secondary", "PanelsTopLeft")
        picture = box(f, "Mina · Picture", 6, 106, w - 12, 90, "Rail", 8)
        art(picture, 277669, (w - 12 - 160) / 2, 0, 160)
        for i, name in enumerate(["Mina", "Owen", "Alex"]):
            avatar(f, name, w / 2 - 65 + 50 * i, 204, 30)
        r = box(f, "Room chat panel", 0, 244, w, h - BAR - 244, "Panel")
        rule(r, 0, 0, w)
        txt(r, "Room chat", 18, 17, 178, 3)
        control(r, "Close room chat", w - 48, 12, 36, None, "quiet", "X")
        rule(r, 0, HEAD - 1, w)
        view = box(r, "Messages", 0, HEAD, w, 116, None)
        message(view, 44, "Mina", "Ready for a sound check?", "19:44", 16)
        scrollbar(view, w - 11, 52, 60)
        c = stroke(box(r, "Message Green Room", 16, 180, w - 32, 96, "Canvas", 10))
        txt(c, "Message Green Room", 14, 12, w - 60, 4, "Muted")
        icon(c, "CirclePlus", 14, 60, 20)
        txt(c, "Aa", 48, 60, 28, 5, "Secondary")
        icon(c, "Smile", w - 170, 60, 20)
        control(c, "Send", w - 136, 48, 94, None, "disabled", "SendHorizontal", 40)
        dock(f, "Green Room", target="nroom")
    elif key == "nsettings":
        win = stroke(box(f, "Personal settings", 18, 18, w - 36, h - 36, "Panel", 14))
        ww, wh = win["width"], win["height"]
        txt(win, "Settings", 20, 15, 180, 2)
        control(win, "Close", ww - 52, 12, 36, to("list"), "secondary", "X")
        rule(win, 0, HEAD - 1, ww)
        section = field(win, "Settings section", "Notifications", 16, 68, ww - 32, 40)
        icon(section, "ChevronDown", ww - 60, 11, 18)
        body = box(win, "Preferences", 1, 146, ww - 2, wh - 212, "Canvas")
        txt(body, "Notifications", 16, 14, 240, 2)
        for i, (name, info) in enumerate(
            [
                ("Do not disturb", "Silence sounds and desktop\nnotifications."),
                ("Desktop notifications", "Show alerts on this computer."),
                ("Show message text", "Include a message preview in\ndesktop alerts."),
            ]
        ):
            y = (62, 152, 224)[i]
            txt(body, name, 16, y, 220)
            txt(body, info, 16, y + 24, 230, 6, "Secondary")
            E["toggle"](body, name, ww - 74, y + 8, i == 1, None)
            if i < 2:
                rule(body, 16, (138, 210)[i], ww - 40)
        scrollbar(body, ww - 13, 60, 90)
        rule(win, 0, wh - 66, ww)
        txt(win, "No changes", 16, wh - 43, 84, 6, "Secondary")
        control(win, "Cancel", ww - 236, wh - 51, 88, to("list"))
        control(win, "Save changes", ww - 140, wh - 51, 124, None, "disabled")
        wire(f, to("list"), "Escape")
    elif key == "nadmin":
        win = stroke(box(f, "Night Shift administration", 16, 16, w - 32, h - 32, "Panel", 14))
        ww, wh = win["width"], win["height"]
        control(win, "Server settings", 16, 18, ww - 80, None, "secondary")
        icon(win, "ChevronDown", ww - 92, 27, 18)
        control(win, "Close", ww - 52, 18, 36, to("list"), "secondary", "X")
        rule(win, 0, 71, ww)
        body = box(win, "Editor", 1, 72, ww - 2, wh - 73, "Canvas")
        field(body, "Server name", "Night Shift", 22, 26, ww - 58)
        field(body, "Description", "A place to catch up after hours.", 22, 108, ww - 58, 92)
        txt(body, "Server icon", 22, 252, 200, 3)
        control(body, "Choose icon", 22, 294, 132)
        control(body, "Remove icon", 162, 294, 126, None, "disabled")
        scrollbar(body, ww - 16, 22, 210)
        rule(body, 22, wh - 143, ww - 48)
        control(body, "Reload settings", ww - 296, wh - 127, 138)
        control(body, "Save settings", ww - 150, wh - 127, 124, None, "disabled")
        wire(f, to("list"), "Escape")


E.update(
    nav=nav,
    shell=shell,
    shell125=shell125,
    heading=heading,
    dock=dock,
    composer=composer,
    message=message,
    overview=overview,
    conversation=conversation,
    room_chat=room_chat,
)

# --- Redraw the everyday walkthrough --------------------------------------------------

titles = {f["name"]: f for page in pages.values() for s in kids(page) if s["type"] == "section" for f in kids(s)}
frames["index", ""] = titles["Start here · Chat and voice"]
frames["picker", "compact"] = titles["Administration sections · compact"]
# These two came after the list of states in everyday.py.
together = next(items for _, _, items in E["states"] if any(title == "Together · In a call" for _, title in items))
together += [("firstChat", "Together · First conversation"), ("publishedHome", "Together · Published introduction")]
for _, _, items in E["states"]:
    for key, title in items:
        for size in ("desktop", "compact", "125%"):
            if title + " · " + size in titles:
                frames[key, size] = titles[title + " · " + size]
frames["name", "125%"] = titles["Full name on focus · 125%"]
everyday = {f["id"] for f in frames.values()}
commented = {c.get("anchor") for c in doc["comments"]}


def clear(f):
    """Empty a frame. Its ID, place and size key stay, and links from other work."""
    for it in list(walk(f))[1:]:
        assert it["id"] not in commented, "Preserve review threads"
        for i in it.get("interactions", []):
            for a in i["actions"]:
                assert "dest" not in a or a["dest"] in everyday, (f["name"], it["name"], a)
        del nodes[str(it["id"])]
    f["children"] = []
    f["interactions"] = [
        i
        for i in f.get("interactions", [])
        if i["trigger"].get("key") in ("h", "c", "d") or i["actions"][0].get("dest") not in everyday
    ]


def draw(key, size, how):
    E["mode"], E["scenario"] = size, key
    how(key)


waits = []
new = {}


def section(title, w):
    s = clone(chat_page, node(667745), True)
    bottom = max(n["transform"][5] + n["height"] for n in kids(chat_page) if n is not s)
    s.update(name=title, transform=[1, 0, 0, 1, 0, bottom + 180], width=w, height=48)
    return s


def frame(s, key, title, size, x, y, w, h):
    f = box(s, title, x, y, w, h, "Canvas")
    frames[key, size] = f
    s["height"] = max(s["height"], y + h + 64)
    if size in ("desktop", "compact"):
        wire(f, ("index", ""), "h")
        other = "compact" if size == "desktop" else "desktop"
        if key != "collapsed":
            wire(f, (key, other), "c" if size == "desktop" else "d")
    new[f["name"]] = f
    return f


def pairs(s, rows):
    for i, (key, title) in enumerate(rows):
        y = 48 + 964 * i
        frame(s, key, title + " · desktop", "desktop", 48, y, 1440, 900)
        frame(s, key, title + " · compact", "compact", 1536, y, 760, 600)


voice = section("People in voice", 2392)
pairs(voice, [("grid", "People in voice"), ("draftpeople", "People with a draft waiting"), ("hover", "Chat icon on hover")])
unread = section("New messages line", 2392)
pairs(unread, [("newline", "New messages"), ("seen", "New messages · seen")])
small = section("Small windows", 856 + 428 * 8)
frame(small, "collapsed", "Channels collapsed · compact", "compact", 48, 48, 760, 600)
for i, (key, title) in enumerate(
    [
        ("list", "Channels"),
        ("nchat", "Read general"),
        ("nroom", "Green Room chat"),
        ("npeople", "People in voice"),
        ("nwatch", "Watch with chat"),
        ("nsettings", "Settings"),
        ("nadmin", "Server administration"),
        ("nkey", "Set up key"),
    ]
):
    frame(small, key, title + " · 380 × 600", "narrow", 856 + 428 * i, 48, 380, 600)

draws = {1: lambda k: overview(k, k == "quiet"), 4: E["recovery"], 5: E["recovery"], 6: conversation}
for group, how, items in E["states"]:
    if group > 6:
        continue
    for key, _ in items:
        how_now = people if key in (*JOINED, "resume", "roomopen") else room_chat if group in (2, 3) else draws[group]
        if how_now is people:
            clear(frames[key, "desktop"])
            draw(key, "desktop", people)
        clear(frames[key, "compact"])
        if group in (4, 5):
            E["message"] = wrapped
        draw(key, "compact", how_now)
        E["message"] = message
E["message"] = wrapped
for key in ("scale", "name", "scaleSent"):
    clear(frames[key, "125%"])
    draw(key, "125%", E["recovery"])
    root = kids(frames[key, "125%"])[0]
    for it in kids(kids(root)[3]):
        # Both belong to the voice bar, which now starts below Channels.
        if it["name"] == "Full room name":
            move(root, it, 16, 480 - BAR - 72)
        elif it["name"] == "Inspect full room name":
            move(root, it, 12, 480 - 58)
E["message"] = message
for size in ("desktop", "compact"):
    draw("grid", size, people)
    draw("draftpeople", size, people)
    draw("newline", size, new_line)
    draw("seen", size, new_line)
    # Reading general in a call, with the pointer on another room.
    frames["inCallChat", size], kept = frames["hover", size], frames["inCallChat", size]
    pointing = True
    draw("inCallChat", size, conversation)
    pointing = False
    frames["inCallChat", size] = kept
    hovered = next(it for it in walk(frames["hover", size]) if it["name"] == "Backstage" and it["type"] == "frame")
    ink(hovered, "Hover")
    count = kids(hovered)[-1]
    count["transform"][4] -= 28
    button = box(hovered, "Open Backstage chat", hovered["width"] - 32, 4, 28, 28, "Edge", 6)
    icon(button, "MessageSquare", 5, 5, 18, "Ink")
    wire(button, to("switch"))
draw("collapsed", "compact", collapsed)
for key in ("list", "nchat", "nroom", "npeople", "nwatch", "nsettings", "nadmin", "nkey"):
    draw(key, "narrow", narrow)

for item, (key, size), shortcut in wires:
    if (key, size) not in frames:
        # These rows lead somewhere only in the larger windows.
        assert size == "narrow", (item["name"], key, size)
        continue
    link(item, frames[key, size], shortcut)
for f in waits:
    size = "desktop" if f["width"] == 1440 else "compact"
    f["interactions"].append(
        {
            "trigger": {"type": "afterDelay", "ms": 3000},
            "actions": [{"type": "navigate", "dest": frames["seen", size]["id"]}],
            "transition": {"type": "instant"},
            "duration_ms": 300,
            "easing": "easeOut",
        }
    )
chat_page["flows"] += [
    {"name": name, "start": new[start]["id"], "description": start}
    for name, start in [
        ("People in voice · desktop", "People in voice · desktop"),
        ("People in voice · compact", "People in voice · compact"),
        ("Open a room’s chat from Channels", "Chat icon on hover · desktop"),
        ("New messages line", "New messages · desktop"),
        ("New messages line · compact", "New messages · compact"),
        ("Collapse Channels · compact", "Channels collapsed · compact"),
        ("Narrowest window", "Channels · 380 × 600"),
    ]
]

# --- Scrollbars and panel handles everywhere ------------------------------------------

LIGHT = {"r": 0.3333333333333333, "g": 0.38823529411764707, "b": 0.43137254901960786, "a": 1.0}
SCROLL = ("Scroll thumb", "Scroll position", "Scroll bar", "Roster scroll")
mine = {it["id"] for f in new.values() for it in walk(f)} | {
    it["id"] for (key, size), f in frames.items() for it in walk(f)
}
counts = defaultdict(int)
for it in list(nodes.values()):
    if it["name"] in SCROLL and it["id"] not in mine and it["width"] <= 8:
        light = not it.get("bound", {}).get("fill")
        if light:
            it["fills"] = [{"type": "solid", "color": dict(LIGHT), "opacity": 0.7, "visible": True, "blend": "normal"}]
        else:
            ink(it, "Muted")["fills"][0]["opacity"] = 0.55
        track = node(it["parent"])
        if track["name"] == "Scroll form":
            track.update(fills=[], bound={})
        if it["width"] in (3, 6, 8):
            it["transform"][4] += (it["width"] - 4) / 2
            it["width"] = 4
        it["corners"] = {"radii": [it["width"] / 2] * 4, "smoothing": 0}
        counts["scrollbars"] += 1
    elif it["name"].startswith("Resize ") and it.get("children"):
        handle = kids(it)[0]
        if handle["name"] != "Handle":
            continue
        panel = node(it["parent"])
        f = panel
        while node(f["parent"])["type"] != "section":
            f = node(f["parent"])
        # The frames with a resized panel show the drag. Everywhere else it is at rest.
        dragged = "· Resized ·" in f["name"] and (
            it["name"] != "Resize Channels" or f["name"].startswith("Workspace")
        )
        if it["name"] == "Resize Channels":
            it["transform"][4] += 3
        if dragged:
            ink(handle, "Mint")
            if it["name"] == "Resize Channels":
                panel["clip"] = False
                f["children"].remove(panel["id"])
                f["children"].append(panel["id"])
            counts["handles shown"] += 1
        else:
            handle["visible"] = False
            counts["handles hidden"] += 1

# --- A board for the parts, and the rules ---------------------------------------------

system = pages["Design system"]
parts = clone(system, node(667745), True)
bottom = max(n.get("transform", [0] * 6)[5] + n["height"] for n in kids(system) if n is not parts)
parts.update(name="Scrollbars and panel edges", transform=[1, 0, 0, 1, 0, bottom + 180], width=1296, height=516)
board = box(parts, "Scrollbars and panel edges", 48, 48, 1200, 420, "Canvas")
txt(board, "Scrollbars and panel edges", 40, 32, 700, 2)
txt(board, "Every scroll area and every resizable panel use these.", 40, 74, 900, 4, "Secondary")
for i, (title, note, color, opacity, width, light) in enumerate(
    [
        ("Scrollbar at rest", "4 px, Muted at 55%", "Muted", 0.55, 4, False),
        ("Scrollbar on hover or drag", "6 px, full Muted", "Muted", 1, 6, False),
        ("Light, at rest", "4 px, Muted at 70%", "Muted", 0.7, 4, True),
        ("Light, on hover or drag", "6 px, full Muted", "Muted", 1, 6, True),
        ("Panel edge at rest", "No handle", None, 0, 0, False),
        ("Panel edge on hover, focus or drag", "3 px, Mint, on the edge", "Mint", 1, 3, False),
    ]
):
    x = 40 + 190 * i
    sample = stroke(box(board, title, x, 128, 170, 180, "Panel", 10))
    if light:
        for attr, value in (("fills", 1), ("strokes", 0.7098)):
            sample[attr][0]["color"] = {"r": value, "g": value, "b": value, "a": 1.0}
        sample["bound"] = {}
    if i < 4:
        thumb = pill(sample, "Scroll thumb", 155 + (10 - width) / 2, 16, width, 82, color, opacity)
        if light:
            thumb["fills"][0]["color"], thumb["bound"] = dict(LIGHT), {}
    else:
        box(sample, "Panel edge", 85, 0, 1, 180, "Edge")
        if color:
            pill(sample, "Handle", 84, 69, width, 42, color)
    txt(board, title, x, 322, 170, 5).update(height=40)
    txt(board, note, x, 364, 170, 7, "Secondary")

RULES = (
    (
        "Room chat first",
        "People come for the conversation. The room’s people are one button away.",
        (
            ("Join to the chat", "Joining a voice room shows its chat in the main area, with any draft left there. The last view returns when you come back to the room. A new join starts with the chat."),
            ("People on request", "Show people in voice puts the people in place of the chat. Hide people in voice returns to it. Opening them never opens the chat panel too."),
            ("Both in a wide window", "Room chat opens the chat beside the people. With a draft it says Resume draft. In a small window only one of them fits next to Channels."),
            ("Chat icon in Channels", "Pointing at a voice room shows a chat icon in its row. It opens the chat without joining, switching or leaving voice. It is a mouse shortcut without its own tab stop."),
            ("Watching a share", "The picture takes the main area and chat stays beside it. In a small window, starting to watch closes the chat. The preview of your own share is with the people."),
            ("Set up key", "When push-to-talk has no key, Set up key sits in the voice bar after Later, where it never covers Send. In the narrowest window it has its own line above the room name."),
        ),
    ),
    (
        "New messages line",
        "Show where the unread messages begin, and leave once they were seen.",
        (
            ("When it shows", "Above the first message that arrived while you were away. Messages you watch arrive get no line, and neither do your own."),
            ("Seen", "It goes about three seconds after the line and the newest message have both been on screen, with Sideband in focus."),
            ("Sending", "It goes at once when you send a message."),
            ("Waiting", "It stays while Sideband is in the background or you’re reading further up."),
            ("More than a screenful", "It stays until you scroll up to it and return to the newest message."),
            ("Nothing jumps", "The newest message keeps its place when the line goes. The messages above it move down."),
        ),
    ),
    (
        "Small windows",
        "Keep Channels in view for as long as they fit.",
        (
            ("601 to 900 px wide", "Channels stays beside the conversation at 220 px. The voice bar runs along the bottom, below both. Saved desktop widths are kept."),
            ("Collapse", "The button at the top of Channels gives its width to the conversation. The Channels button in the header brings it back. Focus moves to that button, and into the list."),
            ("600 px and narrower", "Channels fills the window and shows first. Choosing a conversation opens it at full width. The Channels button returns to the list."),
            ("Watching or an app", "With a panel open beside a picture, or an app beside the chat, Channels opens as a drawer. In the narrowest window, the picture and its chat share the height."),
            ("Smallest size", "The window stops at 380 px wide. That minimum grows with Text size. Settings, administration, dialogs and pickers fit it."),
            ("Growing again", "A wider window puts the list and the conversation side by side. The draft and the reading position stay."),
        ),
    ),
    (
        "Scrollbars and panel edges",
        "Show them when they help, and keep them apart.",
        (
            ("One scrollbar", "Every scroll area has the same slim pill, without a track or arrows. It keeps 10 px beside the content, so nothing moves when it widens."),
            ("Under the pointer", "The pill grows from 4 to 6 px and turns full Muted on hover and while dragging. High contrast keeps the system’s scrollbars."),
            ("Handles stay hidden", "A panel’s edge shows its handle in Mint on hover, keyboard focus and while dragging. Focus left by the pointer doesn’t keep it."),
            ("Touch", "Handles stay visible on touch screens, which have no hover."),
            ("Channels", "Its handle sits across the panel’s edge, so the list’s scrollbar beside it can be dragged without resizing."),
            ("Reduced motion", "The handle shows and hides without a fade."),
        ),
    ),
)
plans = pages["Interaction plan"]
bottom = max(n.get("transform", [0] * 6)[5] + n["height"] for n in kids(plans))
holder = clone(plans, node(872314), True)
holder.update(name="Chat first and small windows", transform=[1, 0, 0, 1, 0, bottom + 180], width=3000, height=1480)
for n, (title, intro, rules) in enumerate(RULES):
    plan = box(holder, title, 40 + 1480 * (n % 2), 40 + 720 * (n // 2), 1440, 680, "Canvas")
    label(plan, "INTERACTION PLAN     /     " + title.upper(), 52, 40, 840, 7, "Mint")
    label(plan, title, 52, 76, 1200, 1, "Ink")
    label(plan, intro, 52, 132, 1300, 4)
    for i, (name, body) in enumerate(rules):
        x, y = 52 + 680 * (i % 2), 186 + 154 * (i // 2)
        box(plan, "Divider", x, y, 630, 1, "Edge")
        label(plan, name, x, y + 16, 620, 3, "Ink")
        label(plan, body, x, y + 50, 620, 4, lines=3)

# Three earlier rules said the opposite.
for key, old, words in (
    (
        289013,
        "Compact Channels closes on the first selection.",
        "In the narrowest window the first selection opens the room.",
    ),
    (289016, "Show people with chat closed and preserve the message draft.", "Show the room’s chat with its draft. People open from the header."),
    (289019, "Restore the people or watched streams and the last panel, including a closed panel. Start fresh after leaving.", "Restore the chat, people or watched streams and the last panel. A new join starts with the chat."),
):
    it = node(key)
    assert old in it["characters"], it["characters"]
    it["characters"] = it["characters"].replace(old, words)
    it["name"] = it["characters"]
panel_rule = node(289063)
assert panel_rule["characters"].startswith("Drag each divider or adjust with the keyboard.")
panel_rule["characters"] = panel_rule["name"] = panel_rule["characters"].replace("Drag each divider", "Drag each panel’s edge")

doc["current_page"] = chat_page["id"]
for it in nodes.values():
    for i in it.get("interactions") or []:
        for a in i["actions"]:
            assert "dest" not in a or str(a["dest"]) in nodes, (it["name"], a)
print(dict(counts), "frames drawn", len(new))
save()
