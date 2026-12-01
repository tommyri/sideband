"""Add the "Name a server · local names" design to the Sideband FigCraft workspace.

Usage: python3 -I build_local_names.py IN.figcraft OUT.figcraft

Replayable: pages are found by name, every source node is checked by name
before it is cloned, and new ids start at the document's next_id.
Text widths and wrapped heights are measured with the headless FigCraft CLI.
"""
import copy
import json
import os
import subprocess
import sys
import tempfile
import time
import zipfile

CLI = os.path.expanduser("~/.local/bin/figcraft-cli")
SRC, OUT = sys.argv[1], sys.argv[2]

zin = zipfile.ZipFile(SRC)
infos = zin.infolist()
blobs = {i.filename: zin.read(i.filename) for i in infos}
d = json.loads(blobs["document.json"])
N = d["nodes"]

assert max(int(k) for k in N) < d["next_id"]
next_id = d["next_id"]
FIRST_ID = next_id


def node(i):
    return N[str(i)]


def expect(i, name):
    got = node(i)["name"]
    assert got == name, f"node {i}: expected {name!r}, found {got!r}"
    return i


def page_by_name(name):
    for p in d["pages"]:
        if node(p)["name"] == name:
            return p
    raise KeyError(name)


def alloc():
    global next_id
    i = next_id
    next_id += 1
    return i


# ---------------------------------------------------------------- sources
SRC_SCREEN = expect(14106, "Saved server · Tommy remembered")
SCREEN_MENU_BTN = expect(14831, "Server menu")
SCREEN_RAIL_ICON = expect(14111, "Night Shift")  # the FG icon in the rail
SCREEN_RAIL_TEXT = expect(14112, "FG")
SCREEN_HEADING = expect(14125, "Friday Games")
SCREEN_SUBTITLE = expect(14126, "fridaygames.example:443")
MENU_DISC = expect(14879, "Disconnected server menu · sign-in preference")
MENU_DISC_HEADER = expect(14880, "Friday Games")
MENU_DISC_ITEM = expect(14882, "Default profile…")
MENU_CONN = expect(14867, "Saved server menu · sign-in preference")
MENU_ITEM_VECTOR = expect(14883, "people")
DLG = expect(14885, "Default profile · ask each time")
DLG_TITLE = expect(14886, "Default profile")
DLG_SUBTITLE = expect(14887, "Friday Games · fridaygames.example:443")
DLG_CLOSE = expect(14888, "Close default profile")
DLG_DIVIDER = expect(14890, "Divider")
DLG_BODY = expect(14891, "Choose who to connect as on your paired devices. This takes effect the next time you connect to Friday Games.")
FORM_LABEL = expect(10345, "Name")
FORM_FIELD = expect(10363, "Enter channel name")
FORM_FIELD_TEXT = expect(10364, "set-notes")
FORM_DIVIDER = expect(10354, "Divider")
FORM_CANCEL = expect(10355, "Cancel")
FORM_PRIMARY = expect(10357, "Create")
GHOST_BUTTON = expect(14835, "Sign-in options")
SECTION_STYLE = expect(17859, "Preserve a reply draft · #69")
BOARD = expect(18644, "Keep profile edits across Settings · #75")
BOARD_TITLE = expect(18645, "Keep profile edits across Settings")
BOARD_DIVIDER = expect(18646, "Divider")
BOARD_HEADING = expect(18647, "Visit another settings page")
BOARD_BODY = expect(18648, "Keep the edited name and photo, including a removed photo, throughout this Settings visit. Return to Profile and devices to see both exactly as left.")

COLOR = {  # value, variable
    "Raised": ({"r": 0.1254902, "g": 0.16470589, "b": 0.20392157, "a": 1.0}, "VariableID:4"),
    "Ink": ({"r": 0.9490196, "g": 0.9607843, "b": 0.9647059, "a": 1.0}, "VariableID:7"),
    "Muted": ({"r": 0.59607846, "g": 0.65882355, "b": 0.70980394, "a": 1.0}, "VariableID:9"),
}
for name, (_, var) in COLOR.items():
    assert any(v["id"] == var and v["name"] == name for v in d["variables"]["variables"]), name

