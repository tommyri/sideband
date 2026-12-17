"""Replay screen-share quality in the shared FigCraft workspace."""
from copy import deepcopy
from io import BytesIO
import json
from pathlib import Path
import zipfile

from display_settings import LIGHT, rgb

TITLE = "Drafts · Screen-share quality (#197)"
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


assert not any(node(key)["name"] == "Choose share quality · #197"
               for key in node(1)["children"]), "Already promoted"
for page in doc["pages"][:]:
    if node(page)["name"] == TITLE:
        assert page == doc["pages"][-1], "Replay against the approved base"
        assert all(node(s)["name"].endswith(" · #197") for s in node(page)["children"])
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
    group.update(name=f"→ {title} · #197", width=w, height=h)
    return group


def light(item):
    for attr, ref in list(item.get("bound", {}).items()):
        token = next((k for k in LIGHT if colors[k][0] == ref), None)
        if token:
            item["bound"].pop(attr)
            item[attr+"s"][0]["color"] = rgb(LIGHT[token])
    for child in item.get("children", []):
        light(node(child))


def center(parent, title, y, width, source=38868, token="Secondary"):
    obj = label(parent, title, 0, y, width, source, token)
    obj.update(align_h="center", auto_resize="height")
    return obj


def tick(parent, x, y):
    box(parent, "Selected", x, y, 18, 18, "Coral", radius=4)
    paint(at(clone(66150, parent), x+3, y+5), "On coral", "stroke")


# Specimens from the approved picker, Green Room and in-room player. Keep
# their source artwork and component instances inside the same workspace.
PRESETS = ("720p30", "1080p30", "1080p60", "1440p30", "1440p60")
RATES = ("2", "4", "8", "8", "16")
HINTS = ("Lower upload", "Everyday sharing", "Smooth motion", "Fine detail", "Detail and motion")
MODES = ("Auto", "Data saver", "Prefer full quality")
RECOMMENDED = 2  # This example has a large source and a 12 Mb/s estimate.
pickers = section("Chat and voice · Choose share quality", 0, 3700, 3070)
sharing = section("Chat and voice · Change quality live", 3190, 6160, 5100)
watching = section("Chat and voice · Playback quality", 8410, 6160, 5010)
rules = section("Interaction plan · Screen-share quality", 13540, 2760, 660)


def caption(index):
    size, fps = PRESETS[index].split("p")
    return f"{size}p · {fps} FPS"


def scene(group, source, title, x, y, skip=()):
    parts = {}
    frame = at(clone(source, group, parts=parts, skip=skip), x, y)
    assert title not in frames
    frame["name"] = title
    frames[title] = frame
    return frame, parts


def dropdown(parent, name, title, x, y, w, dest, h=36):
    control = link(box(parent, name, x, y, w, h, "Raised", edge="Edge"), dest)
    label(control, title, 12, h / 2 - 10, w - 36, 67973, "Ink")
    at(clone(67974, control), w - 22, h / 2 - 2)
    return control


def small(parent, title, x, y, width, token="Secondary"):
    return label(parent, title, x, y, width, 47510, token)


def radio(parent, selected, y):
    if selected:
        paint(at(clone(67976, parent), 13, y-3), "Mint", "stroke")


def option(panel, name, y, height, active, dest, focused=False):
    if focused:
        box(panel, "Keyboard focus", 6, y-2, panel["width"]-12, height+4, "Focus")
    row = box(panel, name, 8, y, panel["width"]-16, height,
              "Voice tint" if active else "Panel", radius=6)
    radio(row, active, height / 2)
    return link(row, dest)


