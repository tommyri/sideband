"""Promote the approved fields and spacing designs on the single Sideband workspace at beca5e4."""

import json
import zipfile
from copy import deepcopy
from hashlib import sha256
from io import BytesIO
from pathlib import Path

from display_settings import LIGHT, rgb

HERE = Path(__file__).resolve().parent
FILE = HERE.parent / "Sideband workspace.figcraft"
TITLE = "Drafts · Fields and spacing (#173, #179)"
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


for root in doc["pages"][:]:
    if node(root)["name"] == TITLE:
        assert root == doc["pages"][-1] and children(node(root))[0]["name"].endswith("#173, #179")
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


page = clone(None, 1964, True)
page.update(name=TITLE, flows=[])
doc["pages"].append(page["id"])
doc["current_page"] = page["id"]


def light_theme(f):
    tokens = {ref: name for name, (ref, _) in colors.items()}
    for it in walk(f):
        for attr in ("fill", "stroke"):
            token = tokens.get(it.get("bound", {}).get(attr))
            if token in LIGHT:
                paint(it, LIGHT[token], attr)


# The reference sizes are logical pixels. At 125% the 608 × 480 viewport
# is drawn inside a 760 × 600 presentation frame.
sizes = {"desktop": (1440, 900, 1), "compact": (760, 600, 1), "125%": (608, 480, 1.25)}
frames, links = {}, []
sections = []
top = 0


def section(title, height):
    global top
    sec = place(clone(page, 227366, True), 0, top)
    sec.update(name="→ " + title, width=3200, height=height)
    sections.append(sec)
    top += height + 128
    return sec


def register(sec, key, title, x, y, w, h, flow=True):
    f = box(sec, title, x, y, w, h, "Canvas")
    assert key not in frames
    frames[key] = f
    if flow:
        page["flows"].append({"name": title, "start": f["id"], "description": sec["name"]})
    return f


def wire(it, dest, key=None):
    if dest:
        links.append((it, dest, {"type": "keyPress", "key": key} if key else {"type": "onClick"}))
    return it


def icon(p, key, x, y, size):
    i = clone(p, key)
    return place(i, x, y, size / i["width"])


def line(p, x, y, w):
    return box(p, "Divider", x, y, w, 1, "Edge")


def focus(p, x, y, w, h):
    return box(p, "Keyboard focus", x - 4, y - 4, w + 8, h + 8, None, 11, "Focus")


def button(p, title, x, y, w, dest=None, main=False, h=36, active=False, disabled=False):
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
    text(btn, title, 1, h / 2 - 10, w - 2, 5, "On coral" if main else "Ink", align="center")
    if disabled:
        btn["opacity"] = 0.5
    return wire(btn, dest)


def field(p, label, value, x, y, w, h=40, select=False, state="", target=None):
    text(p, label, x, y, w, 5, "Secondary")
    ctrl = box(p, label, x, y + 24, w, h, "Canvas", 8, "Alert" if state == "error" else "Edge")
    text(
        ctrl,
        value,
        x=10,
        y=h / 2 - 10,
        w=w - (40 if select else 20),
        style=5,
        color="Muted" if state == "empty" else "Ink",
    )
    if select:
        icon(ctrl, 227540, w - 26, h / 2 - 8, 16)
    if state == "focus":
        wire(focus(p, x, y + 24, w, h), target)
    return wire(ctrl, target)


def check(p, label, x, y, w):
    box(p, "Checkbox", x, y + 2, 16, 16, "Canvas", 4, "Muted")
    text(p, label, x + 24, y, w - 24, 5)


def shade(p):
    box(p, "Backdrop", 0, 0, p["width"], p["height"], "05080c")["opacity"] = 0.68


def dialog(p, title, w, h, close="home", bg="Panel"):
    shade(p)
    m = box(p, title, (p["width"] - w) / 2, (p["height"] - h) / 2, w, h, bg, 12, "Edge")
    text(m, title, 24, 25, w - 146, 2)
    button(m, "Close", w - 102, 22, 78, close)
    return m


def example(sec, key, title, row, mode, flow=True, backdrop=True):
    W, H, z = sizes[mode]
    x = {"desktop": 40, "compact": 1540, "125%": 2360}[mode]
    f = register(sec, (key, mode), title + " · " + mode, x, 72 + row * 986, W * z, H * z, flow)
    panel = place(box(f, "Window", 0, 0, W, H, "Canvas"), 0, 0, z)
    if backdrop:
        base = clone(panel, 290041 if mode == "desktop" else 296364)
        place(base, 0, 0)
    return f, panel


