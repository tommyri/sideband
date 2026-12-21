"""Replay the navigation and richer chat flows on the shared workspace."""

import json
import zipfile
from copy import deepcopy
from hashlib import sha256
from io import BytesIO
from pathlib import Path

from display_settings import rgb

HERE = Path(__file__).resolve().parent
FILE = HERE.parent / "Sideband workspace.figcraft"
TITLE = "Drafts · Navigation and richer chat (#209, #213, #204, #211)"
digest = sha256(FILE.read_bytes()).digest()
with zipfile.ZipFile(FILE) as z:
    entries = [(entry, z.read(entry)) for entry in z.infolist()]
doc = json.loads(
    next(data for entry, data in entries if entry.filename == "document.json")
)
nodes = doc["nodes"]
colors = {
    v["name"]: (v["id"], next(iter(v["values"].values()))["value"])
    for v in doc["variables"]["variables"]
    if v["collection"] == "VariableCollectionId:1" and v["resolvedType"] == "color"
}


def node(k):
    return nodes[str(k)]


def children(it):
    return [node(k) for k in it.get("children", [])]


def walk(it):
    yield it
    for c in children(it):
        yield from walk(c)


def named(p, label):
    return next(c for c in walk(p) if c["name"] == label and c["type"] != "text")


def remove(it):
    for c in list(walk(it)):
        del nodes[str(c["id"])]


for root in doc["pages"][:]:
    if node(root)["name"] == TITLE:
        assert root == doc["pages"][-1] and children(node(root))[0]["name"].endswith(
            "#209"
        )
        comments = json.dumps(doc.get("comments", []))
        assert not any(str(it["id"]) in comments for it in walk(node(root))), (
            "Retain review threads"
        )
        doc["pages"].remove(root)
        remove(node(root))
        if max(map(int, nodes)) < root:
            doc["next_id"] = root


def add(parent, it):
    k = doc["next_id"]
    doc["next_id"] += 1
    it["id"] = k
    nodes[str(k)] = it
    if parent:
        it["parent"] = parent["id"]
        parent["children"].append(k)
    return it


def clone(parent, key, empty=False):
    it = deepcopy(node(key))
    for field in ("interactions", "reactions", "flows"):
        it.pop(field, None)
    add(parent, it)
    if "children" in it:
        it["children"] = []
        if not empty:
            for child in node(key)["children"]:
                clone(it, child)
    return it


def place(it, x, y, scale=1):
    it["transform"] = [scale, 0, 0, scale, x, y]
    return it


def paint(it, token, attr="fill"):
    if token in colors:
        ref, color = colors[token]
        it.setdefault("bound", {})[attr] = ref
    else:
        it.get("bound", {}).pop(attr, None)
        color = rgb(token)
    it[attr + "s"] = [
        {
            "type": "solid",
            "color": color,
            "opacity": 1,
            "visible": True,
            "blend": "normal",
        }
    ]


def box(p, name, x, y, w, h, fill=None, radius=0, border=None):
    assert min(w, h) > 0
    it = add(
        p,
        {
            "type": "frame",
            "name": name,
            "width": w,
            "height": h,
            "clip": True,
            "children": [],
            "corners": {"radii": [radius] * 4, "smoothing": 0},
        },
    )
    if fill:
        paint(it, fill)
    if border:
        paint(it, border, "stroke")
        it["stroke"] = {"weight": 2 if border == "Focus" else 1, "align": "inside"}
    return place(it, x, y)


def text(p, label, x, y, w, style=5, color="Ink", lines=1, align="left"):
    font = deepcopy(doc["styles"][style - 1]["style"])
    font["style_id"] = "S:" + str(style)
    it = add(
        p,
        {
            "name": label,
            "type": "text",
            "characters": label,
            "width": w,
            "height": font["line_height"]["value"] * lines,
            "auto_resize": "height",
            "align_h": align,
            "style": font,
            "styles": {"text": font["style_id"]},
        },
    )
    paint(it, color)
    return place(it, x, y)


page = clone(None, 1964, True)
page.update(name=TITLE, flows=[])
doc["pages"].append(page["id"])
doc["current_page"] = page["id"]


frames, links, sections = {}, [], []
top = 0
MODES = ("desktop", "compact")


def section(title, height):
    global top
    sec = place(clone(page, 227366, True), 0, top)
    sec.update(name="→ " + title, width=3160, height=height)
    sections.append(sec)
    top += height + 128
    return sec


def register(sec, key, title, x, y, w, h, flow=True):
    f = box(sec, title, x, y, w, h, "Canvas")
    assert key not in frames
    frames[key] = f
    if flow:
        page["flows"].append(
            {"name": title, "start": f["id"], "description": sec["name"]}
        )
    return f


def wire(it, dest, key=None):
    if dest:
        links.append(
            (it, dest, {"type": "keyPress", "key": key} if key else {"type": "onClick"})
        )
    return it


def icon(p, key, x, y, size):
    i = clone(p, key)
    return place(i, x, y, size / i["width"])


def line(p, x, y, w):
    return box(p, "Divider", x, y, w, 1, "Edge")


def focus(p, x, y, w, h):
    return box(p, "Keyboard focus", x - 4, y - 4, w + 8, h + 8, None, 11, "Focus")


button_ids = set()


def button(
    p, title, x, y, w, dest=None, main=False, h=36, active=False, disabled=False
):
    btn = box(
        p,
        title,
        x,
        y,
        w,
        h,
        "Coral" if main else "Raised",
        8,
        "Mint" if active else None if main else "Edge",
    )
    text(
        btn,
        title,
        1,
        h / 2 - 10,
        w - 2,
        5,
        "On coral" if main else "Ink",
        align="center",
    )
    if disabled:
        btn["opacity"] = 0.5
    button_ids.add(btn["id"])
    return wire(btn, dest)