# ------------------------------------------------------------ measurement
_measure_cache = {}


def measure_all(requests):
    """requests: list of (text, style_node_id, width|None) -> list of (w, h)."""
    todo = [r for r in requests if r not in _measure_cache]
    if todo:
        steps = []
        for text, sid, width in todo:
            st = node(sid)["style"]
            params = {"text": text, "x": 0, "y": 0, "props": {
                "fontFamily": st["font_family"], "fontStyle": st["font_style"],
                "fontSize": st["font_size"], "lineHeight": st["line_height"]["value"]}}
            if width:
                params["width"] = width
            steps.append({"command": "text.create", "params": params})
        with tempfile.TemporaryDirectory() as tmp:
            p = os.path.join(tmp, "m.json")
            json.dump(steps, open(p, "w"))
            out = subprocess.run([CLI, "run", p], capture_output=True, text=True, check=True).stdout.splitlines()
            ids = [json.loads(l)["result"]["id"] for l in out]
            steps += [{"command": "node.get", "params": {"id": i, "fields": ["width", "height"]}} for i in ids]
            json.dump(steps, open(p, "w"))
            out = subprocess.run([CLI, "run", p], capture_output=True, text=True, check=True).stdout.splitlines()
        for r, line in zip(todo, out[len(todo):]):
            res = json.loads(line)["result"]
            _measure_cache[r] = (res["width"], res["height"])
    return [_measure_cache[r] for r in requests]


def measure(text, sid, width=None):
    return measure_all([(text, sid, width)])[0]


# ------------------------------------------------------------ tree editing
def subtree(i):
    out = [i]
    for c in node(i).get("children", []):
        out += subtree(c)
    return out


def clone(src, parent, x=None, y=None, name=None, deep=True):
    """Deep-clone src under parent with fresh ids. Interactions are dropped.
    Returns (new_root_id, {old_id: new_id})."""
    ids = subtree(src) if deep else [src]
    m = {old: alloc() for old in ids}
    for old in ids:
        n = copy.deepcopy(node(old))
        n.pop("interactions", None)
        n["id"] = m[old]
        if "children" in n:
            n["children"] = [m[c] for c in n["children"]] if deep else []
        n["parent"] = parent if old == src else m[n["parent"]]
        # id-bearing keys must not point inside the source subtree
        for k in ("component", "source"):
            if k in n and n[k] in m:
                n[k] = m[n[k]]
        N[str(m[old])] = n
    root = node(m[src])
    node(parent).setdefault("children", []).append(m[src])
    if x is not None or y is not None:
        move(m[src], x, y)
    if name:
        root["name"] = name
    return m[src], m


def move(i, x=None, y=None):
    n = node(i)
    t = n.get("transform") or [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]
    t = list(t)
    if x is not None:
        t[4] = float(x)
    if y is not None:
        t[5] = float(y)
    n["transform"] = t


def pos(i):
    t = node(i).get("transform") or [1, 0, 0, 1, 0, 0]
    return t[4], t[5]


def set_text(i, chars, width=None, measure_width=False, name=True):
    n = node(i)
    n["characters"] = chars
    if name:
        n["name"] = chars
    if width is not None:
        n["width"] = float(width)
        _, h = measure(chars, i, width)
        n["height"] = float(h)
    elif measure_width:
        w, h = measure(chars, i)
        n["width"] = float(w)
        n["height"] = float(h)


def set_fill(i, color_name):
    val, var = COLOR[color_name]
    n = node(i)
    n["fills"] = [{"type": "solid", "color": dict(val), "opacity": 1.0, "visible": True, "blend": "normal"}]
    n.setdefault("bound", {})["fill"] = var