routes = [
    ("invite", "Invite a friend"),
    ("move", "Move channel"),
    ("search", "Search filters"),
    ("server", "Server settings"),
    ("moderate", "Member search"),
    ("roles", "Roles and permissions"),
    ("welcome", "Welcome and emoji"),
    ("audio", "Audio"),
    ("alerts", "Notifications"),
    ("profile", "Profile setup"),
]
sec = section("Design system · Fields and spacing · #173, #179", 950)
home = register(sec, "home", "Fields and spacing", 40, 72, 1256, 810)
text(home, "Fields and spacing", 40, 34, 920, 1)
text(
    home,
    "Select a window size to try the controls. Escape returns here.",
    40,
    92,
    1180,
    4,
    "Secondary",
)
text(home, "Walkthroughs", 40, 153, 500, 2)
for j, (key, label) in enumerate(routes):
    y = 205 + j * 54
    text(home, label, 40, y + 7, 209, 5)
    for i, mode in enumerate(sizes):
        button(home, mode.capitalize(), 260 + i * 111, y, 103, (key, mode))
    if j < 9:
        line(home, 40, y + 44, 545)
text(home, "Control sizes", 660, 153, 516, 2)
for i, (label, value, h) in enumerate(
    [
        ("Dense settings", "System default", 36),
        ("Standard forms", "Invite only", 40),
        ("Profile setup", "Night Shift", 42),
    ]
):
    y = 205 + i * 90
    field(home, label, value, 660, y, 314, h, i < 2)
    button(home, ["Test", "Save", "Connect"][i], 982, y + 24, 104, None, i == 2, h)
    text(home, str(h) + " px", 1110, y + 24 + h / 2 - 10, 100, 5, "Mint")
line(home, 660, 482, 550)
text(home, "Spacing", 660, 508, 520, 2)
for i, (label, value) in enumerate(
    [
        ("Label to field", 4),
        ("Related actions", 8),
        ("Related groups", 12),
        ("Separate groups", 16),
        ("Sections", 24),
    ]
):
    y = 568 + i * 36
    text(home, label, 660, y, 225, 5, "Secondary")
    box(home, "Gap", 901, y + 6, value, 8, "Mint", 2)
    text(home, str(value) + " px", 964, y, 100, 5)
text(home, "The 125% examples use a 760 × 600 window.", 40, 754, 1090, 6, "Muted")


def invite(p, mode):
    w = min(920, p["width"] - 40)
    d = dialog(p, "Invite a friend", w, 420)
    text(d, "Night Shift", 24, 65, w - 48, 5, "Mint")
    text(
        d,
        "All server invites · Codes are shown once when created and cannot be recovered later.",
        24,
        93,
        w - 48,
        4,
        "Secondary",
        2,
    )
    a = (w - 48 - 128 - 24) / 2
    field(d, "Maximum uses", "1", 24, 161, a, state="focus")
    field(d, "Expires after", "1 day", 36 + a, 161, a, select=True)
    button(d, "Create invite", w - 152, 185, 128, None, True, 40)
    text(d, "Leave maximum uses blank for unlimited uses.", 24, 233, w - 48, 6, "Muted")
    line(d, 24, 277, w - 48)
    text(d, "Invite history", 24, 308, 320, 3)
    button(d, "Refresh", w - 116, 303, 92)
    text(d, "No invites to display.", 24, 355, w - 48, 4, "Secondary")


def move(p, mode, invalid):
    w = min(p["width"] - 32, 876)
    d = dialog(p, "Manage channels", w, min(600, p["height"] - 32))
    text(d, "Only channels visible to your account are listed.", 24, 68, w - 48, 5, "Secondary")
    for x, label, width in [
        (24, "New channel", 135),
        (167, "New category", 142),
        (317, "Refresh", 92),
    ]:
        button(d, label, x, 104, width, None, x == 24, disabled=True)
    c = box(d, "Move channel", 24, 164, w - 48, 254 if invalid else 218, "Canvas", 12, "Edge")
    text(c, "Move Green Room", 20, 16, w - 90, 3)
    a = (w - 104) / 2
    field(
        c,
        "Category",
        "Root (no category)",
        20,
        58,
        a,
        select=True,
        state="" if invalid else "focus",
    )
    target = ("move" if invalid else "invalid", mode)
    field(
        c,
        "Position",
        "0" if invalid else "2",
        36 + a,
        58,
        a,
        state="error" if invalid else "",
        target=target,
    )
    text(c, "1 is first. Hidden channels also count.", 36 + a, 126, a, 6, "Muted", 2)
    if invalid:
        text(c, "Position must be a positive whole number.", 20, 158, w - 90, 5, "Alert")
    y = 194 if invalid else 162
    button(c, "Move channel", 20, y, 146, target, True)
    button(c, "Cancel", 174, y, 98, "home")


