"""Replay the approved Display and microphone changes on the pre-approval workspace."""
from copy import deepcopy
from io import BytesIO
import json
from pathlib import Path
import sys
import zipfile

import display_settings
import microphone_controls
from welcome_art import path

WORKSPACE = Path(__file__).resolve().parents[1] / "Sideband workspace.figcraft"
TITLE = "Drafts · Display and microphone (#155, #105)"
with zipfile.ZipFile(WORKSPACE) as archive:
    entries = [(entry, archive.read(entry)) for entry in archive.infolist()]
doc = json.loads(next(raw for entry, raw in entries if entry.filename == "document.json"))
nodes = doc["nodes"]


def node(key):
    return nodes[str(key)]


def remove(key):
    for child in nodes.pop(str(key)).get("children", []):
        remove(child)


assert not any(node(key)["name"] == "Display · #155" for key in node(8644)["children"]), "Already applied"
for page in doc["pages"][:]:
    if node(page)["name"] == TITLE:
        assert all(node(s)["name"].endswith((" · #155", " · #105", " · #131")) for s in node(page)["children"])
        doc["pages"].remove(page)
        remove(page)
        if max(map(int, nodes)) < page:
            doc["next_id"] = page

assert node(52676)["name"] == "Audio · shortcuts collapsed"
assert node(55613)["name"] == "Night Shift · desktop"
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


first_new_id = doc["next_id"]
draft = clone(1964, empty=True)
draft.update(name=TITLE, flows=[])
doc["pages"].append(draft["id"])
doc["current_page"] = draft["id"]
frames, links = {}, []


def section(page, name, x, y, columns, rows, issue="#105"):
    item = at(clone(18068, draft, empty=True), x, y)
    item.update(name=f"→ {node(page)['name']} · {name} · {issue}",
                width=columns*800+40, height=rows*640+40)
    return item


