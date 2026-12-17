"""Replay screen-sharing privacy in the shared FigCraft workspace."""
from copy import deepcopy
from io import BytesIO
import json
from pathlib import Path
import zipfile

from display_settings import LIGHT, rgb
from welcome_art import path

TITLE = "Drafts · Share privacy (#199)"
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

# Rebuild only this task's draft. Preserve all approved node IDs and comments.
assert not any(n.get("name") == "Share privacy · #199" for n in nodes.values())
for page in doc["pages"][:]:
    if node(page)["name"] == TITLE:
        assert page == doc["pages"][-1], "Replay against the approved base"
        assert all(node(s)["name"].endswith(" · #199") for s in node(page)["children"])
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
    group.update(name=f"→ {title} · #199", width=w, height=h)
    return group


def light(item):
    for attr, ref in list(item.get("bound", {}).items()):
        token = next((k for k in LIGHT if colors[k][0] == ref), None)
        if token:
            item["bound"].pop(attr)
            item[attr+"s"][0]["color"] = rgb(LIGHT[token])
    for child in item.get("children", []):
        light(node(child))


def scene(group, source, title, x, y, skip=()):
    parts = {}
    frame = at(clone(source, group, parts=parts, skip=skip), x, y)
    assert title not in frames
    frame["name"] = title
    frames[title] = frame
    return frame, parts


def small(parent, title, x, y, width, token="Secondary"):
    return label(parent, title, x, y, width, 47510, token)

def children(item):
    return [node(key) for key in item.get("children", [])]


def walk(item):
    yield item
    for part in children(item):
        yield from walk(part)


def find(parent, title):
    return next(part for part in walk(parent) if part["name"] == title)


def discard(item):
    node(item["parent"])["children"].remove(item["id"])
    remove(item["id"])


def pause_mark(parent, x, y, size=14, token="Ink"):
    stem = round(size * .29)
    for dx in (0, size-stem):
        box(parent, "Pause", x+dx, y, stem, size, token, radius=2)


def badge(item, width=51):
    item.update(name="Paused", width=width)
    paint(item, "Secondary")
    paint(text(children(item)[0], "PAUSED", width), "Panel")


def roster(frame, member):
    row = next((n for n in walk(frame) if n["name"] == "Member · "+member), None)
    if row:
        pill = next((n for n in children(row) if n["name"] == "LIVE"), None)
        if pill:
            badge(at(pill, 2, 28), 46)
            at(next(n for n in children(row) if n["name"].startswith("@")), 51, 24)


def shape(compact):
    return "compact" if compact else "desktop"