def server(p, mode):
    w = min(920, p["width"] - 40)
    d = dialog(p, "Server settings", w, 440)
    pic = box(d, "Server icon", 24, 79, 64, 64, "Canvas", 10)
    text(pic, "No icon", 0, 22, 64, 6, "Secondary", align="center")
    field(d, "Choose icon", "Choose file     No file chosen", 104, 79, w - 268)
    box(d, "Scroll thumb", w - 10, 124, 4, 95, "Muted", 2)
    button(d, "Remove icon", w - 152, 103, 128, None, False, 40, disabled=True)
    text(
        d,
        "PNG, JPEG or WebP. Up to 2 MiB and 4096 × 4096 pixels. Applied when you save.",
        104,
        147,
        w - 128,
        6,
        "Muted",
        2,
    )
    check(d, "Show logo before people join", 24, 195, w - 48)
    check(d, "Offer profile sync to members", 24, 231, w - 48)
    text(
        d,
        "Members can choose this server to keep an encrypted copy of their profile.",
        48,
        255,
        w - 72,
        6,
        "Secondary",
        2,
    )
    field(d, "Registration", "Invite only", 24, 303, w - 48, select=True)
    text(
        d,
        "New members need a valid invitation. Anyone with an invite can register until it expires or is revoked.",
        24,
        371,
        w - 48,
        6,
        "Muted",
        2,
    )


def search(p, mode, error):
    src = {"desktop": 253202, "compact": 255890, "125%": 288412}[mode]
    for child in children(node(src)):
        frame = clone(p, child["id"])
        if mode == "125%":
            x, y = frame["transform"][4:]
            place(frame, x / 1.25, y / 1.25)
    panel = named(p, "Search words")
    panel = node(panel["parent"])
    wire(named(panel, "Close Search"), "home")
    target = ("search" if error else "dates", mode)
    for c in children(panel):
        if c["type"] != "frame":
            continue
        x, y = c.get("transform", [0] * 6)[4:]
        if c["height"] == 39:
            c["height"] = 40
            place(c, x, y + 1)
            if error and "(UTC)" in c["name"]:
                item = children(c)[0]
                item["characters"] = (
                    "19 Dec 2026" if c["name"].startswith("After") else "18 Dec 2026"
                )
            wire(c, target)
        elif c["name"] == "Search" and c["width"] > 100:
            c["height"] = 40
            place(c, x + 1, 325)
            place(children(c)[0], 0, 10)
            wire(c, target)
    which = named(panel, "Before (UTC)" if error else "Channel")
    focus(panel, *which["transform"][4:], which["width"], 40)
    text(
        panel,
        "After must be earlier than before."
        if error
        else "Newest matches first. Search words are matched together. Dates use UTC.",
        16,
        377,
        panel["width"] - 32,
        6,
        "Alert" if error else "Muted",
        2,
    )


def moderate(p, mode):
    small = mode == "125%"
    w = min(920, p["width"] - 40)
    d = dialog(p, "Members & moderation", w, 440 if small else 516)
    text(
        d,
        "Actions are checked by the server. You cannot moderate yourself or members protected by the role hierarchy. Manage role assignments in Roles and permissions.",
        24,
        74,
        w - 48,
        4,
        "Secondary",
        3,
    )
    y = 162 if small else 138
    for label, x, bw in [("Members", 24, 104), ("Active bans", 136, 114), ("Refresh", 258, 88)]:
        button(d, label, x, y, bw, active=x == 24)
    field(d, "Search members", "Mina", 24, y + 52, w - 154, state="focus")
    button(d, "Search", w - 118, y + 76, 94, h=40)
    text(
        d,
        "Last session activity records authentication/session activity, not an exact last-online time.",
        24,
        y + 124,
        w - 48,
        6,
        "Secondary",
        2,
    )
    slots = [24, 24 + (w - 48) * 0.22, 24 + (w - 48) * 0.43, 24 + (w - 48) * 0.62, w - 108]
    for x, label in zip(slots, ["Member", "Roles", "Joined", "Last session\nactivity", "Actions"]):
        text(d, label, x, y + 176, 91, 7, "Secondary", 2)
    line(d, 24, y + 218, w - 48)
    if not small:
        for x, value in zip(slots, ["Mina\n@mina", "@everyone", "18 Dec 2026", "Unavailable"]):
            text(d, value, x, y + 234, 120, 6, "Ink", 2)
        button(d, "Kick", slots[-1], y + 232, 76)
        button(d, "Ban", slots[-1], y + 276, 76, None, True)
    box(d, "Scroll thumb", w - 10, 24, 4, 120, "Muted", 2)