def plan(title, groups):
    sec = section("Interaction plan · " + title, 1020)
    for col, (subject, content) in enumerate(groups):
        f = register(sec, subject, subject, 50 + col * 1510, 75, 1420, 875)
        text(f, subject, 42, 38, 1300, 1)
        for i, (label, body, dest) in enumerate(content):
            y = 115 + 144 * i
            line(f, 42, y, 1336)
            text(f, label, 42, y + 26, 270, 3, "Ink", 2)
            text(f, body, 320, y + 26, 730, 4, "Secondary", 4)
            for j, mode in enumerate(MODES):
                button(f, mode.capitalize(), 1086 + j * 142, y + 26, 132, (dest, mode))


def copy_at(p, k, x, y):
    return place(clone(p, k), x, y, node(k)["transform"][0])


def clear(p):
    for c in children(p):
        remove(c)
    p["children"] = []


def badge(p, x, y, value):
    b = box(p, "Unread messages", x, y, 28, 22, "Mint", 11)
    text(b, str(value), 0, 1, 28, 5, "On coral", align="center")


def title(p, label, x, y, w):
    return text(p, label, x, y, w, 3)


AV = {"Mina": 290284, "Owen": 290339, "Jules": 290275, "Alex": 290442}


def face(p, who, x, y, size=36):
    return icon(p, AV[who], x, y, size)


def sidebar(f, mode, state, go):
    small = mode == "compact"
    if small:
        copy_at(f, 296511, 0, 0)
        wire(
            copy_at(f, 296512, 330, 0), go("welcome" if state == "start" else "general")
        )
    rail = copy_at(f, 296513 if small else 290042, 0, 0)
    menu = named(rail, "Scrollable channels")
    clear(menu)
    if small:
        wire(
            named(rail, "Close Channels"),
            go("welcome" if state == "start" else "general"),
        )
    w = menu["width"] - 16
    drag = state in moves
    dm = state in inboxes
    remaining = unread(state)
    scrolled = drag and small
    if not scrolled:
        for i, (name, ico, dest, chosen) in enumerate(
            [
                ("Welcome", 290388, "welcome", state in ("start", "welcome")),
                (
                    "Direct messages",
                    227436,
                    list_page(remaining),
                    dm,
                ),
            ]
        ):
            r = box(menu, name, 8, 8 + 38 * i, w, 36, "Hover" if chosen else None, 8)
            icon(r, ico, 10, 9, 18)
            text(r, name, 38, 8, w - 80, 5, "Ink" if chosen else "Secondary")
            if i and remaining:
                badge(r, w - 36, 7, remaining)
            wire(r, go(dest))
        line(menu, 16, 94, w - 16)
        text(menu, "CHANNELS", 18, 108, w - 18, 7, "Muted")
    else:
        text(menu, "CHANNELS", 18, 9, w - 18, 7, "Muted")
    y = 32 if scrolled else 134
    moved = state in ("moved", "section", "sectionDone")
    groupdone = state == "sectionDone"
    invalid = state == "denied"
    main = [("general", 290393), ("Green Room", 290400)]
    groups = [
        ("Game night", [("maps", 290393), ("Backstage", 290400)]),
        ("Shared", [("music", 290393)]),
    ]
    if state == "after":
        groups[0][1].reverse()
    if moved:
        groups = [
            ("Game night", [("Backstage", 290400)]),
            ("Shared", [("maps", 290393), ("music", 290393)]),
        ]
    if groupdone:
        groups.reverse()

    def marker():
        box(menu, "Insert here", 10, y - 3, w - 4, 2, "Mint", 1)
        box(menu, "Marker", 8, y - 6, 8, 8, "Mint", 4)

    def room(name, ico):
        nonlocal y
        selected = name == "general" and not dm and state not in ("start", "welcome")
        voice = name == "Green Room"
        held = name == "maps" and state in ("between", "inside")
        tint = "Voice tint" if voice or held else "Hover" if selected else None
        r = box(menu, name, 8, y, w, 32, tint, 7)
        icon(r, ico, 10, 7, 18)
        text(
            r,
            name,
            38,
            6,
            w - 76,
            5,
            "Mint" if held or voice else "Ink" if selected else "Secondary",
        )
        if voice:
            text(r, "2", w - 32, 6, 20, 6, "Mint", align="right")
        if name == "maps" and drag:
            wire(r, go("inside" if state == "between" else "between"))
        if name == "general" and not drag:
            wire(r, go("general"))
        y += 36
        if voice:
            y += 2
            for k in (290406, 290441):
                copy_at(menu, k, 22, y)
                y += 35

    for entry in main:
        room(*entry)
    for name, items in groups:
        shared = name == "Shared"
        if not shared and state == "section":
            marker()
            wire(box(menu, "Drop section", 10, y - 12, w - 4, 12), go("sectionDone"))
        target = shared and state == "inside"
        r = box(
            menu,
            name,
            8,
            y,
            w,
            28,
            "Voice tint" if target or (state == "section" and shared) else None,
            6,
            "Mint" if target else None,
        )
        icon(r, 290458, 4, 6, 16)
        text(r, name.upper(), 26, 5, w - 62, 7, "Mint" if target else "Secondary")
        icon(r, 290336, w - 23, 6, 16)
        if drag:
            wire(
                r,
                go(
                    "moved"
                    if target
                    else "sectionDone"
                    if state == "section"
                    else "section"
                    if shared
                    else "organize"
                ),
            )
        y += 32
        for entry in items:
            room(*entry)
        if not shared and state == "between":
            marker()
            wire(box(menu, "Drop below Backstage", 10, y - 16, w - 4, 18), go("after"))
    if drag:
        assert y <= menu["height"], y
        if small:
            box(menu, "Scroll position", menu["width"] - 5, 173, 3, 188, "Muted", 2)
        if state in ("inside", "between", "section"):
            wire(f, go("moved" if state == "section" else "organize"), "Escape")
        if invalid:
            p = box(f, "Move declined", 352, 76, 384, 94, "Panel", 12, "Edge")
            text(p, "Couldn’t move maps", 16, 14, 344, 5)
            text(
                p,
                "You no longer have permission to manage channels.",
                16,
                42,
                348,
                6,
                "Secondary",
                2,
            )
            wire(p, go("organize"))
    elif small:
        menu["height"] = 346
        box(menu, "Scroll position", menu["width"] - 5, 8, 3, 188, "Muted", 2)


