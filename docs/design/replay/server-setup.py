"""Promote the approved server setup flows to the single workspace."""

import json
import zipfile
from copy import deepcopy
from hashlib import sha256
from io import BytesIO
from pathlib import Path

from display_settings import rgb

HERE = Path(__file__).resolve().parent
FILE = HERE.parent / "Sideband workspace.figcraft"
TITLE = "Drafts · Server setup (#162, #163, #166, #178, #188, #189)"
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
        assert root == doc["pages"][-1] and children(node(root))[0]["name"].endswith("#162")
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


modes = ("desktop", "compact")
tools = {
    "server": "Server settings", "welcome": "Welcome page", "roles": "Roles and permissions",
    "channels": "Manage channels", "members": "Members", "invites": "Invites",
    "emoji": "Emoji", "storage": "Storage", "webhooks": "Webhooks", "audit": "Audit log",
}
panels = {}
counts = {}
starts = {"menu", "preferences", "server", "limited", "welcome", "roles", "existing", "mod_conflict", "registration",
          "protected", "join", "stale", "password", "changed", "closed", "saved"}


def frame(group, key, name, mode):
    sec = panels[group]
    row = counts.get((group, mode), 0)
    counts[group, mode] = row + 1
    small = mode == "compact"
    w, h = (760, 600) if small else (1440, 900)
    x, y = (1544 if small else 40), 72 + row * 974
    sec["height"] = max(sec["height"], y + 952)
    return register(sec, (key, mode), name + " · " + mode, x, y, w, h, key in starts)


def guest(key, name, mode):
    f = frame("guest", key, name, mode)
    w, h = f["width"], f["height"]
    m = box(f, "Join a server", w / 2 - 268, h / 2 - 246, 536, 492, "Panel", 14, "Edge")
    return f, box(m, "Profile and server", 28, 28, 480, 436)