def roles(p, mode, delete):
    w = min(834, p["width"] - 40)
    d = dialog(p, "Roles and permissions", w, 378 if delete else min(p["height"] - 32, 458))
    for label, x, bw in [
        ("Roles", 24, 72),
        ("Member roles", 104, 128),
        ("Channel overrides", 240, 158),
        ("Refresh", 406, 90),
    ]:
        button(d, label, x, 82, bw, active=x == 24, disabled=delete)
    if delete:
        text(d, "Delete Editor?", 24, 142, w - 48, 3)
        text(
            d,
            "This removes all member assignments and channel overrides for this role.",
            24,
            176,
            w - 48,
            4,
            "Secondary",
            2,
        )
        field(d, "Type the role name to confirm", "", 24, 238, w - 48, state="focus")
        button(d, "Delete role permanently", 24, 318, 206, None, True, disabled=True)
        button(d, "Cancel", 238, 318, 98, ("roles", mode))
        return
    text(
        d,
        "Highest role first. Drag an editable role onto another to place it above that role, or use Move up and Move down. Protected roles are above your authority.",
        24,
        134,
        w - 48,
        4,
        "Secondary",
        3,
    )
    y = 222 if w < 800 else 198
    focus(d, 24, y, 122, 36)
    button(d, "Create role", 24, y, 122, None, True)
    for i, name in enumerate(["Editor", "@everyone"]):
        r = box(d, name, 24, y + 52 + i * 80, w - 48, 68, "Panel", 10, "Edge")
        box(r, "Role color", 14, 28, 12, 12, "Ink", 6)
        text(r, name, 34, 24, 120, 5)
        if w > 680:
            text(r, "Position 1" if i == 0 else "Everyone", 148, 24, 100, 6, "Secondary")
        x = w - 438
        button(r, "Edit " + name, x, 16, 126)
        for step in [0, 1]:
            b = box(
                r,
                "Move down" if step else "Move up",
                x + 134 + 44 * step,
                16,
                36,
                36,
                "Raised",
                8,
                "Edge",
            )
            arrow = icon(b, 227540, 9, 9, 18)
            if not step:
                arrow["transform"] = [-0.75, 0, 0, -0.75, 27, 27]
            b["opacity"] = 0.5 if step or i == 0 else 1
        button(
            r,
            "Delete " + name,
            x + 222,
            16,
            156,
            ("delete", mode) if not i else None,
            disabled=i == 1,
        )


