"""Replay the Settings → Notifications sound controls in the shared FigCraft workspace."""
from copy import deepcopy
from io import BytesIO
import json
from pathlib import Path
import zipfile

from display_settings import LIGHT, rgb
from welcome_art import path

TITLE = "Drafts · Notification sounds (#111)"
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


assert not any(node(key)["name"] == "Notification sounds · #111"
               for key in node(8644)["children"]), "Already promoted"
for page in doc["pages"][:]:
    if node(page)["name"] == TITLE:
        assert all(node(s)["name"].endswith(" · #111") for s in node(page)["children"])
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
    group.update(name=f"→ {title} · #111", width=w, height=h)
    return group


def light(item):
    for attr, ref in list(item.get("bound", {}).items()):
        token = next((k for k in LIGHT if colors[k][0] == ref), None)
        if token:
            item["bound"].pop(attr)
            item[attr+"s"][0]["color"] = rgb(LIGHT[token])
    for child in item.get("children", []):
        light(node(child))


def switch(parent, title, x, y, enabled, target=None):
    obj = at(clone(8213 if enabled else 8208, parent), x, y)
    obj["name"] = title + " switch"
    return link(obj, target)


def preview(parent, title, x, y, *, quiet, playing, focus, target):
    if focus:
        box(parent, "Keyboard focus", x-4, y-4, 108, 42, "Focus", radius=11)
        box(parent, "Focus inset", x-2, y-2, 104, 38, "Canvas", radius=9)
    obj = box(parent, "Preview "+title, x, y, 100, 34,
              "Voice tint" if playing else "Raised", edge="Mint" if playing else "Edge")
    if playing:
        for i,h in enumerate((6,14,10,6)):
            box(obj, "Playback", 11+i*3.6, 17-h/2, 2, h, "Mint", radius=1)
    else:
        paint(path(clone, at, obj, "Play", [[(14,11), (24,17), (14,23)]]), "Ink")
    label(obj, "Playing" if playing else "Preview", 32, 7, 68, 8206, "Mint" if playing else "Ink")
    if quiet:
        obj["opacity"] = .5
    else:
        link(obj, target)


controls = section("Settings · Notification sounds", 0, 2720, 2488)
groups = (
    ("Messages", ("Direct messages", "Mentions", "Channel messages")),
    ("Voice", ("Joined voice", "Left voice", "Mute", "Unmute", "Deafen")),
    ("Connection", ("Connection lost", "Connection restored")),
)