def remove(i):
    n = node(i)
    p = node(n["parent"])
    p["children"].remove(i)
    for k in subtree(i):
        del N[str(k)]


def find(root, name):
    for k in subtree(root):
        if node(k)["name"] == name:
            return k
    raise KeyError(name)


TRANSITION = {"transition": {"type": "instant"}, "duration_ms": 300, "easing": "easeOut"}


def on(i, trigger, *actions):
    it = {"trigger": trigger, "actions": list(actions)}
    it.update(copy.deepcopy(TRANSITION))
    node(i).setdefault("interactions", []).append(it)


CLICK = {"type": "onClick"}
ESC = {"type": "keyPress", "key": "Escape"}
ENTER = {"type": "keyPress", "key": "Enter"}


def navigate(dest):
    return {"type": "navigate", "dest": dest}


def swap(dest):
    return {"type": "swapOverlay", "dest": dest}


def close():
    return {"type": "closeOverlay"}


def open_menu(dest):  # as 14106 opens its ⋯ menu
    return {"type": "openOverlay", "dest": dest, "position": "center", "close_on_outside": True, "background": None}


def open_dialog(dest):  # the most common dialog presentation in the file
    return {"type": "openOverlay", "dest": dest, "position": "center", "close_on_outside": False,
            "background": {"r": 0.0, "g": 0.0, "b": 0.0, "a": 0.53333336}}


# ----------------------------------------------------------------- pencil
def pencil_network():
    # 45° pencil: tip bottom-left, body to the top right, ferrule line.
    h = 1.27  # half of the 3.6 body width, projected on each axis
    tip = (0.0, 13.0)
    c = (2.1, 10.9)
    e = (11.2, 1.8)
    f = (9.1, 3.9)
    pts = [tip, (c[0] - h, c[1] - h), (e[0] - h, e[1] - h), (e[0] + h, e[1] + h), (c[0] + h, c[1] + h),
           (f[0] - h, f[1] - h), (f[0] + h, f[1] + h)]
    minx = min(p[0] for p in pts)
    miny = min(p[1] for p in pts)
    pts = [(round(x - minx, 3), round(y - miny, 3)) for x, y in pts]
    w = max(p[0] for p in pts)
    hgt = max(p[1] for p in pts)
    z = {"ta": [0.0, 0.0], "tb": [0.0, 0.0]}
    segs = [(0, 1), (1, 2), (2, 3), (3, 4), (4, 0), (5, 6)]
    net = {"vertices": [{"x": x, "y": y, "radius": 0.0} for x, y in pts],
           "segments": [dict(a=a, b=b, **copy.deepcopy(z)) for a, b in segs],
           "regions": []}
    return net, w, hgt


def make_rename_item(menu, x, y, width):
    """Clone the Default profile… row and turn it into Rename…"""
    item, m = clone(MENU_DISC_ITEM, menu, x, y, name="Rename…")
    node(item)["width"] = float(width)
    vec = m[MENU_ITEM_VECTOR]
    net, w, h = pencil_network()
    v = node(vec)
    v["name"] = "pencil"
    v["network"] = net
    v["width"], v["height"] = float(w), float(h)
    move(vec, round(10 + (17 - w) / 2, 2), round((40 - h) / 2, 2))
    txt = m[expect(14884, "Default profile…")]
    set_text(txt, "Rename…", measure_width=True)
    return item


# ================================================================== build
chat = page_by_name("Chat and voice")
plan = page_by_name("Interaction plan")


def bounds(i):
    x, y = pos(i)
    n = node(i)
    return x, y, x + n["width"], y + n["height"]


page_bottom = max(bounds(c)[3] for c in node(chat)["children"])