def welcome(p, mode, state):
    small = mode == "125%"
    w = min(824, p["width"] - 40)
    h = min(620, p["height"] - (24 if small else 40))
    shade(p)
    d = box(
        p, "Welcome page", (p["width"] - w) / 2, (p["height"] - h) / 2, w, h, "Panel", 12, "Edge"
    )
    text(d, "Welcome page", 24, 18, w - 100, 2)
    text(d, "Night Shift", 24, 54, 100, 5, "Secondary")
    text(d, "Unpublished changes", 132, 54, 255, 5, "Mint")
    wire(icon(d, 56926, w - 59, 16, 36), "home")
    x = 24
    line(d, x, 127, w - 48)
    for title, bw in zip(
        ["Greeting and cover", "Announcement", "Shortcuts", "Layout"], [158, 144, 106, 84]
    ):
        if x == 24:
            box(d, title, x, 86, bw, 41, "Raised", 8)
            box(d, "Selected", x, 126, bw, 2, "Mint")
        text(d, title, x, 96, bw, 5, "Mint" if x == 24 else "Secondary", align="center")
        x += bw + 8
    a = w - 48
    toolbar_h = 76 if small else 40
    expanded = state in ("expanded", "writing", "expanded-cover")
    writing_h = (216 if small else 240) if expanded else 120
    cover_y = 36 + toolbar_h + writing_h + 16
    viewport = box(d, "Greeting and cover", 24, 136, a, h - (232 if mode == "compact" else 223))
    lower = state in ("cover", "expanded-cover")
    bottom_gap = {"desktop": 12, "compact": 32, "125%": 12}[mode]
    content_h = cover_y + 164 + bottom_gap
    offset = viewport["height"] - content_h if lower else 0
    if state == "writing":
        offset = -(36 + toolbar_h)
    body = box(viewport, "Form", 0, offset, a, content_h)
    text(body, "Greeting", 0, 6, 160, 5)
    text(body, "Markdown", a - 216, 6, 120, 5, "Muted", align="right")
    action = "Collapse" if expanded else "Expand"
    toggle = button(body, action, a - 84, 0, 84, h=32)
    entry = box(body, "Greeting editor", 0, 36, a, toolbar_h + writing_h, "Canvas", 8, "Edge")
    bar = box(entry, "Formatting", 1, 1, a - 2, toolbar_h, "Raised")
    for item in children(node(56948)):
        x, y = item["transform"][4:]
        if small and x == 369:
            continue
        cloned = clone(bar, item["id"])
        if small and x > 369:
            place(cloned, x - 372, y + 36)
        if cloned["name"] == "Emoji" and state == "welcome":
            wire(cloned, ("emoji", mode))
    line(entry, 1, bar["height"] + 1, a - 2)
    msg = "Hey **{{username}}**, welcome to {{server_name}}!\n\nWe meet in Green Room on Fridays. Bring a rough mix or just listen in."
    if state == "inserted":
        msg += " 😀"
    text(entry, msg, 12, toolbar_h + 9, a - 24, 6, "Ink", 5)
    grip = box(entry, "Resize greeting vertically", a - 26, entry["height"] - 26, 24, 24)
    for row in range(3):
        for col in range(3 - row):
            box(grip, "Grip dot", 18 - 4 * col, 18 - 4 * row, 2, 2, "Secondary", 1)
    if state in ("welcome", "expanded", "writing", "expanded-cover", "cover"):
        target = ("welcome" if expanded else "expanded", mode)
        wire(toggle, target)
        drag_target = ("writing", mode) if small and not expanded else target
        links.append((grip, drag_target, {"type": "onDrag"}))
        wire(grip, drag_target)
    text(body, "Cover image", 0, cover_y, a, 5)
    icon(body, 56997, 0, cover_y + 24, 232)
    button(body, "Replace image", 248, cover_y + 24, 148)
    button(body, "Remove", 404, cover_y + 24, 98)
    text(body, "PNG, JPEG or WebP up to 2 MiB", 248, cover_y + 64, a - 248, 6, "Muted")
    field(
        body, "Alt text", "A lakeside radio studio and its antenna at sunset.", 0, cover_y + 100, a
    )
    if content_h > viewport["height"]:
        travel = viewport["height"]
        track = box(d, "Scroll form", w - 16, 136, 8, travel, "Edge", 4)
        thumb = round(travel**2 / content_h)
        pos = round(-offset * (travel - thumb) / (content_h - travel))
        box(track, "Scroll thumb", 0, pos, 8, thumb, "Muted", 4)
        steps = (
            ["expanded", "writing", "expanded-cover"] if small else ["expanded", "expanded-cover"]
        )
        if not expanded:
            steps = ["welcome", "cover"]
        if state in steps:
            i = steps.index(state)
            if i:
                wire(p, (steps[i - 1], mode), "ArrowUp")
            if not lower:
                wire(p, (steps[i + 1], mode), "ArrowDown")
            wire(track, (steps[(i + 1) % len(steps)], mode))
    line(d, 24, h - 77, w - 48)
    button(d, "Reset to default", 24, h - 56, 152)
    button(d, "Preview", w - 256, h - 56, 104)
    button(d, "Publish", w - 144, h - 56, 120, None, True)
    if state != "emoji":
        return
    shade(p)
    picker = box(
        p, "Emoji", (p["width"] - 352) / 2, (p["height"] - 420) / 2, 352, 420, "Panel", 12, "Edge"
    )
    icon(picker, 32081, 12, 12, 284)
    icon(picker, 32085, 304, 12, 36)
    for i, ref in enumerate([32093, 32095, 32097, 32101, 32099, 32103, 32105, 32107]):
        tab = icon(picker, ref, 16 + 41 * i, 56, 32)
        if i == 0:
            paint(tab, "Hover")
            box(tab, "Selected category", 8, 30, 16, 2, "Mint")
    line(picker, 0, 96, 352)
    text(picker, "SMILEYS AND PEOPLE", 16, 109, 316, 7, "Secondary")
    # Reuse the 40 px cells and their emoji font. Welcome uses standard emoji only.
    symbols = "😀😃😄😁😆😅🤣😂🙂🙃😉😊😇🥰😍🤩😘😗😚😙😋😛😜🤪🤨🧐🤓😎🥳🤠🤗🤭🫢😶😐😑😬🙄😏😣😥😮🤐😯😪😫🥱😴"
    for i, c in enumerate(symbols):
        x = 16 + i % 8 * 40
        y = 135 + i // 8 * 40
        t = icon(picker, 32236, x, y + 5, 40)
        t.update(name=c, characters=c)
        if i == 0:
            wire(t, ("inserted", mode))
    line(picker, 0, 379, 352)
    text(picker, "Type to search. Arrow keys move through the grid.", 16, 389, 320, 6, "Secondary")


