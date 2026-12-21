"""Replay the approved Sideband desktop walkthroughs. Run from any directory with Python 3."""

import sys
from collections import defaultdict

from voice_figcraft import (
    box,
    clone,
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

TITLE = "Drafts · Chat and voice overview (#181, #171, #203, #205, #209, #169)"
assert not any(
    sec["name"] == "Together · #181"
    for root in doc["pages"]
    if node(root)["name"] == "Chat and voice"
    for sec in kids(node(root))
), "Already promoted. Replay from the workspace before approval."
page = new_page(TITLE)
frames, wires, sections = {}, [], {}
rows = defaultdict(int)
# Reuse the native Lucide vectors and member portraits from Workspace and Inbox.
icons = {
    "UserPlus": 239201,
    "PanelLeftOpen": 227401,
    "ArrowRight": 227408,
    "Users": 227418,
    "MessageSquare": 227436,
    "Mic": 227451,
    "ScreenShare": 227468,
    "Monitor": 227487,
    "Plus": 227535,
    "ChevronDown": 227540,
    "PanelLeftClose": 227543,
    "House": 227550,
    "Hash": 227561,
    "Volume2": 227575,
    "MicOff": 227608,
    "Headphones": 227666,
    "Settings": 227669,
    "Search": 227692,
    "Smile": 227751,
    "CirclePlus": 227782,
    "SendHorizontal": 227794,
    "X": 229067,
    "Bell": 231580,
    "Info": 232296,
    "ArrowUpRight": 232631,
    "Signal": 232814,
    "AudioLines": 232824,
    "PhoneOff": 232832,
    "Ellipsis": 232972,
    "Check": 260692,
    "TriangleAlert": 239930,
    "SlidersHorizontal": 250285,
    "ArrowLeft": 255029,
    "RefreshCw": 252118,
}
portraits = {"Mina": 487960, "Jules": 487951, "Owen": 488015, "Alex": 488245}
groups = [
    "Walkthrough index · Everyday review",
    "Chat and voice · Together · #181",
    "Chat and voice · Enter and switch · #171",
    "Chat and voice · Return to a draft · #181",
    "Chat and voice · Call recovery · #203",
    "Chat and voice · Compact controls · #173",
    "Chat and voice · Navigation · #209",
    "Settings · Save and apply · #169",
    "Server administration · Find a section · #169",
    "Join a server · First message · #203",
    "Interaction plan · Everyday behavior",
]
for i, title in enumerate(groups):
    s = clone(page, node(202501), True)
    s.update(name="→ " + title, width=2392, height=48)
    sections[i] = s


def place(it, x, y, scale=1):
    it["transform"] = [scale, 0, 0, scale, x, y]
    return it


def art(p, source, x, y, w):
    return place(clone(p, node(source)), x, y, w / node(source)["width"])


def cover(p, x, y, w, h):
    wrap = box(p, "Night Shift · radio at dusk", x, y, w, h, "Panel", 12)
    art(wrap, 625237, 0, round((h - w / 4) * 0.51), w)


def icon(p, symbol, x, y, size=18, color="Secondary"):
    it = art(p, icons[symbol], x, y, size)
    for shape in walk(it):
        for key in ("stroke", "fill"):
            if shape.get(key + "s"):
                ink(shape, color, key)
    return it


def avatar(p, name, x, y, size):
    return art(p, portraits[name], x, y, size)


def txt(p, title, x, y, w, style=5, color="Ink", align="left"):
    return label(p, title, x, y, w, style, color, title.count("\n") + 1, align)


def rule(p, x, y, w):
    box(p, "Divider", x, y, w, 1, "Edge")


def stroke(it, color="Edge"):
    ink(it, color, "stroke")
    it["stroke"] = {"weight": 2 if color == "Focus" else 1, "align": "inside"}
    return it


def wire(it, target, key=None):
    if target:
        wires.append((it, target, key))
    return it


def control(p, title, x, y, w, target=None, kind="secondary", glyph=None, h=36):
    bg, fg = {
        "primary": ("Coral", "On coral"),
        "secondary": ("Raised", "Ink"),
        "active": ("Voice tint", "Mint"),
        "quiet": (None, "Secondary"),
        "leave": ("Rose tint", "Alert"),
        "disabled": ("Raised", "Muted"),
        "focus": ("Raised", "Ink"),
        "plain": (None, "Mint"),
    }[kind]
    b = box(p, title, x, y, w, h, bg, 8)
    if kind in ("secondary", "focus"):
        stroke(b, "Focus" if kind == "focus" else "Edge")
    if glyph:
        icon(b, glyph, 12 if w > 48 else (w - 18) / 2, (h - 18) / 2, 18, fg)
    if w > 48:
        pad = 32 if glyph else 4
        txt(b, title, pad, (h - 20) / 2, w - pad - 4, 5, fg, "center")
    return wire(b, target)


def screen(group, key, title, size, w=None, h=None):
    global mode, scenario
    mode, scenario = size, key
    s = sections[group]
    if size != "compact":
        rows[group] = s["height"]
    x, y = (1536 if size == "compact" else 48), rows[group]
    w = w or (1440 if size == "desktop" else 760)
    h = h or (900 if size == "desktop" else 600)
    f = box(s, title + (" · " + size if size else ""), x, y, w, h, "Canvas")
    s["height"] = max(s["height"], y + h + 64)
    if not size:
        s["width"] = w + 96
    assert (key, size) not in frames
    frames[key, size] = f
    if key != "index":
        wire(f, ("index", ""), "h")
    if size in ("desktop", "compact") and key != "picker":
        wire(f, (key, "compact" if size == "desktop" else "desktop"), "c" if size == "desktop" else "d")
    return f


def to(key):
    if mode == "125%" and key not in ("scale", "name", "scaleSent", "profile", "remember"):
        return (key, "compact") if key else None
    return (key, mode) if key else None


def nav(p, active, call=None, muted=False, quiet=False):
    rail = art(p, 488071, 0, 0, 66)
    wire(kids(rail)[2], to("together" if call == "Green Room" else "overview"))
    wire(kids(rail)[-1], to("invite"))
    side = box(p, "Channels", 66, 0, 256, 900, "Panel")
    txt(side, "Night Shift", 18, 17, 162, 3)
    icon(side, "ChevronDown", 140, 22, 16)
    wire(box(side, "Server administration", 8, 6, 185, 48, None), to("admin"))
    icon(side, "PanelLeftClose", 218, 20, 20)
    rule(side, 0, 59, 256)

    def row(name, symbol, y, key, count="", selected=False, voice=False):
        fill = "Voice tint" if voice else "Hover" if selected else None
        color = "Mint" if voice else "Ink" if selected or count else "Secondary"
        b = box(side, name, 10, y, 236, 36, fill, 8)
        icon(b, symbol, 10, 9, 18, color)
        txt(b, name, 38, 8, 154, 5, color)
        if count:
            txt(b, count, 192, 9, 32, 7, color, "right")
        if call == "Green Room":
            key = {
                "overview": "together",
                "chat": "inCallChat",
                "music": "inCallMusic",
                "dm": "inCallDm",
            }.get(key, key)
        wire(b, to(key))

    row("Welcome", "House", 72, "overview", selected=active == "Welcome")
    row("Direct messages", "MessageSquare", 112, "dm", selected=active == "Mina")
    rule(side, 18, 162, 220)
    txt(side, "CHANNELS", 20, 180, 212, 7, "Muted")
    row("general", "Hash", 208, "chat", selected=active == "general")
    row("music", "Hash", 246, "music", selected=active == "music")
    row(
        "Green Room",
        "Volume2",
        284,
        "people" if call == "Green Room" else "room",
        "" if quiet else "3" if call == "Green Room" else "2",
        active == "Green Room",
        call == "Green Room",
    )
    y = 328
    for name in ([] if quiet else ["Mina", "Owen"]) + (["Alex"] if call == "Green Room" else []):
        avatar(side, name, 42, y + 3, 24)
        txt(side, name + (" (you)" if name == "Alex" else ""), 76, y + 5, 128, 6)
        if name == "Mina" and call:
            icon(side, "AudioLines", 212, y + 6, 16, "Mint")
        y += 34
    row(
        "Backstage",
        "Volume2",
        y + 4,
        "switch" if call == "Green Room" else "backstage",
        "" if quiet else "2" if call == "Backstage" else "1",
        active == "Backstage",
        call == "Backstage",
    )
    for j, name in enumerate(([] if quiet else ["Jules"]) + (["Alex"] if call == "Backstage" else [])):
        avatar(side, name, 42, y + 48 + j * 34, 24)
        txt(side, name + (" (you)" if name == "Alex" else ""), 76, y + 50 + j * 34, 132, 6)
    if call == LONG:
        row("Field recording…", "Volume2", y + 98, None, "1", False, True)
        avatar(side, "Alex", 42, y + 144, 24)
        txt(side, "Alex (you)", 76, y + 146, 132, 6)
    box(side, "Divider", 255, 0, 1, 900, "Edge")
    account = stroke(box(p, "Alex · Account", 8, 832, 306, 60, "Raised", 12))
    avatar(account, "Alex", 12, 11, 38)
    txt(account, "Alex", 62, 10, 126)
    txt(account, "@alex", 62, 30, 120, 7, "Secondary")
    control(account, "Settings", 260, 12, 36, to("settings"), "quiet", "Settings")
    if not call:
        icon(account, "MicOff" if muted else "Mic", 190, 21)
        icon(account, "Headphones", 228, 21)


def shell(f, active, call=None, muted=False, quiet=False):
    if mode == "desktop":
        nav(f, active, call, muted, quiet)
        return box(f, "Workspace", 322, 0, 1118, 900, "Canvas")
    return f


def heading(p, title, symbol="Hash", right=True):
    w = p["width"]
    small = mode != "desktop"
    if small:
        control(
            p,
            "Channels",
            12,
            12,
            36,
            to(
                "together"
                if scenario in ("people", "inCallChat", "inCallMusic", "inCallDm", "switch")
                else "overview"
            ),
            "secondary",
            "PanelLeftOpen",
        )
    x = 62 if small else 24
    icon(p, symbol, x, 20, 20, "Mint" if symbol == "Volume2" else "Secondary")
    if title != "Welcome":
        txt(p, "Night Shift", x + 30, 7, 158, 7, "Muted")
    txt(p, title, x + 30, 17 if title == "Welcome" else 24, 240, 3)
    if right:
        control(p, "Search", w - 102, 12, 36, to("search"), "quiet", "Search")
        control(p, "Members", w - 54, 12, 36, None, "quiet", "Users")
    rule(p, 0, 59, w)


def overview(key, quiet=False):
    live = key == "together"
    p = shell(frames[key, mode], "Welcome", "Green Room" if live else None, quiet=quiet)
    w, h = p["width"], p["height"]
    small = mode == "compact"
    heading(p, "Welcome", "House")
    m = 24 if small else 44
    custom = key == "publishedHome"
    first = key == "firstChat"
    if custom:
        y = 80 if small else 104
        txt(p, "Welcome to Night Shift", m, y, 460, 2)
        txt(
            p,
            "Bring a rough mix to tonight’s session or just listen in.",
            m,
            y + 44,
            540,
            4,
            "Secondary",
        )
        control(p, "Open #general", m, y + 86, 160, to("chat"), "primary")
        control(p, "#music", m + 168, y + 86, 116, to("music"))
        y += 158
    else:
        cover(p, m, 78 if small else 94, w - 2 * m, 110 if small else 198)
        y = 200 if small else 316
        txt(p, "Night Shift", m, y, 300, 2 if small else 1)
        control(p, "Server settings", w - m - 36, y, 36, to("admin"), "quiet", "Settings")
        y += 54 if small else 84
    gap = 44 if small else 80
    left = round((w - 2 * m - gap) * 0.54)
    x = m + left + gap
    right = w - m - x
    txt(p, "Recent chat", m, y, left, 3)
    txt(p, "In voice", x, y, right, 3)
    if not quiet:
        icon(p, "AudioLines", w - m - 34, y + 2, 20, "Mint")
    box(p, "Column divider", x - gap / 2, y + 3, 1, 205 if small else 258, "Edge")
    # Both columns share the same divider and text baselines. Reserve equal
    # space on each side of the rule, measured from the two-line chat block.
    inset = 16 if small else 20
    row_top = y + 36
    divider = row_top + 30 + (20 if small else 24) + inset
    by = y + (180 if small else 204)

    def overview_row(title, start, width, index):
        top = divider + 1 if index else row_top
        bottom = by - 4 if index else divider
        return box(p, title, start, top, width, bottom - top, None), inset if index else 5

    for j, (channel, name, body, time) in enumerate(
        [
            ("general", "Mina", "Back around eight." if quiet else "I’m in Green Room now.", "19:44"),
            ("music", "Jules", "New mix is up for tonight.", "19:36"),
        ]
    ):
        r, top = overview_row(channel, m, left, j)
        if first:
            icon(r, "MessageSquare", 8, top + 12, 22)
        else:
            avatar(r, name, 0, top + 5, 36 if small else 42)
        icon(r, "Hash", 54, top + 2, 16)
        txt(r, channel, 74, top, 130)
        if not first:
            txt(r, time, left - 64, top + 1, 62, 7, "Muted", "right")
        txt(
            r,
            "Say hello in #" + channel + "." if first else name + " · " + body,
            54,
            top + 25,
            left - 54,
            6 if small else 4,
            "Secondary",
        )
        wire(
            r,
            to(("inCallChat" if not j else "inCallMusic") if live else ("chat" if not j else "music")),
        )
        if not j:
            rule(p, m, divider, left)
    if quiet:
        icon(p, "Headphones", x, y + 55, 24)
        txt(p, "No one in voice yet", x, y + 91, right, 5)
        txt(p, "Open a room to read or start a call.", x, y + 119, right, 6, "Secondary")
    else:
        for j, (room, people) in enumerate(
            [("Green Room", ["Mina", "Owen"]), ("Backstage", ["Jules"])]
        ):
            r, top = overview_row(room, x, right, j)
            for i, name in enumerate(people):
                avatar(r, name, i * 25, top + 7, 34)
            txt(r, room, 76, top, right - 102, 5, "Mint")
            txt(
                r,
                ("You, Mina and Owen" if live and not j else " and ".join(people)),
                76,
                top + 25,
                right - 80,
                6,
                "Secondary",
            )
            icon(r, "ArrowRight", right - 22, top + 13, 18, "Muted")
            wire(
                r, to(("people" if not j else "switch") if live else ("room" if not j else "backstage"))
            )
            if not j:
                rule(p, x, divider, right)
    if not custom:
        control(
            p,
            "Open #general",
            m,
            by,
            160,
            to("inCallChat" if live else "chat"),
            "primary",
            "ArrowRight",
            40,
        )
    if live:
        control(p, "Return to room", x, by, 182, to("people"), "active", "Headphones", 40)
        dock(p, "Green Room")
        return
    control(
        p,
        "Green Room chat" if not quiet else "Open Green Room",
        x,
        by,
        194,
        to("room"),
        "secondary",
        "MessageSquare",
        40,
    )
    rule(p, m, h - 82, w - 2 * m)
    control(p, "Check your headset", m, h - 60, 192, to("audio"), "quiet", "Headphones")
    control(p, "Startup settings", w - m - 164, h - 60, 164, to("startup"), "quiet", "Settings")
    wire(p, to("overview" if quiet else "quiet"), "q")
    wire(p, to("overview" if first else "firstChat"), "n")
    wire(p, to("overview" if custom else "publishedHome"), "p")
    if small:
        wire(p, to("dm"), "m")


LONG = "Field recording and late-night listening with the whole production crew"


def dock(p, room, state="Listening", target="people"):
    w = p["width"]
    narrow = w <= 760
    left = 16 if narrow else 24
    bar = box(p, "Persistent call controls", 0, p["height"] - 64, w, 64, "Panel")
    rule(bar, 0, 0, w)
    ended = state in ("Offline", "Retrying", "Failed")
    muted = state in ("Muted", "Restricted", "Silent")
    color = "Alert" if state in ("Offline", "Failed") else "Secondary" if muted else "Mint"
    icon(
        bar,
        "MicOff" if ended or muted else "AudioLines" if state == "Speaking" else "Signal",
        left,
        21,
        22,
        color,
    )
    name = room
    if name == LONG:
        name = (
            "Field recording and late-night…"
            if w < 700
            else "Field recording and late-night listening…"
            if narrow
            else LONG
        )
    status = {
        "Listening": "Voice activation · Listening",
        "Muted": "Muted · Mic off",
        "Speaking": "Transmitting",
        "Offline": "Reconnecting · Mic off",
        "Retrying": "Rejoining voice… · Mic off",
        "Failed": "Voice disconnected · Mic off",
        "PTT": "Hold Space to speak",
        "Silent": "Mic off · No key assigned",
        "Restricted": "Listen only · Mic off",
    }[state]
    txt(bar, name, left + 34, 11, w - left - 282)
    txt(bar, status, left + 34, 33, w - left - 282, 6, color)
    if ended:
        if state == "Failed":
            control(
                bar,
                "Rejoin voice",
                w - 240,
                14,
                128,
                to("delivered" if scenario == "sentRetry" else "restored"),
                "primary",
            )
            control(
                bar,
                "Dismiss",
                w - 104,
                14,
                88,
                to("sentOffline" if scenario == "sentRetry" else "cancelled"),
            )
        else:
            control(
                bar,
                "Leave voice",
                w - 160,
                14,
                144,
                to("sentOffline" if scenario == "sentWaiting" else "cancelled"),
                "leave",
                "PhoneOff",
            )
        return
    wire(box(bar, "Return to " + room, left, 5, w - left - 265, 54, None), to(target))

    for i, (title, glyph, go) in enumerate(
        [
            (
                "Listen only" if state == "Restricted" else "Unmute" if muted else "Mute",
                "MicOff" if muted else "Mic",
                ("people" if muted else "muted")
                if target == "people" and state in ("Listening", "Muted", "Speaking")
                else None,
            ),
            ("Deafen", "Headphones", None),
            ("Share screen", "ScreenShare", None),
            ("More", "Ellipsis", None),
            (
                "Leave voice",
                "PhoneOff",
                (
                    "backstage"
                    if room == "Backstage"
                    else "writing"
                    if scenario in ("resume", "draftcall")
                    else "room"
                    if room == "Green Room"
                    and scenario not in ("before", "restored", "delivered", "sentBefore")
                    else None
                ),
            ),
        ]
    ):
        control(
            bar,
            title,
            w - 244 + i * 46,
            12,
            40,
            to(go),
            "leave"
            if i == 4
            else "disabled"
            if state in ("Silent", "Restricted") and i == 0
            else "active"
            if muted and i == 0
            else "quiet",
            glyph,
            40,
        )


def composer(
    p, destination, value="", reply=False, disabled=False, target=None, focused=False, bottom=18
):
    w = p["width"] - 32
    h = 132 if reply else 58
    c = stroke(
        box(p, "Message " + destination, 16, p["height"] - bottom - h, w, h, "Panel", 12),
        "Focus" if focused else "Edge",
    )
    if reply:
        icon(c, "ArrowLeft", 14, 16, 16, "Mint")
        txt(c, "Replying to Mina", 40, 14, 126, 6, "Mint")
        txt(c, "Who can bring a recorder?", 168, 14, w - 226, 6, "Secondary")
        icon(c, "X", w - 32, 16, 16)
        rule(c, 14, 48, w - 28)
    cy = 90 if reply else 29
    icon(c, "CirclePlus", 14, cy - 10, 20)
    txt(c, "Aa", 48, cy - 10, 28, 5, "Secondary")
    txt(
        c,
        value or "Message " + destination,
        86,
        cy - (24 if reply else 12),
        w - 256,
        4,
        "Ink" if value else "Muted",
    )
    icon(c, "Smile", w - 138, cy - 10, 20)
    can_send = value and not disabled
    control(
        c,
        "Send",
        w - 104,
        cy - 20,
        94,
        to(target) if can_send else None,
        "primary" if can_send else "disabled",
        "SendHorizontal",
        40,
    )
    if not value:
        wire(c, to(target))
    elif can_send:
        wire(p, to(target), "Enter")
    return c


def message(p, y, name, body, time, x=24, width=None):
    width = width or p["width"] - x - 24
    avatar(p, name, x, y + 2, 36)
    txt(p, name, x + 50, y, 60)
    txt(p, time, x + 112, y + 1, 68, 7, "Muted")
    txt(p, body, x + 50, y + 23, width - 52, 4)


def transcript(p, start, items):
    for i, (name, body, time) in enumerate(items):
        message(p, start + i * 68, name, body, time)


def room_chat(key):
    backstage = key in ("switch", "backstage")
    switching = key == "switch"
    name = "Backstage" if backstage else "Green Room"
    p = shell(frames[key, mode], name, "Green Room" if switching else None)
    heading(p, name, "Volume2")
    w, h = p["width"], p["height"]
    joining = (
        "listenOnly"
        if key == "listen"
        else "silent"
        if key == "nokey"
        else "moved"
        if backstage
        else "draftcall"
        if key == "writing"
        else "people"
    )
    control(
        p,
        "Switch voice to Backstage" if switching else "Join voice",
        w - (352 if switching else 252),
        12,
        236 if switching else 136,
        to(joining),
        "primary",
        "Headphones",
    )
    notice = box(p, "What joining does", 0, 60, w, 50, "Raised")
    icon(notice, "MicOff" if key == "nokey" else "Mic", 22, 16, 18, "Mint")
    detail = {
        "switch": "Switching leaves Green Room. Your mic transmits when you speak.",
        "nokey": "You’ll join with your mic off. Set up a key when you’re ready.",
        "listen": "Listen only · You can hear this room but cannot speak.",
    }.get(key, "Voice activation · After joining, your mic transmits when you speak.")
    txt(notice, detail, 52, 15, w - 76, 6, "Ink")
    end = h - (160 if switching else 96)
    transcript(
        p,
        end - 211,
        [
            ("Jules", "I’ll grab my headset.", "19:38"),
            ("Owen", "Are we meeting here?", "19:40"),
            ("Jules" if backstage else "Mina", "Yes, I’m ready for a sound check.", "19:44"),
        ],
    )
    composer(
        p,
        name,
        "Heading over in a minute!" if key == "writing" else "",
        target="writing" if key == "room" else None,
        focused=key == "writing",
        bottom=82 if switching else 18,
    )
    if switching:
        dock(p, "Green Room")
    if key == "room":
        wire(p, to("nokey"), "k")
        wire(p, to("listen"), "l")
    wire(p, to("people" if switching else "overview"), "Escape")


def people(key):
    moved = key == "moved"
    draft = key in ("draftcall", "resume")
    opened = key in ("resume", "sent")
    room = "Backstage" if moved else "Green Room"
    p = shell(frames[key, mode], room, room)
    heading(p, room, "Volume2")
    w, h = p["width"], p["height"]
    chat_target = {
        "draftcall": "resume",
        "resume": "draftcall",
        "sent": "people",
        "roomopen": "people",
        "people": "roomopen",
    }.get(key)
    control(
        p,
        "Resume draft" if key == "draftcall" else "Room chat",
        w - 268,
        12,
        152,
        to(chat_target),
        "active" if draft or opened or key == "roomopen" else "secondary",
        "MessageSquare",
    )
    split = (392 if mode == "desktop" else 360) if opened or key == "roomopen" else 0
    stage = box(p, "People", 0, 60, w - split, h - 124, "Canvas")
    sw, sh = stage["width"], stage["height"]
    names = ["Jules", "Alex"] if moved else ["Mina", "Owen", "Alex"]
    speaking = "Alex" if key == "talking" else names[0]
    gap = 12
    for i, name in enumerate(names):
        stack = split and mode == "compact"
        tw = sw - 32 if stack else (sw - 44) / 2
        th = (sh - 56) / 3 if stack else (sh - 32 if moved else (sh - 44) / 2)
        # Keep the mic setup prompt and its follow-up beside the self tile.
        if i == 2:
            x = 16 if stack or key in ("silent", "later") else (sw - tw) / 2
        else:
            x = 16 if stack else 16 + i * (tw + gap)
        y = 16 + i * (th + gap) if stack else 16 + (th + gap if i == 2 else 0)
        src = {"Mina": 241132, "Owen": 241151, "Jules": 241161, "Alex": 241176}[name]
        tile = place(clone(stage, node(src), True), x, y)
        tile.update(
            width=tw, height=th, name=name + " · " + ("Speaking" if name == speaking else "Listening")
        )
        tile.pop("strokes", None)
        tile.pop("stroke", None)
        tile.get("bound", {}).pop("stroke", None)
        a = round(min(th * 0.44, tw * 0.38, 116))
        if name == speaking:
            stroke(tile, "Mint")
            tile["stroke"]["weight"] = 2
            art(tile, 241133, (tw - a * 1.72) / 2, (th - a * 1.72) / 2 - 8, a * 1.72)
            icon(tile, "AudioLines", 14, th - 34, 18, "Mint")
        avatar(tile, name, (tw - a) / 2, (th - a) / 2 - 8, a)
        txt(
            tile,
            name + (" (you)" if name == "Alex" else ""),
            40 if name == speaking else 14,
            th - 35,
            134,
        )
        if name == "Alex" and key in ("muted", "silent", "later", "listenOnly"):
            icon(tile, "MicOff", tw - 34, th - 34, 18, "Alert")
        if name == "Alex" and key in ("people", "talking"):
            wire(tile, to("people" if key == "talking" else "talking"))
    if split:
        r = box(p, "Room chat panel", sw, 60, split, sh, "Panel")
        txt(r, "Room chat", 18, 15, 178, 3)
        close = "draftcall" if key == "resume" else "people"
        control(r, "Close chat", split - 48, 10, 36, to(close), "quiet", "X")
        rule(r, 0, 56, split)
        message(r, 78, "Mina", "Ready for sound check?", "19:44", 16, split - 32)
        if key == "sent":
            message(r, 148, "Alex", "Heading over in a minute!", "19:45", 16, split - 32)
        c = stroke(
            box(r, "Message Green Room", 16, sh - 120, split - 32, 104, "Canvas", 10),
            "Focus" if key == "resume" else "Edge",
        )
        txt(
            c,
            "Heading over in a minute!" if key == "resume" else "Message Green Room",
            14,
            12,
            split - 60,
            4,
            "Ink" if key == "resume" else "Muted",
        )
        icon(c, "CirclePlus", 14, 64, 20)
        icon(c, "Smile", 52, 64, 20)
        control(
            c,
            "Send",
            split - 136,
            54,
            94,
            to("sent") if key == "resume" else None,
            "primary" if key == "resume" else "disabled",
            "SendHorizontal",
            40,
        )
        wire(p, to(close), "Escape")
        if key == "resume":
            wire(p, to("sent"), "Enter")
    if key == "silent":
        pw = min(384, tw)
        helpbox = stroke(
            box(stage, "Set up push-to-talk", sw - pw - 16, sh - 154, pw, 138, "Panel", 12)
        )
        txt(helpbox, "You joined with your mic off", 16, 16, pw - 32, 3)
        txt(helpbox, "Choose a push-to-talk key to speak.", 16, 48, pw - 32, 6, "Secondary")
        control(helpbox, "Set up key", 16, 86, 132, to("binding"), "primary")
        control(helpbox, "Later", 156, 86, 92, to("later"))
    if key == "later":
        control(stage, "Set up key", sw - 152, sh - 52, 136, to("binding"))
    dock(
        p,
        room,
        {
            "muted": "Muted",
            "talking": "Speaking",
            "silent": "Silent",
            "later": "Silent",
            "bound": "PTT",
            "listenOnly": "Restricted",
        }.get(key, "Listening"),
        "moved"
        if moved
        else "draftcall"
        if draft
        else key
        if key in ("silent", "later", "bound", "listenOnly")
        else "people",
    )
    if key == "people":
        wire(p, to("switch"), "s")
        wire(p, to("together"), "w")
    if key == "moved":
        wire(p, to("overview"), "Escape")


def recovery(key):
    zoom = mode == "125%"
    clipped = key in ("scale", "name", "scaleSent")
    f = frames[key, mode]
    if zoom:
        p = place(box(f, "125% · 608 × 480 logical viewport", 0, 0, 608, 480, "Canvas"), 0, 0, 1.25)
    else:
        p = shell(
            f,
            "general",
            LONG
            if clipped
            else "Green Room"
            if key in ("before", "restored", "delivered", "sentBefore")
            else None,
        )
    w, h = p["width"], p["height"]
    heading(p, "general")
    state = {
        "offline": "Offline",
        "retry": "Retrying",
        "failed": "Failed",
        "restored": "Muted",
        "delivered": "Muted",
        "before": "Muted",
        "sentBefore": "Muted",
        "sentRetry": "Failed",
        "sentWaiting": "Retrying",
    }.get(key, "PTT")
    sent = key in ("delivered", "scaleSent", "sentOffline", "sentRetry", "sentBefore", "sentWaiting")
    offline = key == "offline"
    if key in ("offline", "retry", "failed", "cancelled", "restored"):
        band = box(
            p, "Chat availability", 16, 80, w - 32, 44, "Rose tint" if offline else "Voice tint", 8
        )
        icon(band, "TriangleAlert" if offline else "Check", 14, 13, 18, "Alert" if offline else "Mint")
        txt(
            band,
            "Connection lost · Your draft stays here."
            if offline
            else "Chat is back. You can send messages.",
            44,
            12,
            w - 88,
            5,
            "Alert" if offline else "Mint",
        )
    y = 144 if h >= 600 else 86
    message(p, y, "Mina", "Who can bring a recorder?", "19:45")
    if h >= 600 or sent:
        message(p, y + 68, "Owen", "I can bring the spare batteries.", "19:46")
    if sent:
        message(
            p, y + 136, "Alex", "I can bring the recorder. Meet you by the north entrance.", "19:47"
        )
    reply_box = composer(
        p,
        "#general",
        "" if sent else "I can bring the recorder.\nMeet you by the north entrance.",
        reply=not sent,
        disabled=offline,
        focused=not sent,
        target=None
        if sent or offline
        else "scaleSent"
        if clipped
        else "delivered"
        if key == "restored"
        else "sentBefore"
        if key == "before"
        else "sentRetry"
        if key == "failed"
        else "sentWaiting"
        if key == "retry"
        else "sentOffline",
        bottom=18 if key in ("cancelled", "sentOffline") else 80,
    )
    if key not in ("cancelled", "sentOffline"):
        dock(p, LONG if clipped else "Green Room", state, None)
    if key == "name":
        tip_y = reply_box["transform"][5] - 16 - 64
        tip = stroke(box(p, "Full room name", 16, tip_y, 346, 64, "Raised", 8))
        txt(
            tip,
            "Field recording and late-night listening\nwith the whole production crew",
            14,
            12,
            318,
            6,
        )
        wire(p, to("scale"), "Escape")
        wire(tip, to("scale"))
    if key == "scale":
        if zoom:
            wire(f, ("name", "125%"), "f")
            wire(box(p, "Inspect full room name", 12, h - 58, 294, 54, None), ("name", "125%"))
        wire(p, ("scale", "125%" if not zoom else "compact"), "z")
    if key == "before":
        wire(p, to("offline"), "ArrowRight")
        wire(p, to("offline"), "o")
    if key in ("offline", "retry"):
        dest = "retry" if offline else "failed"
        wire(band, to(dest))
        wire(p, to(dest), "ArrowRight")
    if key == "retry":
        wire(p, to("restored"), "a")
    if key == "sentWaiting":
        wire(p, to("delivered"), "a")
        wire(p, to("sentRetry"), "ArrowRight")


def conversation(key):
    live = key.startswith("inCall")
    dm = key in ("dm", "inCallDm")
    music = key in ("music", "inCallMusic")
    title = "Mina" if dm else "music" if music else "general"
    dest = "@mina" if dm else "#" + title
    p = shell(frames[key, mode], title, "Green Room" if live else None)
    w, h = p["width"], p["height"]
    heading(p, title, "MessageSquare" if dm else "Hash")
    if dm:
        items = [
            ("Mina", "Are you coming up to the ridge?", "19:40"),
            ("Alex", "Yes, I’m packing the recorder now.", "19:41"),
        ]
    elif music:
        items = [
            ("Jules", "New mix is up for tonight.", "19:36"),
            ("Owen", "That last track is perfect.", "19:38"),
        ]
    else:
        items = [
            ("Jules", "Did anyone find a way over the ridge?", "19:28"),
            ("Mina", "Made it just in time for sunset.", "19:32"),
        ]
    if key == "jump":
        control(p, "Jump to message box", 24, 82, 228, to("editor"), "focus", "ArrowRight")
        wire(p, to("editor"), "Enter")
        wire(p, to("chat"), "Escape")
    if key == "chat":
        wire(p, to("jump"), "Tab")
    y = 142 if key == "jump" else 90
    transcript(p, y, items)
    if not dm and not music:
        if mode == "desktop":
            art(p, 487970, 74, y + 131, 426)
            y += 258
        message(p, y + 146, "Owen", "That light! Can you show us the route?", "19:38")
        message(p, y + 214, "Mina", "I’m in Green Room now.", "19:44")
        if key == "hello":
            message(p, y + 278, "Alex", "Hi everyone!", "19:45")
    destkey = {"chat": "editor", "jump": "editor", "editor": "greeting", "greeting": "hello"}.get(key)
    composer(
        p,
        dest,
        "Hi everyone!" if key == "greeting" else "",
        target=destkey,
        focused=key in ("editor", "greeting"),
        bottom=82 if live else 18,
    )
    if live:
        dock(p, "Green Room")
        wire(p, to("together"), "Escape")
        return
    if key == "editor":
        wire(p, to("greeting"), "Enter")
    if key in ("search", "results"):
        sw = 424 if mode == "desktop" else 380
        side = stroke(box(p, "Search messages", w - sw, 0, sw, h, "Panel"))
        txt(side, "Search", 20, 17, 190, 3)
        control(side, "Close search", sw - 52, 12, 36, to("chat"), "quiet", "X")
        rule(side, 0, 59, sw)
        field = stroke(
            box(side, "Search visible conversations", 16, 80, sw - 32, 42, "Canvas", 8), "Focus"
        )
        icon(field, "Search", 12, 12)
        txt(
            field,
            "ridge" if key == "results" else "Find a message…",
            42,
            11,
            sw - 88,
            5,
            "Ink" if key == "results" else "Muted",
        )
        txt(side, "Night Shift · Visible conversations", 18, 136, sw - 38, 6, "Secondary")
        for i, name in enumerate(["Channel", "Person", "Date"]):
            control(side, name, 16 + 110 * i, 172, 102, None, "secondary", "ChevronDown")
        if key == "results":
            txt(side, "1 match", 18, 238, 280, 6, "Muted")
            result = box(side, "Go to message", 16, 272, sw - 32, 120, "Raised", 8)
            txt(result, "#general", 16, 18, 240, 6, "Mint")
            message(result, 55, "Jules", "…a way over the ridge?", "19:28", 16, sw - 64)
            wire(result, to("chat"))
        else:
            wire(field, to("results"))
            wire(p, to("results"), "Enter")
        wire(p, to("chat"), "Escape")
    elif key != "jump":
        wire(p, to("overview"), "Escape")


def toggle(p, name, x, y, on, target):
    sw = box(p, name, x, y, 42, 24, "Mint" if on else "Edge", 12)
    box(sw, "Switch thumb", 21 if on else 3, 3, 18, 18, "Canvas" if on else "Ink", 9)
    wire(sw, to(target))


def prefs(key):
    f = frames[key, mode]
    small = mode == "compact"
    w, h = (728, 568) if small else (960, 722)
    win = stroke(
        box(f, "Personal settings", (f["width"] - w) / 2, (f["height"] - h) / 2, w, h, "Panel", 14)
    )
    sw = 194 if small else 226
    title = {
        "display": "Display",
        "compact": "Display",
        "audio": "Audio",
        "binding": "Audio",
        "record": "Audio",
        "boundPreview": "Audio",
        "startup": "Startup",
        "boot": "Startup",
    }.get(key, "Notifications")
    editing = key in ("pending", "boundPreview")
    closing = "later" if key in ("binding", "record", "boundPreview") else "overview"
    present = "confirm" if key == "pending" else "binding" if key == "boundPreview" else closing
    txt(win, "Settings", 22, 16, 180, 2)
    control(win, "Close", w - 54, 14, 36, to(present), "quiet", "X")
    rule(win, 0, 63, w)
    body = box(win, "Preferences", sw, 64, w - sw, h - 64, "Canvas")
    bw, bh = body["width"], body["height"]
    y = 80 if small else 84
    for section, options in [
        ("ACCOUNT", [("Profile and devices", None), ("Profile sync", None)]),
        (
            "PREFERENCES",
            [
                ("Audio", "audio"),
                ("Global shortcuts", None),
                ("Notifications", "settings"),
                ("Display", "display"),
                ("Privacy", None),
                ("Startup", "startup"),
            ],
        ),
        ("SUPPORT", [("Updates and build", None), ("Help", None)]),
    ]:
        txt(win, section, 22, y, sw - 36, 7, "Muted")
        y += 24
        for name, target in options:
            row = box(win, name, 10, y, sw - 20, 32, "Voice tint" if name == title else None, 8)
            txt(row, name, 12, 6, sw - 39, 5, "Mint" if name == title else "Secondary")
            if name != title:
                wire(row, to("confirm" if key == "pending" else target))
            y += 33 if small else 38
        y += 10 if small else 18
    rule(win, 16, h - 56, sw - 32)
    control(
        win,
        "Administration",
        12,
        h - 46,
        sw - 24,
        to("confirm" if key == "pending" else "admin"),
        "quiet",
        "Settings",
    )
    txt(body, title, 24, 20, 236, 2)
    if title in ("Display", "Startup"):
        txt(body, "Saved automatically", bw - 230, 27, 204, 6, "Mint", "right")
    if title == "Notifications":
        inset = 18 if small else 20
        row_height = 45 + 2 * inset + 1
        for i, (name, info, on, dest) in enumerate(
            [
                ("Do not disturb", "Silence sounds and desktop notifications.", False, None),
                (
                    "Desktop notifications",
                    "Show alerts on this computer.",
                    key not in ("pending", "saved", "confirm"),
                    "settings" if key == "pending" else "pending",
                ),
                ("Show message text", "Include a message preview in desktop alerts.", False, None),
                ("Room message previews", "Hidden while you share a screen or window.", True, None),
            ]
        ):
            ay = 82 + i * row_height
            txt(body, name, 24, ay, bw - 106)
            txt(body, info, 24, ay + 25, bw - 106, 6, "Secondary")
            toggle(body, name, bw - 66, ay + 9, on, dest)
            rule(body, 24, ay + 45 + inset, bw - 48)
    elif title == "Display":
        for j, (name, items, idx) in enumerate(
            [
                ("Theme", ["Dark", "Light", "Match system"], 0),
                ("Text size", ["90%", "100%", "110%", "125%"], 1),
                ("Message spacing", ["Comfortable", "Compact"], int(key == "compact")),
            ]
        ):
            y = 84 + 106 * j
            txt(body, name, 24, y, 260)
            step = (bw - 40) / len(items)
            for i, item in enumerate(items):
                control(
                    body,
                    item,
                    24 + i * step,
                    y + 32,
                    step - 8,
                    to(["display", "compact"][i]) if j == 2 else None,
                    "active" if i == idx else "secondary",
                    "Check" if i == idx else None,
                    42,
                )
        txt(body, "Changes apply on this computer.", 24, 409, bw - 48, 6, "Secondary")
    elif title == "Startup":
        txt(body, "When Sideband opens", 24, 86, bw - 48, 3)
        for i, (name, sub) in enumerate(
            [
                ("Show Home", "Choose a server each time."),
                ("Connect to Night Shift", "Start on Welcome as Alex, with voice off."),
            ]
        ):
            on = i == int(key == "boot")
            r = stroke(
                box(body, name, 24, 136 + i * 94, bw - 48, 82, "Voice tint" if on else "Panel", 10),
                "Mint" if on else "Edge",
            )
            txt(r, name, 18, 16, bw - 135)
            txt(r, sub, 18, 42, bw - 135, 6, "Secondary")
            if on:
                icon(r, "Check", bw - 94, 30, 20, "Mint")
            wire(r, to("boot" if i else "startup"))
    elif key == "audio":
        for j, (name, device, act) in enumerate(
            [
                ("Microphone", "USB microphone", "Test microphone"),
                ("Output device", "Headphones", "Play test sound"),
            ]
        ):
            ty = 80 + 94 * j
            txt(body, name, 24, ty, 230)
            control(body, device, 24, ty + 28, bw - 222, None, "secondary", "ChevronDown")
            control(body, act, bw - 190, ty + 28, 166)
        txt(body, "Tests stay on this computer. Nothing is recorded.", 24, 260, bw - 48, 6, "Secondary")
        rule(body, 24, 300, bw - 48)
        txt(body, "Talking", 24, 320, 240, 3)
        txt(body, "Voice activation", 24, 363, bw - 48, 5, "Mint")
        txt(body, "Your mic transmits when it detects speech.", 24, 390, bw - 48, 6, "Secondary")
    else:
        txt(body, "Talking", 24, 82, 238, 3)
        txt(body, "Push-to-talk", 24, 130, 260)
        txt(
            body,
            "Your mic stays off until you apply a key and hold it.",
            24,
            158,
            bw - 48,
            6,
            "Secondary",
        )
        dest = "boundPreview" if key == "record" else "record"
        control(
            body,
            {
                "record": "Press a key or mouse button",
                "binding": "Set up key",
                "boundPreview": "Mouse 4",
            }[key],
            24,
            202,
            bw - 48,
            to(dest),
            "focus" if key == "record" else "secondary",
            None,
            46,
        )
        txt(body, "This shortcut also works outside Sideband.", 24, 264, bw - 48, 6, "Secondary")
        rule(body, 24, 309, bw - 48)
        txt(body, "Release delay", 24, 334, bw - 180)
        txt(body, "150 ms", bw - 154, 334, 130, 5, "Secondary", "right")
    if title in ("Audio", "Notifications"):
        rule(body, 0, bh - 74, bw)
        note = "Unsaved changes" if editing else "Changes saved" if key == "saved" else "No changes"
        txt(body, note, 24, bh - 47, bw - 286, 6, "Mint" if key == "saved" else "Secondary")
        control(body, "Cancel", bw - 259, bh - 55, 94, to("settings" if key == "pending" else closing))
        control(
            body,
            "Apply" if title == "Audio" else "Save changes",
            bw - 157,
            bh - 55,
            133,
            to("bound" if title == "Audio" else "saved") if editing else None,
            "primary" if editing else "disabled",
        )
    if key == "confirm":
        veil = box(win, "Scrim", 0, 0, w, h, "Rail")
        veil["opacity"] = 0.74
        prompt = stroke(box(win, "Unsaved changes", w / 2 - 220, h / 2 - 100, 440, 200, "Panel", 12))
        txt(prompt, "Discard notification changes?", 22, 22, 396, 3)
        txt(
            prompt, "Your saved notification settings will stay in effect.", 22, 66, 396, 6, "Secondary"
        )
        control(prompt, "Keep editing", 22, 134, 152, to("pending"), "focus")
        control(prompt, "Discard changes", 250, 134, 168, to("overview"), "leave")
        present = "pending"
    wire(f, to("binding" if key == "record" else present), "Escape")


def admin(key):
    f = frames[key, mode]
    small = mode == "compact"
    w, h = (712, 552) if small else (1040, 756)
    win = stroke(
        box(
            f,
            "Night Shift administration",
            (f["width"] - w) / 2,
            (f["height"] - h) / 2,
            w,
            h,
            "Panel",
            14,
        )
    )
    art(win, 488078, 18, 14, 44)
    txt(win, "Night Shift", 76, 14, 180)
    txt(win, "Server administration", 76, 35, 228, 6, "Secondary")
    control(win, "Close", w - 56, 18, 36, to("overview"), "quiet", "X")
    rule(win, 0, 71, w)
    active = (
        "Members"
        if key == "members"
        else "Welcome page"
        if key in ("welcome", "preview", "published")
        else "Server settings"
    )
    sw = 0 if small else 240
    if small:
        control(
            win,
            active,
            324,
            18,
            246,
            to("picker" if key != "picker" else "admin"),
            "active",
            "ChevronDown",
        )
    if not small or key == "picker":
        y = 98
        for j, (group, items) in enumerate(
            [
                ("Community", ["Server settings", "Welcome page", "Manage channels", "Emoji"]),
                ("Access", ["Members", "Roles and permissions", "Invites"]),
                ("Operations", ["Storage", "Webhooks", "Audit log"]),
            ]
        ):
            x = 16 + (j * 228 if small else 0)
            if small:
                y = 104
            txt(win, group, x + 12, y, 194, 5, "Ink")
            y += 36
            for item in items:
                b = box(win, item, x, y, 208, 38, "Voice tint" if item == active else None, 8)
                txt(b, item, 12, 9, 180, 5, "Mint" if item == active else "Secondary")
                wire(
                    b,
                    to(
                        {
                            "Server settings": "admin",
                            "Members": "members",
                            "Welcome page": "welcome",
                        }.get(item)
                    ),
                )
                y += 42
            y += 18
    if key != "picker":
        body = box(win, "Editor", sw, 72, w - sw, h - 72, "Canvas")
        bw, bh = body["width"], body["height"]
        txt(body, active, 28, 22, bw - 56, 2)
        if active == "Server settings":
            for i, (name, placeholder) in enumerate(
                [("Server name", "Night Shift"), ("Description", "A place to catch up after hours.")]
            ):
                txt(body, name, 28, 86 + i * 94, bw - 56)
                entry = stroke(box(body, name, 28, 112 + i * 94, bw - 56, 40 + i * 52, "Panel", 8))
                txt(entry, placeholder, 12, 10, bw - 84)
            txt(body, "Members see these details when they connect.", 28, 322, bw - 56, 6, "Secondary")
            control(body, "Save changes", bw - 176, bh - 56, 148, None, "disabled")
        elif active == "Members":
            control(body, "Find a member", 28, 78, bw - 56, None, "secondary", "Search", 40)
            inset = 16 if small else 20
            for i, name in enumerate(["Mina", "Owen", "Jules", "Alex"]):
                y = 150 + i * (36 + 2 * inset + 1)
                avatar(body, name, 28, y, 36)
                txt(body, name, 78, y + 8, bw - 286)
                txt(body, "Admin" if i == 0 else "Member", bw - 206, y + 8, 112, 6, "Secondary")
                icon(body, "Ellipsis", bw - 54, y + 9)
                rule(body, 28, y + 36 + inset, bw - 56)
        else:
            cover(body, 28, 76, bw - 56, 128)
            txt(body, "Greeting" if key != "preview" else "Night Shift", 28, 232, bw - 56, 3)
            txt(body, "A place to catch up after hours.", 28, 274, bw - 56, 4, "Secondary")
            txt(
                body,
                "Published · Members can now see your changes."
                if key == "published"
                else "Preview only · Members still see the published page."
                if key == "preview"
                else "Publishing changes Welcome for everyone on Night Shift.",
                28,
                336,
                bw - 56,
                6,
                "Secondary",
            )
            control(
                body,
                "Edit" if key == "preview" else "Preview",
                bw - 268,
                bh - 56,
                112,
                to("welcome" if key == "preview" else "preview"),
            )
            control(
                body,
                "Publish",
                bw - 148,
                bh - 56,
                120,
                None if key == "published" else to("published"),
                "disabled" if key == "published" else "primary",
            )
    wire(f, to("admin" if key == "picker" else "overview"), "Escape")


def onboarding(key):
    f = frames[key, mode]
    zoom = mode == "125%"
    if zoom:
        f = place(box(f, "Profile at 125%", 0, 0, 608, 480, "Canvas"), 0, 0, 1.25)
    if key in ("profile", "remember"):
        wire(f, (key, "compact" if zoom else "125%"), "z")
    w, _h = f["width"], f["height"]
    art(f, 488073, 24, 18, 26)
    txt(f, "Sideband", 62, 20, 160)
    for i, step in enumerate(["Server", "Profile", "Welcome"]):
        current = i == int(key != "invite")
        tx = w - 322 + i * 86
        box(f, step + " step", tx, 27, 7, 7, "Mint" if current else "Edge", 4)
        txt(f, step, tx + 14, 20, 68, 6, "Ink" if current else "Muted")
    control(f, "Close", w - 54, 12, 36, ("index", ""), "quiet", "X")
    rule(f, 0, 59, w)
    p = box(
        f,
        "Join Night Shift",
        (w - 510) / 2,
        72 if zoom else 80 if mode == "compact" else 184,
        510,
        400 if zoom else 500,
        "Canvas",
    )
    if key == "invite":
        txt(p, "Join a server", 8, 30, 490, 1)
        txt(p, "Continue only if you trust the person who invited you.", 8, 100, 492, 4, "Secondary")
        info = stroke(box(p, "Invitation", 8, 158, 494, 124, "Panel", 12))
        txt(info, "nightshift.example", 20, 18, 450, 3)
        txt(info, "Voice port 443   ·   HTTPS port 443", 20, 58, 450, 6, "Secondary")
        txt(info, "Invitation code included", 20, 88, 450, 6, "Mint")
        txt(p, "Check the server’s identity before choosing a profile.", 8, 308, 492, 6, "Secondary")
        control(p, "Check server", 8, 368, 172, to("profile"), "primary", None, 42)
        control(p, "Cancel", 188, 368, 120, ("index", ""), "secondary", None, 42)
        wire(f, to("profile"), "Enter")
    else:
        txt(p, "Join Night Shift", 8, 4, 490, 2)
        icon(p, "Check", 8, 51, 18, "Mint")
        txt(p, "Verified domain · nightshift.example", 34, 50, 460, 6, "Mint")
        for i, (name, note, value) in enumerate(
            [
                ("Profile name", "For your devices and backups", "Alex"),
                ("Username on Night Shift", "What friends see", "alex"),
            ]
        ):
            y = (86 + i * 80) if zoom else (98 + i * 94)
            txt(p, name, 8, y, 212)
            txt(p, note, 224, y, 278, 6, "Secondary", "right")
            field = stroke(box(p, name, 8, y + 26, 494, 42, "Panel", 8))
            txt(field, value, 14, 11, 452)
        txt(p, "Invitation code included", 8, 248 if zoom else 278, 286, 6, "Secondary")
        control(p, "Edit", 430, 240 if zoom else 270, 72, to("invite"), "quiet")
        check_y = 287 if zoom else 331
        check = stroke(box(p, "Remember profile", 8, check_y, 20, 20, "Panel", 5))
        if key == "remember":
            ink(check, "Mint")
            icon(check, "Check", 2, 2, 16, "Canvas")
        txt(p, "Remember this profile for Night Shift", 40, check_y, 454)
        wire(
            box(p, "Toggle profile choice", 4, check_y - 9, 498, 38, None),
            to("remember" if key == "profile" else "profile"),
        )
        inset = 18 if zoom else 32
        rule(p, 8, check_y + 20 + inset, 494)
        actions = check_y + 20 + 2 * inset + 1
        control(p, "Join Night Shift", 8, actions, 182, to("overview"), "primary", None, 42)
        control(p, "I already have a profile", 198, actions, 202, None, "secondary", None, 42)
        control(p, "Back", 408, actions, 94, to("invite"), "quiet", None, 42)
        wire(f, to("overview"), "Enter")
        wire(f, to("invite"), "Escape")


# Declare states once for paired layouts, prototype navigation and the review index.
states = [
    (
        1,
        lambda k: overview(k, k == "quiet"),
        [
            ("overview", "Together · Night Shift"),
            ("quiet", "Together · Quiet server"),
            ("together", "Together · In a call"),
        ],
    ),
    (
        2,
        room_chat,
        [
            ("room", "Read Green Room"),
            ("backstage", "Read Backstage"),
            ("switch", "Switch from Green Room"),
            ("nokey", "No key yet"),
            ("listen", "Before joining · Listen only"),
        ],
    ),
    (
        2,
        people,
        [
            ("people", "Voice activation"),
            ("talking", "Transmitting"),
            ("muted", "Muted"),
            ("moved", "Now in Backstage"),
            ("silent", "Joined silently"),
            ("later", "Set up later"),
            ("bound", "Push-to-talk ready"),
            ("listenOnly", "Listen only"),
        ],
    ),
    (3, room_chat, [("writing", "Typing in Green Room")]),
    (
        3,
        people,
        [
            ("draftcall", "Draft waiting"),
            ("resume", "Resume message"),
            ("sent", "Message sent"),
            ("roomopen", "Room chat open"),
        ],
    ),
    (
        4,
        recovery,
        [
            ("before", "Reply in progress"),
            ("offline", "Network lost"),
            ("retry", "Voice retry"),
            ("failed", "Manual rejoin"),
            ("restored", "Back in voice"),
            ("cancelled", "Return cancelled"),
            ("delivered", "Reply delivered"),
            ("sentOffline", "Sent without voice"),
            ("sentWaiting", "Sent while rejoining"),
            ("sentRetry", "Sent before rejoining"),
            ("sentBefore", "Sent before outage"),
        ],
    ),
    (5, recovery, [("scale", "Long room · Reply"), ("scaleSent", "Long room · Sent")]),
    (
        6,
        conversation,
        [
            ("chat", "Read general"),
            ("jump", "Skip to composer"),
            ("editor", "Write in general"),
            ("greeting", "First hello"),
            ("hello", "Hello sent"),
            ("dm", "Mina on Night Shift"),
            ("music", "Read music"),
            ("inCallChat", "General while talking"),
            ("inCallMusic", "Music while talking"),
            ("inCallDm", "Mina while talking"),
            ("search", "Find messages"),
            ("results", "Search for ridge"),
        ],
    ),
    (
        7,
        prefs,
        [
            ("settings", "Notifications · Saved settings"),
            ("pending", "Notifications · Edited"),
            ("confirm", "Keep or discard"),
            ("saved", "Notifications · Changes saved"),
            ("display", "Display · Comfortable layout"),
            ("compact", "Display · Compact layout"),
            ("audio", "Audio devices"),
            ("binding", "Choose a shortcut"),
            ("record", "Capture a key"),
            ("boundPreview", "Apply Mouse 4"),
            ("startup", "Startup · Home"),
            ("boot", "Startup · Night Shift"),
        ],
    ),
    (
        8,
        admin,
        [
            ("admin", "Community settings"),
            ("members", "Access · Members"),
            ("welcome", "Edit Welcome"),
            ("preview", "Review before publishing"),
            ("published", "Published Welcome"),
        ],
    ),
    (
        9,
        onboarding,
        [
            ("invite", "Check invitation"),
            ("profile", "Choose profile"),
            ("remember", "Profile remembered"),
        ],
    ),
]
tours = [
    ("overview", "Chat and friends", "Open #general or read Green Room before joining.", "House"),
    ("switch", "Switch voice", "Move from Green Room to Backstage.", "Headphones"),
    ("writing", "Resume a draft", "Join voice, find your draft and send it.", "MessageSquare"),
    ("before", "Interrupted call", "Press → three times, then rejoin or dismiss.", "RefreshCw"),
    ("scale", "Compact controls", "Compare a two-line reply at 100% and 125%.", "Monitor"),
    ("chat", "Keyboard and search", "Press Tab, then Enter, or try Search.", "Search"),
    ("settings", "Settings and administration", "Change alerts or open Administration.", "Settings"),
    ("invite", "First visit", "Check the invitation and join Night Shift.", "UserPlus"),
]
start = screen(0, "index", "Start here · Chat and voice", "", 1200, 900)
art(start, 488073, 48, 48, 40)
txt(start, "Sideband", 102, 52, 190, 2)
txt(start, "Chat and voice", 48, 120, 610, 1)
txt(start, "Choose a walkthrough and window size.", 48, 179, 628, 4, "Secondary")
cover(start, 662, 40, 490, 122)
control(start, "Interaction plan", 922, 176, 230, ("plan", ""), "quiet", "ArrowUpRight")
for i, (key, title, description, symbol) in enumerate(tours):
    y = 242 + i * 70
    rule(start, 48, y, 1104)
    icon(start, symbol, 52, y + 24, 22, "Mint")
    txt(start, title, 92, y + 25, 282, 5)
    txt(start, description, 372, y + 25, 444, 6, "Secondary")
    for j, size in enumerate(["desktop", "compact"]):
        control(
            start,
            size.title(),
            830 + j * 110,
            y + 17,
            102,
            (key, size),
            "active" if not j else "secondary",
        )
    if key == "scale":
        control(start, "125%", 1050, y + 17, 102, (key, "125%"), "secondary")
rule(start, 48, 802, 1104)
txt(
    start,
    "H   Review menu          D   Desktop          C   Compact          Q   Quiet server on Welcome",
    48,
    838,
    1000,
    6,
    "Muted",
)

for group, draw, items in states:
    for key, title in items:
        for size in ("desktop", "compact"):
            screen(group, key, title, size)
            draw(key)
# Compact-only chooser fills the space beside a separate administration example.
rows[8] = sections[8]["height"]
screen(8, "picker", "Administration sections", "compact")
admin("picker")
for key, title in [
    ("scale", "Long room · Reply"),
    ("name", "Full name on focus"),
    ("scaleSent", "Long room · Sent"),
]:
    screen(5, key, title, "125%")
    recovery(key)


for key, title in [("profile", "Choose profile"), ("remember", "Profile remembered")]:
    screen(9, key, title, "125%")
    onboarding(key)

plan = screen(10, "plan", "Everyday interactions", "", 1320, 928)
txt(plan, "Everyday interactions", 44, 36, 820, 1)
control(plan, "Review menu", 1084, 38, 192, ("index", ""), "secondary", "ArrowLeft")
for i, (heading_text, lines, action, target) in enumerate(
    [
        (
            "Welcome",
            [
                "Show visible channels and permitted room rosters only.",
                "Hide previews on private surfaces and while sharing.",
                "Keep custom Welcome content. Q compares a quiet room.",
            ],
            "Quiet server",
            ("quiet", "desktop"),
        ),
        (
            "Voice",
            [
                "Joining can move your call. Show the destination and mic mode.",
                "Respect mute, missing keys and listen-only permissions first.",
                "S opens Backstage. Select Alex to simulate speech.",
            ],
            "No shortcut",
            ("nokey", "compact"),
        ),
        (
            "Drafts",
            [
                "Keep text, reply and attachments with the original author and room.",
                "Show a draft cue without its contents until deliberately opened.",
                "Restore the caret. Only Send or Enter submits the draft.",
            ],
            "Resume draft",
            ("writing", "desktop"),
        ),
        (
            "Connection",
            [
                "Press → to drop the call, restore chat and fail voice recovery.",
                "While retrying, A simulates automatic return. Cancel stops retries.",
                "Retain the previous mute choice. This example began muted.",
            ],
            "Call interrupted",
            ("before", "compact"),
        ),
        (
            "Scaling",
            [
                "Reserve control widths. Let only the room label truncate.",
                "Z compares compact sizes. F reveals the full name at 125%.",
                "Focus, sharing controls and the composer stay inside the window.",
            ],
            "Full room name",
            ("name", "125%"),
        ),
        (
            "Navigation",
            [
                "Tab from the heading reveals Jump to message box.",
                "Keep per-message actions accessible. Escape restores the opener.",
                "Match avatar color by member ID across chat, DMs and calls.",
            ],
            "Direct message",
            ("dm", "compact"),
        ),
        (
            "Changes",
            [
                "Display changes save immediately. Audio requires Apply.",
                "Resolve unsaved edits before leaving a section.",
                "Filter admin tools by permission. Only Publish updates Welcome.",
            ],
            "Administration",
            ("admin", "compact"),
        ),
        (
            "Invitations",
            [
                "The first action verifies the destination. The second joins.",
                "Show ports, identity result and the optional remembered profile.",
                "Block mismatches. Keep voice off when opening Welcome.",
            ],
            "First visit",
            ("invite", "desktop"),
        ),
    ]
):
    x, y = 44 + 626 * (i % 2), 110 + 198 * (i // 2)
    rule(plan, x, y, 594)
    txt(plan, heading_text, x, y + 21, 332, 3)
    for j, line in enumerate(lines):
        txt(plan, line, x, y + 55 + 25 * j, 594, 6, "Secondary")
    control(plan, action, x, y + 140, 204, target, "active", "ArrowRight")

for size in ("desktop", "compact"):
    screen(1, "firstChat", "Together · First conversation", size)
    overview("firstChat", True)
for size in ("desktop", "compact"):
    screen(1, "publishedHome", "Together · Published introduction", size)
    overview("publishedHome")

# Arrange each topic in its own lane, with large and compact counterparts side by side.
place(sections[0], 0, 0)
place(sections[10], 1450, 0)
bottoms = [1200] * 3
for i in [1, 2, 3, 4, 5, 6, 7, 8, 9]:
    lane = min(range(3), key=lambda j: bottoms[j])
    place(sections[i], lane * 2560, bottoms[lane])
    bottoms[lane] += sections[i]["height"] + 164
for obj, target, trigger in wires:
    assert target in frames, (obj["name"], target)
    link(obj, frames[target], trigger)
page["flows"].append(
    {
        "start": start["id"],
        "name": "Chat and voice overview",
        "description": "Choose a walkthrough. H returns to the menu. On Welcome use N for first chat or P for published content.",
    }
)
for key, title, desc, _ in tours:
    page["flows"].append({"start": frames[key, "desktop"]["id"], "name": title, "description": desc})


def validate():
    seen = set()
    queue = [start["id"]]
    while queue:
        src = queue.pop()
        if src in seen:
            continue
        seen.add(src)
        for it in walk(node(src)):
            triggers = set()
            for r in it.get("interactions", []):
                trigger = str(r["trigger"])
                assert trigger not in triggers, (node(src)["name"], it["name"], trigger)
                triggers.add(trigger)
                queue.append(r["actions"][0]["dest"])
    missing = [key for key, f in frames.items() if f["id"] not in seen]
    assert not missing, missing
    assert len(seen) == len(frames)
    for sec in kids(page):
        for f in kids(sec):
            for it in walk(f):
                if it["type"] != "text" or not it.get("styles"):
                    continue
                x, y = it["transform"][-2:]
                owner = node(it["parent"])
                assert (
                    x >= 0
                    and y >= 0
                    and x + it["width"] <= owner["width"] + 1
                    and y + it["height"] <= owner["height"] + 1
                ), (f["name"], it["name"], x, y, owner["name"])
    print(len(frames), "reachable frames on", page["name"])


validate()
if "--approve" in sys.argv:
    pages = {node(i)["name"]: node(i) for i in doc["pages"]}
    for section in kids(page):
        theme, title = section["name"].removeprefix("→ ").split(" · ", 1)
        destination = pages[theme]
        y = max(it.get("transform", [0] * 6)[5] + it["height"] for it in kids(destination)) + 180
        place(section, 0, y)
        section.update(name=title, parent=destination["id"])
        destination["children"].append(section["id"])
        destination.setdefault("flows", []).extend(
            flow for flow in page["flows"] if flow["start"] in section["children"]
        )
    doc["pages"].remove(page["id"])
    del nodes[str(page["id"])]
    doc["current_page"] = pages["Walkthrough index"]["id"]
if "--check" not in sys.argv:
    save()