SECTION_W, SECTION_H = 2620, 1100
section, _ = clone(SECTION_STYLE, chat, -40, page_bottom + 300, name="Name a server · local names", deep=False)
node(section)["width"], node(section)["height"] = float(SECTION_W), float(SECTION_H)

# ---------------------------------------------------------------- screens
def make_screen(name, x, y):
    scr, m = clone(SRC_SCREEN, section, x, y, name=name)
    return scr, m


s_start, m_start = make_screen("Saved server · Friday Games", 40, 40)
s_rail, m_rail = make_screen("Server rail · right-click menu", 900, 40)
s_named, m_named = make_screen("Saved server · local name", 1760, 40)

for m in (m_start, m_rail):
    node(m[SCREEN_RAIL_ICON])["name"] = "Friday Games"
node(m_named[SCREEN_RAIL_ICON])["name"] = "Tuesday crew"

# Local name screen: heading, subtitle, rail initials and tooltip.
set_text(m_named[SCREEN_HEADING], "Tuesday crew", measure_width=True)
node(m_named[SCREEN_HEADING])["height"] = 45.0
set_text(m_named[SCREEN_SUBTITLE], "Friday Games · fridaygames.example:443", measure_width=True)
node(m_named[SCREEN_SUBTITLE])["height"] = 20.0
set_text(m_named[SCREEN_RAIL_TEXT], "TC")

tip_w, _ = measure("Tuesday crew", DLG_SUBTITLE)
tooltip, _ = clone(MENU_DISC, s_named, 70, 101, name="Tooltip · Tuesday crew", deep=False)
tn = node(tooltip)
tn["width"], tn["height"] = float(tip_w + 20), 30.0
tn["corners"] = {"radii": [8.0, 8.0, 8.0, 8.0], "smoothing": 0.0}
set_fill(tooltip, "Raised")
tip_text, _ = clone(DLG_SUBTITLE, tooltip, 10, 5)
set_text(tip_text, "Tuesday crew", measure_width=True)
node(tip_text)["height"] = 20.0
set_fill(tip_text, "Ink")

# Right-click menu at the Friday Games icon (drawn on top of the rail screen).
ctx, _ = clone(MENU_DISC, s_rail, 60, 94, name="Server icon menu", deep=False)
node(ctx)["width"], node(ctx)["height"] = 200.0, 100.0
ctx_rename = make_rename_item(ctx, 8, 8, 184)
ctx_default, _ = clone(MENU_DISC_ITEM, ctx, 8, 52)
node(ctx_default)["width"] = 184.0

# ------------------------------------------------------------------ menus
def make_menu(src, name, x, y, header=None):
    menu, m = clone(src, section, x, y, name=name)
    items = [c for c in node(menu)["children"] if node(c)["type"] == "frame"]
    for c in items:
        _, cy = pos(c)
        move(c, None, cy + 44)
    node(menu)["height"] += 44.0
    rename = make_rename_item(menu, 8, 62, 234)
    if header:
        hid = [c for c in node(menu)["children"] if node(c)["type"] == "text"][0]
        set_text(hid, header, measure_width=True)
        node(hid)["height"] = 26.0
    return menu, rename


menu_start, menu_start_rename = make_menu(MENU_DISC, "Server menu · Rename", 40, 740)
menu_conn, menu_conn_rename = make_menu(MENU_CONN, "Server menu · Rename · connected", 330, 740)
menu_named, menu_named_rename = make_menu(MENU_DISC, "Server menu · Rename · local name", 620, 740, header="Tuesday crew")

# ---------------------------------------------------------------- dialogs
LOCAL_HELP = "Only you see this name. It syncs to your paired devices."
DEVICE_HELP = "Only you see this name. It stays on this computer because you sign in to this server with a password."