def composer(p, go, value, send=None):
    w = p["width"] - 24
    r = box(p, "Composer", 12, p["height"] - 66, w, 52, "Panel", 12, "Edge")
    copy_at(r, 290359, 4, 8)
    text(r, value, 48, 16, w - 191, 6, "Ink" if send else "Muted")
    gif = box(r, "GIF", w - 128, 8, 40, 36, None, 6)
    text(gif, "GIF", 0, 8, 40, 5, "Secondary", align="center")
    wire(gif, go("picker") if go else None)
    copy_at(r, 290365, w - 83, 8)
    b = copy_at(r, 290371, w - 42, 8)
    if send:
        for child in list(walk(b))[1:]:
            if child.get("strokes"):
                paint(child, "On coral", "stroke")
            if child.get("fills"):
                paint(child, "On coral")
        b["opacity"] = 1
        paint(b, "Coral")
        wire(b, go(send))
    return r


def message(p, author, time, body, x, y):
    face(p, author, x, y, 38)
    text(p, author, x + 50, y - 1, 55, 5)
    text(p, time, x + 109, y, 86, 7, "Muted")
    text(p, body, x + 50, y + 22, p["width"] - x - 68, 4, "Secondary", 2)


def header(p, mode, go):
    if mode == "desktop":
        copy_at(p, 290255, 0, 0)
    else:
        h = copy_at(p, 296366, 0, 0)
        wire(named(h, "Channels"), go("drawer"))


def stage(f, state, mode, go):
    small = mode == "compact"
    if small:
        copy_at(f, 296480, 0, 546)
    x = 0 if small else 322
    w, h = (760, 546) if small else (1118, 900)
    if state in ("start", "welcome"):
        pane = copy_at(f, 229793 if small else 227967, x, 0)
        if small:
            pane["height"] = h
            wire(box(pane, "Show Channels", 0, 0, 48, 58), go("start"))
        wire(named(pane, "Open #general"), go("general"))
    elif state in inboxes:
        pane = box(f, "Direct messages", x, 0, w, h, "Canvas")
        inbox(pane, state, mode, go)
    elif state in previews or state in gifs:
        pane = box(f, "Conversation", x, 0, w, h, "Canvas")
        header(pane, mode, go)
        if state in previews:
            preview(pane, state, small, go)
        else:
            picker(pane, state, small, go)
    else:
        pane = copy_at(f, 296365 if small else 290254, x, 0)
        if small:
            wire(named(pane, "Channels"), go("drawer"))
        old = named(pane, "Composer")
        pane["children"].remove(old["id"])
        remove(old)
        composer(pane, go, "Message #general")
    if not small or state in ("start", "drawer") or state in moves:
        sidebar(f, mode, state, go)
        if not small and (state in previews or state in gifs):
            target = (
                ("privacyOff" if state == "linksOff" else "privacyOn")
                if state in previews
                else (
                    "displayOff"
                    if state
                    in (
                        "motionOff",
                        "draftStill",
                        "noMatchStill",
                        "stillResults",
                        "stillPreview",
                        "onePreview",
                        "playOnce",
                        "stagedStill",
                    )
                    else "displayOn"
                )
            )
            wire(named(f, "Settings · update available"), go(target))


def unread(state):
    if state in ("groupSeen", "minaSeen", "allRead", "empty"):
        return 0
    if state in ("mina", "read"):
        return 1
    if state in ("group", "groupRead"):
        return 2
    return 3


def list_page(count):
    return ["allRead", "read", "groupRead", "inbox"][count]