def preferences(p, mode, notifications):
    w = min(852, p["width"] - 40)
    h = min(556, p["height"] - 40)
    d = dialog(p, "Settings", w, h, bg="Canvas")
    title = "Notifications" if notifications else "Audio"
    small = mode == "125%"
    if small:
        field(
            d,
            "Settings section",
            title,
            16,
            68,
            w - 32,
            36,
            True,
            target=("audio" if notifications else "alerts", mode),
        )
        x, y = 16, 144
    else:
        line(d, 0, 75, w)
        box(d, "Section navigation", 0, 76, 212, h - 76, "Panel")
        for i, (key, name) in enumerate(
            [
                ("profile", "Profile and devices"),
                (None, "Sync servers"),
                ("audio", "Audio"),
                (None, "Global shortcuts"),
                ("alerts", "Notifications"),
                (None, "Display"),
                (None, "Startup"),
                (None, "Updates and build"),
                (None, "Help"),
                (None, "Server administration"),
            ]
        ):
            label = box(
                d, name, 10, 88 + i * 44, 192, 40, "Voice tint" if title == name else "Panel", 8
            )
            text(label, name, 10, 10, 176, 5, "Mint" if title == name else "Secondary")
            if key and key != "profile":
                wire(label, (key, mode))
        x, y = 236, 98
    a = w - x - (16 if small else 24)
    text(d, title, x, y, a, 2)
    if notifications:
        text(d, "Night Shift", x, y + 48, a, 5)
        check(d, "Mute this server", x, y + 76, a)
        text(
            d,
            "Channels default to mentions, direct conversations notify for incoming messages. Do not disturb and server mute override every channel.",
            x,
            y + 104,
            a,
            6,
            "Secondary",
            3,
        )
        for i, label in enumerate(["#general", "Voice · Green Room"][: 1 if small else 2]):
            top = y + 176 + i * 58
            text(d, label, x, top, a - 200, 5)
            text(d, "Effective: mentions", x, top + 21, a - 200, 7, "Secondary")
            ctrl = box(d, "Level", x + a - 184, top, 184, 36, "Canvas", 8, "Edge")
            text(ctrl, "Mentions only", 10, 8, 140, 5)
            icon(ctrl, 227540, 154, 9, 18)
        line(d, x, h - 64, a)
        button(d, "Close", x + a - 280, h - 51, 128, "home")
        button(d, "Save settings", x + a - 144, h - 51, 144, None, True)
    else:
        for i, (label, value) in enumerate(
            [
                ("Microphone", "System default · Studio microphone"),
                ("Output device", "System default · Headphones"),
                ("Talking mode", "Push-to-talk"),
            ]
        ):
            field(d, label, value, x, y + 48 + i * 76, a, 36, True, "focus" if i == 1 else "")
        if not small:
            text(d, "Active now · Push-to-talk", x, y + 286, a, 5, "Mint")
            text(d, "Hold Space to speak while Sideband is focused.", x, y + 314, a, 6, "Secondary")
    box(d, "Scroll thumb", w - 10, y + 44, 4, 74, "Muted", 2)


def profile(p, mode, state):
    w, h = p["width"], p["height"]
    header = clone(p, 289917)
    header["width"] = w
    for c in children(header):
        if c["name"] == "Divider":
            c["width"] = w
        elif c.get("transform", [0] * 6)[4] > 400:
            c["transform"][4] += w - 760
    wire(named(header, "Close"), "home")
    x = (w - 478) / 2
    grouped = mode == "125%"
    y = 78 if grouped else (h - 490) / 2 + 34
    offset = -118 if state == "lower" else 0
    content = box(p, "Profile form", x, y, 478, 332 if grouped else 436)
    body = box(content, "Scroll content", 0, offset, 478, 450)
    icon(body, 289930, 0, 0, 40)
    text(body, "Night Shift", 52, 0, 372, 5)
    text(body, "nightshift.example:443", 52, 20, 400, 6, "Secondary")
    text(body, "Matches your invitation", 0, 52, 478, 6, "Mint")
    text(body, "Join Night Shift", 0, 76, 478, 2)
    field(body, "Profile name", "Tommy", 0, 124, 478, 42)
    text(body, "For your devices and backups", 116, 124, 340, 6, "Secondary")
    invalid = state == "error"
    field(
        body,
        "Username on Night Shift",
        "night owl" if invalid else "nightowl",
        0,
        206,
        478,
        42,
        state="error" if invalid else "",
        target=("profile" if invalid else "error", mode),
    )
    text(body, "What friends will see", 195, 206, 270, 6, "Secondary")
    text(
        body,
        "Usernames can’t contain spaces."
        if invalid
        else "3–32 lowercase letters, digits, underscores or dots.",
        0,
        276,
        478,
        6,
        "Alert" if invalid else "Secondary",
    )
    text(body, "Invitation code included", 0, 316, 172, 5, "Secondary")
    button(body, "Edit", 180, 308, 60)
    text(
        body, "Joining saves this server’s identity on this computer.", 0, 360, 478, 6, "Secondary"
    )
    check(body, "Remember this profile for Night Shift", 0, 396, 478)
    footer = y + 432
    if grouped:
        content.update(height=306)
        footer = 418
        dest = ("profile" if state == "lower" else "lower", mode)
        track = box(p, "Scroll form", w - 16, 76, 8, 306, "Edge", 4)
        box(track, "Scroll thumb", 0, 89 if state == "lower" else 0, 8, 217, "Muted", 4)
        if not invalid:
            wire(track, dest)
        if not invalid:
            wire(p, dest, "ArrowUp" if state == "lower" else "ArrowDown")
        line(p, x, 400, 478)
    button(p, "Join with profile", x, footer, 180, None, True, 42, disabled=invalid)
    button(p, "I already have a profile", x + 188, footer, 210, None, False, 42)
    button(p, "Back", x + 406, footer, 72, "home", False, 42)