def make_dialog(name, x, subtitle, placeholder, value, helper, server_name_action):
    dlg, _ = clone(DLG, section, x, 740, name=name, deep=False)
    node(dlg)["width"], node(dlg)["height"] = 520.0, 320.0
    t, _ = clone(DLG_TITLE, dlg)
    set_text(t, "Rename server", measure_width=True)
    node(t)["height"] = 26.0
    s, _ = clone(DLG_SUBTITLE, dlg)
    set_text(s, subtitle, measure_width=True)
    node(s)["height"] = 20.0
    c, _ = clone(DLG_CLOSE, dlg, name="Close rename server")
    clone(DLG_DIVIDER, dlg)
    label, _ = clone(FORM_LABEL, dlg, 21, 105)
    field, fm = clone(FORM_FIELD, dlg, 21, 132, name="Name")
    node(field)["width"] = 478.0
    ft = fm[FORM_FIELD_TEXT]
    if value:
        set_text(ft, value, measure_width=True, name=False)
        node(ft)["name"] = "Value"
    else:
        set_text(ft, placeholder, measure_width=True, name=False)
        node(ft)["name"] = "Placeholder"
        set_fill(ft, "Muted")
    node(ft)["height"] = 20.0
    help_text, _ = clone(DLG_BODY, dlg, 21, 186)
    set_text(help_text, helper, width=478)
    div, _ = clone(FORM_DIVIDER, dlg)
    node(div)["width"] = 520.0
    cancel, _ = clone(FORM_CANCEL, dlg, 316, 270)
    save, sm = clone(FORM_PRIMARY, dlg, 408, 270, name="Save")
    set_text(sm[expect(10358, "Create")], "Save")
    use = None
    if server_name_action:
        use, um = clone(GHOST_BUTTON, dlg, 11, 270, name="Use server name")
        ut = um[expect(14836, "Sign-in options")]
        w, _ = measure("Use server name", ut)
        node(use)["width"] = float(w + 20)
        node(use)["height"] = 38.0
        move(ut, None, 9.0)
        set_text(ut, "Use server name")
        node(ut)["width"] = float(w + 20)
    return dlg, dict(close=c, cancel=cancel, save=save, field=field, use=use)


dlg_empty, de = make_dialog("Rename server · empty", 900, "Friday Games · fridaygames.example:443",
                            "Friday Games", None, LOCAL_HELP, False)
dlg_named, dn = make_dialog("Rename server · named", 1480, "Friday Games · fridaygames.example:443",
                            "Friday Games", "Tuesday crew", LOCAL_HELP, True)
dlg_device, dd = make_dialog("Rename server · this computer only", 2060, "Night Shift · nightshift.example:8443",
                             "Night Shift", None, DEVICE_HELP, False)

# -------------------------------------------------------------- prototype
# Start screen: ⋯ opens the menu; clicking the rail icon simulates a right-click.
on(m_start[SCREEN_MENU_BTN], CLICK, open_menu(menu_start))
on(m_start[SCREEN_RAIL_ICON], CLICK, navigate(s_rail))

# Right-click menu screen.
on(ctx_rename, CLICK, navigate(s_start), open_dialog(dlg_empty))
on(m_rail[SCREEN_RAIL_ICON], CLICK, navigate(s_start))
on(s_rail, ESC, navigate(s_start))
on(m_rail[SCREEN_MENU_BTN], CLICK, navigate(s_start), open_menu(menu_start))

# Menus.
on(menu_start_rename, CLICK, swap(dlg_empty))
on(menu_conn_rename, CLICK, swap(dlg_empty))
on(menu_named_rename, CLICK, swap(dlg_named))
for menu in (menu_start, menu_conn, menu_named):
    on(menu, ESC, close())

# Empty dialog: click Name to simulate typing; empty Save keeps the server's own name.
on(dlg_empty, ESC, close())
on(dlg_empty, ENTER, navigate(s_start))
on(de["field"], CLICK, swap(dlg_named))
on(de["close"], CLICK, close())
on(de["cancel"], CLICK, close())
on(de["save"], CLICK, navigate(s_start))

