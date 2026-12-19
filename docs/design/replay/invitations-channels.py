"""Rebuild and promote invitations and Channels on the approved #181 workspace."""

import itertools
import json
import zipfile
from copy import deepcopy
from hashlib import sha256
from io import BytesIO
from pathlib import Path

from display_settings import LIGHT, rgb

HERE = Path(__file__).resolve().parent
FILE = HERE.parent / "Sideband workspace.figcraft"
TITLE = "Drafts · Invitations and Channels (#187, #168, #170, #176, #180)"
digest = sha256(FILE.read_bytes()).digest()
with zipfile.ZipFile(FILE) as z:
    entries = [(entry, z.read(entry)) for entry in z.infolist()]
doc = json.loads(next(data for entry, data in entries if entry.filename == "document.json"))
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


# A second run only replaces our own draft. Never discard review threads.
assert node(227506)["name"] == "Workspace · General · desktop"
assert not any(n.get("name") == "Organize channels · #180" for n in nodes.values()), (
    "Already promoted"
)
for root in doc["pages"][:]:
    if node(root)["name"] == TITLE:
        assert root == doc["pages"][-1] and children(node(root))[0]["name"].endswith("#187")
        threads = json.dumps(doc["comments"])
        assert all(str(i["id"]) not in threads for i in walk(node(root)))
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
        {"type": "solid", "color": color, "opacity": 1, "visible": True, "blend": "normal"}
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


def rename(it, label):
    it.update(name=label, characters=label)
    parent = node(it["parent"])
    for prop in ("Label", "Value"):
        if prop in parent.get("props", {}):
            parent["props"][prop] = label


def icon(p, symbol, x, y, size=18, color="Secondary"):
    src = {
        "House": 227550,
        "Hash": 227561,
        "Volume2": 227575,
        "Plus": 227535,
        "ChevronDown": 227540,
        "SlidersHorizontal": 250285,
        "Settings": 227669,
        "X": 229067,
        "MicOff": 227608,
        "Users": 227418,
        "Check": 260692,
        "ArrowRight": 227408,
        "Ellipsis": 232972,
        "CirclePlus": 227782,
    }[symbol]
    it = clone(p, src)
    for part in walk(it):
        for key in ("fill", "stroke"):
            if part.get(key + "s"):
                paint(part, color, key)
    return place(it, x, y, size / it["width"])


def avatar(p, who, x, y, size):
    src = {"Mina": 238422, "Owen": 238434, "Jules": 238445, "Alex": 238460}[who]
    return place(clone(p, src), x, y, size / 100)


page = clone(None, 1964, True)
page.update(name=TITLE, flows=[])
doc["pages"].append(page["id"])
doc["current_page"] = page["id"]
frames, links, sections = {}, [], []
yy = 0


def link(it, dest, key=None):
    if dest:
        trigger = (
            {"type": "onClick"}
            if key is None
            else (
                {"type": key}
                if key in ("mouseEnter", "mouseLeave", "onDrag")
                else {"type": "keyPress", "key": key}
            )
        )
        links.append((it, (compact, dest), trigger))
    return it


def button(p, label, x, y, w, target=None, primary=False, focus=False, height=36):
    btn = box(
        p,
        label,
        x,
        y,
        w,
        height,
        "Coral" if primary else "Raised",
        8,
        "Focus" if focus else None if primary else "Edge",
    )
    text(btn, label, 1, height / 2 - 10, w - 2, 5, "On coral" if primary else "Ink", align="center")
    return link(btn, target)


def scrim(p, target=None):
    shade = box(p, "Dismiss", 0, 0, p["width"], p["height"], "05080c")
    shade["opacity"] = 0.62
    link(shade, target)
    link(p, target, "Escape")