def settings(slot, key, title, *, wide=False, zoom=False, off=False, quiet=False, end=False):
    w, h = (568,448) if zoom else (852 if wide else 720,556)
    left = 16 if zoom else (254 if wide else 242)
    right = w - (16 if zoom else 24)
    width = right-left
    parts = {}
    frame = clone(8174, controls, skip=tuple(node(8174)["children"][2:])+((8180,) if zoom else ()),
                  parts=parts)
    at(frame, 40+892*(slot%3), 40+612*(slot//3))
    frame.update(name=title, width=w, height=h)
    frames[key] = frame
    parts[8175]["width"] = parts[8179]["width"] = w
    at(parts[8177], w-46, 9)
    if wide:
        parts[8180]["width"] = 230
        at(parts[8181], 229, 0)
        for child in parts[8180]["children"][1:]:
            node(child)["width"] += 12
    if zoom:
        label(frame, "Settings section", 16, 62, 200)
        picker = box(frame, "Settings section", 16, 85, w-32, 36, "Panel", edge="Edge")
        label(picker, "Notifications", 12, 8, 170, 8206)
        caret = path(clone, at, picker, "Choose section", [[(w-64,15), (w-58,21), (w-52,15)]],
                     outline=True)
        paint(caret, "Secondary", "stroke")
    top = 137 if zoom else 74
    bottom = h-57
    label(frame, "Notifications", left, top, 250, 8205)
    line(frame, left, bottom, width)
    button(frame, "Close", right-272, bottom+12, 132)
    button(frame, "Save settings", right-132, bottom+12, 132,
           "saved" if key in ("off","playing","saved") else None, primary=True)
    if key == "saved":
        label(frame, "Settings saved.", left, bottom+20, width-284, 8206, "Mint")
    top += 44
    body = box(frame, "Notification settings", left-4, top, width+8, bottom-top, "Canvas", radius=0)
    start = key == "top"
    if start:
        for i, (name, detail, enabled) in enumerate((
            ("Do not disturb", "Silence sounds and desktop notifications.", False),
            ("Desktop notifications", "Show alerts when Sideband is in the background.", True),
            ("Show message text", "Include message text in desktop notifications.", False),
        )):
            y = 4 + 67*i
            label(body, name, 4, y, width-70, 8206)
            label(body, detail, 4, y+22, width-66)
            switch(body, name, width-42, y+6, enabled, "quiet" if not i else None)
            if i != 2:
                line(body, 4, y+54, width)
        button(body, "Save and send test notification", 4, 199, 270)
        label(body, "Your system can block desktop notifications.", 4, 242, width)
        line(body, 4, 277, width)
    y = 294 if start else 4
    if not end:
        link(label(body, "Sounds", 4, y, 132, 28356), "messages" if start else "top")
        label(body, "On this device", width-166, y+3, 170)["align_h"] = "right"
        detail = "Preview any sound, even when it’s off. Volume follows Audio settings."
        if quiet:
            detail = "Do not disturb is on. Turn it off and save to hear previews."
        elif key == "error":
            detail = "Can’t play a preview. Check your output device in Audio settings."
        elif key == "volume":
            detail = "Volume is off. Raise Master and Cue volume in Audio settings."
        label(body, detail, 4, y+30, width, 8207, "Alert" if key=="error" else "Secondary")
        y += 65
    for index,(group,events) in enumerate(groups):
        if start or (index==0 and end) or (index==2 and not end) or (index==1 and zoom):
            continue
        jump = "end" if index==1 and key=="messages" else "messages" if index==1 and end else None
        link(label(body, group, 4, y, 144, 8206, "Secondary"), jump)
        line(body, 118, y+10, width-114)
        y += 25
        for event in events:
            if y+39 > body["height"]:
                break
            dm = event=="Direct messages"
            selected = dm and off
            playing = dm and key=="playing"
            label(body, event, 4, y+10, width-180, 8206)
            action = None
            if dm:
                action = {"off":"playing", "playing":"off", "error":"playing"}.get(key)
            preview(body, event, width-162, y+3, quiet=quiet or key=="volume",
                    playing=playing, focus=dm and key=="light", target=action)
            toggle = None
            if dm and key in ("messages","saved","off","playing"):
                toggle = "messages" if selected else "off"
            switch(body, event, width-42, y+7.5, not selected, toggle)
            y += 41
        y += 11
    pos = 0 if start else .55 if end else .29
    box(frame, "Scroll position", right+8, top+round(pos*(bottom-top)),
        4, 55 if zoom else 90, "Muted", radius=2)
    if key == "light":
        light(frame)


settings(0, "top", "Notifications · Overview")
settings(1, "messages", "Sounds · Messages")
settings(2, "end", "Sounds · Voice and connection", end=True)
settings(3, "off", "Sounds · Direct messages off", off=True)
settings(4, "playing", "Sounds · Preview while off", off=True)
settings(5, "saved", "Sounds · Saved", off=True)
settings(6, "quiet", "Sounds · Do not disturb", quiet=True)
settings(7, "volume", "Sounds · Volume off")
settings(8, "error", "Sounds · Output unavailable", off=True)
settings(9, "light", "Sounds · Light and keyboard", wide=True, off=True)
settings(10, "zoom", "Sounds · 125% at 760 × 600", zoom=True)
settings(11, "wide", "Sounds · Voice and connection · desktop", wide=True, end=True)

flow("top", "Choose Sounds to scroll. Switch Direct messages off, preview it and save.")
flow("messages", "Select Voice to scroll to the remaining sounds.")
flow("volume", "Previews are unavailable at zero volume.")
flow("error", "Retry Preview next to Direct messages.")
flow("light", "Check keyboard focus, light colors and an off switch.")
flow("zoom", "Read the compact layout with larger text and controls.")
flow("wide", "Review Voice and Connection in the wider window.")

plan = section("Interaction plan · Notification sounds", 2590, 920, 610)
board(plan, 40, 40, "Notification sounds", [
    ("Settings → Notifications → Sounds",
     "Scroll between desktop alerts and server settings. In the prototype, choose Sounds, then Voice to scroll. Tab to each preview or switch. Announce the event name, control and switch state. Space toggles a switch."),
    ("Preview without changing settings",
     "Press Enter or Space to play one local sound, even if its switch is off. Keep focus there. Show Playing during playback, then restore Preview. Use the Audio output, master and cue volumes. Never open the microphone."),
    ("When sound is unavailable",
     "Disable previews during Do not disturb or at zero volume. Keep switches editable and explain how to hear sounds again. If playback fails, announce the reason and allow another try without losing edits."),
    ("Save settings",
     "Apply the switches to this device in and out of voice. A muted server stays quiet. Desktop alerts, channel levels and unread counts are independent. Close discards unsaved edits. If saving fails, keep them for retry."),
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


# Approved 15 December. Preserve the original board and its decisions in Archive.
def active(item):
    while "parent" in item:
        item = node(item["parent"])
        if item["name"].startswith(("Archive", "Drafts")):
            return False
    return True


def redirect(value):
    if isinstance(value, list):
        for part in value:
            redirect(part)
    if isinstance(value, dict):
        if value.get("dest") == 8174:
            value["dest"] = frames["top"]["id"]
        for part in value.values():
            redirect(part)


node(8793)["name"] = "Archive · Notifications"
text(node(8722), "Desktop alerts, sounds and message previews", 351)
for item in nodes.values():
    if "interactions" in item and active(item):
        redirect(item["interactions"])

# Keep Settings navigation and the original pending-edit exit rules.
for frame in frames.values():
    frame["interactions"] = deepcopy(node(8174)["interactions"])
    for child in map(node, frame["children"]):
        if child["name"] == "Settings header":
            node(child["children"][1])["interactions"] = deepcopy(node(8177)["interactions"])
        if child["name"] == "Settings sections":
            for old, new in zip(node(8180)["children"], child["children"]):
                if "interactions" in node(old):
                    node(new)["interactions"] = deepcopy(node(old)["interactions"])
        if child["name"] == "Close":
            child["interactions"] = deepcopy(node(8222)["interactions"])

for group, page in ((controls, node(8644)), (plan, node(1849))):
    bottom = max(node(k)["transform"][5]+node(k)["height"] for k in page["children"])
    at(group, 0, bottom+120)
    group.update(parent=page["id"], name="Notification sounds · #111")
    page["children"].append(group["id"])
node(8644)["flows"].extend(draft["flows"])
doc["pages"].remove(draft["id"])
del nodes[str(draft["id"])]
doc["current_page"] = 8644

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
print(f"Approved #111 · {len(frames)} screens, {len(links)} links, {len(draft['flows'])} flows")