# Named dialog.
on(dlg_named, ESC, close())
on(dlg_named, ENTER, navigate(s_named))
on(dn["close"], CLICK, close())
on(dn["cancel"], CLICK, close())
on(dn["save"], CLICK, navigate(s_named))
on(dn["use"], CLICK, navigate(s_start))

# Password-only server variant (not in the flow).
on(dlg_device, ESC, close())
for k in ("close", "cancel", "save"):
    on(dd[k], CLICK, close())

# Local name screen: its ⋯ menu reopens the named dialog.
on(m_named[SCREEN_MENU_BTN], CLICK, open_menu(menu_named))

node(chat)["flows"].append({"name": "Rename a server", "start": s_start, "description": ""})

# ---------------------------------------------------------- plan board
SECTIONS = [
    ("Open rename",
     "The ⋯ menu lists Rename… first, above Default profile… and the other server actions. Right-clicking a server icon in the rail, or pressing "
     "Shift+F10 or the Menu key on it, opens the same items in a menu at the icon; Default profile… appears there "
     "only when it applies. Escape closes the rail menu and returns focus to the icon."),
    ("Edit the name",
     "The dialog opens with focus in Name and its text selected. Enter saves, Escape cancels, and focus returns to "
     "the control that opened the dialog. Names are trimmed, contain no control characters and stop at 64 characters."),
    ("Show or reset the name",
     "Saving an empty field restores the server’s own name; Use server name does the same when a local name exists. "
     "The local name replaces the server’s name in the rail initials and tooltip, the server page heading, the voice "
     "dock and Settings headings. The server page shows the server’s own name and address beneath it."),
    ("Sync and privacy",
     "Only you see a local name. It syncs with your profile to your paired devices, and the latest edit wins. A "
     "server you sign in to with a password only keeps the name on this computer, as the dialog explains. "
     "Invitations and messages to others always use the server’s own name."),
]

plan_right = max(bounds(c)[2] for c in node(plan)["children"])
board, _ = clone(BOARD, plan, plan_right + 80, 0, name="Name a server · local names", deep=False)
title, _ = clone(BOARD_TITLE, board, 28, 24)
set_text(title, "Name a server · local names", measure_width=True)
node(title)["height"] = 32.0
y = 77
for heading, body in SECTIONS:
    div, _ = clone(BOARD_DIVIDER, board, 28, y)
    h, _ = clone(BOARD_HEADING, board, 28, y + 13)
    set_text(h, heading, measure_width=True)
    node(h)["height"] = 26.0
    b, _ = clone(BOARD_BODY, board, 28, y + 45)
    set_text(b, body, width=776)
    y = y + 45 + node(b)["height"] + 23
node(board)["height"] = float(y - 23 + 44)

# ------------------------------------------------------------------ write
d["next_id"] = next_id
doc = json.dumps(d, separators=(",", ":"), ensure_ascii=False).encode()
tmp_out = OUT + ".tmp"
with zipfile.ZipFile(tmp_out, "w") as zout:
    for info in infos:
        zi = zipfile.ZipInfo(info.filename, date_time=info.date_time)
        zi.compress_type = info.compress_type
        zi.create_system = info.create_system
        zi.external_attr = info.external_attr
        data = blobs[info.filename]
        if info.filename == "document.json":
            data = doc
            zi.date_time = time.localtime()[:6]
        zout.writestr(zi, data)
os.replace(tmp_out, OUT)

print(json.dumps({
    "section": section, "screens": [s_start, s_rail, s_named],
    "menus": [menu_start, menu_conn, menu_named], "context_menu": ctx, "tooltip": tooltip,
    "dialogs": [dlg_empty, dlg_named, dlg_device], "board": board,
    "section_pos": pos(section), "board_pos": pos(board), "board_h": node(board)["height"],
    "new_ids": [FIRST_ID, next_id - 1],
}, ensure_ascii=False))