def group(title, states):
    sec = section(title, len(states) * 986 + 72)
    for row, (key, label, draw) in enumerate(states):
        for mode in sizes:
            if key in ("lower", "writing") and mode != "125%":
                continue
            if key == "cover" and mode == "desktop":
                continue
            f, p = example(
                sec,
                key,
                label,
                row,
                mode,
                key in dict(routes),
                key not in {"profile", "error", "lower", "search", "dates"},
            )
            draw(p, mode)
            back = {
                "emoji": "welcome",
                "delete": "roles",
                "dates": "search",
                "invalid": "move",
            }.get(key)
            wire(f, (back, mode) if back else "home", "Escape")
            if mode == "desktop" and key in (
                "move",
                "invalid",
                "audio",
                "welcome",
                "expanded",
                "expanded-cover",
                "inserted",
                "emoji",
                "search",
                "dates",
                "roles",
                "delete",
            ):
                light_theme(p)


group(
    "Server administration · Form rows · #173",
    [
        ("invite", "Invite a friend", invite),
        ("moderate", "Members · Search", moderate),
        ("server", "Server settings · Registration", server),
        ("move", "Move channel", lambda p, m: move(p, m, False)),
        ("invalid", "Move channel · Invalid position", lambda p, m: move(p, m, True)),
    ],
)
group(
    "Chat and voice · Aligned filters · #173",
    [
        ("search", "Search · Filter sizes", lambda p, m: search(p, m, False)),
        ("dates", "Search · Date error", lambda p, m: search(p, m, True)),
    ],
)
group(
    "Settings · Dense controls · #173, #179",
    [
        ("audio", "Audio · Devices", lambda p, m: preferences(p, m, False)),
        ("alerts", "Notifications · Server mute", lambda p, m: preferences(p, m, True)),
    ],
)
group(
    "Server administration · Role spacing · #177, #179",
    [
        ("roles", "Roles · Create role focus", lambda p, m: roles(p, m, False)),
        ("delete", "Roles · Confirm deletion", lambda p, m: roles(p, m, True)),
    ],
)
group(
    "Server administration · Welcome controls · #164, #165, #179",
    [
        ("welcome", "Welcome · Formatting", lambda p, m: welcome(p, m, "welcome")),
        ("emoji", "Welcome · Standard emoji", lambda p, m: welcome(p, m, "emoji")),
        ("inserted", "Welcome · Inserted", lambda p, m: welcome(p, m, "inserted")),
        ("cover", "Welcome · Cover in view", lambda p, m: welcome(p, m, "cover")),
        ("expanded", "Welcome · Expanded", lambda p, m: welcome(p, m, "expanded")),
        (
            "expanded-cover",
            "Welcome · Expanded cover",
            lambda p, m: welcome(p, m, "expanded-cover"),
        ),
        ("writing", "Welcome · Writing area", lambda p, m: welcome(p, m, "writing")),
    ],
)
group(
    "Join a server · Profile actions · #179",
    [
        ("profile", "Profile · Ready", lambda p, m: profile(p, m, "ready")),
        ("error", "Profile · Invalid username", lambda p, m: profile(p, m, "error")),
        ("lower", "Profile · Scrolled", lambda p, m: profile(p, m, "lower")),
    ],
)

sec = section("Interaction plan · Fields and spacing · #173, #179", 880)
for i, (title, rows) in enumerate(
    [
        (
            "Line up controls",
            [
                (
                    "Mixed fields",
                    "Use 40 px for ordinary single-line fields. An adjacent action shares the height. Keep 36 px in dense settings and 42 px for onboarding and the main search row.",
                    "invite",
                ),
                (
                    "Search",
                    "Give the query and filter toggle the same height. Choose Search to simulate an invalid date range. Keep fields in reading order when space requires a single column.",
                    "search",
                ),
                (
                    "Move a channel",
                    "Select Position to try an invalid value and select it again to correct it. Keep the 4 px label gap even if help wraps. Stack fields if either cannot fit.",
                    "move",
                ),
                (
                    "Dense settings",
                    "Open Audio and select Notifications. Use 8 px between sibling actions, 12–16 px between groups and 24 px between sections. Let help wrap under its own field.",
                    "audio",
                ),
                (
                    "Server settings",
                    "Keep the checkbox beside its label. Fit file controls to the row. Keep native selectors, multiline fields, range inputs and special controls usable.",
                    "server",
                ),
            ],
        ),
        (
            "Keep actions in reach",
            [
                (
                    "Roles",
                    "Use Tab to reach Create role without touching the instructions or list. Try Delete Editor and cancel. The example never removes a role.",
                    "roles",
                ),
                (
                    "Welcome editor",
                    "Start at 120 px. Drag the corner vertically or use Expand and Collapse with Enter or Space. Keep text and selection. Scroll to the cover with Preview and Publish in view.",
                    "welcome",
                ),
                (
                    "Standard emoji",
                    "Keep tabs on one line and wrap tool groups. Choose Emoji and then the first smile. Escape closes the picker. Return focus to Greeting. Keep search and all categories visible.",
                    "emoji",
                ),
                (
                    "Profile setup",
                    "Select the username to simulate an invalid name. At 125% use the down arrow or scrollbar to review the invitation and remember option. Keep Back and Join visible.",
                    "profile",
                ),
                (
                    "Keyboard and zoom",
                    "Tab follows reading order. Keep the 2 px focus ring visible. Preserve drafts and scroll only the panel that needs it. Use Escape to return to the examples.",
                    "alerts",
                ),
            ],
        ),
    ]
):
    f = register(sec, ("plan", i), title, 40 + i * 1470, 70, 1410, 760, True)
    text(f, title, 40, 32, 990, 1)
    button(f, "Fields and spacing", 1180, 37, 190, "home")
    for j, (label, copy, key) in enumerate(rows):
        y = 111 + j * 126
        line(f, 40, y, 1330)
        text(f, label, 40, y + 25, 240, 3)
        text(f, copy, 300, y + 25, 735, 4, "Secondary", 4)
        button(f, "Compact", 1076, y + 24, 138, (key, "compact"))
        button(f, "125%", 1222, y + 24, 134, (key, "125%"))
    wire(f, "home", "Escape")
    button(home, ["Field plan", "Spacing plan"][i], 660 + i * 196, 747, 188, ("plan", i))