def position(pos, compact, offset):
    return (44 + (pos % 4)*(820 if compact else 1520),
            58 + (pos // 4)*(670 if compact else 978) + (offset if compact else 0))


def sender_key(compact, action, silent=False, screen=False):
    suffix = " · sound off" if silent and action != "Stopped" else ""
    return f"{'Screen' if screen else 'Window'} · {action}{suffix} · {shape(compact)}"


def live_bar(frame, compact, paused, silent, dest, focus):
    row = find(frame, "Voice dock · independent bottom row")
    trigger = find(row, "Share details")
    sound = find(row, "Sound off" if silent else "Stop sound")
    # The voice buttons, Stop sharing and Pause/Resume each stay in one
    # place. Compact buttons use the same icon sizes as the voice controls.
    start = 132 if compact else 268
    tx = 272 if compact else 428
    width = 38 if compact else 102
    at(trigger, start, 21)
    trigger["width"] = tx-start-8
    pill, source, chevron = children(trigger)
    at(chevron, trigger["width"]-19, 16)
    if compact:
        at(pill, 8, 11)
        at(source, 46, 8).update(width=66)
        at(sound, 316, 21).update(width=36)
        at(children(sound)[0], 8, 10)
        find(row, "Call status")["width"] = 108
        find(row, "Green Room")["width"] = 92
    if paused:
        roster(frame, "Alex Morgan")
        badge(pill)
        at(source, 67 if compact else 69, 8).update(width=trigger["width"]-86)
        if compact:
            at(source, 64, 8).update(width=51)
            source["style"] = deepcopy(node(47510)["style"])
            source["styles"] = deepcopy(node(47510)["styles"])
            at(chevron, 115, 16)
            discard(sound)
            muted = clone(find(node(132749), "Sound off")["id"], row)
            at(muted, 316, 21).update(name="Shared sound paused", width=36)
            at(children(muted)[0], 8, 10)
        else:
            discard(sound)
            label(row, "Sound paused" if not silent else "Sound off", 546, 29, 126, 8206, "Secondary")
    elif not silent:
        link(sound, dest("Live", True))
    link(trigger, dest(("Paused" if paused else "Live") if "details" in frame["name"].lower()
                       else ("Paused details" if paused else "Details")))
    link(find(row, "Stop sharing"), dest("Stopped"))
    title = "Resume" if paused else "Pause"
    action = box(row, title, tx, 21, width, 36, "Voice tint" if paused else "Raised")
    if paused:
        mark = path(clone, at, action, "Resume", [[(0, 0), (12, 7), (0, 14)]])
        paint(at(mark, 14 if compact else 15, 11), "Mint")
    else:
        pause_mark(action, 12 if compact else 16, 11)
    if not compact:
        label(action, title, 37, 8, 65, 8206, "Mint" if paused else "Ink")
    if focus:
        paint(action, "Focus", "stroke")
        action["stroke"] = dict(weight=2, align="outside")
    link(action, dest("Live" if paused else "Paused"))
    return start


def detail(frame, compact, x, paused, silent, dest):
    h = 216 if paused else 263
    menu = box(frame, "Share details", x, (515 if compact else 816)-h,
               352, h, "Panel", edge="Edge", radius=12)
    label(menu, dest("source"), 16, 14, 160, 8206)
    small(menu, "2 watching", 194, 15, 98)
    link(at(clone(67675, menu), 308, 5), dest("Paused" if paused else "Live"))
    line(menu, 16, 48, 320)
    if paused:
        label(menu, "Your picture and shared sound are paused.", 16, 61, 324)
        label(menu, "You’re still in voice.", 16, 85, 324, 38868, "Secondary")
        label(menu, "Sound on resume", 16, 119, 151, 38868, "Secondary")
    else:
        label(menu, "Sound", 16, 63, 100, 38868, "Secondary")
        label(menu, "Quality", 16, 105, 120, 38868, "Secondary")
        at(clone(100783, menu), 180, 97)
        line(menu, 16, 149, 320)
        label(menu, "59 FPS · 7.6 Mb/s", 16, 164, 158)
        label(menu, "Stable connection", 180, 164, 156, 38868, "Mint")
    scope = "Off" if silent else "Computer audio" if dest("source") == "Screen 1" else "Studio"
    label(menu, scope, 180, 119 if paused else 63, 150, 8206,
          "Secondary" if silent or paused else "Mint")
    line(menu, 16, h-62, 320)
    button(menu, "Change source", 16, h-49, 320, dest("Choose"))


def sender(group, compact, pos, action, silent=False, screen=False):
    name = sender_key(compact, action, silent, screen)

    def dest(state, muted=silent):
        if state == "Choose":
            return picker_key(compact, screen, silent, "Windows")
        if state == "source":
            return "Screen 1" if screen else "Studio"
        return sender_key(compact, state, muted, screen and state != "Stopped")

    base = "Ready" if action == "Stopped" else (
        ("Silent" if silent else "Sharing")+(" screen" if screen else " window"))
    source = find(node(125337), f"One row · {base} · {shape(compact)}")
    frame, _ = scene(group, source["id"], name, *position(pos, compact, 2940))
    if action == "Stopped":
        return
    paused = action.startswith("Paused")
    focus = action == "Keyboard focus"
    start = live_bar(frame, compact, paused, silent, dest, focus)
    if "details" in action.lower():
        detail(frame, compact, start, paused, silent, dest)
    if focus:
        light(frame)
        flow(name, "Tab to Pause. Activate it to hide the share.")
    if action == "Live" and not silent and not screen:
        flow(name, "Pause, check the paused details, then Resume. Try Stop sound before pausing.")


def picker_key(compact, screen, silent, action):
    source = "screen" if screen else "window"
    suffix = " · silent" if silent else ""
    return f"From {source}{suffix} · {action} · {shape(compact)}"


sender_group = section("Chat and voice · Share privacy", 0, 6180, 5020)
for compact in (False, True):
    for pos, state in enumerate(("Live", "Details", "Paused", "Paused details", "Stopped",
                                 "Keyboard focus", "Live", "Details", "Paused", "Paused details")):
        sender(sender_group, compact, pos, state, silent=pos >= 6)

viewer_group = section("Chat and voice · Watching a paused share", 5140, 6180, 3980)


def slate(frame):
    # Delete the video subtree, not just its top picture. Resizing or
    # moving a paused player cannot reveal even one pixel of that artwork.
    picture = find(frame, "Native video · Mina")
    for part in children(picture):
        discard(part)
    picture["name"] = "Privacy slate"
    player = node(picture["parent"])
    for part in children(player):
        if part["name"] in ("Share volume", "Playback quality", "1440p · 30 FPS"):
            discard(part)
        elif part["name"] == "Streaming":
            paint(part, "Secondary")
            part["name"] = "Paused"
    roster(frame, "Mina")
    w, h = picture["width"], picture["height"]
    mini = w < 400
    size = 16 if mini else 22
    pause_mark(picture, (w-size)/2, h/2-size-6, size, "Secondary")
    label(picture, "Sharing paused", 0, h/2+6, w, 8206 if mini else 7456, "Ink").update(
        align_h="center", auto_resize="height")
    assert not any(n["name"] == "Native video · Mina" for n in walk(frame))
    return player


def watching(compact, pos, state, base):
    def name(key):
        return f"Watching · {key} · {shape(compact)}"

    frame, _ = scene(viewer_group, base, name(state), *position(pos + (8 if compact else 0), False, 0))
    if state in ("Stopped in room", "Stopped in chat", "Owen only"):
        roster(frame, "Mina")
        return
    player = slate(frame)
    if state == "Two shares":
        owen = find(frame, "Owen’s screen")
        link(find(owen, "Stop watching"), name("Room"))
    if state == "Room" and not compact:
        link(find(frame, "Channel / general"), name("Mini player"))
    close = {"Two shares": "Owen only", "Mini player": "Stopped in chat"}.get(state, "Stopped in room")
    actions = {"Focus": "Room", "Pop out": "Pop out", "Return to room": "Room",
               "Fullscreen": "Fullscreen", "Exit fullscreen": "Room", "Stop watching": close}
    for control in children(player):
        if control["name"] in actions:
            link(control, name(actions[control["name"]]))
    if state in ("Room", "Two shares", "Mini player"):
        flow(name(state), "Mina has paused. Move the player or stop watching. Only Mina can resume.")


for compact in (False, True):
    for pos, (title, desktop_id, compact_id) in enumerate((
        ("Room", 115463, 121566), ("Two shares", 119292, 123894),
        ("Mini player", 120208, 124494), ("Fullscreen", 121126, 121126),
        ("Pop out", 121350, 121350), ("Stopped in room", 71074, 72333),
        ("Stopped in chat", 75194, 76861), ("Owen only", 70728, 72244),
    )):
        # Fullscreen and pop-out are native windows with their own sizes.
        watching(compact, pos, title, compact_id if compact else desktop_id)


rules = section("Interaction plan · Share privacy", 26660, 3740, 660)
board(rules, 44, 56, "Pause and resume", [
    ("Pause immediately", "Pause stops picture and shared sound together. It leaves the call, microphone, chat and other shares alone. Keep Stop sharing available. Focus stays on the control when it becomes Resume."),
    ("While paused", "PAUSED replaces LIVE. Keep the source visible to the sender. Open details to check the viewer count and what sound would resume. A share that was silent stays silent."),
    ("Resume deliberately", "Check the same source, permission to share and sound scope again. Wait for a fresh keyframe. Never resume on focus, a window reopening or a permission prompt closing."),
    ("Try the prototype", "Pause Studio, open PAUSED, close details and Resume. Now stop sound and pause again. Open the paused details to check that sound will stay off. Stop sharing ends the session."),
])
board(rules, 940, 56, "Watching a paused share", [
    ("Hide the last frame", "Replace the native picture immediately with Sharing paused. Clear the queued frames and sound. Don’t show a thumbnail, app name, reason or a reconnect message."),
    ("While watching", "Keep the player, viewer preferences and Stop watching. Moving it, opening it from another chat or joining while paused shows the same slate. Only the person sharing can resume."),
    ("A second share", "Pause affects only Mina’s share. Owen’s picture and chosen volume continue. Leave or lose access and the player closes as usual. A stopped viewer stays stopped."),
    ("Try the prototype", "In Room, open Fullscreen or Pop out and return. Choose #general on desktop to see the mini player. In Two shares, stop watching either person. Pause and playback are simulated."),
])

switched = section("Chat and voice · After a switch", 9240, 6180, 5080)
pickers = section("Chat and voice · Change source", 14450, 5960, 5660)
lost = section("Chat and voice · Source unavailable", 20240, 6180, 1720)
recover = section("Chat and voice · Return to a source", 22060, 5960, 2400)
keys = section("Settings · Share shortcut", 24560, 3260, 1970)


def outcome(group, pos, compact, screen, silent, reason):
    title = sender_key(compact, reason, silent, screen)
    base = frames[sender_key(compact, "Paused", silent, screen)]
    x, y = position(pos, compact, 980 if group is lost else 2940)
    frame, _ = scene(group, base["id"], title, x, y)
    row = find(frame, "Voice dock · independent bottom row")
    resume = find(row, "Resume")
    current = "Screen 1" if screen else "Studio"
    failed = reason == "Switch failed"
    target = picker_key(compact, screen, silent, "Windows")
    if not failed:
        target = recovery_key(compact, reason, "Screens")
    link(find(row, "Stop sharing"), sender_key(compact, "Stopped"))
    link(find(row, "Share details"), target)
    if failed:
        link(resume, sender_key(compact, "Live", silent, screen))
        message = f"Notes closed. {current} is still paused."
    else:
        # Keep the dock positions stable, but disable Resume until the
        # original window and access can both be verified again.
        resume["opacity"] = .38
        resume["name"] = "Resume unavailable"
        message = {
            "Minimized": "Studio is minimized. Restore its window to resume.",
            "Closed": "Studio closed. Choose another source to resume.",
            "Access lost": "Screen recording access was lost. Check permissions before sharing.",
        }[reason]
        flow(title, "Only the sender sees why the share was paused. Select Change source or stop.")
    w, bottom = (724, 429) if compact else (758, 715)
    notice = box(frame, "Only you can see this", 18 if compact else 364, bottom-56,
                 w, 56, "Panel", edge="Edge")
    pause_mark(notice, 18, 21, 14, "Secondary")
    notice_copy = label(notice, message, 46, 18, w-218, 38868, "Ink")
    if reason in ("Minimized", "Access lost"):
        # A click on the notice simulates restoration in the operating system.
        link(notice_copy, sender_key(compact, "Paused", reason == "Access lost"))
    button(notice, "Change source", w-156, 10, 144, target)


def recovery_key(compact, reason, state):
    return f"{reason} · {state} · {shape(compact)}"


def recovery_picker(compact, pos, reason, state):
    # Reuse the screen path, with a distinct cancellation destination.
    # No window is currently available. Screen sound always needs opt-in.
    def key(action):
        return recovery_key(compact, reason, action)
    selected = state.startswith("Screen 1")
    base = frames[picker_key(compact, False, True, state)]
    x, y = 44+(pos%8)*737, 52+(pos//8)*(500 if compact else 600)+(1220 if compact else 0)
    frame, _ = scene(recover, base["id"], key(state), x, y)
    for name in ("Cancel", "Close screen picker"):
        link(find(frame, name), sender_key(compact, reason))
    link(find(frame, "Refresh"), key("Windows" if state == "Windows" else "Screens"))
    if state == "Windows":
        for name in ("Studio", "Notes"):
            discard(find(frame, name))
        link(find(frame, "Screens"), key("Screens"))
        label(frame, "No windows available", 24, 164, frame["width"]-48, 7456, "Ink")
        label(frame, "Open a window and refresh, or choose a screen.", 24, 202, frame["width"]-48)
        return
    link(find(frame, "Windows"), key("Windows"))
    link(find(frame, "Screen 1 · Built-in display"), key(state if selected else "Screen 1 off"))
    if selected:
        on = state.endswith(" on")
        toggle = next(c for c in children(frame) if c["name"] == "Share sound" and c["type"] == "frame")
        link(toggle, key("Screen 1 off" if on else "Screen 1 on"))
        link(find(frame, "Resume"), sender_key(compact, "Live", not on, True))


def source_picker(compact, pos, screen, silent, state):
    def key(action):
        return picker_key(compact, screen, silent, action)

    def dock(action):
        return sender_key(compact, action, silent, screen)

    # Each path remembers the previous source for cancellation. Previews
    # never authorize a switch. Clicking Notes simulates its window closing
    # between selecting the card and pressing Resume.
    fresh = state.startswith(("Windows", "Screens"))
    display = state.startswith("Screen")
    notes = state.startswith("Notes")
    on = state.endswith(" on")
    title = key(state)
    tab = "Screen" if display else "Window"
    choice = "fresh · off" if fresh else "on" if on else "off"
    original = find(node(107123), f"{tab} {choice} · {shape(compact)}")
    x = 44 + (pos % 8) * 737
    y = 58 + (pos // 8) * (510 if compact else 606) + (3030 if compact else 0)
    frame, _ = scene(pickers, original["id"], title, x, y)
    width = frame["width"]
    current = "Screen 1" if screen else "Studio"
    suffix = " · muted" if not (screen or silent) and (
        state.endswith(" · muted") or not fresh and state != "Studio on") else ""
    text(find(frame, "Choose what to share"), "Change source", width-196)
    if compact:
        small(frame, current+" paused", width-172, 24, 112)
    else:
        text(find(frame, "Sharing sound won’t change your microphone settings."),
             f"{current} is paused. Only you can see these previews.", width-44)
    link(find(frame, "Close screen picker"), dock("Paused"))
    link(find(frame, "Cancel"), dock("Paused"))
    if display:
        discard(find(frame, "Screen 2 · Studio Display"))
        link(find(frame, "Windows"), key("Windows"+suffix))
        link(find(frame, "Screen 1 · Built-in display"), key("Screen 1 off" if fresh else state))
    else:
        link(find(frame, "Screens"), key("Screens"+suffix))
        if not compact:
            discard(find(frame, "Gallery"))
        studio = find(frame, "Studio")
        other = find(frame, "Notes")
        text(find(studio, "Night Shift · Mix 03"), "Night Shift · Mix 04", 149)
        same = not (screen or silent or suffix)
        link(studio, key(state if state.startswith("Studio") else "Studio on" if same else "Studio off"))
        link(other, key(state if notes else "Notes off"))
        if notes:
            for attr in ("bound", "strokes", "fills"):
                studio[attr], other[attr] = other[attr], studio[attr]
            for name in ("Selected", "Checked"):
                mark = find(studio, name)
                studio["children"].remove(mark["id"])
                mark["parent"] = other["id"]
                other["children"].append(mark["id"])
            text(next(v for v in children(frame) if v["name"] == "Studio" and v["type"] == "text"),
                 "Notes", 62)
    link(find(frame, "Refresh"), key(("Screens" if display else "Windows")+suffix))

    submit = find(frame, "Share")
    text(children(submit)[0], "Resume", submit["width"])
    submit["name"] = "Resume"
    toggle = next(c for c in children(frame) if c["name"] == "Share sound" and c["type"] == "frame")
    caption = next(c for c in children(frame) if c["type"] == "text"
                   and c.get("transform", [0]*6)[5] == toggle["transform"][5]+33)
    note = next(c for c in children(frame) if c["name"].startswith(("Recommended for", "Choose a source")))
    if fresh:
        toggle["opacity"] = .45
        text(caption, "Choose a source to check what people could hear.", width-44)
        text(note, "Cancel keeps your current share paused.", width-44)
    else:
        base = "Screen 1" if display else "Notes" if notes else "Studio"
        link(toggle, key(base+(" off" if on else " on")))
        if display:
            copy = "Computer audio includes calls, alerts and apps on other screens. Sideband is excluded."
        elif notes:
            copy = "Other Notes windows may be heard. Sideband is excluded."
        else:
            copy = "Other Studio windows may be heard. Sideband is excluded."
        if compact and display:
            copy = "Includes calls, alerts and apps on other screens. Excludes Sideband."
        text(caption, copy, width-44)
        if not on:
            summary = f"Resume {base} without sound."
        elif not screen and not silent and not (display or notes):
            summary = "Same app. Studio sound stays on."
        else:
            summary = "Resume with computer audio." if display else f"Resume with {base} sound."
        text(note, summary, width-44)
        paint(note, "Mint" if on else "Secondary")
        link(submit, dock("Switch failed") if notes else sender_key(compact, "Live", not on, display))


for compact in (False, True):
    for pos, action in enumerate(("Live", "Details", "Paused", "Paused details")*2):
        sender(switched, compact, pos, action, silent=pos >= 4, screen=True)
    position_id = 0
    for idx, (screen, silent) in enumerate(((False, False), (False, True), (True, False), (True, True))):
        outcome(switched, idx+8, compact, screen, silent, "Switch failed")
        states = ["Windows", "Studio on", "Studio off", "Notes off", "Notes on",
                  "Screens", "Screen 1 off", "Screen 1 on"]
        if not (screen or silent):
            states.extend(["Windows · muted", "Screens · muted"])
        for state in states:
            source_picker(compact, position_id, screen, silent, state)
            position_id += 1
    for pos, reason in enumerate(("Minimized", "Closed", "Access lost")):
        outcome(lost, pos, compact, False, False, reason)
        for offset, state in enumerate(("Screens", "Windows", "Screen 1 off", "Screen 1 on")):
            recovery_picker(compact, pos*4+offset, reason, state)

# Settings shows the expanded shortcut list scrolled to the new row.
def shortcut(state):
    return "Share shortcut · "+state


def key_frame(pos, state):
    title = shortcut(state)
    frame, parts = scene(keys, 52732, title, 44 + 800*(pos%4), 54 + 626*(pos//4),
                         skip=tuple(range(52764, 52782)))
    for item in children(frame):
        if item["id"] >= parts[52782]["id"]:
            item["transform"][5] -= 149
    text(parts[52788], "Use these four in Sideband, outside text fields and dialogs.", 454)
    line(frame, 242, 380, 454)
    label(frame, "Pause or resume sharing", 242, 398, 237, 8206, "Ink")
    recording = state in ("Listening", "Conflict", "Reassigning")
    saved = state in ("Saved", "In app only", "Focus")
    empty = state in ("Unassigned", "Cleared")
    keycap = "Not set" if empty else "Press keys…" if recording else "Ctrl + Shift + 9"
    color = "Focus" if recording else "Secondary" if empty else "Ink"
    label(frame, keycap, 478, 398, 200, 8206, color)
    explanation = {
        "Unassigned": "Optional. Set a shortcut to use while you’re in a game.",
        "Listening": "Press a key combination. Escape cancels.",
        "Reassigning": "Press another shortcut. Escape keeps your previous choice.",
        "Conflict": "Space is used for push-to-talk. Try another shortcut.",
        "Ready": "After saving, this will also work outside Sideband.",
        "Saved": "Saved. Works even when a game has focus.",
        "Cleared": "Save to remove this shortcut from this device.",
        "In app only": "Only works in Sideband. Check access in Global shortcuts.",
        "Focus": "Works even when a game has focus.",
    }[state]
    label(frame, explanation, 242, 432, 454, 38868,
          "Alert" if state == "Conflict" else "Mint" if state == "Saved" else "Secondary")
    if recording:
        button(frame, "Cancel", 242, 474, 100, shortcut("Unassigned") if state == "Conflict" else "back")
        # Simulate the next physical keypress on the listening indicator.
        key = next(n for n in children(frame) if n["name"] == keycap)
        link(key, shortcut("Conflict" if state == "Listening" else "Ready"))
    else:
        set_key = button(frame, "Change shortcut" if not empty else "Set shortcut", 242, 474,
                         156, shortcut("Listening" if state == "Unassigned" else "Reassigning"))
        if not empty:
            button(frame, "Clear", 408, 474, 82, shortcut("Cleared" if saved else "Unassigned"))
        if state in ("Ready", "Cleared"):
            button(frame, "Save shortcut", 556, 474, 140,
                   shortcut("Saved" if state == "Ready" else "Unassigned"), primary=True)
        if state == "Focus":
            paint(set_key, "Focus", "stroke")
            set_key["stroke"] = dict(weight=2, align="outside")
            light(frame)
    if state in ("Unassigned", "In app only", "Focus"):
        flow(title, "Set shortcut. Click Press keys… twice to simulate a conflict and then a valid chord. Save or clear.")


for pos, state in enumerate(("Unassigned", "Listening", "Conflict", "Ready",
                              "Saved", "Cleared", "In app only", "Focus", "Reassigning")):
    key_frame(pos, state)

board(rules, 1836, 56, "Change source privately", [
    ("Pause before the picker", "Change source stops video and sound before local previews appear. Nothing starts when you select a card. Resume confirms the selection. Cancel, Escape and a failed switch leave the previous share paused."),
    ("Keep the same scope", "Keep sound on only for a window of the same verified, running app if it was on before. A different app or screen starts silent. A name match is insufficient. Off stays off until you turn it on."),
    ("If the source disappears", "Pause on minimize, closure or access loss. After a permission prompt, recheck access before capture. Restore and resume the original or choose another source. Stop or loss of room access cancels pending work."),
    ("Try the prototype", "Open LIVE and select Change source. Studio is another window of the same app. Confirm Notes to simulate it closing. Try Screens, select Screen 1, check the sound scope and Resume."),
])
board(rules, 2732, 56, "Toggle sharing from a game", [
    ("One shortcut", "Optional on this device. Under Audio, open Keyboard shortcuts. Detect conflicts with push-to-talk, mute, deafen and other Sideband actions. Show whether the shortcut can work outside Sideband."),
    ("One press, one action", "Pause a live share or resume the same verified source. Require key release before another action. Ignore key repeat. Never start a share, accept a picker choice or bypass a missing source or permission."),
    ("Keep controls available", "Ignore the shortcut while assigning a key, choosing a source or confirming a change. Keep Pause and Resume available in Sideband when global shortcuts are unavailable. Escape cancels key assignment."),
    ("Try the prototype", "Set shortcut. Select Press keys… to simulate Space conflicting with push-to-talk. Select it again for Ctrl + Shift + 9. Save, then clear. The example chord is not assigned by default."),
])

draft["children"].sort(key=lambda k: node(k)["transform"][5])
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

# A reachable frame can still be unsafe, e.g. Cancel returning to Live.
# Check the actual paths, not just the number of links.
def follow(title, control):
    item = find(frames[title], control)
    action = item["interactions"][0]["actions"][0]
    return node(action["dest"])["name"]


for compact in (False, True):
    for screen in (False, True):
        for silent in (False, True):
            live = sender_key(compact, "Live", silent, screen)
            paused = sender_key(compact, "Paused", silent, screen)
            assert follow(live, "Pause") == paused
            assert follow(paused, "Resume") == live
            for start in (live, paused):
                details = follow(start, "Share details")
                picker = follow(details, "Change source")
                assert follow(picker, "Cancel") == paused
                studio = follow(picker, "Studio")
                expected = "Studio on" if not (screen or silent) else "Studio off"
                assert studio == picker_key(compact, screen, silent, expected)
                assert "Notes off" in follow(picker, "Notes")
                display = follow(follow(picker, "Screens"), "Screen 1 · Built-in display")
                assert "Screen 1 off" in display
                assert follow(display, "Resume") == sender_key(compact, "Live", True, True)
                assert follow(follow(picker, "Notes"), "Resume") == sender_key(
                    compact, "Switch failed", silent, screen)
    for reason in ("Minimized", "Closed", "Access lost"):
        blocked = sender_key(compact, reason)
        assert "interactions" not in find(frames[blocked], "Resume unavailable")
        assert follow(follow(blocked, "Change source"), "Cancel") == blocked

for group in [draft, *children(draft)]:
    for i, item in enumerate(children(group)):
        x, y = item["transform"][-2:]
        right, bottom = x + item["width"], y + item["height"]
        if group is not draft:
            assert 0 <= x < right <= group["width"] and 0 <= y < bottom <= group["height"], item["name"]
        for other in children(group)[i+1:]:
            left, top = other["transform"][-2:]
            assert (right <= left or bottom <= top or left+other["width"] <= x
                    or top+other["height"] <= y), (item["name"], other["name"])


# The maintainer approved all sections and their interaction plans.
# Retain the IDs of the reviewed frames and keep each flow with its page.
for section_id in draft["children"]:
    section_node = node(section_id)
    theme, title = section_node["name"][2:].split(" · ", 1)
    page = next(node(k) for k in doc["pages"] if node(k)["name"] == theme)
    bottom = max(child["transform"][5]+child["height"] for child in children(page))
    at(section_node, 0, bottom+120)
    section_node.update(name=title, parent=page["id"])
    page["children"].append(section_id)
    page.setdefault("flows", []).extend(entry for entry in draft["flows"]
                                         if entry["start"] in section_node["children"])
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
print(f"Approved #199 · {len(frames)} frames, {len(links)} actions")