def quality_menu(frame, x, y, index, destination, *, live=False, limited=False, focus=False):
    panel = box(frame, "Share quality", x, y, 392, 320, "Panel", edge="Edge", radius=12)
    label(panel, "Share quality", 18, 12, 205, 8206)
    small(panel, "Target upload", 270, 13, 104).update(align_h="right")
    line(panel, 16, 41, 360)
    for i in range(5):
        disabled = limited and i >= 3
        row = option(panel, caption(i), 48+i*43, 39, i == index,
                     None if disabled else destination(i), focus and i == 3)
        label(row, caption(i), 34, 10, 121, 8206, "Muted" if disabled else "Ink")
        if i == RECOMMENDED:
            small(row, "Recommended", 164, 11, 114, "Mint")
        else:
            small(row, "Unavailable" if disabled else HINTS[i], 164, 11, 120,
                  "Muted" if disabled else "Secondary")
        small(row, f"{RATES[i]} Mb/s", 287, 11, 78, "Muted" if disabled else "Secondary").update(align_h="right")
    line(panel, 16, 267, 360)
    if limited:
        reason = "1440p needs a supported hardware encoder."
    elif live:
        reason = "Changing quality keeps both viewers connected."
    else:
        reason = "Smooth motion fits your estimated 12 Mb/s upload."
    label(panel, reason, 18, 283, 356, 38868, "Secondary")
    return panel


