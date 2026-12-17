"""Replay per-share sound controls in the shared FigCraft workspace."""
from copy import deepcopy
from io import BytesIO
import json
from pathlib import Path
import zipfile

from display_settings import LIGHT, rgb
from welcome_art import path

TITLE = "Drafts · Share sound (#198)"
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


# Replay the reviewed draft or the original workspace before promotion.
# Preserve approved nodes and their IDs, including on subsequent replays.
assert not any(node(k)["name"] == "One row · #198" for k in node(1)["children"]), "Already promoted"
promoted = {}
def remember(key):
    promoted[str(key)] = node(key)
    for item in node(key).get("children", []):
        remember(item)

for page_id in (1, 1849):
    page = node(page_id)
    for key in page["children"][:]:
        if node(key)["name"].endswith(" · #198"):
            remember(key)
            page["children"].remove(key)
            remove(key)
    if promoted:
        page["flows"] = [f for f in page.get("flows", []) if str(f["start"]) not in promoted]
for page in doc["pages"][:]:
    if node(page)["name"] == TITLE:
        assert page == doc["pages"][-1], "Replay against the approved base"
        assert all(node(s)["name"].endswith(" · #198") for s in node(page)["children"])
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
    group.update(name=f"→ {title} · #198", width=w, height=h)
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



picker = section("Chat and voice · Sound by source", 0, 3720, 3480)
compare = section("Chat and voice · Compare live bars", 0, 1580, 1110)
room = section("Chat and voice · Listening to a share", 8810, 6180, 8370)
views = section("Chat and voice · Sound across players", 17300, 6180, 6770)
rules = section("Interaction plan · Share sound", 24200, 2760, 660)
mac_reason = ("People watching a window hear its app. Sharing a screen includes "
              "computer audio, even notifications and other calls. Sideband is excluded.")


def toggle(parent, title, x, y, on, target, focus=False):
    if focus:
        box(parent, "Keyboard focus", x-4, y-4, 54, 33, "Focus", radius=16)
        box(parent, "Inset", x-2, y-2, 50, 29, "Panel", radius=14)
    control = at(clone(66500 if on else 66673, parent), x, y)
    control["name"] = title
    return link(control, target)


def speaker(parent, x, y, muted=False, token="Ink"):
    outline = [(0,5),(4,5),(9,1),(9,17),(4,13),(0,13),(0,5)]
    waves = ([[(13,6),(19,12)],[(13,12),(19,6)]] if muted else
             [[(12.5,5.8),(14,7.6),(14,10.4),(12.5,12.2)],
              [(15.5,2.5),(17.8,5.5),(18.5,9),(17.8,12.5),(15.5,15.5)]])
    icon = path(clone, at, parent, "Muted" if muted else "Sound on", [outline, *waves], outline=True)
    icon["stroke"]["weight"] = 1.7
    paint(at(icon, x, y), token, "stroke")


