"""Replay the share picker in the shared FigCraft workspace."""
from copy import deepcopy
from io import BytesIO
import json
from pathlib import Path
import zipfile

from display_settings import LIGHT, rgb
from welcome_art import path

TITLE = "Drafts · Share picker (#107)"
WORKSPACE = Path(__file__).resolve().parents[1] / "Sideband workspace.figcraft"
with zipfile.ZipFile(WORKSPACE) as archive:
    entries = [(entry, archive.read(entry)) for entry in archive.infolist()]
doc = json.loads(next(raw for entry, raw in entries if entry.filename == "document.json"))
nodes = doc["nodes"]


def node(key):
    return nodes[str(key)]


def remove(key):
    for child in nodes.pop(str(key)).get("children", []):
        remove(child)


assert not any(node(key)["name"] == "Share picker · #107"
               for key in node(1)["children"]), "Already promoted"
for page in doc["pages"][:]:
    if node(page)["name"] == TITLE:
        assert all(node(s)["name"].endswith(" · #107") for s in node(page)["children"])
        doc["pages"].remove(page)
        remove(page)
        if max(map(int, nodes)) < page:
            doc["next_id"] = page

colors = {v["name"]: (v["id"], next(iter(v["values"].values()))["value"])
          for v in doc["variables"]["variables"]
          if v["collection"] == "VariableCollectionId:1" and v["resolvedType"] == "color"}


def paint(item, token, field="fill"):
    ref, color = colors[token]
    item.setdefault("bound", {})[field] = ref
    item[field+"s"] = [dict(type="solid", color=color, opacity=1, visible=True, blend="normal")]
    return item


def clone(source, parent=None, *, empty=False, parts=None, skip=()):
    item = deepcopy(node(source))
    key = doc["next_id"]
    doc["next_id"] += 1
    nodes[str(key)] = item
    item["id"] = key
    if parts is not None:
        parts[source] = item
    if parent is not None:
        item["parent"] = parent["id"]
        parent["children"].append(key)
    for prop in ("interactions", "reactions"):
        item.pop(prop, None)
    item.get("bound", {}).pop("visible", None)
    if "children" in item:
        children, item["children"] = item["children"], []
        if not empty:
            for child in children:
                if child not in skip:
                    clone(child, item, parts=parts, skip=skip)
    return item


def at(item, x, y):
    item["transform"] = [1, 0, 0, 1, x, y]
    return item


def text(item, label, width):
    item.update(name=label, characters=label, width=width)
    parent = node(item["parent"])
    if "Label" in parent.get("props", {}):
        parent["props"]["Label"] = label
    return item


def label(parent, title, x, y, width, source=38868, token=None):
    obj = text(at(clone(source, parent), x, y), title, width)
    return paint(obj, token) if token else obj


draft = clone(1964, empty=True)
draft.update(name=TITLE, flows=[])
doc["pages"].append(draft["id"])
doc["current_page"] = draft["id"]
frames, links = {}, []


def flow(key, description):
    frame = frames[key]
    draft["flows"].append(dict(name=frame["name"], start=frame["id"], description=description))


def link(item, target):
    if target:
        links.append((item, target))
    return item


def button(parent, title, x, y, width, target=None, *, primary=False):
    obj = at(clone(38866 if primary else 43895, parent), x, y)
    obj.update(name=title, width=width)
    text(node(obj["children"][0]), title, width)
    return link(obj, target)


def box(parent, name, x, y, w, h, token="Raised", *, edge=None, radius=8):
    item = at(clone(43874, parent, empty=True), x, y)
    item.update(name=name, width=w, height=h)
    item["corners"]["radii"] = [radius]*4
    paint(item, token)
    if edge:
        paint(item, edge, "stroke")
    return item


def line(parent, x, y, w, h=1, color="Edge"):
    obj = at(clone(44736, parent), x, y)
    obj.update(width=w, height=h)
    return paint(obj, color)


def board(group, x, y, title, rows):
    parts = {}
    frame = at(clone(28353, group, parts=parts), x, y)
    frame["name"] = title
    text(parts[28354], title, 784)
    for i, (name, body) in enumerate(rows):
        text(parts[28356+i*3], name, 784)
        text(parts[28357+i*3], body, 784)
    return frame




def section(title, y, w, h):
    group = at(clone(18068, draft, empty=True), 0, y)
    group.update(name=f"→ {title} · #107", width=w, height=h)
    return group


def light(item):
    for attr, ref in list(item.get("bound", {}).items()):
        token = next((k for k in LIGHT if colors[k][0] == ref), None)
        if token:
            item["bound"].pop(attr)
            item[attr+"s"][0]["color"] = rgb(LIGHT[token])
    for child in item.get("children", []):
        light(node(child))