def picker(compact, index, count, *, menu=False, sample=None):
    shape = "compact" if compact else "desktop"
    key = sample or ("Options" if menu else "Picker")
    title = f"{key} · {PRESETS[index]} · {shape}"
    x = 42 + (count % 5) * 730
    y = 58 + (count // 5) * 490 + (1468 if compact else 0)
    frame, items = scene(pickers, 69350 if compact else 67672, title, x, y,
                         skip=(69594, 67972, 69597))
    if compact:
        card = items[69363]
        paint(paint(card, "Voice tint"), "Mint", "stroke")
        tick(card, 222, 16)
        tick(frame, 254, 359)
        items[69601].pop("opacity", None)
    bottom = frame["height"] - 54
    current = f"Picker · {PRESETS[index]} · {shape}"
    expanded = f"Options · {PRESETS[index]} · {shape}"
    share = items[69601 if compact else 67980]
    link(share, current if menu else f"Live · {PRESETS[index]} · {shape}")
    # A narrow picker places the reason above the controls, clear of Cancel.
    hint = ("Recommended for smooth motion on your connection." if index == RECOMMENDED else
            "May exceed your estimated 12 Mb/s upload." if index == 4 else
            "Recommended on this connection · 1080p at 60 FPS")
    if not menu:
        label(frame, hint, 22, bottom-10, frame["width"]-44, 38868,
              "Mint" if index == RECOMMENDED else "Secondary")
    frame["height"] += 24
    for child in frame["children"]:
        item = node(child)
        if item["transform"][5] >= bottom:
            item["transform"][5] += 24
    bottom += 24
    dropdown(frame, "Quality", caption(index), 82, bottom, 156, current if menu else expanded)
    for key in ((69353, 69599) if compact else (67675, 67978)):
        link(items[key], current if menu else "back")
    if menu:
        quality_menu(frame, 82, bottom-328, index, lambda i: f"Picker · {PRESETS[i]} · {shape}",
                     limited=sample == "Hardware unavailable", focus=sample == "Light and keyboard")
    if sample == "Light and keyboard":
        light(frame)
    if sample or (index == RECOMMENDED and not menu):
        flow(title, "Choose Quality, then a preset. Share to try changing quality while live.")


def first_share(compact):
    shape = "compact" if compact else "desktop"
    title = f"First share · {shape}"
    frame, items = scene(pickers, 69350 if compact else 67364, title,
                         42, 58 + (1468 if compact else 0), skip=(69597,))
    if compact:
        tick(frame, 254, 359)
    bottom = frame["height"] - 54
    frame["height"] += 24
    for child in frame["children"]:
        item = node(child)
        if item["transform"][5] >= bottom:
            item["transform"][5] += 24
    label(frame, "Choose a source to see the recommended quality.", 22, bottom-10, 495)
    control = items[69594 if compact else 67662]
    text(node(control["children"][0]), "Recommended", 119)
    control["opacity"] = .65
    source = "Studio" if compact else "Screen 1"
    link(items[69363 if compact else 67377], f"Picker · 1080p60 · {shape}")
    flow(title, f"Select {source} to see the first recommendation. Open Quality, choose 1440p at 30 FPS, then Share.")


for compact in (False, True):
    first_share(compact)
    for pos, index in enumerate((2, 3, 4, 1, 0)):
        picker(compact, index, pos+1)
        picker(compact, index, pos+6, menu=True)
    picker(compact, RECOMMENDED, 11, menu=True, sample="Hardware unavailable")
    picker(compact, RECOMMENDED, 12, menu=True, sample="Light and keyboard")


def dock_scene(group, compact, pos, title, stopped=False):
    x = 44 + (pos % 4)*(820 if compact else 1520)
    y = 58 + (pos // 4)*(666 if compact else 978) + (2940 if compact else 0)
    skip = (72413,) if stopped else (72413, 72410, 47641)
    frame, items = scene(group, 72333 if compact else 47487, title, x, y, skip)
    text(items[72358 if compact else 47535], "Can you show us the new track?", 645)
    text(items[72365 if compact else 47542], "I’ll follow along. Try the part after the break.", 645)
    if stopped:
        return frame, None
    if compact:
        stack = items[72372]
        stack.pop("layout", None)
        at(stack, 0, 383).update(height=217)
        at(items[72384], 0, 140)
        bar = box(stack, "Your share", 0, 84, 760, 56, "Panel", radius=0)
        line(bar, 0, 0, 760)
    else:
        bar = box(items[47615], "Your share", 236, 10, 620, 56, "Panel", radius=0)
        at(items[48104], 13, 1)
        at(clone(70057, items[48103]), 11, 28)
    return frame, bar


def live(compact, index, pos, *, menu=False, issue=None):
    shape = "compact" if compact else "desktop"
    current = f"Live · {PRESETS[index]} · {shape}"
    expanded = f"Change quality · {PRESETS[index]} · {shape}"
    title = f"{issue} · {shape}" if issue else expanded if menu else current
    frame, bar = dock_scene(sharing, compact, pos, title)
    limited = issue == "Upload limited"
    x = 18 if compact else 4
    at(clone(70057, bar), x, 10)
    label(bar, "Studio" if compact else "Screen 1", x+42, 7, 100, 8206)
    small(bar, "2 watching", x, 29, 131)
    bandwidth = box(bar, "Actual quality", x+148, 4, 168, 48, "Panel")
    fps = "59" if PRESETS[index].endswith("60") else "30"
    mbps = "3.2" if limited else ("1.8", "3.8", "7.6", "7.8", "15.4")[index]
    label(bandwidth, f"{fps} FPS · {mbps} Mb/s", 4, 3, 162, 8206)
    small(bandwidth, "Upload limited" if limited else "Stable connection", 4, 25, 160,
          "Secondary" if limited else "Mint")
    right = bar["width"] - (16 if compact else 0)
    dropdown(bar, "Change share quality", caption(index), right-290, 10, 156,
             current if menu else expanded)
    stop = button(bar, "Stop sharing", right-126, 10, 126, f"Stopped · {shape}")
    paint(stop, "Rose tint")
    paint(node(stop["children"][0]), "Alert")
    if menu:
        def apply(i):
            if index == 3 and i == 4:
                return f"Change failed · {shape}"
            return f"Live · {PRESETS[i]} · {shape}"
        quality_menu(frame, 351 if compact else 552, 143 if compact else 498,
                     index, apply, live=True)
    elif issue:
        is_error = issue == "Change failed"
        notice = box(frame, issue, 206 if compact else 844, 284 if compact else 625,
                     536, 86, "Panel", edge="Edge", radius=12)
        label(notice, "Still sharing at 1440p · 30 FPS" if is_error else "Using less bandwidth",
              16, 12, 450, 8206, "Alert" if is_error else "Ink")
        msg = ("The encoder couldn’t start at 60 FPS. Your viewers stayed connected."
               if is_error else "Your upload slowed down. Detail will return as it improves.")
        label(notice, msg, 16, 43, 508, 38868, "Secondary")
        link(at(clone(67675, notice), 488, 6), current)
    elif index == RECOMMENDED:
        link(bandwidth, f"Upload limited · {shape}")
    if issue or (not menu and index == 3):
        flow(title, "Open quality at 1440p30 and choose 1440p60 for a failed change. At 1080p60 select Stable connection to simulate a slower upload.")


for compact in (False, True):
    for pos, index in enumerate((3, 2, 4, 1, 0)):
        live(compact, index, pos)
        live(compact, index, pos+5, menu=True)
    live(compact, 3, 10, issue="Change failed")
    live(compact, 2, 11, issue="Upload limited")
    shape = "compact" if compact else "desktop"
    # The stopped state is a destination only. A real second share must ask
    # for a source again. No loop that silently reselects the previous one.
    stopped, _ = dock_scene(sharing, compact, 12, f"Stopped · {shape}", True)
    at(stopped, 3324 if compact else 4620, 2998 if compact else 3976)


def playback(compact, pos, mode=0, *, menu=False, reduced=False, single=False):
    shape = "compact" if compact else "desktop"
    name = "One quality" if single else MODES[mode]
    if reduced:
        name += " · reduced"
    title = f"{'Playback menu' if menu else 'Playback'} · {name} · {shape}"
    x = 44 + (pos % 4) * (820 if compact else 1520)
    y = 58 + (pos // 4) * (666 if compact else 978) + (2940 if compact else 0)
    frame, items = scene(watching, 71797 if compact else 69917, title, x, y,
                         skip=(70081, 71870) if menu else ())
    player = items[71861 if compact else 70072]
    right = player["width"]-132
    low = reduced or mode == 1
    actual = "360p · 15 FPS" if low else "1440p · 30 FPS"
    current = f"Playback · {name} · {shape}"
    expanded = f"Playback menu · {name} · {shape}"
    if single:
        label(player, actual, right-137, 11, 135, 38868, "Secondary")
    else:
        dropdown(player, "Playback quality", MODES[mode], right-178, 4, 178,
                 current if menu else expanded, h=34)
        stats = label(player, actual, right-300, 11, 118, 38868, "Secondary")
        if mode != 1 and not menu:
            other = MODES[mode] if reduced else MODES[mode] + " · reduced"
            link(stats, f"Playback · {other} · {shape}")
    if reduced and not menu:
        note = "Slow connection · retrying full quality" if compact else "Your connection slowed down. Retrying full quality."
        if compact:
            label(frame, note, 24, 330, 640, 47510, "Mint")
        else:
            label(player, note, 193, 11, 420, 38868, "Mint")
    if menu:
        # A native picture cannot cover a webview menu. Hide it first.
        box(player, "Picture hidden while choosing quality", 1, 42, player["width"]-2,
            player["height"]-43, "Canvas", radius=0)
        panel = box(frame, "Playback quality", 242 if compact else 880,
                    124 if compact else 140, 400, 296, "Panel", edge="Edge", radius=12)
        label(panel, "Playback quality", 18, 13, 250, 8206)
        link(at(clone(67675, panel), 354, 5), current)
        small(panel, f"Receiving {actual}" + ("  ·  Slower connection" if reduced else ""),
              18, 38, 370)
        line(panel, 16, 64, 368)
        details = ("Adjust to keep playback smooth.", "Stay at 360p · 15 FPS to use less data.",
                   "Try 1440p · 30 FPS first. Reduce after repeated stalls.")
        for i, option_name in enumerate(MODES):
            dest = current if i == mode else f"Playback · {option_name} · {shape}"
            row = option(panel, option_name, 71+i*60, 56, i == mode, dest)
            label(row, option_name, 34, 7, 330, 8206, "Mint" if i == mode else "Ink")
            small(row, details[i], 34, 29, 335)
        line(panel, 16, 254, 368)
        small(panel, "Only changes how you watch Mina’s screen.", 18, 266, 370)
    if not menu and (mode == 0 or reduced):
        flow(title, "Try Data saver and Prefer full quality. Click the received resolution to simulate a slowdown or recovery.")


for compact in (False, True):
    for pos, mode in enumerate((0, 1, 2, 0, 2)):
        for menu in (False, True):
            playback(compact, pos*2+int(menu), mode, menu=menu, reduced=pos >= 3)
    playback(compact, 10, single=True)
board(rules, 48, 56, "Choose a starting quality", [
    ("First share", "Start with no source. Select a window or screen to get a recommendation based on size, encoder support and estimated upload. Select that quality by default, with the cursor on."),
    ("A manual choice wins", "Keep a manual choice while switching sources if it still works. Remember quality and cursor per server on this device only after success. Never restore a source."),
    ("Uncertainty and hardware", "Without a useful estimate, suggest up to 1080p at 30 FPS. If a saved setting is unavailable, explain why and select the recommendation. Allow manual choices on slower uploads."),
    ("Keyboard", "Enter or Space opens Quality. Arrows move through choices. Enter selects and returns focus. Escape closes only the menu. Name the checked option, recommendation and unavailable reason."),
])
board(rules, 950, 56, "Change a live share", [
    ("While sharing", "Keep source, audience and Stop sharing visible. Show actual FPS and bitrate beside the chosen preset. At compact width keep the call controls in their own row."),
    ("Apply at a keyframe", "Select a quality to apply. Keep sharing the old picture during setup. Commit only after a decodable first picture. Keep viewers, voice, shared sound and the media clock."),
    ("If a change fails", "Keep the current encoder, selected quality and saved setting. Announce the failure and the setting still in use. Return focus to Quality. Stop sharing cancels a pending change."),
    ("Upload changes", "Explain a reduction caused by the uplink or by viewers falling behind. Recover gradually as the link improves. In this demo select Stable connection at 1080p60 to simulate a dip."),
])
board(rules, 1852, 56, "Choose playback quality", [
    ("Per viewer and share", "Start on Auto. Show the received size and frame rate separately. Use only levels sent by the sharer. When just one exists, show the measurements without a menu."),
    ("Auto and Data saver", "Auto adapts to congestion and recovers after a stable interval. Data saver caps just this subscription to the lower level. Keep the choice through pause, resume, fullscreen and pop-out."),
    ("Prefer full quality", "Favor detail at the highest offered level. After repeated stalls, temporarily step down and explain why. Retry once stable. Never let a single preference slow another viewer."),
    ("Menus and recovery", "Hide the native picture before opening the menu. Escape restores focus and picture if still allowed. In this demo click the resolution in Auto or Prefer full quality to simulate a dip or recovery."),
])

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


# Approved 17 December 2026. The source picker still documents platform
# access, window selection and the remembered per-server controls.
for group, page in ((pickers, node(1)), (sharing, node(1)), (watching, node(1)), (rules, node(1849))):
    bottom = max(node(k)["transform"][5] + node(k)["height"] for k in page["children"])
    at(group, 0, bottom + 120)
    group.update(parent=page["id"], name=group["name"].split(" · ", 1)[1])
    page["children"].append(group["id"])
node(1)["flows"].extend(draft["flows"])
doc["pages"].remove(draft["id"])
del nodes[str(draft["id"])]
doc["current_page"] = 1
text(node(69724), "Open Screens. Never restore a source. Start with the recommendation and cursor on. Remember quality and cursor per server on this device after success.", 784)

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
print(f"Approved #197 · {len(frames)} screens, {len(links)} links, {len(draft['flows'])} flows")