def inbox(p, state, mode, go):
    small = mode == "compact"
    thread = state in ("mina", "group", "minaSeen", "groupSeen")
    read = state in ("mina", "minaSeen")
    remaining = unread(state)
    w, h = p["width"], p["height"]
    side = 760 if small else 338
    if not small or not thread:
        q = box(p, "Inbox", 0, 0, side, h, "Canvas")
        if small:
            wire(copy_at(q, 296367, 8, 12), go("drawer"))
        title(q, "Direct messages", 54 if small else 18, 17, 210)
        line(q, 0, 59, side)
        field = box(
            q,
            "Search conversations",
            16,
            76,
            side - 32,
            40,
            "Rail",
            8,
            "Focus" if state == "search" else "Edge",
        )
        icon(field, 290270, 12, 11, 18)
        text(
            field,
            "Min" if state == "search" else "Search conversations",
            40,
            10,
            side - 107,
            6,
            "Ink" if state == "search" else "Muted",
        )
        if state == "search":
            icon(field, 229067, side - 62, 11, 18)
        wire(field, go("inbox" if state == "search" else "search"))
        button(q, "New message", 16, 128, side - 32, go("new"), True, h=40)
        if state == "empty":
            text(q, "No messages yet", 16, 220, side - 32, 3, align="center")
            text(
                q,
                "Start a conversation on Night Shift.",
                16,
                256,
                side - 32,
                6,
                "Secondary",
                align="center",
            )
        else:
            rows = [
                ("Mina", "@mina", "19:48", remaining & 2),
                (
                    "Raid crew",
                    "Group · 3 people",
                    "19:36",
                    remaining & 1,
                ),
                ("Owen", "@owen", "Yesterday", 0),
                ("Jules", "@jules", "Mon", 0),
            ]
            if state == "search":
                rows = rows[:1]
            text(
                q,
                "MATCHES" if state == "search" else "RECENT",
                18,
                190,
                side - 34,
                7,
                "Muted",
            )
            for j, (name, handle, time, count) in enumerate(rows):
                selected = thread and j == int(not read)
                r = box(
                    q,
                    "Open " + name,
                    10,
                    216 + 66 * j,
                    side - 20,
                    62,
                    "Hover" if selected else None,
                    9,
                )
                if j == 1:
                    g = box(r, "Group", 10, 12, 38, 38, "Raised", 19)
                    icon(g, 227418, 9, 9, 20)
                else:
                    face(r, name, 10, 12, 38)
                text(r, name, 60, 9, side - 172, 5)
                text(r, handle, 60, 32, side - 172, 6, "Secondary")
                text(r, time, side - 119, 9, 85, 7, "Muted", align="right")
                if count:
                    badge(r, side - 60, 32, count)
                if j < 2:
                    dest = (
                        ("mina" if remaining & 1 else "minaSeen")
                        if j == 0
                        else ("group" if remaining & 2 else "groupSeen")
                    )
                    wire(r, go(dest))
        if not small:
            box(p, "Divider", side - 1, 0, 1, h, "Edge")
    if thread:
        left = 0 if small else side
        t = box(p, "Selected conversation", left, 0, w - left, h, "Canvas")
        if small:
            button(t, "Back", 14, 12, 74, go(list_page(remaining)))
            wire(p, go(list_page(remaining)), "Escape")
        title(t, "Mina" if read else "Raid crew", 104 if small else 22, 17, 177)
        text(
            t,
            "@mina" if read else "3 people",
            175 if small and read else 224 if small else 90 if read else 136,
            20,
            190,
            6,
            "Muted",
        )
        copy_at(t, 290269, t["width"] - 114, 11)
        line(t, 0, 59, t["width"])
        y = h - 380
        message(
            t,
            "Mina" if read else "Owen",
            "19:34",
            "Are you still coming climbing tomorrow?"
            if read
            else "Anyone up for one more run?",
            24,
            y,
        )
        message(
            t,
            "Alex",
            "19:35",
            "I’m in. Where should we meet?" if read else "Give me five minutes.",
            24,
            y + 76,
        )
        line(t, 24, y + 156, t["width"] - 48)
        message(
            t,
            "Mina",
            "19:47" if read else "19:36",
            "By the south entrance at seven." if read else "I’ll keep the room open.",
            24,
            y + 176,
        )
        if read:
            text(t, "I’ll bring the spare shoes.", 74, y + 224, 440, 4, "Secondary")
        composer(t, None, "Message Mina" if read else "Message Raid crew")
    elif not small:
        mid = (w - side) / 2 + side
        b = box(p, "Messages", mid - 28, h / 2 - 92, 56, 56, "Voice tint", 28)
        icon(b, 227436, 14, 14, 28)
        title(
            p,
            "Choose a conversation" if state != "empty" else "Direct messages",
            mid - 220,
            h / 2 - 14,
            440,
        )["align_h"] = "center"
        text(
            p,
            "Your private conversations stay on Night Shift.",
            mid - 243,
            h / 2 + 24,
            486,
            4,
            "Secondary",
            align="center",
        )
    if state == "new":
        box(p, "Scrim", 0, 0, w, h, "Rail")["opacity"] = 0.78
        dialog = box(
            p,
            "New message",
            (w - 450) / 2,
            (h - 336) / 2,
            450,
            336,
            "Panel",
            16,
            "Edge",
        )
        title(dialog, "New message", 24, 22, 300)
        wire(button(dialog, "Cancel", 338, 16, 88), go("inbox"))
        wire(p, go("inbox"), "Escape")
        field = box(dialog, "Find someone", 24, 76, 402, 40, "Canvas", 8, "Focus")
        icon(field, 290270, 10, 10, 20)
        text(field, "Search members", 40, 10, 320, 6, "Muted")
        for j, who in enumerate(["Mina", "Owen", "Jules"]):
            row = box(
                dialog, who, 20, 132 + 60 * j, 410, 56, "Hover" if not j else None, 8
            )
            face(row, who, 10, 10)
            text(row, who, 60, 8, 240)
            text(row, "@" + who.lower(), 60, 28, 240, 6, "Muted")
            if not j:
                wire(row, go("mina"))


def preview(p, state, small, go):
    y = 82 if small else 234
    if not small:
        message(p, "Owen", "19:27", "Which trail are we taking tomorrow?", 24, y - 94)
    sources = {
        "post": (
            "https://x.com/trailclub/status/…",
            "X · @trailclub",
            "Night Shift Trail Club",
            "The south entrance is open again. See you at seven!",
        ),
        "og": (
            "https://trails.example/club",
            "trails.example",
            "South Ridge trail guide",
            "Directions, meeting points and the weekend forecast.",
        ),
        "video": (
            "https://youtu.be/…",
            "YouTube",
            "The ridge at sunset",
            "A short climb from the southern shore.",
        ),
    }
    source = {"plain": "post", "noimage": "og"}.get(state, state)
    url, src, headline, desc = sources.get(source, sources["video"])
    message(p, "Mina", "19:32", "This is the way up.", 24, y)
    text(p, url, 74, y + 52, 497, 6, "Mint")
    if state == "plain":
        message(
            p,
            "Jules",
            "19:36",
            "That post is private. I’ll ask for a public link.",
            24,
            y + 111,
        )
        message(p, "Mina", "19:39", "Here’s the club page instead.", 24, y + 197)
        wire(text(p, sources["og"][0], 74, y + 247, 497, 6, "Mint"), go("og"))
    elif state == "linksOff":
        message(p, "Jules", "19:36", "Can you send the map too?", 24, y + 111)
        message(p, "Mina", "19:39", "Here’s the trail guide.", 24, y + 197)
        text(p, sources["og"][0], 74, y + 247, 497, 6, "Mint")
    else:
        ph = 0 if state == "noimage" else 76 if state == "missing" else 132
        c = box(p, "Preview · " + src, 74, y + 84, 598, 106 + ph, "Panel", 12, "Edge")
        box(c, "Source accent", 0, 0, 3, c["height"], "Mint")
        text(c, src, 18, 12, 556, 7, "Mint")
        title(c, headline, 18, 36, 555)
        if state == "focus":
            focus(c, 18, 36, 214, 26)
        text(c, desc, 18, 67, 560, 6, "Secondary")
        if ph:
            art = box(c, "Thumbnail", 18, 94, 562, ph, "Canvas", 8)
            if state == "missing":
                text(art, "Image unavailable", 14, 14, 356, 5)
                text(art, "The link still works.", 14, 40, 360, 6, "Secondary")
                button(art, "Try again", 426, 20, 122, go("video"))
            elif state == "loading":
                text(art, "Loading image…", 0, 56, 562, 6, "Muted", align="center")
                wire(art, go("video"))
            else:
                icon(art, 290294, 0, -71, 562)
    composer(p, go, "Message #general")