def admin(tool, key, name, mode, group=None):
    f = frame(group or tool, key, name, mode)
    small = mode == "compact"
    limited = key == "limited"
    pending = key in ("pending-welcome", "renamed", "pending-roles", "pick-edited", "discard")
    close = ("discard", mode) if pending else "home"
    w, h = (608, 430) if small else (948, 596)
    m = box(f, "Server administration", (f["width"]-w)/2, (f["height"]-h)/2, w, h, "Panel", 14, "Edge")
    icon(m, 289930, 22, 18, 36)
    text(m, "Night Shift Radio" if key=="saved-name" else "Night Shift", 70, 15, 166, 5)
    text(m, "Server administration", 70, 35, 168, 6, "Secondary")
    button(m, "Close", w-98, 18, 76, close)
    line(m, 0, 71, w)
    label = tools[tool]
    if small:
        if limited:
            text(m, label, 248, 26, 242, 5)
        else:
            title = button(m, label, 248, 18, 242, ("pick-edited" if pending else "picker", mode))
            icon(title, 227540, 214, 10, 16)
    else:
        text(m, label, 260, 20, 454, 2)
        box(m, "Section boundary", 234, 72, 1, h-72, "Edge")
    if not small or key in ("picker", "pick-edited"):
        for i, (dest, title) in enumerate(tools.items()):
            if limited and dest != "roles":
                continue
            x = 14 if not small else 24 + (i//5)*284
            y = (94 + 46 * (i % 5)) if small else (90 + 45*(0 if limited else i))
            active = dest == tool
            item = box(m, title, x, y, 276 if small else 206, 40,
                       "Voice tint" if active else None, 8)
            text(item, title, 12, 10, item["width"]-22, 5, "Mint" if active else "Secondary")
            if pending and dest == "server":
                box(item, "Unsaved server settings", item["width"]-20, 17, 7, 7, "Mint", 4)
            if not limited and dest in ("roles", "welcome", "server"):
                target = {"roles": "pending-roles", "server":"renamed", "welcome":"pending-welcome"}.get(dest, dest) if pending else dest
                wire(item, (target, mode))
        if small:
            focus(m, 24, 94, 276, 40)
            button(m, "Cancel", 480, 370, 104, ("renamed" if pending else "server", mode))
    if key not in ("picker", "pick-edited", "discard"):
        wire(f, close, "Escape")
    return f, box(m, "Section content", 24 if small else 260, 80 if small else 96,
                  560 if small else 664, 326 if small else 476)


def question(f, title, detail, action, target, cancel):
    shade(f)
    m = box(f, title, (f["width"]-484)/2, (f["height"]-226)/2, 484, 226, "Panel", 12, "Edge")
    text(m, title, 24, 22, 436, 3)
    text(m, detail, 24, 65, 436, 4, "Secondary", 4)
    button(m, "Cancel", 152, 166, 100, cancel)
    button(m, action, 260, 166, 200, target, True)
    focus(m, 152, 166, 100, 36)
    links[:] = [e for e in links if e[0] is not f]
    wire(f, cancel, "Escape")


def entry_points(mode):
    # Reuse the approved Channels and Settings surfaces. Strip all old prototype links.
    f = frame("server", "menu", "Administration · Server menu", mode)
    place(clone(f, 290041 if mode == "desktop" else 296364), 0, 0)
    pop = box(f, "Server menu", 76, 55, 238, 318, "Raised", 12, "Edge")
    y = 9
    for label in ("Rename…", "Default profile…", "Server details", "Create channel",
                  "Invite a friend", "Server administration", "Disconnect from server"):
        if label in ("Create channel", "Disconnect from server"):
            line(pop, 12, y+7, 214)
            y += 16
        entry = label == "Server administration"
        row = box(pop, label, 8, y, 222, 38, "Hover" if entry else None, 7)
        text(row, label, 12, 9, 204, 5, "Alert" if label.startswith("Disconnect") else "Ink")
        if entry:
            wire(row, ("server", mode))
        y += 38
    wire(f, ("server", mode), "Enter")
    wire(f, "home", "Escape")
    f = frame("server", "preferences", "Administration · From Settings", mode)
    origin = next(v for v in nodes.values() if v["name"]=="Audio · Devices · "+mode and v["type"]=="frame")
    view = clone(f, origin["children"][0])
    row = named(view, "Server administration")
    settings = node(row["parent"])
    for child in children(settings):
        if child["name"] == "Keyboard focus":
            child["opacity"] = 0
    wire(row, ("server", mode))
    paint(row, "Focus", "stroke")
    row["stroke"] = {"weight": 2, "align": "inside"}
    wire(named(settings, "Close"), "home")
    wire(f, ("server", mode), "Enter")
    wire(f, "home", "Escape")


def draw_shell(mode):
    entry_points(mode)
    small = mode == "compact"
    def to(key):
        return (key, mode)
    if small:
        for key, title in [("picker", "Choose section"), ("pick-edited", "Sections with draft")]:
            f, _ = admin("server", key, "Administration · "+title, mode)
            wire(f, to("server" if key == "picker" else "renamed"), "Escape")
    for key, label in (("server", "Server settings"), ("renamed", "Name edited"),
                       ("discard", "Close with edits"), ("saved-name", "Name saved")):
        f, p = admin("server", key, "Administration · " + label, mode)
        w, h = p["width"], p["height"]
        changed = key in ("renamed", "discard")
        field(p, "Server name", "Night Shift" if key == "server" else "Night Shift Radio",
              0, 0, w, 40, target=to("renamed"))
        field(p, "Description", "A place to trade mixes and play together.", 0, 76, w, 40 if small else 72)
        y = 154 if small else 188
        if not small:
            icon(p, 289930, 0, y, 48)
            button(p, "Choose icon", 64, y+4, 132, h=40)
            button(p, "Remove icon", 204, y+4, 134, h=40)
            text(p, "PNG, JPEG or WebP up to 2 MiB", 354, y+14, w-356, 6, "Secondary")
            check(p, "Show logo before people join", 0, y+68, w)
            check(p, "Offer profile sync to members", 0, y+100, w)
            y += 148
        field(p, "Registration", "Invite only", 0, y, w, select=True, target=to("registration"))
        if small:
            text(p, "New members need a valid invitation.", 0, y+69, w, 6, "Secondary")
        line(p, 0, h-54, w)
        text(p, "Unsaved changes" if changed else "Server settings saved." if key == "saved-name" else "Changes apply when you save.",
             0, h-28, w-300, 6, "Mint" if key != "server" else "Secondary")
        button(p, "Reload settings", w-286, h-36, 140, to("discard" if changed else "server"))
        button(p, "Save settings", w-138, h-36, 138, to("saved-name") if changed else None, True, disabled=not changed)
        if key == "discard":
            question(f, "Discard your changes?", "Server settings has unsaved changes. Closing this window will discard the new server name.",
                     "Discard changes", "home", to("renamed"))
    for key, title in [("pending-roles", "Draft kept in Settings"), ("limited", "Roles access only")]:
        f, p = admin("roles", key, "Administration · " + title, mode, "server")
        w = p["width"]
        text(p, "Member roles", 0, 0, w, 3)
        text(p, "Your access is limited to managing roles." if key == "limited" else
             "You have unsaved changes in Server settings.", 0, 38, w, 5, "Secondary")
        for i,(name,level) in enumerate([("Owen","Admin"),("Mina","User"),("Alex","User")]):
            y = 82+i*64
            line(p, 0, y, w)
            box(p, name, 0, y+14, 36, 36, ["Avatar sage","Avatar lilac","Avatar clay"][i], 18)
            text(p, name[0], 0, y+22, 36, 5, "Canvas", align="center")
            text(p, name, 48, y+22, 160)
            text(p, level, 222, y+22, 126, 5, "Secondary")
            button(p, "Edit roles", w-110, y+14, 110)
        if key == "pending-roles":
            button(p, "Return to Server settings", 0, p["height"]-36, 222, to("renamed"))


def draw_registration(mode):
    def to(key):
        return (key, mode)

    confirms = {
        "confirm-first": ("Open Night Shift with a password?", "Anyone with the address and password will be able to join. Existing members will need the password when they reconnect.", "Open registration", "protected", "first-filled"),
        "confirm-open": ("Open Night Shift?", "Anyone with the address can join without an invitation or server password. Existing members will stay connected.", "Open registration", "opened", "open"),
        "confirm-remove": ("Remove the server password?", "Anyone with the address will be able to join. Returning members will no longer need a password.", "Remove password", "opened", "remove"),
        "confirm-invite": ("Switch to Invite only?", "New members will need an invitation. The shared password will be removed. Existing members can return without it.", "Use Invite only", "server", "invite"),
        "confirm-closed": ("Close registration?", "No new members can join. The shared password will be removed. Existing members can return without it.", "Close registration", "shut", "closing"),
    }
    states = {
        "registration": "Choose mode", "open": "Open selected", "opened": "Open saved",
        "first-require": "Open with a password", "first-filled": "Ready to open", "require": "Require a password", "filled": "Password entered", "protected": "Password required",
        "rotate": "Change password", "rotated": "Password changed", "remove": "Remove password",
        "switch": "Switch protected mode", "invite": "Invite only selected", "closing": "Closed selected",
        "plain-close": "Close without password", "shut": "Closed saved", "expired-edit": "Newer password",
    }
    for key, label in list(states.items()) + [(k, v[0]) for k,v in confirms.items()]:
        f, p = admin("server", key, "Registration · "+label, mode, "access")
        w, h = p["width"], p["height"]
        state = confirms[key][-1] if key in confirms else key
        protected = state in ("protected", "rotate", "rotated", "remove", "invite", "closing", "switch")
        picking = state in ("registration", "switch")
        selected = "Invite only" if state in ("invite", "registration") else "Closed" if state in ("closing", "shut", "plain-close") else "Open"
        field(p, "Registration", selected, 0, 0, w, select=True, target=to("switch" if protected else "registration"))
        if picking:
            for j, (name, detail, dest) in enumerate([
                ("Invite only", "New members need an invitation.", "invite" if protected else "server"),
                ("Open", "No invitation needed. A server password is optional.", "protected" if protected else "open"),
                ("Closed", "Only existing members can sign in.", "closing" if protected else "plain-close"),
            ]):
                item = box(p, name, 0, 74 + j*61, w, 56, "Raised" if selected == name else "Canvas", 8, "Mint" if selected == name else "Edge")
                text(item, name, 14, 6, w-28, 5, "Mint" if selected == name else "Ink")
                text(item, detail, 14, 29, w-28, 6, "Secondary")
                wire(item, to(dest))
            button(p, "Cancel", w-104, h-36, 104, to("protected" if protected else "server"))
            continue
        first = state in ("first-filled", "first-require")
        active = first or state in ("require", "filled", "protected", "rotate", "rotated", "expired-edit")
        if selected == "Open":
            text(p, "Anyone with the address and password can join." if active else
                 "Anyone with the address can join. No invite or server password needed.", 0, 76, w, 5, "Secondary")
            toggle = box(p, "Password requirement", 0, 109, w, 32)
            check(toggle, "Require a server password", 0, 6, w)
            if active:
                box(toggle, "Enabled", 0, 8, 16, 16, "Mint", 4)
                text(toggle, "✓", 0, 6, 16, 5, "Canvas", align="center")
            if state != "expired-edit":
                toggle_target = {
                    "open":"first-require", "first-filled":"open", "first-require":"open",
                    "require":"opened", "filled":"opened", "remove":"protected", "opened":"require",
                }.get(state, "remove")
                wire(toggle, to(toggle_target))
            if first or state in ("require", "filled", "rotate"):
                field(p, "New server password" if state == "rotate" else "Server password",
                      "" if state in ("first-require", "require") else "••••••••••••••", 4, 151, w-8, state="focus" if state in ("first-require","require") else "",
                      target=to("first-filled" if first else "filled") if state in ("first-require", "require") else None)
                text(p, "Members stay connected. Give them the new password before they reconnect."
                     if state=="rotate" else "Share it privately. Sideband won’t include it in invitations.",
                     0, 228, w, 6, "Secondary", 2)
            elif state in ("protected", "rotated"):
                button(p, "Change password", 0, 154, 174, to("rotate"))
                text(p, "Everyone needs the password each time they connect.", 0, 208, w, 5, "Secondary")
            elif state == "expired-edit":
                text(p, "Owen changed the password while you were editing.", 0, 150, w, 5, "Alert")
                text(p, "Review the latest settings before entering a new password.", 0, 179, w, 6, "Secondary")
                button(p, "Review changes", 0, 218, 156, to("protected"))
            else:
                text(p, "Returning members won’t need a password." if state=="remove" else
                     "If enabled, members need the password every time they connect.",
                     24, 146, w-24, 6, "Secondary")
        else:
            text(p, "New members need a valid invitation." if selected=="Invite only" else
                 "New members can’t join, even with an invitation.", 0, 80, w, 5)
            text(p, "Existing members can still sign in.", 0, 110, w, 5, "Secondary")
            if protected:
                text(p, "Saving will remove the shared password.", 0, 162, w, 5, "Alert")
        line(p, 0, h-54, w)
        target = {"open":"confirm-open", "filled":"protected", "rotate":"rotated", "remove":"confirm-remove",
                  "invite":"confirm-invite", "closing":"confirm-closed", "plain-close":"shut", "first-filled":"confirm-first"}.get(state)
        note = {"opened":"Open · No server password", "rotated":"Server password changed.",
                "protected":"Server password required.", "shut":"Registration closed."}.get(state)
        if note:
            text(p, note, 0, h-28, w-160, 5, "Mint")
        elif state != "expired-edit":
            button(p, "Cancel", w-254, h-36, 98, to("protected" if protected else "opened" if state in ("require","filled") else "server"))
        button(p, "Save settings", w-148, h-36, 148, to(target) if target else None, True, disabled=not target)
        if key in confirms:
            title, detail, action, target, back = confirms[key]
            question(f, title, detail, action, to(target), to(back))


def group(key, title):
    panels[key] = section(title, 1)
    panels[key]["width"] = 2344


directory = section("Walkthrough index · Set up a server · #162", 920)
directory["width"] = 1376
home = register(directory, "home", "Set up a server", 40, 72, 1296, 790)
text(home, "Set up a server", 40, 32, 1180, 1)
text(home, "Try a path as an admin or a member. The examples use Night Shift and simulated data.", 40, 97, 1204, 4, "Secondary")
for col, (heading, items) in enumerate([
    ("Administration", [("server","Server settings"), ("limited","Roles access only"), ("welcome","Drop a cover image"),
                        ("roles","New server roles"), ("existing","Add Mod to an existing server"), ("mod_conflict","Custom Mod already exists"),
                        ("registration","Open registration"), ("protected","Change or remove a password"), ("expired-edit","Another admin made a change")]),
    ("Member and admin entry points", [("join","Join an open server"), ("password","Use a server password"), ("stale","Saved password rejected"),
                               ("saved","Forget a saved password"), ("changed","Invitation now required"), ("closed","Registration closed"),
                               ("menu","Enter from the server menu"), ("preferences","Enter from Settings")]),
]):
    x = 40 + 620*col
    text(home, heading, x, 155, 570, 2)
    for row, (key,title) in enumerate(items):
        y = 206 + row * 53
        text(home, title, x, y+8, 322, 5)
        for i, mode in enumerate(modes):
            button(home, mode.capitalize(), x+330+i*118, y, 110, (key,mode))
line(home, 40, 694, 1216)
for i, title in enumerate(("Administration","Welcome covers","Default roles","Open registration","Server passwords")):
    button(home, title, 40+245*i, 721, 231, ("plan",i))

group("server","Server administration · One window · #162")
for mode in modes:
    draw_shell(mode)
group("access","Server administration · Registration · #188, #189")
for mode in modes:
    draw_registration(mode)
group("roles","Server administration · Default roles · #178")


def draw_roles():
    for mode in ("desktop", "compact"):
        small = mode == "compact"

        def body(key, title):
            _, p = admin("roles", key, "Roles · " + title, mode)
            return p, p["width"], p["height"]

        def dest(key):
            return (key, mode)

        def tabs(p, home, member):
            button(p, "Roles", 0, 0, 72, dest(home), active=True)
            button(p, "Member roles", 80, 0, 128, dest(member) if member else None)
            button(p, "Channel overrides", 216, 0, 158)
            button(p, "Refresh", 382, 0, 90, dest(home))

        def footer(p, w, h, label, target, back=None, primary=False):
            line(p, 0, h - 49, w)
            if back:
                button(p, "Cancel", w - 272, h - 36, 96, dest(back))
            button(p, label, w - 168, h - 36, 168, dest(target), main=primary)

        def overview(key, title, rows, note=None):
            p, w, h = body(key, title)
            tabs(p, key, {"roles": "assign", "assigned_roles": "granted"}.get(key))
            y = 48 if small else 56
            button(p, "Create role", 0, y, 116)
            if key == "existing":
                button(p, "Create Mod", 124, y, 120, dest("create_mod"), True)
            if note:
                text(p, note, 132, y + 8, w - 132, 6, "Mint" if key == "mod_created" else "Secondary")
            elif key == "roles":
                text(p, "Highest role first", 128, y + 8, w - 128, 6, "Secondary")
            y += 48 if small else 56
            rh = 68 if small else 88
            for name, count, desc in rows:
                row = box(p, name, 0, y, w, rh, "Panel", 10, "Edge")
                top = (rh - 44) / 2
                text(row, name, 16, top, 112, 5)
                text(row, count, 132, top, w - 248, 6, "Secondary")
                text(row, desc, 16, top + 24, w - 125, 6, "Secondary")
                action = name == "Mod" and key == "roles"
                button(row, "Review" if action else "Edit", w - 96, (rh - 36) / 2, 80,
                       dest("mod") if action else None)
                if action:
                    wire(row, dest("mod"))
                y += rh + (8 if small else 12)

        owner = ("Admin", "1 member", "Full server access, including private channels.")
        starter = ("Mod", "Unassigned", "Moderates chat and voice. Can kick members.")
        baseline = ("@everyone", "Automatic", "Everyone keeps the server’s current permissions.")
        overview("roles", "New server", [
            owner, starter, ("User", "Automatic", "Chat, upload, react, join voice, share screens and invite.")
        ])
        for key, title in (("mod", "Mod scope"), ("create_mod", "Preview Mod")):
            p, w, h = body(key, title)
            create = key == "create_mod"
            text(p, "Create Mod?" if create else "Mod", 0, 0, w, 3)
            text(p, "Creates an unassigned role. Existing roles and grants stay the same."
                 if create else "Unassigned. Members keep permissions from their other roles.",
                 0, 32, w, 5, "Secondary")
            y = 68 if small else 84
            for label, detail in (
                ("Members", "Kick, time out and mute lower-ranked members."),
                ("Voice", "Move peers or lower ranks past Connect and room limits."),
                ("Chat", "Delete others’ messages and skip slow mode where allowed."),
                ("Limits", "No bans, server management or private channel bypass."),
            ):
                line(p, 0, y, w)
                text(p, label, 0, y + 12, 94, 5)
                text(p, detail, 100, y + 12, w - 100, 5, "Secondary", 2)
                y += 52 if small else 68
            footer(p, w, h, "Create Mod" if create else "Member roles",
                   "mod_created" if create else "assign", "existing" if create else "roles", True)

        for key, title, on, saved in (
            ("assign", "Choose a role", False, False),
            ("grant", "Review assignment", True, False),
            ("granted", "Mod assigned", True, True),
            ("revoke", "Remove Mod", False, True),
        ):
            p, w, h = body(key, title)
            text(p, "Mina  @mina", 0, 0, w - 164, 3)
            button(p, "All roles", w - 112, 0, 112, dest("roles" if not saved else "assigned_roles"))
            text(p, "Roles saved. Mina is a Mod." if key == "granted" else
                 "Review Mina’s access before saving.", 0, 32, w - 120, 5,
                 "Mint" if key == "granted" else "Secondary")
            y = 64 if small else 80
            for role, checked, description in (
                ("Admin", False, "Full server access, including private channels."),
                ("Mod", on, "Kick, time out, mute, move and manage messages."),
                ("User", True, "Automatic for everyone on this server."),
            ):
                row = box(p, role, 0, y, w, 40 if small else 56)
                top = (row["height"] - 20) / 2
                box(row, role + " checkbox", 0, top + 1, 18, 18,
                    "Mint" if checked else "Canvas", 4, "Mint" if checked else "Muted")
                if checked:
                    text(row, "✓", 0, top, 18, 5, "Canvas", align="center")
                text(row, role, 28, top, 86, 5)
                text(row, description, 120, top, w - 120, 5, "Secondary")
                if role == "Mod":
                    wire(row, dest({ "assign": "grant", "grant": "assign",
                                     "granted": "revoke", "revoke": "granted" }[key]))
                if role == "User":
                    row["opacity"] = 0.76
                y += row["height"] + 4
            y += 8 if small else 24
            if on:
                text(p, "Can move peers into full rooms and skip slow mode. No bans or private channel bypass.", 0, y, w - 154, 6, "Secondary", 2)
                button(p, "Check access", w - 144, y, 144, dest("effective" if saved else "preview_access"))
            elif saved:
                text(p, "Mina keeps User and loses Mod permissions.", 0, y, w, 5, "Secondary")
            else:
                text(p, "Mina has the same access as other new members.", 0, y, w, 5, "Secondary")
            if on == saved:
                footer(p, w, h, "Done", "roles" if not saved else "assigned_roles")
            else:
                footer(p, w, h, "Save assignments", "granted" if on else "assign",
                       "assign" if on else "granted", True)

        overview("assigned_roles", "Roles after assignment", [
            owner, ("Mod", "Mina  @mina", "Moderates chat and voice. Can kick members."),
            ("User", "Automatic", "Chat, upload, react, join voice, share screens and invite.")
        ])
        for key, title in (("preview_access", "Preview access"), ("effective", "Effective access")):
            p, w, h = body(key, title)
            text(p, "Mina’s access" if key == "effective" else "Mina’s access after saving", 0, 0, w, 3)
            text(p, "User and Mod  ·  Includes channel overrides", 0, 32, w, 5, "Secondary")
            y = 68 if small else 84
            for label, detail in (
                ("Server", "Kick, time out and mute lower ranks. No ban or role edits."),
                ("Green Room", "Join, speak, share and move peers or lower ranks."),
                ("#general", "Post, delete others’ messages and skip slow mode."),
                ("#admins", "Hidden from Mina by channel permissions."),
            ):
                line(p, 0, y, w)
                text(p, label, 0, y + 12, 116, 5)
                text(p, detail, 120, y + 12, w - 120, 5, "Secondary", 2)
                y += 52 if small else 68
            footer(p, w, h, "Back to Mina", "granted" if key == "effective" else "grant")

        overview("existing", "Existing server", [owner, baseline])
        overview("mod_created", "Mod created", [owner, starter, baseline], "Mod created. No members assigned.")
        overview("mod_conflict", "Custom Mod exists", [
            owner, ("Mod", "1 member", "Can kick members. Other powers stay unchanged."), baseline
        ], "A role named Mod already exists. Review it before editing.")


draw_roles()


group("welcome", "Server administration · Welcome covers · #163, #166")
def draw_cover():
    states = [
        ("welcome", "Empty cover"),
        ("pending-welcome", "Server name pending"),
        ("drop", "Drop an image"),
        ("decorative", "Optional description"),
        ("described", "Description added"),
        ("replace", "Drop to replace"),
        ("replaced", "Replacement"),
        ("invalid", "Image too large"),
        ("multiple", "Multiple files"),
        ("cover-preview", "Preview"),
        ("cover-published", "Published"),
    ]
    for mode in ("desktop", "compact"):
        for key, title in states:
            f, p = admin("welcome", key, "Welcome · " + title, mode)
            w, h = p["width"], p["height"]
            if key == "cover-preview":
                text(p, "Preview", 0, 6, w - 172, 3)
                button(p, "Back to editor", w - 156, 0, 156, ("decorative", mode))
                icon(p, 56997, 0, 48, w)
                y = 48 + round(w * 232 / 920) + 14
                text(p, "Hey Alex, welcome to Night Shift!", 0, y, w, 3)
                text(p, "We meet in Green Room on Fridays. Bring a rough mix or just listen in.",
                     0, y + 34, w, 6, "Secondary", 2)
                continue

            empty = key in ("welcome", "pending-welcome", "drop")
            over = key in ("drop", "replace")
            described = key in ("described", "replace", "invalid", "multiple")
            published = key == "cover-published"
            error = key in ("invalid", "multiple")
            x = 0
            line(p, 0, 41, w)
            for tab, bw in zip(
                ("Greeting and cover", "Announcement", "Shortcuts", "Layout"),
                (158, 144, 106, 84),
            ):
                if not x:
                    box(p, tab, x, 0, bw, 41, "Raised", 8)
                    box(p, "Selected", x, 40, bw, 2, "Mint")
                text(p, tab, x, 10, bw, 5, "Secondary" if x else "Mint", align="center")
                x += bw + 8

            # A scrolled excerpt of the Greeting tab. Keep the footer fixed.
            view = box(p, "Greeting and cover", 0, 50, w, h - 114)
            cy = min(212, view["height"] - (100 if empty else 212 if error else 190))
            body = box(view, "Form", 0, cy - 212, w, 212 + view["height"] - cy)
            text(body, "Greeting", 0, 6, 160, 5)
            text(body, "Markdown", w - 216, 6, 120, 5, "Muted", align="right")
            button(body, "Expand", w - 84, 0, 84, h=32)
            entry = box(body, "Greeting editor", 0, 36, w, 160, "Canvas", 8, "Edge")
            icon(entry, 56948, 1, 1, w - 2)
            text(entry, "Hey **{{username}}**, welcome to {{server_name}}!\n\nWe meet in Green Room on Fridays. Bring a rough mix or just listen in.",
                 12, 49, w - 24, 6, "Ink", 4)
            for row in range(3):
                for col in range(3 - row):
                    box(entry, "Grip dot", w - 8 - 4 * col, 152 - 4 * row, 2, 2, "Secondary", 1)

            text(body, "Cover image", 0, 212, w, 5)
            zone = box(body, "Drop target", 0, 236, 232, 60, "Canvas", 10, "Edge")
            if not empty:
                icon(zone, 56997, 0, 0, 232)
                if key == "replaced":
                    box(zone, "Blue hour", 0, 0, 232, 60, "243faa")["opacity"] = 0.48
            if over:
                if not empty:
                    box(zone, "Shade", 0, 0, 232, 60, "05080c")["opacity"] = 0.76
                box(zone, "Ready to drop", 0, 0, 232, 60, None, 10, "Mint")["stroke"]["weight"] = 2
                text(zone, "Drop to add" if empty else "Drop to replace", 0, 20, 232, 5,
                     "Mint" if empty else "ffffff", align="center")
            elif empty:
                text(zone, "Drop an image here", 0, 20, 232, 5, "Secondary", align="center")

            target = {"pending-welcome":"drop", "welcome": "drop", "drop": "decorative", "replace": "replaced"}.get(key, "replace")
            wire(zone, (target, mode))
            if key == "replace":
                wire(f, ("multiple", mode), "m")
            if not over:
                links.append((zone, (target, mode), {"type": "onDrag"}))
            if empty:
                button(body, "Choose image", 248, 236, 148, ("decorative", mode))
            else:
                button(body, "Replace image", 248, 236, 148, ("invalid" if described else "replaced", mode))
                button(body, "Remove", 404, 236, 98, ("welcome", mode))
            hint = text(body, "PNG, JPEG or WebP up to 2 MiB", 248, 276, w - 248, 6, "Muted")
            if key == "replace":
                wire(hint, ("multiple", mode))
            if not empty:
                field(body, "Alt text (optional)",
                      "Sunset over a lake, with a cabin on the shore." if described else "Describe what the image shows",
                      4, 308, w-8, h=40, state="focus" if key == "described" else "" if described else "empty",
                      target=("decorative" if described else "described", mode))
                text(body, "Describe anything people need to know that isn’t in the greeting.",
                     0, 378, w, 6, "Secondary")
            if error:
                message = ("Choose an image up to 2 MiB." if key == "invalid" else "Drop one image at a time.")
                text(body, message + " Your cover is unchanged.", 0, 402, w, 5, "Alert")
            line(p, 0, h - 54, w)
            if published:
                text(p, "Published", 0, h - 28, 150, 5, "Mint")
            else:
                button(p, "Reset to default", 0, h - 36, 152)
            button(p, "Preview", w - 232, h - 36, 104,
                   ("cover-preview", mode) if key == "decorative" else None)
            button(p, "Publish", w - 120, h - 36, 120,
                   ("cover-published", mode) if key == "decorative" else None, True, disabled=published)


draw_cover()


group("guest", "Join a server · Server access · #188, #189")
def draw_guest():
    for mode in ("desktop", "compact"):
        def dest(key):
            return (key, mode)

        def screen(key, name, heading, saved=False):
            f, p = guest(key, name, mode)
            icon(p, 289930, 0, 0, 40)
            text(p, "Night Shift", 52, 0, 425, 5)
            text(p, "nightshift.example:443", 52, 20, 425, 6, "Secondary")
            text(p, "Saved server" if saved else "Server verified", 0, 52, 480, 6, "Secondary" if saved else "Mint")
            text(p, heading, 0, 80, 480, 2)
            button(p, "Close" if saved else "Cancel", 384, 394, 96, "home", h=42)
            wire(f, "home", "Escape")
            return p

        def profile_row(p, y):
            box(p, "Profile initial", 0, y, 40, 40, "Avatar sage", 20)
            text(p, "M", 0, y + 7, 40, 3, "Canvas", align="center")
            text(p, "Mina", 52, y, 425)
            text(p, "@mina  ·  On this computer", 52, y + 20, 425, 6, "Secondary")

        def remember_row(p, checked, target):
            row = box(p, "Remember password", 0, 314, 478, 56)
            check(row, "Remember password", 0, 4, 478)
            if checked:
                box(row, "Selected", 0, 6, 16, 16, "Mint", 4)
                text(row, "✓", 0, 4, 16, 5, "Canvas", align="center")
            text(row, "Only for Mina on this computer.", 24, 28, 454, 6, "Secondary")
            wire(row, dest(target))

        p = screen("join", "Joining · Open server", "Join Night Shift")
        text(p, "No invitation or server password needed.", 0, 122, 480, 5, "Secondary")
        field(p, "Profile name", "Mina", 0, 166, 480, 42)
        field(p, "Username on Night Shift", "mina", 0, 248, 480, 42)
        text(p, "Use a username your friends will recognize.", 0, 320, 480, 6, "Secondary")
        button(p, "Join with profile", 0, 394, 162, dest("connected"), True, 42)
        button(p, "I already have a profile", 170, 394, 202, h=42)

        for key, name in [
            ("password", "Joining · Server password"),
            ("remember-empty", "Joining · Remember before typing"),
            ("typed", "Joining · Password entered"),
            ("remember", "Joining · Remember password"),
            ("stale", "Reconnecting · Saved password rejected"),
            ("updated", "Reconnecting · New password"),
        ]:
            retry = key in ("stale", "updated")
            empty = key in ("password", "remember-empty", "stale")
            remember = key in ("remember", "remember-empty")
            p = screen(key, name, "Reconnect to Night Shift" if retry else "Join Night Shift")
            profile_row(p, 128)
            if retry:
                text(p, "Your saved password no longer works. Reconnecting is paused.", 0, 183, 480, 5, "Alert")
                text(p, "Ask the host for the new server password.", 0, 205, 480, 6, "Secondary")
            else:
                text(p, "Ask the host for the server password.", 0, 183, 480)
                text(p, "This password is separate from your profile.", 0, 205, 480, 6, "Secondary")
            field(p, "Server password", "" if empty else "••••••••••••", 4, 236, 472, 42,
                  state="error" if key == "stale" else "focus" if empty else "",
                  target=dest("updated" if retry else "remember" if remember else "typed") if empty else None)
            if retry:
                text(p, "Your profile and membership are unchanged.", 0, 316, 478, 6, "Secondary")
                button(p, "Update and reconnect", 0, 394, 202, None if empty else dest("connected-saved"), True, 42, disabled=empty)
                button(p, "Forget password", 210, 394, 164, dest("forgotten"), h=42)
            else:
                toggles = {"remember": "typed", "typed": "remember", "password": "remember-empty", "remember-empty": "password"}
                remember_row(p, remember, toggles[key])
                button(p, "Join with profile", 0, 394, 162, None if empty else dest("connected-saved" if remember else "connected"), True, 42, disabled=empty)
                button(p, "Back", 170, 394, 90, dest("profile"), h=42)

        p = screen("profile", "Joining · Profile before password", "Join Night Shift")
        profile_row(p, 136)
        text(p, "This server requires a password. Ask the host for it.", 0, 208, 480)
        button(p, "Continue", 0, 394, 142, dest("password"), True, 42)

        for key, name in [("connected", "Joining · Connected"), ("connected-saved", "Joining · Password saved")]:
            p = screen(key, name, "Welcome to Night Shift", saved=True)
            profile_row(p, 136)
            text(p, "Connected", 0, 207, 480, 5, "Mint")
            text(p, "Choose a channel when you’re ready.", 0, 239, 480, 4)
            if key == "connected-saved":
                text(p, "Password saved for Mina on this computer.", 0, 287, 480, 5, "Secondary")
                button(p, "Saved server options", 0, 394, 202, dest("saved"), h=42)

        for key, name in [("saved", "Saved server · Password"), ("forgotten", "Saved server · Password forgotten")]:
            p = screen(key, name, "Saved server options", saved=True)
            profile_row(p, 136)
            line(p, 0, 199, 480)
            text(p, "Server password", 0, 223, 480, 3)
            if key == "saved":
                text(p, "Saved for Mina on this computer.", 0, 259, 480, 5, "Secondary")
                text(p, "Forgetting it keeps your profile and membership.", 0, 283, 480, 5, "Secondary")
                button(p, "Forget password", 0, 323, 166, dest("forgotten"), h=40)
            else:
                text(p, "Password forgotten on this computer.", 0, 259, 480, 5, "Mint")
                text(p, "You’ll be asked for it next time you connect.", 0, 283, 480, 5, "Secondary")

        p = screen("changed", "Joining · Invitation now required", "Invitation now required")
        profile_row(p, 136)
        text(p, "Your details are still here. Ask the host for an invitation.", 0, 200, 480)
        field(p, "Invitation code", "", 4, 248, 472, 42, state="focus")
        button(p, "Join with profile", 0, 394, 162, None, True, 42, disabled=True)
        button(p, "Back", 170, 394, 90, dest("join"), h=42)

        p = screen("closed", "Joining · Registration closed", "Registration closed")
        profile_row(p, 136)
        text(p, "The host stopped accepting new members.", 0, 207, 480)
        text(p, "You can still sign in with a profile that’s already a member.", 0, 239, 480, 5, "Secondary")
        button(p, "Back", 0, 394, 96, dest("join"), h=42)


draw_guest()


plans = [
    ("One administration window", [
        ("Enter", "The server menu and Settings open the same window for the selected server. Keep Invite a friend and Create channel available to members who can use them."),
        ("Navigate", "Use the list on desktop or the section picker in compact windows. Keep keyboard focus visible. Escape closes the picker first. Return focus to the opener on exit."),
        ("Keep drafts", "Switch sections without saving. Keep each draft, selection and scroll position for this visit. Save settings, role changes and Publish work independently. Keep the existing review of concurrent edits."),
        ("Leave", "Confirm before discarding unsaved edits. When permissions change, immediately remove restricted sections and their data. Focus the next permitted section or close the window if none remain."),
    ]),
    ("Welcome covers", [
        ("Choose", "Drop one local PNG, JPEG or WebP on the empty target or existing cover. Keep the keyboard chooser. Use the same 2 MiB and 4096 × 4096 limits for both."),
        ("Replace", "Highlight the target during drag. A valid replacement updates the preview and clears the previous description. Cancel and invalid drops preserve all edits. Never pass a file on to chat."),
        ("Describe", "Leave Alt text blank for decorative images. Use an empty alt attribute in Preview and Welcome. Keep existing descriptions on unrelated edits."),
        ("Publish", "Only Publish updates Welcome. Keep the image and its description together in conflict review. Check keyboard access, screen readers and actual file drags on Windows and macOS."),
    ]),
    ("Default roles", [
        ("New server", "The first account receives Admin. All members receive User automatically. Keep the existing baseline ID, channel overrides and @everyone mention. Mod starts unassigned."),
        ("Review Mod", "Allow kick, timeout and voice mute for lower ranks. Allow moving visible peers or lower ranks past Connect and room limits. Require destination visibility. No ban, server management or private room bypass."),
        ("Assign", "Manage messages permits deletion and slow mode bypass in eligible channels. Review effective access with overrides. Save assignments explicitly. Removing Mod preserves User and unrelated roles."),
        ("Existing servers", "Never change existing roles automatically. Offer Create Mod with a grant preview when permitted. Handle a duplicate name without replacing the existing role or granting anything."),
    ]),
    ("Open registration", [
        ("Default", "Keep Invite only as the starting mode. Preserve the saved mode on upgrade and keep owner setup private. Only Manage server can change registration."),
        ("Open", "Start with Require a server password unchecked. Allow Save without one. Verify the destination, then offer Join with profile. An invite link supplies the address without being consumed or granting extra rights."),
        ("Changes", "Check the current policy before enrollment. If an invitation is now required, preserve profile setup and prompt for it. Closed blocks new memberships. Both modes allow existing members to return."),
        ("Enforce", "Keep bans, limits and ordinary new member permissions. Audit changes and preserve active sessions. A rejected join must leave no membership behind."),
    ]),
    ("Server passwords", [
        ("Protect", "Only a Manage server admin can enable this under Open. While off, skip the prompt and never send a saved server password. While on, check every connection, including invited joins, reconnects and resumed sessions."),
        ("Remember", "After verification, ask separately from the profile. Remember starts unchecked. Save only after success in the device credential store for that server and profile. Forget removes only this password."),
        ("Change", "Never display the saved value. A replacement keeps connected members online until disconnect. Stop retries on rejection and preserve progress. Offer update or forget. Resolve concurrent changes without revealing secrets."),
        ("Remove", "Confirm removal and switching away from protected Open. Existing members can then return without the shared password. The notice must explain who else can join."),
    ]),
]
board = section("Interaction plan · Set up a server · #162, #163, #166, #178, #188, #189", 3880)
board["width"] = 1180
for i, (title, points) in enumerate(plans):
    f = register(board, ("plan",i), title, 40, 72+i*752, 1100, 680)
    text(f, title, 40, 32, 816, 2)
    button(f, "All walkthroughs", 878, 30, 182, "home")
    wire(f, "home", "Escape")
    for j,(step,detail) in enumerate(points):
        y = 100+j*140
        line(f, 40, y, 1020)
        text(f, step, 40, y+22, 184, 3, "Mint")
        text(f, detail, 240, y+22, 820, 4, "Secondary", 4)

# Height depends on the number of rows in each group.
y = 0
for sec in sections:
    place(sec, 0, y)
    y += sec["height"] + 128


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
doc["current_page"] = pages["Walkthrough index"]["id"]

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
    "# Set up a server",
    "",
    "Open [Sideband workspace](../Sideband%20workspace.figcraft) → **Walkthrough index → Set up a server · #162**. Start at **Set up a server** and choose Desktop or Compact. The two sizes are 1440 × 900 and 760 × 600.",
    "",
    "Start from the server menu or Settings and choose Server administration. Select the server name field to simulate editing. Visit Roles and permissions and return to Server settings. Try Close and Cancel. On compact screens, select the section name at the top. The examples focus on the changed controls. Other tools appear for context.",
    "",
    "Choose Registration → Open. Leave **Require a server password** unchecked, select **Save settings** and confirm. From the index, try **Join an open server** → **Join with profile**. No server password is needed.",
    "",
    "For the optional password path, enable **Require a server password**, select the field and save. Try changing or removing it. In **Use a server password**, select the field, Remember password and Join with profile. Try the rejected password and Forget password separately.",
    "",
    "In Roles, try Review → Member roles → Mod → Check access → Back to Mina → Save assignments. In Existing server try Create Mod. In Welcome, select the empty target twice, then Preview or Alt text. Select the image twice to replace it. While replacing, press M for a multiple-file error. Replace image after adding a description simulates an oversized file.",
    "",
    "The examples simulate edits, local files and account actions. No changes reach a server. Run `python3 -B docs/design/replay/server-setup.py` to replay on the workspace from f0c3881. The replay promotes the approved flows and stops if already promoted.",
]
for sec in sections:
    lines.extend(["", "## " + node(sec["parent"])["name"] + " → " + sec["name"], ""])
    lines.extend("- " + f["name"] for f in children(sec))
Path(__file__).with_suffix(".md").write_text("\n".join(lines)+"\n")
print(len(frames), "frames", len(links), "links")