for it, key, trigger in links:
    assert key in frames, key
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
    assert all(
        a["dest"] in {f["id"] for f in frames.values()}
        for e in it.get("interactions", [])
        for a in e["actions"]
    )
assert len({f["name"] for f in frames.values()}) == len(frames)
# Every example must be reachable from the size chooser and have a route back.
paths = {}
for key, f in frames.items():
    paths[f["id"]] = {
        a["dest"] for item in walk(f) for e in item.get("interactions", []) for a in e["actions"]
    }
for reverse in [False, True]:
    reached = {home["id"]}
    for _ in paths:
        for src, ends in paths.items():
            if reverse and ends & reached:
                reached.add(src)
            if not reverse and src in reached:
                reached.update(ends)
    assert reached == set(paths), set(paths) - reached
# Move the reviewed sections without changing frame IDs or their cross-page links.
pages = {node(k)["name"]: node(k) for k in doc["pages"]}
for sec in sections:
    theme, title = sec["name"].removeprefix("→ ").split(" · ", 1)
    destination = pages[theme]
    assert all(c["name"] != title for c in children(destination)), "Already promoted"
    bottom = max(c.get("transform", [0] * 6)[5] + c.get("height", 0) for c in children(destination))
    sec.update(name=title, parent=destination["id"])
    place(sec, 0, bottom + 200)
    destination["children"].append(sec["id"])
for destination in pages.values():
    if destination is page:
        continue
    starts = [
        dict(flow, description=flow["description"].removeprefix("→ "))
        for flow in page["flows"]
        if node(flow["start"])["parent"] in destination["children"]
    ]
    if starts:
        destination["flows"] = starts + destination.get("flows", [])
doc["pages"].remove(page["id"])
del nodes[str(page["id"])]
doc["current_page"] = pages["Design system"]["id"]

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
    "# Fields and spacing",
    "",
    "Open [Sideband workspace](../Sideband%20workspace.figcraft) → **Design system** → **Fields and spacing · #173, #179** → **Fields and spacing**. Select a size beside any example. Escape returns here from each main screen.",
    "",
    "Select Search or Position to simulate validation. Open Delete Editor and cancel. In Welcome choose Emoji and then the first smile. Select the username in Profile to try an invalid value. At 125%, use the down arrow or scrollbar to see the lower part of the form.",
    "",
    "In **Welcome · Formatting**, drag the lower-right grip or select Expand. Use Collapse to return to 120 px. Try the scrollbar or Down arrow to reach the cover. At 125%, the first step after Expand shows the writing area and the second shows the cover. Use Up to return. The prototype simulates resizing between two heights. In the app a vertical drag adjusts the height continuously and Enter or Space activates the button. Keep text, selection and paragraph breaks when resizing. Preview and Publish stay visible.",
    "",
    "The 125% examples represent 760 × 600. The desktop examples include both themes. These are layout previews with selected interactions. Server settings and Notifications show the relevant scroll position. No action sends an invitation, deletes data or publishes a draft.",
    "",
]
for sec in sections:
    lines.extend(
        ["## " + node(sec["parent"])["name"] + " → " + sec["name"], ""]
        + ["- " + f["name"] for f in children(sec)]
        + [""]
    )
lines.extend(
    [
        "## Replay",
        "",
        "Run `python3 -B docs/design/replay/desktop-consistency.py` on the workspace at beca5e4. The script promotes the approved sections and stops if already promoted or if the draft has review threads.",
    ]
)
Path(__file__).with_suffix(".md").write_text("\n".join(lines) + "\n")
print(len(frames), "frames", len(links), "links")