def reaction(p, x, y, w, h, j=0):
    name = [
        "Jules celebrates",
        "Moonrise",
        "Sunset",
        "High five",
        "Night hike",
        "Confetti",
    ][j]
    a = box(
        p,
        name,
        x,
        y,
        w,
        h,
        ["522e45", "38385b", "283256", "28473e", "263e45", "56382e"][j],
        8,
    )
    if j == 5:
        face(a, "Owen", w * 0.12, h * 0.24, w * 0.41)
        face(a, "Jules", w * 0.47, h * 0.24, w * 0.41)
    elif j == 2:
        icon(a, 290294, 0, (h - w * 0.5625) / 2, w)
    else:
        s = min(h * 0.74, w * 0.56)
        face(
            a,
            ["Jules", "Owen", "Mina", "Alex", "Mina", "Jules"][j],
            (w - s) / 2,
            (h - s) / 2,
            s,
        )
        for k, (u, v) in enumerate(
            [
                (0.12, 0.21),
                (0.24, 0.65),
                (0.68, 0.13),
                (0.81, 0.54),
                (0.74, 0.73),
                (0.11, 0.44),
            ]
        ):
            box(
                a,
                "Spark",
                w * u,
                h * v,
                4 + 2 * (k % 2),
                4 + 2 * (k % 2),
                ["Mint", "Coral", "Ink"][k % 3],
                3,
            )
    return a