def screen(group, slot, key, title, source=44727, skip=(44729,)):
    parts = {}
    frame = at(clone(source, group, parts=parts, skip=skip),
               40+800*(slot % 4), 40+640*(slot // 4))
    frame["name"] = title
    assert key not in frames
    frames[key] = frame
    return parts


def flow(key, description):
    frame = frames[key]
    draft["flows"].append(dict(name=frame["name"], start=frame["id"], description=description))


def link(item, target):
    if target:
        links.append((item, target))
    return item


def button(parent, title, x, y, width, target=None, *, primary=False, disabled=False):
    obj = at(clone(38866 if primary else 43895, parent), x, y)
    obj.update(name=title, width=width)
    text(node(obj["children"][0]), title, width)
    if disabled:
        obj["opacity"] = .55
        return obj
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


def dot(parent, x, y, diameter, color):
    obj = at(clone(1697, parent), x, y)
    obj.update(name=color, width=diameter, height=diameter)
    return paint(obj, color)


def icon(parent, name, x, y, color, *strokes):
    obj = path(clone, at, parent, name, strokes, outline=True)
    obj["stroke"]["weight"] = 1.65
    return paint(at(obj, x, y), color, "stroke")


def rich_label(parent, body, x, y, width, runs, source=38868, color="Secondary"):
    """Keep emphasized and linked words in one editable line of text."""
    item = label(parent, body, x, y, width, source, color)
    for word, face, token in runs:
        offset = body.index(word)
        style = deepcopy(item["style"])
        style.update(font_style=face, fills=[dict(type="solid", color=colors[token][1],
                                                  opacity=1, visible=True, blend="normal")])
        item.setdefault("runs", []).append(dict(start=offset, end=offset+len(word), style=style))
    return item


def board(group, x, y, title, rows):
    parts = {}
    frame = at(clone(28353, group, parts=parts), x, y)
    frame["name"] = title
    text(parts[28354], title, 784)
    for i, (name, body) in enumerate(rows):
        text(parts[28356+i*3], name, 784)
        text(parts[28357+i*3], body, 784)
    return frame


def settings_nav(nav, current="Audio", *, audio="mic-audio", display="display"):
    """Keep the two revised pages in the same Settings shell."""
    for child in nav["children"]:
        item = node(child)
        if item["name"] in ("Updates and build", "Server administration", "Divider"):
            item["transform"][5] += 43
        if current == "Display" and item["name"] == "Audio":
            item.pop("fills", None)
            item.pop("bound", None)
            for key in item["children"]:
                paint(node(key), "Secondary", "stroke" if node(key)["type"] == "vector" else "fill")
            link(item, audio)
    selected = current == "Display"
    row = at(clone(52690 if selected else 52694, nav, empty=True), 8, 229)
    row.update(name="Display", width=nav["width"]-16)
    if selected:
        clone(52691, row)
    else:
        link(row, display)
    token = "Ink" if selected else "Secondary"
    icon(row, "Monitor", 16, 11, token,
         [(1, 0), (15, 0), (16, 1), (16, 10), (15, 11), (1, 11), (0, 10), (0, 1), (1, 0)],
         [(8, 11), (8, 14)], [(4, 14), (12, 14)])
    label(row, "Display", 44, 8, 100, 52696, token)


api = sys.modules[__name__]
microphone_controls.build(api)
display_settings.build(api)
# Put Display first in the editor. Keep the microphone frames first in the
# file so the light theme can use the revised voice controls.
draft["children"].sort(key=lambda k: node(k)["transform"][5] >= 6400)
draft["flows"].sort(key=lambda f: f["start"] != frames["display"]["id"])

for item, key in links:
    action = {"type": "back"} if key == "back" else {"type": "navigate", "dest": frames[key]["id"]}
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

# Approved 15 December 2026. Move the sections without cloning nodes or
# renumbering links. Each flow belongs to its starting frame's final page.
for section_id in draft["children"]:
    group = node(section_id)
    page_name, section_title = group["name"].removeprefix("→ ").split(" · ", 1)
    page = next(node(k) for k in doc["pages"] if node(k)["name"] == page_name)
    bottom = max(node(k).get("transform", [0]*6)[5] + node(k)["height"] for k in page["children"])
    at(group, 0, bottom+120)
    group.update(parent=page["id"], name=section_title)
    page["children"].append(section_id)
    page.setdefault("flows", []).extend(f for f in draft["flows"] if f["start"] in group["children"])
doc["pages"].remove(draft["id"])
del nodes[str(draft["id"])]
doc["current_page"] = 8644


def finish_guides():
    # Retain comments and the old three-mode decision history off the active routes.
    retired = set()
    for group_id in (17238, 17239):
        group = node(group_id)
        group["name"] = "Archive · " + group["name"]
        retired.update(group["children"])
    archive = at(clone(18068, node(1), empty=True), 0,
                 max(node(k)["transform"][5]+node(k)["height"] for k in node(1)["children"][:-1])+120)
    archive.update(name="Archive · Open microphone · #103", width=1180, height=680)
    for key, x in ((52242, 40), (52396, 352)):
        item = node(key)
        node(item["parent"])["children"].remove(key)
        at(item, x, 40)["parent"] = archive["id"]
        archive["children"].append(key)
        retired.add(key)

    def active(item):
        while "parent" in item:
            item = node(item["parent"])
            if item["name"].startswith(("Archive", "Drafts")):
                return False
        return True

    def navigate(item, dest):
        item["interactions"] = deepcopy(node(8712)["interactions"])
        item["interactions"][0]["actions"] = [dict(type="navigate", dest=dest)]

    for page in (node(1), node(8644)):
        page["flows"] = [f for f in page["flows"] if f["start"] not in retired]
    for flow in node(1)["flows"]:
        flow["name"] = flow["name"].replace("Dropped call", "Voice interrupted").replace("in a call", "in voice")

    # Settings and #103 entered these examples through prototype links.
    for key in (8166, 18335, 18622):
        navigate(node(key), frames["mic-menu"]["id"])
    navigate(node(8712), frames["mic-audio"]["id"])
    navigate(node(17229), frames["mic-moved"]["id"])
    text(node(17230), "Talking mode", 285)
    text(node(17231), "Set up push-to-talk or use voice activation", 365)
    parts = {}
    entry = at(clone(17229, node(8646), parts=parts), 469, 842)
    entry["name"] = "Display"
    text(parts[17230], "Display", 285)
    text(parts[17231], "Theme, size, time and message spacing", 365)
    navigate(entry, frames["display"]["id"])

    for key, value in {
        1862: "Compact voice layout",
        1890: "At minimum size, keep two short messages visible while replying in voice. A failed send retains its draft.",
        1910: "The room name joins and opens its chat. Use the bubble to browse without switching rooms.",
        3949: "Invitations and interrupted voice",
        3962: node(3962)["characters"].replace("Restore the call", "Restore voice"),
        10802: node(10802)["characters"].replace("current call", "voice connection"),
        17262: "Choose Push-to-talk while Voice activation is live. Show the active mode and key setup. Apply only with a usable shortcut. Keep the live mode until the device confirms the change.",
        52661: node(52661)["characters"].replace("the call", "voice"),
        59967: node(59967)["characters"].replace("join a call", "join voice"),
    }.items():
        text(node(key), value, node(key)["width"])

    # Keep the existing geometry and all links in the shared Settings shell.
    for item in list(nodes.values()):
        if item["id"] >= first_new_id or not active(item):
            continue
        if item["name"] == "Settings sections" and item["type"] == "frame":
            settings_nav(item, display=None)
            row = node(item["children"][-1])
            navigate(row, frames["display"]["id"])
            item["children"].insert(6, item["children"].pop())
        if item["type"] == "instance" and item["name"] == "Hold to talk":
            # This is static status. Detach from the former action component.
            child = node(item["children"][0])
            for prop in ("component", "source", "props", "interactions", "fills", "strokes", "bound"):
                item.pop(prop, None)
            item.update(type="frame", name="Microphone status")
            child.pop("interactions", None)
            paint(text(child, "Hold Space", 110), "Secondary")
        if item["type"] == "text":
            value = item["characters"]
            updated = value.replace("Open microphone", "Voice activation").replace(
                "Audio transmits automatically while you are unmuted.", "Your microphone transmits when it detects speech."
            ).replace("Unmute in the call dock", "Unmute in voice controls").replace(
                "Hold Space or press and hold the talk button to speak.",
                "Hold Space to speak while Sideband is focused."
            ).replace("Push to talk", "Push-to-talk")
            if updated != value:
                text(item, updated, item["width"])
        for interaction in item.get("interactions", []):
            for action in interaction["actions"]:
                assert action.get("dest") not in retired, (item["id"], action)

finish_guides()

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
print(f"Approved #155, #105 and #131 · {len(frames)} screens, {len(links)} links, {len(draft['flows'])} flows")