def slot(group, source, title, pos, compact, skip=(), compact_offset=2940):
    x = 44 + (pos % 4)*(820 if compact else 1520)
    y = 58 + (pos // 4)*(670 if compact else 978) + (compact_offset if compact else 0)
    return scene(group, source, title, x, y, skip)


def child(parent, name):
    return next(node(k) for k in parent["children"] if node(k)["name"] == name)


def shift(parent, threshold, dy):
    for key in parent["children"]:
        item = node(key)
        if item["transform"][5] >= threshold:
            item["transform"][5] += dy
    parent["height"] += dy


def picker_scene(compact, pos, state):
    shape = "compact" if compact else "desktop"

    def dest(s):
        return f"{s} · {shape}"

    window = state.startswith("Window") or state == "Keyboard and light"
    fresh = "fresh" in state
    unavailable = state == "Unavailable"
    enabled = not state.endswith("off") and not unavailable
    source_name = "Window" if window else "Screen"
    preserve = "" if enabled or unavailable else " · off"
    name = dest(state)
    x = 44 + 732*(pos % 5)
    y = 58 + 594*(pos // 5) + (1780 if compact else 0)
    source = 96981 if compact else 68502 if window else 92811
    skip = (96983, 96994, 97206) if compact and not window else (96983,) if compact else ()
    frame, parts = scene(picker, source, name, x, y, skip)
    width = frame["width"]
    if compact:
        if not window:
            for i, key in enumerate((92824, 92848)):
                card = at(clone(key, frame), 22+i*268, 136)
                card.update(width=256, height=182)
                for cid in card["children"]:
                    part = node(cid)
                    if part["type"] == "text":
                        part["width"] = 232
                        part["transform"][5] -= 34
                    elif part["name"] == "Local thumbnail":
                        part.update(width=240, height=116)
                    else:
                        part["transform"][4] -= 56
            at(parts[96991], 22, 115)
            paint(child(parts[96987], "Screens"), "Ink")
            paint(child(parts[96989], "Windows"), "Secondary")
        # Reserve space for the sound row even at 125% on 760 × 600.
        for key in frame["children"]:
            item = node(key)
            if item["transform"][5] == 136:
                child(item, "Local thumbnail")["height"] = 80
                shift(item, 126, -36)
        shift(frame, 300, -36)
        shift(frame, 72, -24)
    else:
        text(parts[68504 if window else 92813],
             "Sharing sound won’t change your microphone settings.", 634)
        if window:
            shift(frame, 348, 24)
            label(frame, "Recommended for smooth motion on your connection.", 22, 340, 590, 38868, "Mint")
            text(parts[68705], "1080p · 60 FPS", 119)
    footer = frame["height"]-94
    shift(frame, footer+1, 80)
    line(frame, 22, footer+78, width-44)
    if fresh:
        card = child(frame, "Studio" if window else "Screen 1 · Built-in display")
        paint(paint(card, "Raised"), "Edge", "stroke")
        for mark in ("Selected", "Checked"):
            child(card, mark)["visible"] = False
        link(card, dest(source_name + (" on" if enabled else " off")))
        quality = next(node(k) for k in frame["children"]
                       if node(k)["name"] == "Quality" and "children" in node(k))
        text(node(quality["children"][0]), "Recommended", 119)
        quality["opacity"] = .55
        hint = child(frame, "Recommended for smooth motion on your connection.")
        paint(text(hint, "Choose a source to see the recommended quality.", width-44), "Secondary")
    prompt = "Share sound"
    target = None if unavailable else dest(source_name + (
        (" fresh · off" if enabled else " fresh") if fresh else (" off" if enabled else " on")))
    link(label(frame, prompt, 22, footer+18, 107, 8206), target)
    switch = toggle(frame, prompt, 133, footer+15, enabled, target, state == "Keyboard and light")
    if unavailable:
        switch["opacity"] = .45
        hint = "Sideband can’t exclude its own audio here. You can still share video."
    else:
        scope = ("Window’s app" if fresh else "Studio") if window else "Computer audio"
        scope_width = 62 if scope == "Studio" else 126
        color = "Mint" if enabled else "Secondary"
        speaker(frame, width-50-scope_width, footer+19, not enabled, color)
        label(frame, scope, width-20-scope_width, footer+17, scope_width, 8206, color)
        if not enabled:
            hint = "Only video will be shared. Your microphone settings won’t change."
        elif window:
            hint = ("Other windows of the same app may be heard. Sideband is excluded." if fresh else
                    "Other Studio windows may be heard. Sideband and other apps are excluded.")
        else:
            hint = "Includes notifications, calls and apps on all displays. Excludes Sideband."
    label(frame, hint, 22, footer+48, width-44, 38868, "Secondary")
    for control in ("Close screen picker", "Cancel"):
        link(child(frame, control), dest("Ready"))
    if not unavailable:
        link(child(frame, "Screens"), dest("Screen fresh" + preserve))
        link(child(frame, "Windows"), dest("Window fresh" + preserve))
        link(child(frame, "Refresh"), dest(source_name + " fresh" + preserve))
    share = child(frame, "Share")
    if fresh:
        share["opacity"] = .45
    else:
        live = ("Allow window sound" if window else "Allow screen sound") if enabled else (
            "Silent window" if window else "Silent screen")
        link(share, dest(live))
    if state == "Keyboard and light":
        light(frame)
    if state in ("Window on", "Screen on", "Unavailable", "Keyboard and light", "Screen fresh"):
        flow(name, "Sound starts on. Switch it off, then switch tabs. Start a new share to restore the default.")


def permission(compact, window):
    shape = "compact" if compact else "desktop"
    kind = "window" if window else "screen"
    name = f"Allow {kind} sound · {shape}"
    frame, _ = scene(picker, 92811, name, 774 if window else 44, 1246+(1780 if compact else 0),
                     skip=node(92811)["children"])
    frame.update(width=464, height=302)
    small(frame, "macOS   /   Permission request preview", 26, 23, 400)
    speaker(frame, 27, 64, token="Mint")
    label(frame, "Allow Sideband to capture audio?", 62, 57, 387, 7456, "Ink")
    label(frame, mac_reason, 26, 105, 412, 67973, "Secondary").update(auto_resize="height")
    line(frame, 26, 204, 412)
    button(frame, "Don’t Allow", 194, 233, 120, f"{kind.title()} access denied · {shape}")
    button(frame, "Allow", 326, 233, 112, f"Sharing {kind} · {shape}", primary=True)


for compact in (False, True):
    for pos, state in enumerate(("Screen fresh", "Screen on", "Screen off", "Screen fresh · off",
                                 "Unavailable", "Window fresh", "Window on", "Window off",
                                 "Window fresh · off", "Keyboard and light")):
        picker_scene(compact, pos, state)
    permission(compact, False)
    permission(compact, True)


# Leave the first live bar’s draft IDs unused so approved player comments
# continue to point to their original nodes on a replay of the base.
doc["next_id"] += 2705


def sound_button(player, x, target, *, muted=False, open_menu=False, focus=False):
    control = box(player, "Share volume", x, 4, 34, 34, "Raised" if open_menu else "Panel",
                  edge="Focus" if focus else None)
    if focus:
        control["stroke"] = {"weight": 2, "align": "outside"}
    speaker(control, 7, 9, muted, "Secondary" if muted else "Mint")
    return link(control, target)


def mix_menu(frame, x, y, who, volume, muted, lower, targets, *, focus=False):
    # Keep all controls outside the native child view. The picture is
    # hidden while covered in the app, and the sample uses its dark surface.
    menu = box(frame, f"{who} · Share sound", x, y, 320, 207, "Panel", edge="Edge", radius=12)
    label(menu, f"{who}’s share", 16, 13, 230, 8206)
    link(at(clone(67675, menu), 275, 4), targets["close"])
    line(menu, 16, 47, 288)
    mute = box(menu, "Unmute" if muted else "Mute", 16, 59, 109, 34, "Raised", edge="Edge")
    speaker(mute, 10, 9, muted, "Ink")
    label(mute, "Unmute" if muted else "Mute", 38, 7, 68, 8206)
    link(mute, targets.get("mute"))
    label(menu, "Muted" if muted else "Volume", 146, 66, 79, 67973, "Secondary")
    label(menu, f"{volume}%", 239, 66, 65, 8206).update(align_h="right")
    track = link(box(menu, "Volume", 14, 96, 292, 32, "Panel",
                     edge="Focus" if focus else None), targets.get("volume"))
    box(track, "Range", 8, 14, 276, 5, "Edge", radius=2)
    length = 276*volume/100
    color = "Secondary" if muted else "Mint"
    box(track, "Volume level", 8, 14, length, 5, color, radius=2)
    paint(at(clone(66501, track), length, 8), color)
    line(menu, 16, 135, 288)
    link(label(menu, "Lower sound during conversation", 16, 149, 236, 38868, "Ink"), targets.get("lower"))
    toggle(menu, "Lower sound during conversation", 257, 148, lower, targets.get("lower"))
    small(menu, "Only this share changes for you.", 16, 176, 287)
    return menu


def hide_picture(player, who):
    picture = child(player, f"Native video · {who}")
    picture["visible"] = False
    box(player, "Covered video", *picture["transform"][4:], picture["width"], picture["height"],
        "Rail", radius=0)



def mix_name(player, mix, opened=False, compact=False):
    level, muted, lower = mix
    title = f"{player} · {'Volume' if opened else 'Watching'} · {level}%"
    if muted:
        title += " · muted"
    if lower:
        title += " · conversation"
    if player not in ("Fullscreen", "Pop out"):
        title += " · compact" if compact else " · desktop"
    return title


initial = (50, False, False)
quiet = (25, False, False)


def listening(compact, pos, player_name, mix=initial, opened=False, example=None):
    mini = player_name == "Mini player"
    full = player_name == "Fullscreen"
    popped = player_name == "Pop out"
    normal = not (mini or full or popped)
    shape = "compact" if compact else "desktop"
    volume, muted, lower = mix
    deaf = example == "Deafened"
    focus = example == "Keyboard focus"

    def dest(values, menu=False, place=player_name):
        return mix_name(place, values, menu, compact)

    title = f"{example} · {shape}" if example else dest(mix, opened)
    if normal:
        frame, parts = slot(room, 105935 if compact else 103921, title, pos, compact, compact_offset=4900)
        player = parts[105999 if compact else 104064]
        sx = player["width"]-474
        mx, my = (242,124) if compact else (675,143)
    elif mini:
        frame, parts = slot(views, 75646 if compact else 72969, title, pos, compact, compact_offset=3920)
        player = parts[75726 if compact else 73150]
        text(child(player, "Mina’s screen"), "Mina", 72)
        sx = 129 if compact else 115
        mx, my = (124, 217) if compact else (724, 464)
    elif full:
        frame, parts = slot(views, 76944, title, pos, False)
        player = parts[76945]
        sx, mx, my = 1280, 994, 46
    else:
        frame, _ = slot(views, 76988, title, pos, False)
        player = frame
        sx, mx, my = 674, 388, 46

    if example != "Video only":
        sound_button(player, sx, dest(mix, not opened) if not deaf else dest(initial),
                     muted=muted or deaf, open_menu=opened)
    if opened:
        if not mini:
            hide_picture(player, "Mina")
        targets = {
            "close": dest(mix),
            "volume": dest((75-volume, muted, lower), True),
        }
        if normal:
            targets.update(mute=dest((volume, not muted, lower), True),
                           lower=dest((volume, muted, not lower), True))
        mix_menu(frame, mx, my, "Mina", volume, muted, lower, targets, focus=focus)
    elif not example and mix in (initial, quiet):
        if normal:
            if not compact:
                link(parts[103979], dest(mix, place="Mini player"))
                link(parts[104024], "Two shares · desktop")
            if mix == initial:
                link(parts[105982 if compact else 104047], f"Deafened · {shape}")
        if not compact:
            if not mini and not full:
                link(child(player, "Fullscreen"), dest(mix, place="Fullscreen"))
            if not popped:
                link(child(player, "Pop out"), dest(mix, place="Pop out"))
        if not normal:
            link(child(player, "Exit fullscreen" if full else "Return to room"), dest(mix, place="Room"))
    if deaf:
        d = parts[105982 if compact else 104047]
        d["width"] = 108
        child(d, "Undeafen state")["visible"] = True
        link(d, dest(initial))
        p = box(frame, "Muted by deafen", 200 if compact else 733,
                125 if compact else 143, 268, 42, "Raised", edge="Edge")
        small(p, "Deafened · All shares are silent", 16, 12, 246)
        hide_picture(player, "Mina")
    if example in ("Keyboard focus","Video only") or (mix == initial and not opened and not example):
        flow(title, "Open the speaker. Click the slider to try 25%. In Room, mute or lower the share during conversation. Close the menu to move the player.")


def pair(compact, pos, unmuted, opened):
    shape = "compact" if compact else "desktop"

    def dest(on, menu):
        title = "Two shares" if not on else "Both audible"
        if menu:
            title += " · Owen’s volume"
        return f"{title} · {shape}"

    frame, parts = slot(views, 71904 if compact else 70115, dest(unmuted, opened),
                        pos, compact, compact_offset=3920)
    for who in ("Mina", "Owen"):
        player = child(frame, f"{who}’s screen")
        if compact:
            text(child(player, f"{who}’s screen"), who, 85)
        if who == "Mina":
            sound_button(player, player["width"]-198, None)
        else:
            sound_button(player, player["width"]-198, dest(unmuted, not opened),
                         muted=not unmuted, open_menu=opened)
            if opened:
                hide_picture(player, who)
                mix_menu(frame, 393 if compact else 930, 124 if compact else 143, who,
                         50, not unmuted, False, {"mute":dest(not unmuted, True), "close":dest(unmuted, False)})
    if not unmuted and not opened:
        flow(dest(False, False), "Mina is playing. Open the speaker on Owen’s screen to unmute his share independently.")


for compact in (False, True):
    pos = 0
    for lower in (False, True):
        for muted in (False, True):
            for level in (50, 25):
                for opened in (False, True):
                    listening(compact, pos, "Room", (level, muted, lower), opened)
                    pos += 1
    for example in ("Deafened", "Video only", "Keyboard focus"):
        listening(compact, pos, "Room", opened=example == "Keyboard focus", example=example)
        pos += 1

    for i in range(4):
        pair(compact, i, i >= 2, bool(i % 2))
    pos = 4
    for mode in (("Mini player",) if compact else ("Mini player", "Fullscreen", "Pop out")):
        for values in (initial, quiet):
            for opened in (False, True):
                listening(compact, pos, mode, values, opened)
                pos += 1


board(rules, 44, 56, "Share sound by source", [
    ("Start with sound on", "No source is preselected. Share sound starts on for each fresh share. Show the scope before Share. Keep an explicit off choice when switching sources, tabs or refreshing this picker. Previews are silent."),
    ("Window or screen", "A window shares its app, including its other windows. A whole screen shares computer audio, including other calls, notifications and apps on other displays. Always exclude Sideband. Never follow focus."),
    ("Keep Sideband out", "If Sideband cannot exclude itself, keep video only. Stop sound if exclusion fails, the app disappears or speaking rights are lost. Microphone mute stays independent. macOS provides its own permission dialog."),
    ("Stop sound", "Stop sound releases capture immediately. Start a new share to add sound again. Denying permission leaves video live. Keep the sound action separate from stopping video and leaving voice."),
])
board(rules, 948, 56, "Mix a share", [
    ("Listen on this device", "The first share with audio starts at 50%. Further shares with sound start muted. Unmute each deliberately. Closing the first never unmutes another. Video-only shares have no speaker."),
    ("Speaker and volume", "Enter or Space opens the controls. Mute keeps the slider value. Use arrows on the slider from 0 to 100%. Escape closes the panel, restores focus and leaves fullscreen intact. Hide covered video first."),
    ("Lower sound during conversation", "Off by default for each share. When enabled, reduce just that share gently during speech, then restore the chosen level. Never move the slider or change anyone’s microphone or voice gain."),
    ("Deafen", "Silence all shares immediately while deafened. Discard buffered sound. Undoing deafen restores the local choices. Only the listener hears changes to this mix."),
])
board(rules, 1852, 56, "Keep the same sound", [
    ("One mix per subscription", "Keep one decoder and clock while moving between the room, mini player, fullscreen and pop-out. Retain mute, volume and conversation settings. A quality change keeps sound continuous."),
    ("While browsing", "A hidden, paused share is silent. Resume from live packets. Keep the mini player menu clear of the composer. A pop-out stays independent. Closing a player stops its sound. A reconnect or a new publication starts a new mix."),
    ("Try a move", "In Room choose 25% on the volume slider, close the panel and use Pop out or Fullscreen. Select #general for the mini player. Reopen the speaker to check the same level. Return to the room."),
    ("Prototype scope", "The slider alternates between 50% and 25%. Try all combinations in Room, the slider in other views and Owen’s mute under Two shares. The example permission prompt and sound are simulated."),
])


# Cancel returns to Ready. Share leads to the selected source’s live controls.
for compact in (False, True):
    size = "compact" if compact else "desktop"
    title = f"Ready · {size}"
    _, parts = scene(picker, 103841 if compact else 102445, title, 1600 if compact else 44, 3490)
    link(parts[103918 if compact else 102601], f"Screen fresh · {size}")
picker["height"] = 4460
def picker_exit(key):
    if key == "back" or key in frames:
        return key
    state, size = key.split(" · ")
    assert state in {"Sharing screen", "Sharing window", "Silent screen", "Silent window",
                     "Screen access denied", "Window access denied"}
    return f"One row · {key}"


links = [(item, picker_exit(key)) for item, key in links]

dock = section("Chat and voice · One row", 1240, 6180, 8340)
strip = section("Chat and voice · Slim strip", 9700, 6180, 8340)
bar_rules = section("Interaction plan · Live sharing bar", 18160, 960, 660)


def share_bar(parent, compact, split, window, silent, dest, focus=False):
    # Only the single-row compact treatment needs icon-only voice controls.
    icons = compact and not split
    width = parent["width"]
    start = 16 if split else 148 if compact else 378
    y = 4 if split else 21
    sound_x = width-285 if split else start+160
    stop_x = width-142 if split else sound_x+(50 if icons else 147)
    name = "Studio" if window else "Screen 1"
    live = box(parent, "Share details", start, y, 152, 36, "Raised")
    at(clone(100776, live), 10, 11)
    label(live, name, 52, 8, 72, 8206)
    at(clone(100785, live), 131, 16)
    link(live, dest("Details"))
    audio = box(parent, "Sound off" if silent else "Stop sound", sound_x, y, 42 if icons else 135, 36,
                "Panel" if silent else "Voice tint", edge="Focus" if focus else None)
    if focus:
        audio["stroke"] = {"weight": 2, "align": "outside"}
    color = "Secondary" if silent else "Mint"
    speaker(audio, 11, 10, silent, color)
    if not icons:
        label(audio, audio["name"], 40, 8, 92, 8206, color)
    if not silent:
        link(audio, dest("Silent"))
    if icons:
        stop = box(parent, "Stop sharing", stop_x, y, 42, 36, "Rose tint")
        box(stop, "Stop", 14, 11, 14, 14, "Alert", radius=3)
    else:
        stop = at(clone(100786, parent), stop_x, y)
    link(stop, dest("Ready"))
    return start, sound_x


def voice_row(voice, compact, split):
    if compact and not split:
        for name, icon, x in (("Mute", 103899, 553), ("Deafen", 103905, 603),
                              ("Audio", 103911, 653), ("Leave voice", 103914, 703)):
            btn = box(voice, name, x, 21, 42, 36, "Rose tint" if icon == 103914 else "Raised")
            at(clone(icon, btn), (42-node(icon)["width"])/2, (36-node(icon)["height"])/2)
        at(child(voice, "Microphone status"), 427, 21)
        line(voice, 413, 24, 1, 30)
    if not compact and not split:
        line(voice, 836, 24, 1, 30)


def details(frame, x, bottom, window, silent, dest, quality):
    if quality:
        menu = at(clone(102995, frame), x, bottom-320)
        link(menu, dest("Details"))
        return
    menu = box(frame, "Share details", x, bottom-215, 352, 215, "Panel", edge="Edge", radius=12)
    label(menu, "Studio" if window else "Screen 1", 16, 14, 160, 8206)
    small(menu, "2 watching", 194, 15, 100)
    link(at(clone(67675, menu), 308, 5), dest("Silent" if silent else "Sharing"))
    line(menu, 16, 48, 320)
    label(menu, "Sound", 16, 63, 100, 38868, "Secondary")
    scope = "Off" if silent else "Studio" if window else "Computer audio"
    label(menu, scope, 180, 63, 150, 8206, "Secondary" if silent else "Mint")
    label(menu, "Quality", 16, 105, 120, 38868, "Secondary")
    link(at(clone(100783, menu), 180, 97), dest("Quality"))
    line(menu, 16, 149, 320)
    label(menu, "59 FPS · 7.6 Mb/s", 16, 171, 158, 38868)
    label(menu, "Stable connection", 180, 171, 156, 38868, "Mint")


def sending(group, compact, split, pos, state):
    shape = "compact" if compact else "desktop"
    layout = "Slim strip" if split else "One row"
    window = "window" in state.lower()
    source = "window" if window else "screen"
    silent = state.startswith(("Silent", "Exclusion", "Window", "Screen", "Speaking"))
    title = f"{layout} · {state} · {shape}"

    def dest(action):
        if action in ("Details", "Quality") and silent:
            action = "Silent "+action.lower()
        if action != "Ready":
            action += " "+source
        return f"{layout} · {action} · {shape}"

    if state == "Ready":
        _, parts = slot(group, 103841 if compact else 102445, title, pos, compact, compact_offset=4910)
        if not split:
            link(parts[103918 if compact else 102601], f"Screen fresh · {shape}")
        return
    skip = (102890,) if compact else (100773,)
    if compact and not split:
        skip += (102870, 102876, 102882, 102885)
    frame, parts = slot(group, 102813 if compact else 100617, title, pos, compact, skip, 4910)
    voice = parts[102864 if compact else 100747]
    voice_row(voice, compact, split)
    bottom = (523 if compact else 824) - (44 if split else 0)
    if compact:
        at(parts[102852], 0, bottom-84).update(height=684-bottom)
        at(voice, 0, 128 if split else 84)
    elif split:
        at(parts[100679], 364, 685)
        for k in (100689, 100690, 100618):
            parts[k]["height"] -= 44
        for k in (100738, 100739, 100740, 100741, 100744, 100627, 100628):
            parts[k]["transform"][5] -= 44
    parent = voice
    if split:
        parent = box(frame, "Sharing strip", 0, bottom, frame["width"], 44, "Panel", radius=0)
        line(parent, 0, 0, frame["width"])
        line(parent, 0, 43, frame["width"])
    focus = state == "Keyboard focus"
    start, sx = share_bar(parent, compact, split, window, silent, dest, focus)
    if "details" in state.lower() or "quality" in state.lower():
        details(frame, start, bottom-8, window, silent, dest, "quality" in state.lower())
        if not silent and "Details" in state:
            link(child(child(frame, "Share details"), "2 watching"),
                 f"{layout} · {'Window sound lost' if window else 'Exclusion lost'} · {shape}")
    if focus:
        tip = box(frame, "Tooltip", sx-50, bottom-43, 218, 36, "Raised", edge="Edge")
        label(tip, "Stop sharing computer audio", 12, 8, 198, 38868)
    loss = {
        "Window access denied": "Studio sound wasn’t allowed",
        "Screen access denied": "Computer audio wasn’t allowed",
        "Speaking restricted": "You can’t share sound right now",
        "Window sound lost": "Couldn’t capture Studio’s sound",
        "Exclusion lost": "Sound stopped to keep Sideband out of your share",
    }
    if state in loss:
        notice = box(frame, state, 202 if compact else 830, bottom-(181 if compact else 199),
                     540, 88, "Panel", edge="Edge", radius=12)
        note = "Video is still live. Start a new share to try again with sound."
        if state.endswith("denied"):
            note = "Video is still live. Allow access in macOS, then start a new share."
        if state == "Speaking restricted":
            note = "Video is still live. Start a new share when you can speak in this room."
        label(notice, loss[state], 16, 13, 470, 8206, "Alert")
        label(notice, note, 16, 47, 507, 38868, "Secondary")
        link(at(clone(67675, notice), 492, 6), dest("Silent"))
    if state.startswith("Sharing") or state.endswith("denied") or state in ("Keyboard focus", "Speaking restricted"):
        flow(title, "Select LIVE to inspect the share, then 2 watching to simulate a sound failure. Stop sound keeps video live.")


def comparison(compact):
    shape = "compact" if compact else "desktop"
    width = 760 if compact else 1440
    frame = box(compare, f"Compare · {shape}", 44, 584 if compact else 58, width+48, 464)
    frames[frame["name"]] = frame
    paint(frame, "Canvas")
    for row, layout in enumerate(("One row", "Slim strip")):
        title = f"{layout} · Sharing screen · {shape}"
        origin = frames[title]
        parent = child(origin, "Bottom controls · content-sized stack") if compact else origin
        voice = child(parent, "Voice dock · independent bottom row")
        y = 22+row*185
        label(frame, layout, 24, y, 290, 7456, "Ink")
        if row:
            at(clone(child(origin, "Sharing strip")["id"], frame), 24, y+48)
        at(clone(voice["id"], frame), 24, y+48+44*row)
        button(frame, "Try this layout", width-122, y-2, 146, title)
    label(frame, "Try each layout in Green Room. Both keep sound and video controls within reach.", 24, 402, width, 38868, "Secondary")
    flow(frame["name"], "Compare the same live screen in each layout, then open a full-size example.")


for compact in (False, True):
    for group, split in ((dock, False), (strip, True)):
        for pos, state in enumerate(("Sharing screen", "Details screen", "Silent screen", "Exclusion lost",
                                     "Sharing window", "Details window", "Silent window", "Window sound lost",
                                     "Screen access denied", "Window access denied", "Speaking restricted", "Ready",
                                     "Quality screen", "Quality window", "Keyboard focus",
                                     "Silent details screen", "Silent details window",
                                     "Silent quality screen", "Silent quality window")):
            sending(group, compact, split, pos, state)
    comparison(compact)

board(bar_rules, 44, 56, "One row while sharing", [
    ("One row", "LIVE replaces Share screen. Use it to see the source, viewers, sound, quality, frame rate, upload and connection. Keep voice in the same row. Compact buttons have accessible names and tooltips."),
    ("Both sizes", "Keep the source visible. Use labels on desktop and separate speaker and stop icons at compact widths. Keep the microphone state and voice actions in the same row. The slim strip is archived."),
    ("Stop and recover", "Stop sound releases capture immediately and keeps the video live. Stop sharing ends both. Show a warning immediately if sound is lost. Always keep voice independent. A new share starts with sound on."),
    ("Try the controls", "Select LIVE, then 2 watching to simulate loss or open Quality to inspect presets. Escape returns focus to the trigger. The preset list returns to details in this prototype. See #197 for live changes."),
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

# Neither closing details nor inspecting the preset list can restart sound.
for layout in ("One row", "Slim strip"):
    for size in ("compact", "desktop"):
        for source in ("screen", "window"):
            def state(action):
                return frames[f"{layout} · {action} {source} · {size}"]

            close = child(state("Silent details"), "Share details")["children"][2]
            assert node(close)["interactions"][0]["actions"][0]["dest"] == state("Silent")["id"]


# Move only approved sections and flows to their permanent pages.
for group, page in ((picker, node(1)), (room, node(1)), (views, node(1)), (rules, node(1849)),
                    (dock, node(1)), (bar_rules, node(1849)), (compare, node(1)), (strip, node(1))):
    bottom = max(node(k)["transform"][5] + node(k)["height"] for k in page["children"])
    at(group, 0, bottom + 120)
    group.update(parent=page["id"], name=group["name"].split(" · ", 1)[1])
    archive = group is compare or group is strip
    if archive:
        group["name"] = "Archive · "+group["name"]
    page["children"].append(group["id"])
    draft["children"].remove(group["id"])
    for entry in draft["flows"][:]:
        if entry["start"] in group["children"]:
            draft["flows"].remove(entry)
            if not archive:
                page["flows"].append(entry)
# Picker links to the live bar now. No approved artwork was redrawn.
for key, item in promoted.items():
    before, after = item.copy(), nodes[key].copy()
    for v in (before, after):
        v.pop("interactions", None)
    assert before == after, key
assert not draft["flows"] and not draft["children"]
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
print(f"Approved #198 · {len(frames)} screens including archived alternatives, {len(links)} links")