def picker(p, state, small, go):
    w, h = p["width"], p["height"]
    manual = state in {
        "motionOff",
        "playOnce",
        "stillResults",
        "stillPreview",
        "onePreview",
        "stagedStill",
        "draftStill",
        "noMatchStill",
    }
    sent = state in {"sent", "still", "motionOff", "playOnce", "expired"}
    pending = state in ("staged", "stagedStill")
    y = h - 418 if sent else h - 350 if pending else h - 216
    message(p, "Mina", "19:48", "We made it to the top!", 24, y)
    if sent:
        message(p, "Alex", "19:49", "First try!", 24, y + 82)
        if state == "expired":
            art = box(p, "Unavailable GIF", 74, y + 144, 300, 116, "Panel", 10, "Edge")
            text(art, "GIF unavailable", 14, 22, 270)
            text(art, "This GIF is no longer on Gifbox.", 14, 54, 270, 6, "Secondary")
        else:
            reaction(p, 74, y + 144, 264, 146)
            paused = state in ("still", "motionOff")
            partner = {
                "motionOff": "playOnce",
                "playOnce": "motionOff",
                "still": "sent",
                "sent": "still",
            }
            button(
                p, "Play" if paused else "Pause", 74, y + 300, 82, go(partner[state])
            )
            text(p, "Jules celebrates  ·  via Gifbox", 168, y + 308, 320, 6, "Muted")
    else:
        line(p, 14, h - 118, w - 28)
        text(p, "Replying to Mina", 24, h - 103, w - 80, 5, "Mint")
        icon(p, 229067, w - 44, h - 103, 18)

    def route(key):
        if manual:
            key = {
                "picker": "stillResults",
                "draft": "draftStill",
                "noMatch": "noMatchStill",
            }.get(key, key)
        return go(key)

    composer(
        p,
        route,
        "Message #general" if sent else "First try!",
        ("motionOff" if manual else "sent") if pending else None,
    )
    if pending:
        s = box(p, "GIF ready to send", 14, h - 237, w - 28, 108, "Panel", 10, "Edge")
        reaction(s, 12, 12, 144, 84)
        text(s, "Jules celebrates", 172, 27, 275)
        text(s, "via Gifbox  ·  Ready to send", 172, 55, 275, 6, "Secondary")
        button(s, "Remove", s["width"] - 116, 36, 100, route("draft"))
    if state in ("draft", "draftStill") or pending or sent:
        return
    q = box(p, "GIF picker", w - 446, h - 458, 432, 378, "Panel", 14, "Edge")
    title(q, "GIFs", 18, 15, 100)
    text(q, "via Gifbox", 76, 19, 260, 6, "Muted")
    close = box(q, "Close", 382, 10, 36, 36, None, 7)
    icon(close, 229067, 9, 9, 18)
    wire(close, route("draft"))
    showing = state in ("chosen", "previewPause", "stillPreview", "onePreview")
    wire(p, route("picker" if showing else "draft"), "Escape")
    if showing:
        reaction(q, 18, 57, 396, 202)
        text(q, "Jules celebrates", 18, 275, 270)
        playing = state in ("chosen", "onePreview")
        next_state = {
            "chosen": "previewPause",
            "previewPause": "chosen",
            "stillPreview": "onePreview",
            "onePreview": "stillPreview",
        }[state]
        button(q, "Pause" if playing else "Play", 318, 267, 96, go(next_state))
        button(q, "Back", 18, 318, 91, route("picker"), h=40)
        button(
            q,
            "Add to message",
            214,
            318,
            200,
            go("stagedStill" if manual else "staged"),
            True,
            h=40,
        )
        return
    field = box(
        q,
        "Search GIFs",
        18,
        55,
        396,
        40,
        "Canvas",
        8,
        "Focus" if state == "picker" else "Edge",
    )
    icon(field, 290270, 12, 11, 18)
    text(
        field,
        "celebrate" if state not in ("noMatch", "noMatchStill") else "celebratte",
        42,
        10,
        280,
        6,
    )
    wire(field, route("picker" if state in ("noMatch", "noMatchStill") else "noMatch"))
    if state in ("noMatch", "noMatchStill", "offline"):
        offline = state == "offline"
        text(
            q,
            "Gifbox couldn’t load" if offline else "No GIFs found",
            18,
            170,
            396,
            3,
            align="center",
        )
        button(
            q,
            "Try again" if offline else "Clear search",
            136,
            224,
            160,
            route("picker"),
        )
        return
    for j in range(6):
        x = 18 + (j % 3) * 135
        y = 113 + (j // 3) * 110
        a = reaction(q, x, y, 126, 100, j)
        if manual:
            play = box(a, "Play", 44, 31, 38, 38, "Rail", 19)
            icon(play, 262725, 9, 9, 20)
            if j == 0:
                wire(play, go("onePreview"))
        if not j:
            wire(a, go("stillPreview" if manual else "chosen"))
            if state == "key":
                focus(q, x, y, 126, 100)
    text(q, "Your server sends search terms to Gifbox.", 18, 340, 398, 6, "Muted")


def switch(p, label, y, on, dest=None):
    w = p["width"]
    ctrl = wire(box(p, label, 0, y, w, 36), dest)
    text(ctrl, label, 0, 8, w - 56)
    copy_at(ctrl, 8213 if on else 8208, w - 46, 6)
    return ctrl


def preference(f, state, mode, go):
    small = mode == "compact"
    privacy = state.startswith("privacy")
    # Keep the two choices independent while navigating within Settings.
    _, links_on, autoplay, reduced = preferences[state]
    on = links_on if privacy else autoplay

    def target(section, flip=False):
        values = (
            section,
            not links_on if flip and privacy else links_on,
            not autoplay if flip and not privacy else autoplay,
            reduced,
        )
        return go(next(k for k, v in preferences.items() if v == values))

    label = "Privacy" if privacy else "Display"
    dest = (
        ("video" if on else "linksOff")
        if privacy
        else ("sent" if on and not reduced else "motionOff")
    )
    # Keep the dimmed conversation and return route in sync with the shown preference.
    stage(f, dest, mode, lambda _: None)
    box(f, "Backdrop", 0, 0, f["width"], f["height"], "05080c")["opacity"] = 0.68
    original = node(374106 if small else 373677)
    shell = clone(f, original["id"], True)
    for item in children(original)[:4]:
        layer = clone(shell, item["id"])
        if layer["name"] == "Close":
            wire(layer, go(dest))
    wire(f, go(dest), "Escape")
    entries = children(original)[4:14]
    entries.insert(6, entries[5])
    for k, entry in enumerate(entries):
        it = copy_at(shell, entry["id"], 10, 86 + 42 * k)
        if k == 6:
            it["name"] = "Privacy"
            child = children(it)[0]
            child["name"] = child["characters"] = "Privacy"
        active = it["name"] == label
        paint(it, "Voice tint" if active else "Panel")
        paint(children(it)[0], "Mint" if active else "Secondary")
        if it["name"] == "Privacy" and not privacy:
            wire(it, target("Privacy"))
        if it["name"] == "Display" and privacy:
            wire(it, target("Display"))
    w = shell["width"] - 260
    p = box(shell, label + " settings", 236, 96, w, 440)
    p["clip"] = False
    text(p, label, 0, 0, w - 145, 2)
    text(p, "On this device", w - 139, 7, 139, 6, "Muted", align="right")
    if privacy:
        switch(p, "Show link previews", 60, on, target("Privacy", True))
        text(
            p,
            "Show titles, descriptions and images for links in chat. Turn this off to see plain links.",
            0,
            102,
            w,
            6,
            "Secondary",
            2,
        )
        line(p, 0, 168, w)
        title(p, "How previews work", 0, 194, w)
        text(
            p,
            "Your Sideband server fetches and saves preview images. Your device only contacts the server to display them.",
            0,
            232,
            w,
            6,
            "Secondary",
            3,
        )
        text(
            p,
            "Turning previews off here won’t stop the server from fetching them for other members.",
            0,
            312,
            w,
            6,
            "Secondary",
            3,
        )
    else:
        # The Display examples are scrolled to the existing message controls.
        text(p, "Message spacing", 0, 58, w, 5)
        for i, k in enumerate((80869, 80876)):
            choice = copy_at(p, k, i * ((w - 8) / 2 + 8), 88)
            choice["width"] = (w - 8) / 2
        line(p, 0, 176, w)
        switch(p, "Automatically load media", 192, True)
        text(
            p,
            "Images up to 5 MiB and videos up to 10 MiB in chat and DMs. Videos stay paused. Larger files load on request.",
            0,
            234,
            w,
            6,
            "Secondary",
            3,
        )
        switch(p, "Autoplay GIFs", 304, on, target("Display", True))
        text(
            p,
            "Play visible GIFs in chats and search results. When autoplay is off, select Play to start a GIF.",
            0,
            346,
            w,
            6,
            "Secondary",
            3,
        )
        if reduced:
            text(p, "Reduced motion is on. GIFs wait for Play.", 0, 413, w, 5, "Mint")
        box(shell, "Scroll thumb", shell["width"] - 10, 326, 4, 196, "Edge", 2)


inboxes = {
    "inbox": "Recent",
    "search": "Search",
    "new": "New message",
    "empty": "Empty",
    "mina": "Mina",
    "group": "Raid crew",
    "read": "Back to list",
    "groupRead": "Group read",
    "allRead": "All read",
    "minaSeen": "Mina after group",
    "groupSeen": "Group after Mina",
}
moves = {
    "organize": "Original order",
    "between": "Between rooms",
    "after": "Moved past Backstage",
    "inside": "Into Shared",
    "moved": "Channel moved",
    "section": "Move Shared",
    "sectionDone": "Category moved",
    "denied": "Permission lost",
}
previews = {
    "video": "YouTube",
    "loading": "Fetching thumbnail",
    "focus": "Keyboard focus",
    "post": "X post",
    "og": "Trail guide",
    "missing": "Image unavailable",
    "noimage": "Text only",
    "plain": "Private post",
    "linksOff": "Previews off",
}
gifs = {
    "draft": "Reply draft",
    "picker": "Search results",
    "key": "Keyboard focus",
    "chosen": "Preview",
    "staged": "Added to draft",
    "sent": "Sent",
    "still": "Paused",
    "noMatch": "No results",
    "offline": "Unavailable",
    "previewPause": "Preview paused",
    "motionOff": "Autoplay off",
    "playOnce": "Playing once",
    "stillResults": "Still results",
    "stillPreview": "Still preview",
    "onePreview": "Play selection",
    "stagedStill": "Still in draft",
    "expired": "Removed from Gifbox",
    "draftStill": "Draft with autoplay off",
    "noMatchStill": "No results with autoplay off",
}


def screens(label, number, prefix, states, draw=stage):
    sec = section(
        ("Settings · " if draw == preference else "Chat and voice · ")
        + label
        + " · #"
        + str(number),
        112 + 960 * len(states),
    )
    sec["width"] = 2370
    for i, (key, title_) in enumerate(states.items()):
        for mode in MODES:
            small = mode == "compact"
            f = register(
                sec,
                (key, mode),
                prefix + " · " + title_ + " · " + mode,
                1552 if small else 48,
                72 + i * 960,
                760 if small else 1440,
                600 if small else 900,
            )
            draw(f, key, mode, lambda k, mode=mode: (k, mode))


screens(
    "Inbox",
    209,
    "Inbox",
    {
        "start": "Channels",
        "welcome": "Welcome",
        "general": "General",
        "drawer": "From general",
        **inboxes,
    },
)
screens("Arrange channels", 213, "Arrange", moves)
screens("Link previews", 204, "Link", previews)
screens("GIF draft", 211, "GIF", gifs)
preferences = {}
preference_sections = []
for label, number in [("Privacy", 204), ("Display", 211)]:
    names = {}
    for reduced in (False, True):
        for other in (True, False):
            for enabled in (True, False):
                privacy = label == "Privacy"
                name = "Show link previews" if privacy else "Autoplay GIFs"
                name += " on" if enabled else " off"
                if not other:
                    name += " · " + ("Autoplay off" if privacy else "Previews off")
                if reduced:
                    name += " · Reduced motion"
                key = (
                    label.lower()
                    + ("On" if enabled else "Off")
                    + ("" if other else "OtherDisabled")
                    + ("Reduced" if reduced else "")
                )
                if key == "displayOnReduced":
                    key = "reduced"
                    name = "Reduced motion"
                preferences[key] = (
                    label,
                    enabled if privacy else other,
                    other if privacy else enabled,
                    reduced,
                )
                names[key] = name
    preference_sections.append((label, number, names))

# Both sections need their destinations registered before either one is drawn.
for label, number, names in preference_sections:
    screens(
        "Link previews" if label == "Privacy" else "GIF playback",
        number,
        label,
        names,
        preference,
    )

plan(
    "Inbox and ordering · #209, #213",
    [
        (
            "Find a conversation",
            [
                (
                    "Enter a server",
                    "Welcome stays the landing page. Direct messages sits above Channels. Keep server order and active voice visible. Switch pages without changing the call, share or saved drafts.",
                    "start",
                ),
                (
                    "Open the inbox",
                    "Show recent conversations and groups, newest first. Never open one automatically. Names and unread activity only. Count across pages, using a dot when the total is unknown.",
                    "inbox",
                ),
                (
                    "Read and return",
                    "Select Mina to read her thread. Mark read only at the visible end. Desktop keeps the list. Compact Back returns to the list and restores focus, filter and scroll position.",
                    "mina",
                ),
                (
                    "Find someone",
                    "Search conversation names or participants across pages. New message opens the existing member picker with current permissions. Select Mina to reopen her conversation. Escape closes the picker.",
                    "new",
                ),
                (
                    "Switch safely",
                    "Respect notification and member links. Isolate the inbox, results, counts and drafts by server and membership. At narrow widths keep voice controls visible below the list.",
                    "empty",
                ),
            ],
        ),
        (
            "Drag without handles",
            [
                (
                    "Start",
                    "People with Manage channels drag a channel row or category label. Keep the original icons. Wait for movement before dragging. Suppress clicks only after a drag begins. Keep participant rows and action buttons separate.",
                    "organize",
                ),
                (
                    "Position",
                    "Simulate a drag by clicking maps. The line shows the destination after Backstage. Click the line to drop or maps again to move over Shared. Scroll near edges. Count hidden siblings using server positions.",
                    "between",
                ),
                (
                    "Change category",
                    "Drop on the highlighted header to insert first in Shared. Empty and folded categories work without expanding. A drop on an outer edge moves to the top level. Never make nested categories.",
                    "inside",
                ),
                (
                    "Move a section",
                    "After moving maps into Shared, click Shared to lift it. Click the line above Game night to drop. Its children move together. Keep Manage channels for exact and keyboard moves.",
                    "section",
                ),
                (
                    "Cancel or refuse",
                    "Escape, invalid and unchanged drops do nothing. One valid drop sends one move. Cancel on order or permission change. Explain a rejection and restore authoritative order. Keep the call and selected page.",
                    "denied",
                ),
            ],
        ),
    ],
)
plan(
    "Richer chat · #204, #211",
    [
        (
            "Read a shared link",
            [
                (
                    "Helpful details",
                    "Keep the original link. Show a public source, useful title and available description for a video, public post or ordinary site. Open only the shared destination on explicit action.",
                    "video",
                ),
                (
                    "Protect readers",
                    "Show link previews starts on in Settings → Privacy. The Sideband server fetches and caches thumbnails. Readers get them automatically from that server only. No direct fallback, embedded players or third-party scripts.",
                    "privacyOn",
                ),
                (
                    "Public posts",
                    "Use public metadata when available. Never present a generic login page as a post. If the host supplies no useful information, keep the message as a plain link.",
                    "post",
                ),
                (
                    "No preview",
                    "Turn off Show link previews for plain links on this device. Other members can still get cards. Respect host policy and suppression. An edit or deletion must also invalidate delayed results.",
                    "privacyOff",
                ),
                (
                    "Recovery",
                    "Keep the link usable if the server cannot fetch an image. Retry through the server. A page with no image still gets a text card. Keep the same behavior across reloads, text channels, voice-room chat and DMs.",
                    "missing",
                ),
            ],
        ),
        (
            "Choose a GIF",
            [
                (
                    "Keep the reply",
                    "Select GIF beside Emoji. The Sideband server sends search terms to Gifbox and serves the results and playback to members. Keep the API key on the server. Preserve attribution. The draft simulates playback with local artwork.",
                    "draft",
                ),
                (
                    "Preview",
                    "Choose the first sample to preview. Keep the draft and reply intact. Escape returns to results, then closes the picker. Support keyboard selection and accessible names.",
                    "picker",
                ),
                (
                    "Send deliberately",
                    "Add to message stages the choice locally. Remove returns to the existing draft. Only Send posts to this conversation. Recheck permissions and moderation before posting.",
                    "staged",
                ),
                (
                    "Control motion",
                    "Autoplay GIFs starts on. Animate visible chat and picker results only. Pause off-screen. Keep manual Pause and Play available by keyboard. Never autoplay ordinary videos.",
                    "displayOn",
                ),
                (
                    "Failures",
                    "No results and unavailable search are separate. Retry or close without losing text. Keep an unavailable GIF from breaking the rest of a conversation.",
                    "offline",
                ),
            ],
        ),
    ],
)

plan(
    "Media preferences · #204, #211",
    [
        (
            "Preview links on this device",
            [
                (
                    "Default on",
                    "Open Privacy. The switch applies immediately on this device. Close or Escape returns to the conversation with thumbnails fetched by the Sideband server.",
                    "privacyOn",
                ),
                (
                    "Turn off",
                    "Switch off and close. Show the original message and plain links. No card or thumbnail request from this device. Other readers may still see previews.",
                    "privacyOff",
                ),
                (
                    "Preview delivery",
                    "Allow access only for a visible message. Keep host restrictions, size limits and per-link suppression. Show the link immediately while the preview loads. Select the loading area to simulate completion.",
                    "loading",
                ),
                (
                    "No useful details",
                    "When a post is private or returns a sign-in page, keep a plain link. Opening the original site always requires an explicit action.",
                    "plain",
                ),
                (
                    "Text only",
                    "If a useful title is available without an image, show the text without reserving space for a thumbnail.",
                    "noimage",
                ),
            ],
        ),
        (
            "Control GIF playback",
            [
                (
                    "On this device",
                    "Display is scrolled to message settings. Turn Autoplay GIFs off and close to see a still. Keep this choice across restarts. Play and Pause affect only the selected GIF.",
                    "displayOff",
                ),
                (
                    "Reduced motion",
                    "System reduced motion takes priority over autoplay, including when it changes while Sideband is open. Keep the saved preference and allow manual playback.",
                    "reduced",
                ),
                (
                    "Picker",
                    "With motion off, show stills. Choose the first sample to preview or use its Play control. Adding to a draft or sending never overrides the receiver’s motion choice.",
                    "stillResults",
                ),
                (
                    "Downloads",
                    "Keep attachment download choices separate from animation. Respect the existing image and video limits, even with autoplay on. Stop when off-screen and preserve a deliberate pause.",
                    "motionOff",
                ),
                (
                    "Provider unavailable",
                    "Do not fetch directly from recipients. If Gifbox removes a post, invalidate cached media and show an unavailable item. Keep the reply and surrounding conversation usable.",
                    "expired",
                ),
            ],
        ),
    ],
)

for it, key, trigger in links:
    assert str(it["id"]) in nodes and key in frames, (key, it["name"])
    it.setdefault("interactions", []).append(
        {
            "trigger": trigger,
            "actions": [{"type": "navigate", "dest": frames[key]["id"]}],
            "transition": {"type": "instant"},
            "duration_ms": 300,
            "easing": "easeOut",
        }
    )
for it in walk(page):
    assert all(n["parent"] == it["id"] for n in children(it))
starts = {flow["start"] for flow in page["flows"]}
routes = {
    f["id"]: {
        a["dest"]
        for it in walk(f)
        for i in it.get("interactions", [])
        for a in i["actions"]
    }
    for f in frames.values()
}
reachable = starts.copy()
while extra := set().union(*(routes[k] for k in reachable)) - reachable:
    reachable.update(extra)
assert set(routes) == reachable, [node(k)["name"] for k in set(routes) - reachable]
assert len({f["name"] for f in frames.values()}) == len(frames)
print(TITLE, len(frames), "frames,", len(links), "links")
for f in frames.values():
    print(f["id"], f["name"])
pages = {node(k)["name"]: node(k) for k in doc["pages"]}
for sec in sections:
    theme, section_title = sec["name"].removeprefix("→ ").split(" · ", 1)
    dest = pages[theme]
    assert all(c["name"] != section_title for c in children(dest)), (
        "Replay on the base workspace"
    )
    bottom = max(c["transform"][5] + c.get("height", 0) for c in children(dest))
    page["children"].remove(sec["id"])
    dest["children"].append(sec["id"])
    sec.update(name=section_title, parent=dest["id"])
    place(sec, 0, bottom + 200)

for theme in ("Chat and voice", "Settings", "Interaction plan"):
    dest = pages[theme]
    starts = [
        f for f in page["flows"] if node(f["start"])["parent"] in dest["children"]
    ]
    page["flows"] = [f for f in page["flows"] if f not in starts]
    for f in starts:
        f["description"] = f["description"].removeprefix("→ ")
    dest["flows"] = starts + dest.get("flows", [])
assert not page["children"] and not page["flows"]
doc["pages"].remove(page["id"])
remove(page)
doc["current_page"] = pages["Chat and voice"]["id"]


result = BytesIO()
with zipfile.ZipFile(result, "w") as target:
    for entry, data in entries:
        if entry.filename == "document.json":
            data = json.dumps(doc, separators=(",", ":"), ensure_ascii=False).encode()
        target.writestr(entry, data)
assert zipfile.ZipFile(result).testzip() is None
assert sha256(FILE.read_bytes()).digest() == digest, "Workspace changed during replay"
FILE.write_bytes(result.getvalue())
for sec in sections:
    print(node(sec["parent"])["name"], sec["name"], len(children(sec)))