def section(title, states, draw, starts):
    global yy, compact, W, H
    sec = place(clone(page, 227366, True), 0, yy)
    sec.update(name="→ " + title, width=4800)
    sections.append(sec)
    top = 76
    for compact in (False, True):
        W, H = (760, 600) if compact else (1440, 900)
        cols = 6 if compact else 3
        group = [(key, name) for key, name in states if compact or key != "large"]
        for i, (key, name) in enumerate(group):
            f = draw(sec, key)
            place(f, 40 + (i % cols) * (792 if compact else 1584), top + (i // cols) * (H + 88))
            f["name"] = name + (" · compact" if compact else " · desktop")
            assert (f["width"], f["height"]) == (W, H)
            assert (compact, key) not in frames
            frames[compact, key] = f
            if key in starts:
                page["flows"].append({"name": f["name"], "start": f["id"], "description": title})
        top += ((len(group) + cols - 1) // cols) * (H + 88)
    sec.update(height=top)
    yy += top + 140


def review_invitation(f):
    body = named(f, "Form content")
    lead = next(t for t in children(body) if t["name"].startswith("Only continue"))
    rename(
        lead,
        "Only continue if someone you trust sent you this invitation.\n"
        "Sideband will check this server. You’ll choose a profile\nbefore joining.",
    )
    lead.update(height=72)
    place(lead, 0, 106)
    cta = named(f, "Find server")
    rename(children(cta)[0], "Join server")
    cta["name"] = "Join server"
    return body, cta


def invitation(sec, k):
    sources = {
        "browser": (219712, 220345),
        "paste": (220211, 220844),
        "web": (220161, 220794),
        "direct": (220186, 220819),
        "manual": (204997, 204230),
        "verified": (219183, 218659),
        "matched": (205062, 204295),
        "address": (219535, 219011),
        "webReady": (219269, 218745),
        "directReady": (205148, 204381),
        "welcome": (210205, 205742),
    }
    f = clone(sec, sources[k][compact])
    if k == "browser":
        link(named(f, "Open Sideband"), "web")
        link(f, "web", "Enter")
        link(named(f, "Copy invitation"), "paste")
    elif k in ("web", "direct"):
        body, cta = review_invitation(f)
        if k == "web":
            box(body, "Keyboard focus", -4, 376, 176, 50, None, 12, "Focus")
            body["clip"] = False
            body["children"].insert(0, body["children"].pop())
        target = "verified" if k == "web" else "matched"
        link(cta, target)
        link(f, target, "Enter")
        link(named(f, "Cancel"), "paste")
        link(named(f, "Close"), "paste")
        link(f, "paste", "Escape")
    elif k in ("paste", "manual"):
        entry = named(f, "Entry / filled")
        if k == "paste":
            link(entry, "web")
            link(f, "manual", "Tab")
        else:
            field = children(entry)[0]
            rename(field, "nightshift.example")
            field["width"] = 440
            paint(field, "Ink")
            primary = named(f, "Action / primary")
            primary.pop("opacity", None)
            paint(primary, "Coral")
            link(primary, "address")
            link(f, "address", "Enter")
            link(f, "paste", "Escape")
    elif k == "welcome":
        link(f, "browser", "Escape")
    else:
        back = {
            "verified": "web",
            "webReady": "web",
            "matched": "direct",
            "directReady": "direct",
            "address": "manual",
        }[k]
        link(named(f, "Back"), back)
        link(named(f, "Close"), "paste")
        link(f, back, "Escape")
        if k in ("verified", "matched"):
            link(named(f, "Profile name"), back + "Ready")
        elif k.endswith("Ready"):
            link(named(f, "Join with profile"), "welcome")
    return f


section(
    "Join a server · Invitation wording · #187",
    [
        ("browser", "Invitation · Browser"),
        ("web", "Invitation · Web link"),
        ("verified", "Invitation · Verified domain"),
        ("paste", "Invitation · Paste"),
        ("manual", "Invitation · Manual address"),
        ("address", "Invitation · Address checked"),
        ("direct", "Invitation · Direct link"),
        ("matched", "Invitation · Identity matched"),
        ("directReady", "Invitation · Private profile ready"),
        ("webReady", "Invitation · Web profile ready"),
        ("welcome", "Invitation · Welcome"),
    ],
    invitation,
    {"browser", "direct", "manual", "paste"},
)


# Reuse the approved workspace, real account dock, conversation and rail.
# Keep the prototype's administrative permissions distinct from its creator-only example.
def clear(p):
    for c in children(p):
        remove(c)
    p["children"] = []


def light_theme(f):
    tokens = {ref: name for name, (ref, _) in colors.items()}
    for it in walk(f):
        for attr in ("fill", "stroke"):
            token = tokens.get(it.get("bound", {}).get(attr))
            if token in LIGHT:
                paint(it, LIGHT[token], attr)


def channel_list(f, k):
    nav = named(f, "Night Shift · Channels")
    scroll = named(nav, "Scrollable channels")
    clear(scroll)
    width = nav["width"]
    admin = k not in ("empty", "creator", "first", "firstName", "firstDone", "ordinary", "plain")
    create = k not in ("ordinary", "plain")
    group = k not in ("plain", "empty", "creator", "first", "firstName", "firstDone")
    empty = k in ("empty", "creator", "first", "firstName")
    menu = "menu" if admin else "creator" if empty else None
    if menu:
        link(box(nav, "Server menu", 6, 6, width - 58, 48), menu)
    selected = "Backstage" if k in ("room", "roomSettings") else "general"
    if k in ("rootDone", "childDone"):
        selected = "clips"
    y = 4 if compact else 6
    if compact and k in ("afterMove", "weekend", "rootDone", "childDone"):
        y -= 68

    def channel(label, symbol, count=None, target=None, unread=False):
        nonlocal y
        active = label == selected
        color = "Mint" if count else "Ink" if active or unread else "Secondary"
        row = box(
            scroll,
            label,
            8,
            y,
            width - 16,
            32 if compact else 34,
            "Voice tint"
            if count
            else "Hover"
            if active or (k == "context" and label == "Backstage")
            else None,
            9,
        )
        icon(row, symbol, 10, 8, 18, color if count else "Muted")
        text(row, label, 37, 7, width - 98, 5, color)
        if count:
            text(row, str(count), width - 63, 7, 32, 6, color, align="right")
        if unread:
            box(row, "Unread messages", width - 41, 13, 8, 8, "Mint", 4)
        if target:
            link(row, target)
        y += 34 if compact and k not in ("last", "large") else 36
        return row

    def heading(label, closed=False):
        nonlocal y
        y += 3 if compact else 5
        head = box(scroll, "Category · " + label, 8, y, width - 16, 32)
        arrow = icon(head, "ChevronDown", 4, 8, 16, "Muted")
        if closed:
            arrow["transform"] = [0, -2 / 3, 2 / 3, 0, 4, 24]
        text(head, label.upper(), 25, 7, width - 86, 7, "Muted")
        if create:
            plus = box(head, "Create channel in " + label, width - 49, 0, 32, 32)
            icon(plus, "Plus", 8, 8, 16)
            link(plus, "child")
        if label == "Game night":
            link(
                box(head, "Toggle " + label, 0, 0, width - 50, 32),
                "mixed" if closed else "collapsed",
            )
        y += 32 if compact else 34

    # The last-row samples show a scrolled list. Only the member card is an overlay.
    if k in ("large", "last"):
        y = scroll["height"] - 4 * 36 - 36 - 8
        for i, name in enumerate(
            [
                "general",
                "music",
                "community",
                "weekend",
                "maps",
                "highlights",
                "looking-for-group",
                "replays",
                "event-chat",
                "screenshots",
                "recordings",
                "after-hours",
                "backlog",
                "high-scores",
                "breakfast",
                "team-two",
                "patch-notes",
                "voice-setup",
            ]
        ):
            top = y - (i + 1) * 36
            if top < 0:
                break
            prev = y
            y = top
            channel(name, "Hash")
            y = prev
    else:
        channel("Welcome", "House")
        if empty:
            return
        if k == "musicFirst":
            channel("music", "Hash", unread=True)
        channel("general", "Hash", target="reading" if compact else "mixed")
        if k == "firstDone":
            return

    def game_night():
        if group:
            heading("Game night", k == "collapsed")
        if k != "collapsed":
            channel("maps", "Hash")
            channel("Backstage", "Volume2", target="room")
            channel("screenshots", "Hash")
        if k == "childDone":
            channel("clips", "Hash")

    if k == "groupFirst":
        game_night()
    party = ["Mina", "Owen", "Jules", "Alex"]
    if compact and k not in ("large", "last"):
        party = ["Mina", "Alex"]
    channel("Green Room", "Volume2", len(party))
    y += 6
    for who in party:
        hot = (k in ("hover", "focus", "light") and who == "Mina") or (
            k in ("large", "last") and who == "Alex"
        )
        row = box(
            scroll,
            "Participant · " + who,
            22,
            y,
            width - 30,
            34,
            "Hover" if hot else None,
            8,
            "Focus" if hot and k in ("focus", "large") else None,
        )
        avatar(row, who, 8, 5, 24)
        name = "Alexandra Lindstr…" if who == "Alex" and k in ("large", "last") else who
        text(row, name, 41, 7, width - 100, 6, "Mint" if who == "Mina" else "Secondary")
        if who == "Jules":
            icon(row, "MicOff", width - 58, 9, 16, "Muted")
        elif who == "Mina":
            badge = box(row, "LIVE", width - 133, 6, 44, 22, "Coral", 6)
            text(row, "Watch", width - 82, 7, 45, 6, "Mint")
            text(badge, "LIVE", 0, 2, 44, 7, "On coral", align="center")
        if k == "mixed" and who == "Mina":
            link(row, "hover", "mouseEnter")
            link(row, "hover")
        if hot:
            tooltip(f, who, 66 + width + 10, 60 + y + 17, k)
            link(row, "mixed")
            if k == "hover":
                link(row, "mixed", "mouseLeave")
        y += 36
    if k in ("last", "large"):
        return
    y += 4
    if k not in ("afterMove", "musicFirst"):
        channel("music", "Hash", unread=True)
    if k == "rootDone":
        channel("clips", "Hash")
    if k != "groupFirst":
        game_night()
    if k in ("afterMove", "weekend"):
        heading("Weekend")
        if k == "afterMove":
            channel("music", "Hash", unread=True)
    if k == "mixed":
        link(f, "context", "F10")
        link(f, "focus", "Tab")
    if k in ("collapsed", "afterMove", "weekend", "musicFirst", "groupFirst"):
        link(f, "mixed", "Escape")


def tooltip(f, who, x, cy, k):
    long = who == "Alex"
    w = min(274, f["width"] - x - 12)
    h = 100
    bottom = named(f, "Account and voice")["transform"][5] - 8
    y = max(10, min(cy - h / 2, bottom - h))
    if not compact and not long:
        y = min(y, 96)
    box(f, "Card shadow", x + 1, y + 4, w, h, "030509", 13)["opacity"] = 0.24
    p = box(f, "Profile card", x, y, w, h, "Raised", 12, "Edge")
    avatar(p, who, 14, 14, 34)
    box(p, "Presence", 38, 38, 11, 11, "Mint", 6, "Raised")
    text(p, "Alexandra Lindström" if long else "Mina", 60, 12, w - 68)
    text(p, "@alex" if long else "@mina", 60, 32, w - 68, 6, "Secondary")
    box(p, "Divider", 14, 60, w - 28, 1, "Edge")
    text(p, "Admin · Online" if long else "Moderator · Online", 14, 69, w - 28, 6, "Secondary")
    link(f, "mixed", "Escape")
    link(p, "mixed")


def overlay_menu(f, k):
    ctx = k == "context"
    manager = k == "menu"
    base = "empty" if k == "creator" else "mixed"
    link(box(f, "Dismiss menu", 0, 0, W, H), base)
    link(f, base, "Escape")
    if ctx:
        target = named(named(f, "Scrollable channels"), "Backstage")
        y = min(
            named(f, "Account and voice")["transform"][5] - 96, 60 + target["transform"][5] - 18
        )
        x = 299
        pop = box(f, "Backstage context menu", x, y, 203, 84, "Raised", 12, "Edge")
        text(pop, "Backstage", 16, 9, 170, 6, "Muted")
        control = box(pop, "Room settings", 7, 36, 189, 40, "Hover", 8, "Focus")
        icon(control, "SlidersHorizontal", 11, 11)
        text(control, "Room settings", 40, 10, 142)
        link(control, "contextSettings")
        link(f, "contextSettings", "Enter")
        return
    choices = [
        ("Rename…", None),
        ("Default profile…", None),
        ("Server details", None),
        ("Create channel", "root" if manager else "first"),
    ]
    if manager:
        choices.append(("Manage channels", "manage"))
    choices.append(("Disconnect from server", None))
    pop = box(f, "Server menu", 76, 55, 238, 52 + len(choices) * 38, "Raised", 12, "Edge")
    y = 9
    for label, dest in choices:
        if label in ("Create channel", "Disconnect from server"):
            box(pop, "Divider", 12, y + 7, 214, 1, "Edge")
            y += 16
        row = box(pop, label, 8, y, 222, 38, "Hover" if label == "Create channel" else None, 7)
        text(row, label, 12, 9, 204, 5, "Alert" if label.startswith("Disconnect") else "Ink")
        link(row, dest)
        y += 38
    link(f, "root" if manager else "first", "Enter")


def header(f, k):
    h = named(f, "Conversation header")
    for el in children(h):
        if el["name"] == "Channels":
            link(el, "mixed")
        if el["name"] in ("Search", "Members", "Join voice"):
            el["transform"][4] -= 44
    a = box(
        h,
        "Room settings",
        h["width"] - 50,
        11,
        38,
        38,
        "Hover" if k == "header" else None,
        9,
        "Focus" if k == "header" else None,
    )
    icon(a, "SlidersHorizontal", 9, 9, 20)
    if k not in ("rootDone", "childDone", "firstDone"):
        link(a, "roomSettings" if k in ("room", "roomSettings") else "textSettings")
    if k == "header":
        pop = box(f, "Settings tooltip", W - 147, 55, 134, 35, "Raised", 8, "Edge")
        text(pop, "Room settings", 8, 7, 118, 6, "Ink", align="center")
        link(f, "textSettings", "Enter")
    if not compact and k == "mixed":
        link(a, "header", "mouseEnter")


def room_dialog(f, k):
    in_chat = k == "textSettings"
    back = (
        ("reading" if compact else "mixed")
        if in_chat
        else "room"
        if k == "roomSettings"
        else "mixed"
    )
    scrim(f, back)
    modal = clone(f, 12116 if in_chat else 12033)
    place(modal, (W - modal["width"]) / 2, (H - modal["height"]) / 2)
    for t in walk(modal):
        if t.get("characters"):
            val = t["characters"]
            if val.startswith("Green Room") or " · Night Shift" in val:
                rename(
                    t,
                    ("general" if in_chat else "Backstage")
                    + (" · Night Shift" if " · " in val else ""),
                )
            elif in_chat and val.lower().lstrip("#") in (
                "general",
                "lobby",
                "music",
                "announcements",
            ):
                rename(t, "general")
        if t["name"] in ("Close room settings", "Cancel", "Close"):
            link(t, back)


def design(sec, k):
    settings = k in ("room", "roomSettings", "header", "reading", "textSettings")
    first_link = len(links)
    if k in ("empty", "creator", "first", "firstName"):
        src = (227797, 282002)
    elif k in ("room", "roomSettings"):
        src = (238680, 240424)
    elif settings and compact:
        src = (238346, 240277)
    elif k == "firstDone":
        src = (227506, 229852)
    else:
        src = (238346, 282632)
    f = clone(sec, src[compact])
    if k in ("empty", "creator", "first", "firstName"):
        for label in ("Open #general", "Green Room chat"):
            shortcut = named(f, label)
            node(shortcut["parent"])["children"].remove(shortcut["id"])
            remove(shortcut)
    if k in ("room", "roomSettings"):
        for t in walk(named(f, "Composer")):
            if "Green Room" in t.get("characters", ""):
                rename(t, t["characters"].replace("Green Room", "Backstage"))
    if k == "large":
        f.update(width=608, height=480)
        rail = named(f, "Server rail and channels")
        rail.update(height=480)
        named(f, "Account and voice")["transform"][5] = 311
        named(f, "Scrollable channels")["height"] = 243
    if k in ("rootDone", "childDone", "firstDone"):
        conversation = named(f, "Conversation")
        for c in children(conversation):
            if c["name"] not in ("Conversation header", "Composer"):
                conversation["children"].remove(c["id"])
                remove(c)
        if k != "firstDone":
            rename(next(t for t in walk(conversation) if t.get("characters") == "general"), "clips")
        for t in walk(named(conversation, "Composer")):
            if "general" in t.get("characters", "") and k != "firstDone":
                rename(t, t["characters"].replace("general", "clips"))
        link(f, "mixed" if k != "firstDone" else "empty", "Escape")
    if k not in ("empty", "creator", "first", "firstName", "ordinary", "plain"):
        header(f, k)
    if not compact or not settings:
        channel_list(f, MANAGER_BACK.get(k, k))
        if compact and k not in (
            "empty",
            "creator",
            "first",
            "firstName",
            "firstDone",
            "rootDone",
            "childDone",
            "ordinary",
            "plain",
        ):
            link(named(f, "Dismiss Channels"), "reading")
            link(named(f, "Close Channels"), "reading")
    if k in ("menu", "creator", "context"):
        overlay_menu(f, k)
    if k in ("textSettings", "contextSettings", "roomSettings"):
        room_dialog(f, k)
    if k in ("root", "rootName", "child", "childName", "first", "firstName"):
        creation(f, k)
    if k in MANAGER_BACK:
        # Keep the list in sync behind the modal, without active shortcuts.
        del links[first_link:]
        manager(f, k)
    if k == "light":
        light_theme(f)
    if k == "large":
        f.update(width=W, height=H)
        for c in children(f):
            c["transform"] = [v * 1.25 for v in c.get("transform", [1, 0, 0, 1, 0, 0])]
    return f


def field(p, label, value, x, y, w, target=None, focus=False, dropdown=False, height=40):
    text(p, label, x, y, w, 5, "Secondary")
    control = box(
        p, label + " input", x, y + 25, w, height, "Canvas", 8, "Focus" if focus else "Edge"
    )
    if value:
        text(control, value, 12, 10, w - 40)
    if dropdown:
        icon(control, "ChevronDown", w - 30, 11)
    link(control, target)
    return control


def creation(f, k):
    parent = k.startswith("child")
    first = k.startswith("first")
    filled = k.endswith("Name")
    back = "empty" if first else "mixed"
    dest = k[:-4] + "Done" if filled else k + "Name"
    scrim(f, back)
    p = box(f, "Create channel", (W - 438) / 2, (H - 420) / 2, 438, 420, "Panel", 16, "Edge")
    text(p, "Create channel", 22, 19, 364, 2)
    text(p, "In Game night" if parent else "In Night Shift", 22, 56, 372, 5, "Secondary")
    field(p, "Name", ("general" if first else "clips") if filled else "", 22, 95, 394, dest, True)
    for j, (label, choices) in enumerate(
        [("Type", ["Text", "Voice"]), ("Access", ["Open", "Invite only"])]
    ):
        top = 177 + j * 77
        text(p, label, 22, top, 300, 5, "Secondary")
        for index, choice in enumerate(choices):
            x = 22 + index * 202
            b = box(
                p,
                choice,
                x,
                top + 25,
                192,
                40,
                "Raised" if index else "Voice tint",
                8,
                "Edge" if index else "Mint",
            )
            if j == 0:
                icon(
                    b,
                    "Hash" if not index else "Volume2",
                    14,
                    11,
                    18,
                    "Secondary" if index else "Mint",
                )
            text(b, choice, 42 if not j else 15, 10, 132, 5, "Secondary" if index else "Mint")
            if not index:
                icon(b, "Check", 159, 11, 18, "Mint")
    box(p, "Divider", 0, 343, 438, 1, "Edge")
    button(p, "Cancel", 217, 362, 91, back)
    button(p, "Create", 319, 362, 97, dest if filled else None, True)
    if filled:
        link(f, dest, "Enter")


MANAGER_BACK = dict.fromkeys(
    ("manage", "newCategory", "categoryName", "dragMusic", "dragGroup"), "mixed"
)
MANAGER_BACK.update(
    created="weekend",
    returned="weekend",
    move="weekend",
    chosen="weekend",
    dragInto="weekend",
    moved="afterMove",
    dragOut="afterMove",
    reordered="musicFirst",
    regrouped="groupFirst",
)

# Source state, handle, target, insert vs. contain, result. Both sizes use the same routes.
DROPS = {
    "dragMusic": ("manage", "music", "general", "before", "reordered"),
    "dragGroup": ("manage", "Game night", "Green Room", "before", "regrouped"),
    "dragInto": ("created", "music", "Weekend", "into", "moved"),
    "dragOut": ("moved", "music", "Game night", "before", "returned"),
}


def manager(f, k):
    move = k in ("move", "chosen")
    new = k in ("newCategory", "categoryName")
    back = MANAGER_BACK[k]
    drag = DROPS.get(k)
    status = {
        "created": "Category created.",
        "returned": "Channel moved.",
        "moved": "Channel moved.",
        "reordered": "Channel moved.",
        "regrouped": "Category moved.",
    }.get(k)
    if drag:
        cancel, source, target, action, result = drag
        status = f"Move {source} {action} {target}  ·  Esc to cancel"
    scrim(f, cancel if drag else "created" if move else "manage" if new else back)
    w, h = (728, 568) if compact else (876, 708)
    p = box(f, "Manage channels", (W - w) / 2, (H - h) / 2, w, h, "Panel", 16, "Edge")
    text(p, "Manage channels", 24, 24, w - 150, 2)
    button(p, "Close", w - 103, 20, 79, cancel if drag else back)
    intro = "Only channels visible to your account are listed."
    if not (new or move):
        intro = "Drag a handle or choose Move. Only channels you can see are listed."
    text(p, status or intro, 24, 68, w - 48, 5, "Mint" if status else "Secondary")
    for x, sz, label in [
        (24, 135, "New channel"),
        (170, 142, "New category"),
        (323, 92, "Refresh"),
    ]:
        b = button(
            p, label, x, 109, sz, "newCategory" if x == 170 and k == "manage" else None, x == 24
        )
        if move or new or drag:
            b["opacity"] = 0.48
    if new or move:
        content = box(p, "Editor", 24, 170, w - 48, 340 if new else 282, "Canvas", 12, "Edge")
        text(content, "New category" if new else "Move music", 20, 19, w - 96, 3)
        col = (w - 104) / 2
        if new:
            ready = k == "categoryName"
            field(content, "Name", "Weekend" if ready else "", 20, 64, col, "categoryName", True)
            field(content, "Type", "Category", 36 + col, 64, col, dropdown=True)
            field(content, "Topic", "", 20, 151, w - 88, height=68)
            label, confirm, back = (
                "Create category",
                "created" if ready else "categoryName",
                "manage",
            )
        else:
            chosen = k == "chosen"
            field(
                content,
                "Category",
                "Weekend" if chosen else "Root (no category)",
                20,
                64,
                col,
                "chosen",
                True,
                True,
            )
            field(content, "Position", "1" if chosen else "3", 36 + col, 64, col)
            text(
                content,
                "1 is first. Hidden channels also count.",
                36 + col,
                140,
                col,
                6,
                "Muted",
                2,
            )
            label, confirm, back = "Move channel", "moved" if chosen else "chosen", "created"
        y = content["height"] - 58
        button(content, label, 20, y, 155, confirm, True)
        button(content, "Cancel", 185, y, 96, back)
        link(f, confirm, "Enter")
        return
    roots = ["general", "Green Room", "music", "Game night"]
    groups = {"Game night": ["maps", "Backstage", "screenshots"]}
    if back in ("weekend", "afterMove"):
        roots.append("Weekend")
        groups["Weekend"] = []
    if back == "afterMove":
        roots.remove("music")
        groups["Weekend"].append("music")
    if back == "musicFirst":
        roots.insert(0, roots.pop(2))
    if back == "groupFirst":
        roots.insert(1, roots.pop(3))

    # Keep each category and its children together. The child indent and drop
    # line start at the same x so the destination level is clear.
    rows = []
    for pos, name in enumerate(roots, 1):
        rows.append((name, None, pos))
        for index, child in enumerate(groups.get(name, []), 1):
            rows.append((child, name, index))
    start, step = (170, 44) if compact else (182, 59)
    type_x, pos_x = (260, 368) if compact else (332, 465)
    for label, x in [("Channel", 68), ("Type", type_x), ("Position", pos_x), ("Actions", w - 248)]:
        text(p, label, x, start, 128, 6, "Muted")

    for j, (name, parent, position) in enumerate(rows):
        y = start + 28 + j * step
        assert y + step <= h - 14
        kind = (
            "Category"
            if name in groups
            else "Voice"
            if name in ("Green Room", "Backstage")
            else "Text"
        )
        into = drag and name == target and action == "into"
        before = drag and name == target and action == "before"
        moving = drag and source in (name, parent)
        indent = 24 if parent else 0
        row = box(
            p,
            "Row · " + name,
            24,
            y,
            w - 48,
            step,
            "Voice tint" if into else "Hover" if moving else None,
            8,
            "Mint" if into else None,
        )
        if moving:
            row["opacity"] = 0.52
        if not (into or moving or before):
            box(row, "Row divider", indent, 0, w - 48 - indent, 1, "Edge")
        handle = box(row, "Drag " + name, indent, step / 2 - 18, 36, 36)
        for x in (14, 20):
            for top in (11, 17, 23):
                box(handle, "Grip", x, top, 3, 3, "Mint" if into else "Muted", 1.5)
        for state, (origin, subject, *_) in DROPS.items():
            if origin == k and subject == name:
                link(handle, state, "onDrag")
                link(handle, state)
        middle = step / 2 - 10
        text(
            row,
            name,
            44 + indent,
            middle if compact else 9,
            type_x - 84 - indent,
            5,
            "Mint" if into else "Ink",
        )
        if not compact:
            text(row, parent or "Root", 44 + indent, 31, 170, 7, "Muted")
        text(row, kind, type_x - 24, middle, 98, 5, "Secondary")
        text(row, str(position), pos_x - 24, middle, 40)
        for label, x, size in [
            ("Edit", w - 248, 60),
            ("Move", w - 180, 68),
            ("Delete", w - 104, 80),
        ]:
            route = (
                "move"
                if name == "music" and k in ("created", "returned") and label == "Move"
                else None
            )
            b = button(row, label, x - 24, step / 2 - 17, size, route, height=34)
            if drag:
                b["opacity"] = 0.45
        if before:
            box(p, "Insert before " + name, 28 + indent, y - 1, w - 52 - indent, 3, "Mint", 1.5)
            box(p, "Insertion point", 23 + indent, y - 4, 9, 9, "Mint", 4.5)
        if into or before:
            drop = box(
                p,
                "Drop " + source + " " + action + " " + target,
                24,
                y if into else y - 14,
                w - 48,
                step if into else 38,
            )
            link(drop, result)
            link(f, result, "Enter")


section(
    "Chat and voice · Channel list · #168, #170, #180",
    [
        ("mixed", "Channels · Mixed order"),
        ("collapsed", "Channels · Collapsed"),
        ("plain", "Channels · No categories"),
        ("menu", "Channels · Server menu"),
        ("root", "Channels · Create at top level"),
        ("rootName", "Channels · Top level named"),
        ("rootDone", "Channels · Top level created"),
        ("child", "Channels · Create in Game night"),
        ("childName", "Channels · Game night named"),
        ("childDone", "Channels · Game night created"),
        ("ordinary", "Channels · Member"),
        ("empty", "Channels · Empty server"),
        ("creator", "Channels · Creator menu"),
        ("first", "Channels · First channel"),
        ("firstName", "Channels · First named"),
        ("firstDone", "Channels · First created"),
    ],
    design,
    {"mixed", "empty", "ordinary", "plain"},
)

section(
    "Chat and voice · Room settings access · #168",
    [
        ("reading", "Settings access · Text chat"),
        ("header", "Settings access · Keyboard focus"),
        ("textSettings", "Settings access · General"),
        ("room", "Settings access · Reading Backstage"),
        ("roomSettings", "Settings access · Backstage from header"),
        ("context", "Settings access · Context menu"),
        ("contextSettings", "Settings access · Backstage from menu"),
    ],
    design,
    {"context", "header", "room"},
)

section(
    "Chat and voice · Participant cards · #176",
    [
        ("hover", "Participant · Hover"),
        ("focus", "Participant · Keyboard focus"),
        ("light", "Participant · Light"),
        ("last", "Participant · Last visible row"),
        ("large", "Participant · 125% at 760 × 600"),
    ],
    design,
    {"hover", "last", "large"},
)

section(
    "Server administration · Organize channels · #180",
    [
        ("manage", "Organize · Manage channels"),
        ("newCategory", "Organize · New category"),
        ("categoryName", "Organize · Category named"),
        ("created", "Organize · Weekend created"),
        ("dragInto", "Organize · Drop into Weekend"),
        ("moved", "Organize · Moved"),
        ("afterMove", "Organize · Music in Weekend"),
        ("dragOut", "Organize · Drop at top level"),
        ("returned", "Organize · Returned to top level"),
        ("weekend", "Organize · Empty Weekend"),
        ("dragMusic", "Organize · Drop before general"),
        ("reordered", "Organize · Music first"),
        ("musicFirst", "Organize · Reordered channels"),
        ("dragGroup", "Organize · Move Game night"),
        ("regrouped", "Organize · Category moved"),
        ("groupFirst", "Organize · Reordered categories"),
        ("move", "Organize · Move music"),
        ("chosen", "Organize · Weekend selected"),
    ],
    design,
    {"manage", "created", "move"},
)


plans = [
    (
        "#187",
        "Review an invitation",
        "browser",
        "manual",
        [
            (
                "One review",
                "Open Sideband or paste a complete invitation. Show the host and both ports, keep the code private and remind guests to check who sent it.",
            ),
            (
                "Join server",
                "Join server checks the server’s identity before opening profile setup. A manual address still uses Find server. The visible button and accessible name agree.",
            ),
            (
                "Explicit membership",
                "A matching private invitation shows Matches your invitation. A trusted public domain shows Verified domain. Only Join with profile submits the code. Cancel before that to leave it unused.",
            ),
            (
                "Try it",
                "Choose Open Sideband or Copy invitation, then the paste field. Select Join server, the profile name field and Join with profile. The manual address and private invitation have their own starting frames.",
            ),
        ],
    ),
    (
        "#168",
        "Manage another room",
        "mixed",
        "context",
        [
            (
                "Room header",
                "For members with permission, show Room settings after Search and Members. A narrow header uses an icon with a tooltip. Keep the current call and the draft intact.",
            ),
            (
                "Channel menu",
                "Right-click the row or press Shift+F10. Manage that room without selecting it or switching voice. Recheck access on open and save. Escape closes the menu and returns focus to its row.",
            ),
            (
                "Navigation",
                "One click on an unjoined room still opens chat. On desktop only, a double-click joins. Neither settings action joins. Closing returns to the invoking control or a visible fallback.",
            ),
            (
                "Try it",
                "Select Backstage once and use the sliders in the header. For right-click, start at Context menu or press F10 in Mixed order. Both routes keep Green Room connected.",
            ),
        ],
    ),
    (
        "#170   /   #180",
        "Create and organize channels",
        "mixed",
        "empty",
        [
            (
                "Permission",
                "Create channels or Manage channels gives access to Create channel in the server menu. The plus on a category targets that category. Only managers get Manage channels and New category.",
            ),
            (
                "One list",
                "Show visible channels in server order. Keep named categories collapsible, with participants under their room. Type icons, accessible names and unread counts survive moves and reconnects.",
            ),
            (
                "Create",
                "Select Night Shift and Create channel, or the plus on Game night. Select Name to fill an example and Create to finish. The empty server shows a creator without management rights.",
            ),
            (
                "Organize",
                "From Manage channels choose New category, Name and Create category. Drag music into Weekend or choose Move for an exact position. See Drag channels and categories.",
            ),
        ],
    ),
    (
        "#180",
        "Drag channels and categories",
        "manage",
        "created",
        [
            (
                "Manage channels",
                "Drag the handle beside a channel or category. Keep Move for keyboard use and exact positions. The Channels sidebar stays unchanged, including dragging participants.",
            ),
            (
                "Choose a destination",
                "A line marks the new position. Drop on a highlighted category to move inside it. Move a category at the top level with all its channels. Scroll near the edges for longer lists.",
            ),
            (
                "Drop or cancel",
                "Drop once to save. Escape cancels the drag and keeps the dialog open. Ignore unchanged or invalid drops. On failure show the server order and the error. Keep chat and voice active.",
            ),
            (
                "Try it",
                "Drag music or Game night by its handle. Select the line to simulate release. After creating Weekend, drag music onto it and back out. Close to check Channels.",
            ),
        ],
    ),
    (
        "#176",
        "Inspect a participant",
        "hover",
        "last",
        [
            (
                "Separate the rows",
                "Keep a gap after the room, inset the participant rows and keep all click targets still. Preserve presence, voice state, Watch, drag and member actions.",
            ),
            (
                "Show identity",
                "Hover or focus a member to see the same name, handle, role, status and optional activity. Keep the focus ring visible. The card provides context and never takes focus.",
            ),
            (
                "Stay in view",
                "Leave space beside the row, shift up near the bottom and use the opposite side if needed. Keep the full name readable. Avoid the dock, screen shares and panel edges.",
            ),
            (
                "Try it",
                "Hover Mina in Mixed order. Tab simulates keyboard focus. Compare Light, Last visible row and 125% at 760 × 600. Escape dismisses the sample card.",
            ),
        ],
    ),
]

sec = place(clone(page, 227366, True), 0, yy)
sec.update(
    name="→ Interaction plan · Invitations and Channels · #187, #168, #170, #176, #180",
    width=2560,
    height=2340,
)
sections.append(sec)
for i, (issues, title, first, alternate, rows) in enumerate(plans):
    frame = box(sec, title, 52 + i % 2 * 1256, 66 + i // 2 * 765, 1190, 697, "Panel", 16, "Edge")
    page["flows"].append({"name": title, "start": frame["id"], "description": "Interaction plan"})
    text(frame, issues, 38, 28, 1110, 5, "Mint")
    text(frame, title, 38, 64, 1110, 1)
    for j, (label, body) in enumerate(rows):
        y = 134 + 110 * j
        box(frame, "Divider", 38, y, 1114, 1, "Edge")
        text(frame, label, 38, y + 20, 229, 3)
        text(frame, body, 286, y + 20, 862, 4, "Secondary", 3)
    for j, (compact, dest) in enumerate([(False, first), (True, first), (True, alternate)]):
        button(
            frame,
            ["Try desktop", "Try compact", frames[True, dest]["name"].split(" · ")[1]][j],
            38 + j * 213,
            610,
            197,
            dest,
            not j,
        )

ids = {i["id"] for i in walk(page)}
assert len(ids) == len(list(walk(page)))
assert all(node(e["start"])["parent"] in page["children"] for e in page["flows"])
for part, target, trigger in links:
    assert target in frames, target
    assert part["id"] in ids
    existing = part.setdefault("interactions", [])
    assert not any(entry["trigger"] == trigger for entry in existing), (
        part["name"],
        target,
        trigger,
    )
    existing.append(
        {
            "trigger": trigger,
            "actions": [{"type": "navigate", "dest": frames[target]["id"]}],
            "transition": {"type": "instant"},
            "duration_ms": 300,
            "easing": "easeOut",
        }
    )
for part in walk(page):
    assert all(c["parent"] == part["id"] for c in children(part))
    assert all(a["dest"] in ids for e in part.get("interactions", []) for a in e["actions"])
for mobile in (False, True):
    for path in (
        "browser web verified webReady welcome",
        "browser paste web paste",
        "direct matched directReady welcome",
        "manual address manual",
        "mixed menu root rootName rootDone",
        "mixed child childName childDone",
        "empty creator first firstName firstDone",
        "mixed room roomSettings room",
        "mixed context contextSettings mixed",
        "header textSettings",
        "mixed hover mixed",
        "mixed collapsed mixed",
        "mixed menu manage newCategory categoryName created move chosen moved afterMove",
        "manage dragMusic manage dragMusic reordered musicFirst",
        "manage dragGroup manage dragGroup regrouped groupFirst",
        "created dragInto created dragInto moved dragOut moved dragOut returned weekend",
        "created dragInto moved afterMove",
    ):
        steps = path.split()
        for a, b in itertools.pairwise(steps):
            dest = frames[mobile, b]["id"]
            assert any(
                dest == action["dest"]
                for it in walk(frames[mobile, a])
                for e in it.get("interactions", [])
                for action in e["actions"]
            ), (mobile, a, b)
assert len({f["name"] for sec in sections for f in children(sec)}) == sum(
    len(children(s)) for s in sections
)

# Preserve the reviewed frame IDs, including cross-page routes to and from
# Manage channels. Retain unrelated and historical flows on each themed page.
pages = {node(i)["name"]: node(i) for i in doc["pages"]}
for sec in sections:
    theme, title = sec["name"].removeprefix("→ ").split(" · ", 1)
    destination = pages[theme]
    bottom = max(c["transform"][5] + c["height"] for c in children(destination))
    sec.update(name=title, parent=destination["id"])
    place(sec, 0, bottom + 200)
    destination["children"].append(sec["id"])
for theme in ("Join a server", "Chat and voice", "Server administration", "Interaction plan"):
    destination = pages[theme]
    starts = [
        dict(flow, description=flow["description"].removeprefix("→ "))
        for flow in page["flows"]
        if node(flow["start"])["parent"] in destination["children"]
    ]
    assert starts
    destination["flows"] = starts + destination.get("flows", [])
doc["pages"].remove(page["id"])
del nodes[str(page["id"])]
doc["current_page"] = pages["Chat and voice"]["id"]


def refresh_entry_points():
    # Existing links to the shared invitation review must use the same wording.
    for section in children(pages["Join a server"]):
        for frame in children(section):
            if any("Find server checks" in t.get("characters", "") for t in walk(frame)):
                review_invitation(frame)
    for key in (204182, 227315):
        item = node(key)
        rename(item, item["characters"].replace("Find server", "Join server"))
    # Retain the earlier creation and delegation flows as decision history.
    for flow in pages["Chat and voice"]["flows"]:
        if flow["start"] in {9646, 10130, 11818, 11880}:
            flow["name"] = "Archive · " + flow["name"]


refresh_entry_points()
result = BytesIO()
with zipfile.ZipFile(result, "w") as target:
    for entry, data in entries:
        if entry.filename == "document.json":
            data = json.dumps(doc, separators=(",", ":"), ensure_ascii=False).encode()
        target.writestr(entry, data)
assert zipfile.ZipFile(result).testzip() is None
assert sha256(FILE.read_bytes()).digest() == digest, "Workspace changed during replay"
FILE.write_bytes(result.getvalue())

lines = [
    "# Invitations and Channels",
    "",
    "Open the [Sideband workspace](../Sideband%20workspace.figcraft). Start at **Join a server → Invitation · Browser**, **Chat and voice → Channels · Mixed order** or **Server administration → Organize · Manage channels**. Each has desktop and compact versions. The five boards are on **Interaction plan**.",
    "",
    "## Walkthroughs",
    "",
]
for _, title, _, _, rows in plans:
    lines.extend(["### " + title, ""] + [body + "\n" for _, body in rows])
lines.extend(
    [
        "## Prototype scope",
        "",
        "In Manage channels, drag or select a six-dot handle to preview a destination. Select the line or highlighted category, or press Enter, to simulate dropping. Escape cancels. FigCraft illustrates fixed examples. In the app, releasing the pointer completes the move in one gesture.",
        "",
        "The frames simulate typing, checking an identity, opening another application, category selection, scrolling and saving. No request is made. Only the illustrated actions are wired. The context menu example uses F10 in place of a secondary click or Shift+F10. The real shortcut remains Shift+F10.",
        "",
        "The Windows Brave handoff investigation is tracked separately in [the invitation bug](https://github.com/tommyri/sideband/issues/186).",
        "",
        "## Frame index",
        "",
    ]
)
for sec in sections:
    lines.extend(
        ["### " + node(sec["parent"])["name"] + " → " + sec["name"], ""]
        + ["- " + f["name"] for f in children(sec)]
        + [""]
    )
lines.extend(
    [
        "## Replay",
        "",
        "Run `python3 -B docs/design/replay/invitations-channels.py` from the repository root on the workspace at 7965bc2. The script recreates the approved draft, checks its routes and moves the sections to their themed pages.",
        "",
    ]
)
Path(__file__).with_suffix(".md").write_text("\n".join(lines))
print(len(frames), "screens,", len(plans), "plans,", len(links), "links,", len(ids), "draft nodes")