def solid(obj, hex_color):
    obj.pop("bound", None)
    obj["fills"] = [dict(type="solid", color=rgb(hex_color), visible=True, opacity=1, blend="normal")]


def art(parent, index, width, height):
    # Local sample sources. Never capture or embed anyone's desktop.
    panel = box(parent, "Local thumbnail", 8, 8, width, height, "Canvas", radius=5)
    def block(name, x, y, w, h, color, r=2):
        solid(box(panel, name, x, y, w, h, radius=r), color)
    def peaks(x, y, step):
        for i, shade in enumerate(["978fc5", "756aa5", "383b6b"]):
            points = [(x, height), (x, y+20*i)]
            for j in range(1, 10):
                points.append((x+j*step, y+20*i+((j*17+i*9) % 23)-11))
            points.append((x+9*step, height))
            solid(path(clone, at, panel, "Ridge", [points]), shade)
    if index in (0, 4):
        solid(panel, "f6b6a3")
        block("Sun", width*.6, 16, 36, 36, "ffe3ae", 18)
        peaks(0, height*.43, width/9)
        if index == 0:
            block("Desktop menu", 0, 0, width, 8, "423852", 0)
            for j in range(5):
                block("Menu item", 8+17*j, 3, 11, 2, "facebc")
            block("Desktop dock", width/2-58, height-24, 116, 20, "242645", 6)
            for j, color in enumerate(["eb886c","e4b372","6eafbc","aed5bd","9594cc","e6aeaf","f8e6ba"]):
                block("App", width/2-51+j*15, height-20, 12, 12, color, 3)
    elif index in (1, 2):
        solid(panel, "212934")
        block("Toolbar", 0, 0, width, 14, "394350", 0)
        block("Transport", width/2-21, 3, 42, 8, "121922")
        for i in range(3):
            block("Window control", 6+i*6, 5, 4, 4, ["dc897f", "ead8a0", "80bda8"][i])
        for j, accent in enumerate(["78b8c5", "dc907f", "ba9ada", "e6b270"]):
            y = 19+j*(height-20)/4
            block("Track", 4, y, 30, (height-20)/4-4, "353f4d")
            block("Meter", 9, y+4, 16, 3, accent)
            for k in range(3):
                span = (width-40)/3
                left = 37+k*span
                if (j+k) % 4 != 2:
                    block("Clip", left, y, span-3, (height-20)/4-4, accent)
                    for n in range(int((span-6)/3)):
                        h = 2+(n*7+3*j+k) % int((height-20)/4-8)
                        block("Wave", left+3+3*n, y+(height-20)/8-2-h/2, 1.5, h, "394054")
        block("Playhead", width*.57, 15, 1, height-15, "f7eee4")
    else:
        solid(panel, "f9f4e9")
        block("Toolbar", 0, 0, width, 12, "e3dccb")
        block("Title", 19, 23, width*.48, 6, "494153")
        for j, portion in enumerate([.75,.67,.62,.35,.75,.54,.49]):
            block("Line", 19, 39+j*7+(j//4)*6, width*portion, 2.5, "968d87")


def center(parent, title, y, width, source=38868, token="Secondary"):
    obj = label(parent, title, 0, y, width, source, token)
    obj.update(align_h="center", auto_resize="height")
    return obj


def tick(parent, x, y):
    box(parent, "Selected", x, y, 18, 18, "Coral", radius=4)
    paint(at(clone(66150, parent), x+3, y+5), "On coral", "stroke")


def tile(frame, x, width, idx, selected, target, focus=False, unavailable=False):
    title, subtitle = [
        ("Screen 1 · Built-in display", "3024 × 1964"),
        ("Screen 2 · Studio Display", "5120 × 2880"),
        ("Studio", "Night Shift · Mix 03"),
        ("Notes", "Episode outline"),
        ("Gallery", "Midnight ridge"),
    ][idx]
    height = 150 if idx < 2 else 116
    if focus:
        box(frame, "Keyboard focus", x-4, 132, width+8, height+74, "Focus", radius=12)
        box(frame, "Focus inset", x-2, 134, width+4, height+70, "Panel", radius=10)
    card = link(box(frame, title, x, 136, width, height+66,
                    "Voice tint" if selected else "Raised",
                    edge="Mint" if selected else "Edge"), target)
    if unavailable:
        area = box(card, "Preview missing", 8, 8, width-16, height, "Canvas")
        center(area, "Preview unavailable", 48, width-16)
    else:
        art(card, idx, width-16, height)
    if selected:
        tick(card, width-34, 16)
    left = 12
    if idx >= 2:
        left = 48
        icon = box(card, "App icon", 12, height+23, 26, 26, ["Avatar lilac","Avatar sand","Avatar sage"][idx-2])
        if idx == 2:
            for j, h in enumerate([6,14,10,5]):
                line(icon, 6+4*j, 13-h/2, 2, h, "Canvas")
        elif idx == 3:
            for j in range(3):
                line(icon, 6, 8+j*5, 14-2*j, 2, "Canvas")
        else:
            paint(path(clone, at, icon, "Landscape", [[(4,18),(12,7),(16,14),(19,10),(23,18)]]), "Canvas")
    label(card, title, left, height+16, width-left-6, 8206)
    label(card, subtitle, left, height+36, width-left-6)


group = section("Chat and voice · Share picker", 0, 2240, 2584)


def picker(key, name, *, window=False, picked=None, state=None, small=False, bright=False):
    w = 568 if small else 680
    h = 438 if state is None and not window else 404
    if state in ("permission", "portal"):
        h = 310
    if state == "failed":
        h += 34
    col, row = len(frames) % 3, len(frames) // 3
    frame = frames[key] = box(group, name, 48+732*col, 58+504*row, w, h,
                              "Panel", edge="Edge", radius=14)
    label(frame, "Choose what to share", 22, 16, w-90, 8205)
    label(frame, "Only video is shared. Voice settings control your microphone.", 22, 52, w-44)
    closer = box(frame, "Close screen picker", w-56, 14, 36, 36, "Raised")
    paint(clone(66129, closer), "Secondary", "stroke")
    if state == "permission":
        label(frame, "Screen Recording access needed", 22, 98, w-150, 8206)
        label(frame, "Allow Sideband in System Settings → Privacy & Security → Screen & System Audio Recording. Then reopen Sideband if prompted and refresh.", 22, 128, w-54)
        button(frame, "Refresh", 22, 182, 92, "screens")
    elif state == "portal":
        p = link(box(frame, "System picker", 22, 96, w-44, 104,
                     "Voice tint" if picked else "Raised", edge="Mint" if picked else "Edge"), "portal-picked")
        label(p, "System picker", 44, 18, w-100, 8206)
        label(p, "Select Share to choose and approve a screen or window in the system dialog.", 44, 46, w-108)
        box(p, "Radio", 16, 20, 16, 16, "Mint" if picked else "Canvas", edge="Muted", radius=8)
    else:
        line(frame, 22, 117, w-44)
        for i, (title, tab) in enumerate([("Screens","screens"),("Windows","windows")]):
            active = bool(i) == window
            x = 22+96*i
            tab_obj = link(box(frame, title, x, 78, 96, 38, "Panel", radius=0), tab)
            center(tab_obj, title, 9, 96, 8206, "Ink" if active else "Secondary")
            if active:
                line(frame, x, 115, 96, 3, "Coral")
        button(frame, "Refresh", w-114, 76, 92, "screens" if state == "loading" else "loading")
        if state in ("empty", "loading"):
            center(frame, "No windows available" if state == "empty" else "Loading screens and windows…", 204, w, 8206)
            if state == "empty":
                center(frame, "Open a window, then select Refresh.", 232, w)
        else:
            count = 3 if window and not small else 2
            width = (w-44-12*(count-1))/count
            for i in range(count):
                idx = i+2 if window else i
                tile(frame, 22+i*(width+12), width, idx, idx == picked,
                     ("window" if i == 0 else "focus" if i == 1 else "missing") if window else ("chosen" if not i else "light"),
                     key == "focus" and i == 1, key == "missing" and i == 2)
        if state == "failed":
            label(frame, "Couldn’t start sharing. Refresh and choose a source again.", 22, 332, w-44, token="Alert")
    y = h-70
    line(frame, 0, y, w)
    label(frame, "Quality", 22, y+24, 54, 8206)
    quality = box(frame, "Quality", 82, y+16, 156, 36, "Raised", edge="Edge")
    label(quality, "720p · 30 FPS" if small else "1080p · 30 FPS", 10, 8, 126, token="Ink")
    paint(path(clone, at, quality, "Options", [[(130,15),(135,20),(140,15)]], outline=True), "Ink", "stroke")
    if small:
        box(frame, "Cursor off", 254, y+25, 18, 18, "Canvas", edge="Muted", radius=4)
    else:
        tick(frame, 254, y+25)
    label(frame, "Show cursor", 280, y+24, 98, token="Ink")
    cancel = button(frame, "Cancel", w-198, y+16, 84)
    share = button(frame, "Share", w-104, y+16, 82, primary=True)
    if picked is None:
        share["opacity"] = .42
    else:
        link(share, "failed" if window else "screens")
    for obj in (closer, cancel):
        obj["interactions"] = [dict(trigger=dict(type="onClick"), actions=[dict(type="back")],
                                     transition=dict(type="instant"), duration_ms=300, easing="easeOut")]
    if bright:
        light(frame)


picker("screens", "Screens · Fresh")
picker("chosen", "Screens · Selected", picked=0)
picker("light", "Screens · Light", picked=1, bright=True)
picker("windows", "Windows · Fresh", window=True)
picker("window", "Windows · Selected", window=True, picked=2)
picker("focus", "Windows · Keyboard focus", window=True, picked=3)
picker("missing", "Windows · Preview unavailable", window=True, picked=4)
picker("failed", "Windows · Start failed", window=True, state="failed", picked=2)
picker("small", "Windows · 125% at 760 × 600", window=True, small=True)
picker("empty", "Windows · Empty", window=True, state="empty")
picker("loading", "Screens · Refreshing", state="loading")
picker("permission", "macOS · Access missing", state="permission")
picker("portal", "Wayland · System picker", state="portal")
picker("portal-picked", "Wayland · Selected", state="portal", picked=True)
flow("screens", "Select a screen or open Windows. Choose Studio and Share to see a failed start.")
flow("small", "A different server remembers 720p at 30 FPS with the cursor off.")
flow("empty", "No usable windows. Refresh reloads both tabs.")
flow("permission", "Only show help while Screen Recording permission is missing.")
flow("portal", "Choose the system picker before opening the portal.")
rules = section("Interaction plan · Share picker", 2660, 950, 640)
board(rules, 52, 54, "Choosing a share", [
    ("Start with no selection",
     "Open Screens. Never restore a source. Remember quality and cursor on this device per server after a successful start. Default to 1080p at 30 FPS with the cursor visible."),
    ("Find a source",
     "Show local thumbnails only for the active tab. Use the app icon when available and a window symbol otherwise. Skip Sideband, untitled and zero-size windows. Refresh or changing tabs clears the choice."),
    ("Keyboard and feedback",
     "Left and Right switch tabs. Tab enters the radio group. Arrows select a source. Enter on a chosen source shares. Escape cancels. Announce loading, errors and empty results. A missing preview does not prevent sharing."),
    ("Platform and privacy",
     "On Wayland offer one system picker. Share opens the portal for final approval. Only missing macOS access shows Screen Recording help. Never save titles, IDs or previews. Sending video does not change microphone state."),
])

for item, key in links:
    action = {"type": "navigate", "dest": frames[key]["id"]}
    assert "interactions" not in item, f"Duplicate action on {item['name']}"
    item["interactions"] = [{
        "trigger": {"type": "onClick"}, "actions": [action],
        "transition": {"type": "instant"}, "duration_ms": 300, "easing": "easeOut",
    }]

# Every walkthrough stays on this page. Exclude reference boards and masters.
screens = {frame["id"] for frame in frames.values()}
seen = set()
pending = [flow["start"] for flow in draft["flows"]]
while pending:
    key = pending.pop()
    if key in seen:
        continue
    seen.add(key)
    item = node(key)
    pending.extend(item.get("children", []))
    for interaction in item.get("interactions", []):
        for action in interaction["actions"]:
            if action["type"] != "back":
                assert action["type"] == "navigate" and action["dest"] in screens
                pending.append(action["dest"])
assert screens <= seen, [node(key)["name"] for key in screens - seen]


# Approved 15 December. Keep the original light specimen for decision history.
node(66125)["name"] = "Archive · Light · Choose what to share"
for item in list(nodes.values()):
    if item["name"] != "Share screen" or item["type"] != "instance":
        continue
    owner = node(node(item["parent"])["parent"])
    section_name = node(owner["parent"])["name"]
    if section_name.endswith((" · #102", " · #103", " · #155")):
        item["interactions"] = deepcopy(node(65485)["interactions"])
        dest = "light" if item["id"] == 65485 else "screens"
        item["interactions"][0]["actions"][0]["dest"] = frames[dest]["id"]
for section_obj, page in ((group, node(1)), (rules, node(1849))):
    bottom = max(node(k)["transform"][5]+node(k)["height"] for k in page["children"])
    at(section_obj, 0, bottom+120)
    section_obj.update(parent=page["id"], name="Share picker · #107")
    page["children"].append(section_obj["id"])
node(1)["flows"].extend(draft["flows"])
doc["pages"].remove(draft["id"])
del nodes[str(draft["id"])]
doc["current_page"] = 1

output = BytesIO()
with zipfile.ZipFile(output, "w") as archive:
    for entry, raw in entries:
        if entry.filename == "document.json":
            raw = json.dumps(doc, ensure_ascii=False, separators=(",", ":")).encode()
        archive.writestr(entry, raw)
with zipfile.ZipFile(output) as result:
    assert result.testzip() is None
if output.getvalue() != WORKSPACE.read_bytes():
    WORKSPACE.write_bytes(output.getvalue())
print(f"Approved #107 · {len(frames)} screens, {len(links)} links, {len(draft['flows'])} flows")
