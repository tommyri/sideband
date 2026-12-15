"""Replay approved #102 and #103 on the Sideband workspace before these changes."""
from copy import deepcopy
from io import BytesIO
import json
from pathlib import Path
import zipfile

from welcome_art import cover, path

WORKSPACE = Path(__file__).resolve().parents[1] / "Sideband workspace.figcraft"
TITLE = "Drafts · Voice rooms (#103)"
with zipfile.ZipFile(WORKSPACE) as archive:
    entries = [(entry, archive.read(entry)) for entry in archive.infolist()]
doc = json.loads(next(data for entry, data in entries if entry.filename == "document.json"))
nodes = doc["nodes"]


def node(key):
    return nodes[str(key)]


def remove(key):
    for child in nodes.pop(str(key)).get("children", []):
        remove(child)


# Only replace our temporary page. Other drafts and promoted flows stay intact.
for key in doc["pages"][:]:
    if node(key)["name"] in (TITLE, "Drafts · Voice rooms and screen shares (#103, #102)"):
        assert all(node(i)["type"] == "section" for i in node(key)["children"]), "Review manual draft edits first"
        doc["pages"].remove(key)
        remove(key)
        if max(map(int, nodes)) < key:
            doc["next_id"] = key

assert node(44011)["name"] == "Room chat · desktop in call"
assert node(44343)["name"] == "Room chat · in call"
assert node(16518)["name"] == "Open microphone active · compact"
assert not any(node(k)["name"].endswith("· #103") for k in node(1)["children"])


def clone(source, parent=None, *, skip=(), empty=False, parts=None):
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
    for name in ("interactions", "reactions"):
        item.pop(name, None)
    item.get("bound", {}).pop("visible", None)
    if "children" in item:
        children, item["children"] = item["children"], []
        if not empty:
            for child in children:
                if child not in skip:
                    clone(child, item, skip=skip, parts=parts)
    return item


def at(item, x, y):
    item["transform"] = [1, 0, 0, 1, x, y]
    return item


def text(item, label, width=None):
    item.update(name=label, characters=label)
    if width is not None:
        item["width"] = width
    parent = node(item["parent"])
    for prop in ("Label", "Value"):
        if prop in parent.get("props", {}):
            parent["props"][prop] = label
    return item


draft = clone(1964, empty=True)
draft.update(name=TITLE, flows=[])
doc["pages"].append(draft["id"])
doc["current_page"] = draft["id"]


def section(target, label, x, y, width, height):
    group = at(clone(18068, draft, empty=True), x, y)
    group.update(name=f"→ {node(target)['name']} · {label}", width=width, height=height)
    return group


def screen(group, source, label, x, y, skip=()):
    parts = {}
    frame = at(clone(source, group, parts=parts, skip=skip), x, y)
    frame["name"] = label
    return parts


def flow(start, description):
    page = node(node(start["parent"])["parent"])
    page["flows"].append(dict(name=start["name"], start=start["id"], description=description))


def link(control, target):
    control["interactions"] = [{
        "trigger": {"type": "onClick"}, "actions": [{"type": "navigate", "dest": target["id"]}],
        "transition": {"type": "instant"}, "duration_ms": 300, "easing": "easeOut",
    }]


def board(group, x, title, rows):
    parts = screen(group, 28353, title, x, 40)
    text(parts[28354], title, 784)
    for index, (heading, detail) in enumerate(rows):
        text(parts[28356 + index * 3], heading, 784)
        text(parts[28357 + index * 3], detail)
    return parts[28353]


def button(parent, label, x, y, width):
    control = at(clone(43895, parent), x, y)
    control.update(name=label, width=width)
    text(node(control["children"][0]), label, width)
    return control


def caption(parent, source, label, x, y, width):
    return text(at(clone(source, parent), x, y), label, width)


arrivals = section(1, "Server welcome · #103", 0, 0, 3120, 1920)
rooms = section(1, "Join voice or open chat · #103", 0, 2010, 3000, 1920)
states = section(1, "Channel controls · #103", 5140, 0, 1240, 2280)
audio = section(8644, "In-app shortcuts · #103", 3240, 740, 1560, 636)
plan = section(1849, "Voice room navigation · #103", 3240, 0, 1780, 610)
continuation = section(1, "Browse during voice · #103", 0, 4420, 5960, 2860)
compact_rooms = section(1, "Compact navigation · #103", 3120, 2380, 3240, 1960)
guidance = section(1, "Voice access and microphone · #103", 0, 7380, 3240, 1320)
actions = section(1, "Room name and chat icon · #103", 3240, 1470, 1800, 820)


def dock(parts, compact, state="Hold to talk", room="Green Room"):
    # Keep the independent dock visible while browsing another room.
    bar = parts[44394 if compact else 44160]
    bar.pop("layout", None)
    if not compact:
        at(bar, 0, 824)
        bar["width"] = 1440
    status = 44395 if compact else 44161
    at(parts[status], 16, 18)
    text(parts[status+3], room, 120)
    mute = 44400 if compact else 44166
    right = bar["width"] - 16
    for idx, w in ((mute+15, 126), (mute+12, 90), (mute+6, 105), (mute, 96)):
        right -= w
        at(parts[idx], right, 21)
        parts[idx]["width"] = w
        right -= 8
    if state == "Muted":
        parts[mute+1]["visible"] = parts[mute+2]["visible"] = False
        parts[mute+3]["visible"] = True
        parts[mute]["name"] = "Unmute"
    size = 125 if state == "Server muted" else 110
    mic = button(bar, state, right-size, 21, size)
    if state != "Hold to talk":
        mic["opacity"] = .77
    share = button(bar, "" if compact else "Share screen", right-size-(50 if compact else 144), 21, 42 if compact else 136)
    share["name"] = "Share screen"
    at(clone(3977, share), 13, 11)
    if not compact:
        at(node(share["children"][0]), 30, 8)["width"] = 103


def room(source, name, x, y, notice="", *, join=True, denied=False, busy=False, other=False, group=rooms):
    compact = source in (44221, 44343)
    has_dock = source in (44011, 44343)
    parts = screen(group, source, name, x, y, skip=(43895, 44186, 44277, 44423))
    header = parts[source + (1 if compact else 12)]
    if has_dock:
        dock(parts, compact, room="Backstage" if other else "Green Room")
    if notice:
        extra = 30
        base = header["height"]
        header["height"] += extra
        for key in header["children"]:
            if node(key)["name"] == "Divider":
                node(key)["transform"][5] += extra
        for key in parts[source]["children"]:
            item = node(key)
            y0 = item.get("transform", [0]*6)[5]
            if base <= y0 < (330 if compact else 650):
                item["transform"][5] += extra
        offset = 18 if compact else 30
        caption(header, 7951, notice, offset, base-(2 if compact else 8), header["width"]-offset-14)
    if join:
        control = at(clone(1324, header), 266 if compact else 756, 13 if compact else 20)
        parts["join"] = control
        if denied or busy:
            control["opacity"] = .55
        if busy:
            text(node(control["children"][1]), "Joining…", 76)
    return parts


hint = "Push to talk · After joining, hold Space to speak."
wide = room(43758, "Room chat · before voice · desktop", 40, 40, hint)
watch_source = room(44011, "Room chat · in voice · desktop", 1520, 40, join=False)

if not any(node(k)["name"] == "Watching screen shares · #102" for k in node(1)["children"]):
    from watch_shares import build
    # Use the in-call room frame as the context for the #102 controls.
    watch_source[44100]["height"] = 824
    for i in [44129, 44130, 44131, 44132, 44135]:
        watch_source[i]["transform"][5] -= 76
    build(globals())
    watch_plan = section(1849, "Watch a share · #102", 3320, 3740, 920, 610)
    board(watch_plan, 40, "Watching a screen share", [
        ("Spot a share", "A coral LIVE badge sits on the sharer’s avatar in Channels and Members. Keep names, voice flags and presence visible. The sharer has no Watch action."),
        ("Watch", "In the same voice room, LIVE and Watch open one viewer. Both show focus for one keyboard stop, named Watch Mina’s screen. Show Opening… while it starts."),
        ("Outside the room", "Only visible rooms announce shares. Join to watch stays disabled. Opening a chat does not join voice. Keep member actions and dragging separate."),
        ("Return to the viewer", "Watching raises the existing window. Close the viewer to stop watching. When sharing ends, remove both the badge and the action."),
    ])
    for group_id, target in zip(draft["children"][-2:], (1, 1849)):
        page, group = node(target), node(group_id)
        draft["children"].remove(group_id)
        group["parent"] = target
        group["name"] = group["name"].split(" · ", 1)[1]
        at(group, -40, max(node(i)["transform"][5] + node(i)["height"] for i in page["children"]) + 120)
        page["children"].append(group_id)
        for entry in draft["flows"][:]:
            if entry["start"] in group["children"]:
                page["flows"].append(entry)
                draft["flows"].remove(entry)

colors = {v["name"]: (v["id"], next(iter(v["values"].values()))["value"])
          for v in doc["variables"]["variables"]
          if v["collection"] == "VariableCollectionId:1" and v["resolvedType"] == "color"}


def paint(item, token, field="fill"):
    ref, color = colors[token]
    item.setdefault("bound", {})[field] = ref
    item[field+"s"] = [dict(type="solid", color=color, opacity=1, visible=True, blend="normal")]
    return item


def box(parent, label, x, y, w, h, fill=None, radius=8):
    frame = at(clone(43874, parent, empty=True), x, y)
    frame.update(name=label, width=w, height=h)
    frame["corners"]["radii"] = [radius]*4
    return paint(frame, fill) if fill else frame


def label(parent, value, x, y, w, source=7951, color="Secondary"):
    return paint(caption(parent, source, value, x, y, w), color)


def home_icon(parent, x, y, color="Mint"):
    mark = path(clone, at, parent, "Welcome", [[(0,7),(8,0),(16,7),(16,16),
                (10,16),(10,10),(6,10),(6,16),(0,16),(0,7)]], outline=True)
    return paint(at(mark, x, y), color, "stroke")


def discard(parts, *keys):
    for k in keys:
        item = parts[k]
        node(item["parent"])["children"].remove(item["id"])
        remove(item["id"])


def overlay(control, panel):
    if control["name"] == "Navigation":
        control["name"] = "Channels"
    control["interactions"] = deepcopy(node(10940)["interactions"])
    action = control["interactions"][0]["actions"][0]
    x, y = control["transform"][-2:]
    action.update(dest=panel["id"], offset=[12-x, 68-y])


def room_actions(panel, name, y, count, active, selected, focus=None):
    # The buttons are siblings. The 40 px chat target never invokes the room name.
    action = "Show current room" if active else "Join voice"
    row = box(panel, name+" · voice and chat", 12, y, 216, 44)
    buttons = []
    for kind, x, width in (("voice", 2, 168), ("chat", 174, 40)):
        if focus == kind:
            box(row, "Focus ring", x-2, 0, width+4, 44, "Focus", 10)
        title = action+" · "+name if kind=="voice" else "Open chat · "+name
        fill = ("Voice tint" if active else "Panel") if kind=="voice" else ("Hover" if selected else "Raised")
        hit = box(row, title, x, 2, width, 40, fill)
        buttons.append(hit)
    voice, chat = buttons
    at(clone(44120, voice), 12, 14)
    label(voice, name, 40, 10, 99, 7952, "Mint" if active else "Ink")
    label(voice, str(count), 137, 10, 21, 44122, "Mint")
    paint(at(clone(39361, chat), 13, 13), "Mint" if selected else "Secondary", "stroke")
    if selected:
        paint(chat, "Mint", "stroke")
    return buttons


def sidebar(panel, page, seat=None, *, drawer=False, voice_only=False):
    # Reuse the approved workspace chrome and member rows. Welcome is a server
    # destination. Selected chat and connected audio have independent highlights.
    for k in panel["children"]:
        remove(k)
    panel["children"] = []
    height = 514 if drawer else (824 if seat else 900)
    panel["height"] = height
    at(clone(44101, panel), 239, 0)["height"] = height
    at(clone(44102, panel), 12, 10)
    at(clone(44107, panel), 0, 74)
    selected = page == "Welcome"
    welcome = box(panel, "Welcome", 14, 86, 212, 40, "Hover" if selected else None)
    home_icon(welcome, 12, 12, "Mint" if selected else "Muted")
    label(welcome, "Welcome", 42, 10, 150, 7952, "Ink" if selected else "Secondary")
    controls = {"home": welcome}
    top = 146
    if not voice_only:
        at(clone(44108, panel), 20, top)
        top += 24
        controls["general"] = at(clone(245 if page == "general" else 43850, panel), 14, top)
        top += 44
        top += 8
    at(clone(44118, panel), 20, top)
    top += 22
    for name, people in (("Green Room", [44138, 44144]), ("Backstage", [])):
        if voice_only and name == "Backstage":
            continue
        if seat == name:
            people.append(44150)
        controls[name] = room_actions(panel, name, top, len(people), seat == name, page == name)
        top += 44
        for source in people:
            at(clone(source, panel), 14, top)
            top += 44
        top += 2
    if not seat and page in ("Welcome", "general"):
        label(panel, "Push to talk", 24, top+10, 184, 7952, "Mint")
        label(panel, "Hold Space to speak in voice.", 24, top+32, 204)
    elif seat and not voice_only and (drawer or page in ("Welcome", "general", seat)):
        label(panel, "Switching rooms disconnects you from "+seat+".", 18, top+2, 208)["height"] = 40
    if not drawer:
        for i in (44129, 44130, 44131, 44132, 44135):
            obj = clone(i, panel)
            obj["transform"][5] += height-900
    return controls


def drawer(page, idx, seat=None, voice_only=False):
    panel = at(clone(44100, states, empty=True), 40+idx%4*300, 40+idx//4*558)
    panel["name"] = "Channels · " + page + (" · in "+seat if seat else "") + (" · voice only" if voice_only else "")
    panel["interactions"] = deepcopy(node(11287)["interactions"])
    return panel, sidebar(panel, page, seat, drawer=True, voice_only=voice_only)


def connection_frame(name, x, y, small=False, voice_only=False):
    source = 44221 if small else 43758
    keep = {44222} if small else {43759, 43770, 43841}
    parts = screen(arrivals, source, name, x, y, skip=set(node(source)["children"])-keep | {43895, 44277, 43889})
    if small:
        text(parts[44226], "Welcome")
        # Keep the channel list discoverable when the sidebar is collapsed.
        at(parts[44225], 146, 7)
        at(parts[44226], 146, 26)
        discard(parts, 44223)
        parts[44223] = box(parts[44222], "Channels", 12, 14, 112, 38, "Raised")
        paint(parts[44223], "Edge", "stroke")
        at(clone(44224, parts[44223]), 12, 14)
        label(parts[44223], "Channels", 35, 9, 74, 7952, "Ink")
    else:
        text(parts[43771], "Welcome")
        home_icon(parts[43770], 31, 32)
        parts["tree"] = sidebar(parts[43841], "Welcome", voice_only=voice_only)
    return parts


def welcome_message(parts, small=False):
    art = cover(clone, at, parts[44221 if small else 43758], 680 if small else 920)
    x, y = (40, 86) if small else (412, 122)
    at(art, x, y)
    base = int(y+art["height"])+(15 if small else 28)
    parent = parts[44221 if small else 43758]
    label(parent, "Welcome to Night Shift", x, base, 640, 43771 if small else 1304, "Ink")
    label(parent, "We make music after hours. Share a rough mix, trade feedback or just listen in.",
          x, base+(38 if small else 54), 674 if small else 860, 43788)
    # Announcement and shortcuts are independent of the customizable cover.
    banner_y = base+(76 if small else 112)
    banner = box(parent, "Featured announcement", x, banner_y,
                 680 if small else 920, 100 if small else 132, "Panel", 12)
    inset = 16 if small else 24
    at_y = 11 if small else 19
    mark = path(clone, at, banner, "Announcement", [
        [(0,5),(5,5),(14,1),(14,13),(5,9),(0,9),(0,5)],
        [(3,9),(4,14),(7,14),(6,10)], [(5,5),(5,9)]], outline=True)
    paint(at(mark, inset, at_y+3), "Mint", "stroke")
    label(banner, "Announcement from Mina", inset+24, at_y, 350, 7952, "Mint")
    label(banner, "Friday listening session", inset, at_y+(23 if small else 31), 540, 43844, "Ink")
    label(banner, "Bring a track you’re working on. We’ll meet in Green Room at 20:00 on Friday.",
          inset, at_y+(52 if small else 65), 640 if small else 845, 7951 if small else 43788)
    y = banner_y+(115 if small else 164)
    label(parent, "Shortcuts", x, y+(10 if small else 0), 114, 7952 if small else 43844, "Ink")
    left = x+(88 if small else 0)
    top = y if small else y+40
    parts["shortcuts"] = {}
    for key, title, icon, w in (("general","general",43851,112), ("Green Room","Green Room chat",39361,182)):
        shortcut = box(parent, "Open "+title, left, top, w, 40, "Raised")
        paint(shortcut, "Edge", "stroke")
        paint(at(clone(icon, shortcut), 15, 13), "Secondary", "stroke")
        label(shortcut, title, 41, 10, w-48, 7952, "Ink")
        parts["shortcuts"][key] = shortcut
        left += w+12


def plain_welcome(parts, small=False):
    parent = parts[44221 if small else 43758]
    x, y = (90, 157) if small else (530, 300)
    tile = box(parent, "Night Shift · server icon", x, y, 60, 60, "Coral", 16)
    label(tile, "N", 0, 17, 60, 43766, "On coral")
    label(parent, "Welcome to Night Shift", x, y+82, 620, 43771 if small else 1304, "Ink")
    label(parent, "You’re connected. Choose a room name to join voice or" if small else
          "You’re connected. Choose a room name to join voice or use the chat bubble",
          x, y+(126 if small else 142), 650, 43788)
    label(parent, "use the chat bubble to read messages without joining." if small else
          "to read messages without joining.", x, y+(150 if small else 166), 650, 43788)
    if small:
        parts["browse"] = button(parent, "Open Channels", x, y+202, 154)


home = connection_frame("Welcome · desktop", 40, 40)
small_home = connection_frame("Welcome · compact", 1520, 40, small=True)
default = connection_frame("Welcome · voice only · desktop", 40, 980, voice_only=True)
small_default = connection_frame("Welcome · voice only · compact", 1520, 980, small=True, voice_only=True)
plain_welcome(default)
plain_welcome(small_default, True)
welcome_message(home)
welcome_message(small_home, True)
flow(home[43758], "Connect to Night Shift. Choose the Green Room name for voice or its speech bubble for messages.")
flow(small_home[44221], "Open Channels to choose a conversation or join a voice room.")
flow(default[43758], "This voice-only server has no custom welcome. The same room actions are available.")
flow(small_default[44221], "Choose Open Channels. No room is selected and audio is off.")

green, back = "Green Room", "Backstage"
# Text is a reading destination. Voice membership belongs to the dock and
# stays independent of the currently open chat or welcome screen.
def conversation(parts, page, seat, small, voice_only):
    src = (44343 if seat else 44221) if small else (44011 if seat else 43758)
    parts["frame"] = parts[src]
    if not small:
        parts["tree"] = sidebar(parts[44100 if seat else 43841], page, seat, voice_only=voice_only)
    title = parts[src + (5 if small else 13)]
    text(title, page, 182 if small else 240)
    editor = parts[(44390 if seat else 44268) if small else (44078 if seat else 43825)]
    if page == back:
        # The room has no messages. Its draft and actions are independent.
        start, end = ((src+16, src+26) if small else (src+21, src+49))
        for key in node(src)["children"]:
            if start <= key <= end:
                discard(parts, key)
        text(editor, "Message Backstage")
        paint(editor, "Muted")
    if page == "general":
        if not small:
            discard(parts, 44156 if seat else 43889)
            clone(270, parts[src+12])
        else:
            text(title, "# general")
        if not small:
            text(parts[44041 if seat else 43788], "Welcome to the new members of Night Shift. What do you play?")
            text(parts[44048 if seat else 43795], "Drums, mostly. I can bring my kit on Friday.")
        text(parts[(44368 if seat else 44246) if small else (44058 if seat else 43805)],
             "I’m on keys. Has anyone seen the session notes?")
        message = parts[(44375 if seat else 44253) if small else (44065 if seat else 43812)]
        text(message, "I’ve put the session notes in the shared folder. See you all on Friday!")
        text(editor, "Message #general")
        paint(editor, "Muted")
    if small and page != green:
        discard(parts, 44391 if seat else 44269)
        at(clone(43826, node(editor["parent"])), 627, 12)
    if seat:
        parts["leave"] = parts[44415 if small else 44181]
    return parts


def chat(page, seat, small, voice_only, group, x, y):
    src = (44343 if seat else 44221) if small else (44011 if seat else 43758)
    name = ("#general" if page == "general" else page+" chat")
    name += " · in "+seat if seat else " · before voice"
    name += " · compact" if small else " · desktop"
    if voice_only:
        name += " · voice only"
    has_join = page != "general" and page != seat
    notice = ("Joining "+page+" will disconnect you from "+seat+"." if seat else hint) if has_join else ""
    parts = room(src, name, x, y, notice, join=has_join, other=seat == back, group=group)
    return conversation(parts, page, seat, small, voice_only)


def welcome_in_voice(original, group, x, y, seat, small, voice_only):
    source = original[44221 if small else 43758]
    name = "Welcome · in "+seat+(" · compact" if small else " · desktop")
    if voice_only:
        name += " · voice only"
    refs = screen(group, source["id"], name, x, y)
    parent = refs[source["id"]]
    parts = {"frame": parent}
    parts["shortcuts"] = {name: refs[hit["id"]] for name,hit in original.get("shortcuts",{}).items()}
    if small:
        parts[44223] = refs[original[44223]["id"]]
        if "browse" in original:
            parts["browse"] = refs[original["browse"]["id"]]
        at(clone(44394, parent, parts=parts), 0, 523)
        parts["leave"] = parts[44415]
    else:
        parts[44100] = refs[original[43841]["id"]]
        clone(44160, parent, parts=parts)
        parts["leave"] = parts[44181]
    dock(parts, small, room=seat)
    if not small:
        parts["tree"] = sidebar(parts[44100], "Welcome", seat, voice_only=voice_only)
    return parts


# A single state table drives room name clicks, chat bubbles, keyboard
# activation, Open Channels, Welcome and Leave voice on both window sizes.
def destinations(small, voice_only):
    initial = (small_default if small else default) if voice_only else (small_home if small else home)
    initial["frame"] = initial[44221 if small else 43758]
    pages = {("Welcome",None): initial}
    if not small and not voice_only:
        pages[green,None] = conversation(wide, green, None, False, False)
        pages[green,green] = conversation(watch_source, green, green, False, False)
    if small:
        group = compact_rooms
        if voice_only:
            layout = [(green,None), (green,green)]
            pages["Welcome",green] = welcome_in_voice(initial, arrivals, 2320, 980, green, True, True)
        else:
            layout = [(green,None), (green,green), (back,None), (back,back),
                      (back,green), (green,back), ("Welcome",green), ("Welcome",back),
                      ("general",green), ("general",back)]
            pages["general",None] = chat("general",None,True,False,arrivals,2320,40)
    else:
        group = continuation
        if voice_only:
            layout = [("Welcome",green), (green,None), (green,green)]
        else:
            layout = [("Welcome",green), ("general",green), (back,green), (back,back),
                      ("Welcome",back), ("general",back), (green,back)]
            pages["general",None] = chat("general",None,False,False,rooms,40,980)
            pages[back,None] = chat(back,None,False,False,rooms,1520,980)
    start = (10 if small else 8) if voice_only else 0
    for pos, (page, seat) in enumerate(layout, start=start):
        x = 40 + pos%4*(800 if small else 1480)
        y = 40 + pos//4*(640 if small else 940)
        if page == "Welcome":
            parts = welcome_in_voice(initial, group, x, y, seat, small, voice_only)
        else:
            parts = chat(page, seat, small, voice_only, group, x, y)
        pages[page,seat] = parts
    if small:
        for idx, ((page,seat), parts) in enumerate(pages.items(), start=12 if voice_only else 0):
            panel, parts["tree"] = drawer(page, idx, seat, voice_only)
            overlay(parts[44345 if seat and page != "Welcome" else 44223], panel)
            if "browse" in parts:
                overlay(parts["browse"], panel)
    return pages


desktop = destinations(False, False)
compact = destinations(True, False)
voice_desktop = destinations(False, True)
voice_compact = destinations(True, True)

def wire(pages):
    for (page, seat), parts in pages.items():
        tree = parts["tree"]
        link(tree["home"], pages["Welcome",seat]["frame"])
        if "general" in tree:
            link(tree["general"], pages["general",seat]["frame"])
        for name in (green, back):
            if name in tree:
                voice, bubble = tree[name]
                link(voice, pages[name,name]["frame"])
                link(bubble, pages[name,seat]["frame"])
        for key, control in parts.get("shortcuts",{}).items():
            link(control, pages[key,seat]["frame"])
        if "join" in parts:
            link(parts["join"], pages[page,page]["frame"])
        if seat:
            link(parts["leave"], pages[page,None]["frame"])


for pages in (desktop, compact, voice_desktop, voice_compact):
    wire(pages)


def example(label_text, x, focus, tip, mode, hint_text):
    panel = box(actions, label_text, x, 40, 252, 256, "Panel", 12)
    at(clone(44118, panel), 20, 18)
    voice, bubble = room_actions(panel, green, 44, 2, False, False, focus)
    if focus:
        link(voice, desktop[green,green]["frame"])
        link(bubble, desktop[green,None]["frame"])
    label(panel, mode, 24, 112, 209, 7952, "Mint" if mode=="Push to talk" else "Ink")
    label(panel, hint_text, 24, 138, 205)["height"] = 60
    if tip:
        tooltip = box(panel, tip, 17, 202, 218, 36, "Raised")
        paint(tooltip, "Edge", "stroke")
        label(tooltip, tip, 0, 8, 218, 43896, "Ink")
    return voice, bubble


example("Room name · focus",40,"voice","Join Green Room","Push to talk","Hold Space to speak in voice.")
example("Chat bubble · focus",328,"chat","Open Green Room chat","Push to talk","Hold Space to speak in voice.")
example("Room name · open microphone",616,None,None,"Open microphone","Your microphone will transmit as soon as you join.")
example("Room name · voice activation",904,None,None,"Voice activation","After joining, your mic transmits when it detects speech.")
example("Room name · listen only",1192,None,None,"Listen only","You can listen in Green Room. Your mic will stay off.")
locked, readable = example("Room name · join denied",1480,None,None,"Voice unavailable",
                           "You don’t have permission to join this room.")
locked["opacity"] = .55


def sample(name, x, y, notice, **options):
    return room(44221, name, x, y, notice, group=guidance, **options)


denied = sample("Room chat · join denied",40,40,"You don’t have permission to join this room.",denied=True)
opening = sample("Room chat · joining",840,40,"Joining Green Room…",busy=True)
sample("Room chat · open microphone",1640,40,"Open microphone · Your microphone will transmit automatically as soon as you join.")
sample("Room chat · voice activation",2440,40,"Voice activation · After joining, your microphone will transmit when it detects speech.")
sample("Room chat · listen only",40,680,"Listen only · You can only listen in this channel.")
link(readable,denied[44221])
link(opening[44221],compact[green,green]["frame"])
opening[44221]["interactions"][0]["trigger"] = {"type":"afterDelay","ms":850}
for pos, state in enumerate(("Muted","Server muted","Listen only")):
    row = screen(guidance, 44394, "Voice controls · "+state, 840, 680+pos*140)
    dock(row, True, state)
    link(row[44415],compact[green,None]["frame"])


board(plan, 40, "Connect to the server", [
    ("Welcome on every connection", "A fresh connection opens Welcome, even for returning members and voice-only servers. Leave all conversations unselected. Never join audio, restore the last chat or open #general on its own."),
    ("Server content", "Admins can supply a cover with alternative text, a greeting, one featured announcement and shortcuts. Each is optional. With no custom content, show the server identity and how to use Channels."),
    ("Let the member choose", "Welcome stays in Channels. In a compact window open Channels from the header. #general and the Green Room chat shortcut open just the conversation. Show only destinations the member can see."),
    ("Keep your place", "Browsing Welcome, text or another room’s chat keeps the call and drafts intact. A live connection recovering from a brief network interruption is separate from starting a new visit."),
])
board(plan, 900, "Join voice or open chat", [
    ("Room name", "Choose Green Room to join audio and show its conversation. List participants beneath the room. Show the microphone mode before joining. Activating the current room again only shows its conversation."),
    ("Chat bubble", "Open Green Room chat without changing audio. Search, links and notifications only open messages. Focus the heading or the linked message. Keep Search, Members and Join voice within reach."),
    ("Switch, wait or leave", "Show which room you will leave. Explain denied access in chat and keep allowed messages readable. Prevent repeat joins while connecting. Leave voice ends audio and leaves the current page open."),
    ("Keyboard and audio", "Tab to Join Green Room or Open Green Room chat. Activate with Enter or Space. Escape closes Channels. The dock shows mute, server mute and listen-only status. Find shortcuts in Audio."),
])


def shortcuts(expanded, x):
    label = "Audio · shortcuts " + ("expanded" if expanded else "collapsed")
    parts = screen(audio, 16518, label, x, 40)
    text(parts[16530], "Push to talk", 200)
    text(parts[16534], "Active now · Push to talk", 300)
    text(parts[16535], "Hold Space or press and hold the talk button to speak.", 422)
    parts[15775]["interactions"] = deepcopy(node(11289)["interactions"])
    parts[16518]["interactions"] = deepcopy(node(11287)["interactions"])
    # The expanded frame shows the lower portion of the scrollable audio page.
    if expanded:
        for k in (16520, 16521, 16524, 16525, 16528, 16529):
            parts[k]["visible"] = False
        for k in (16532, 16537, 16538, 16539, 16540):
            parts[k]["transform"][5] -= 207
    y = 324 if expanded else 522
    at(clone(16537, parts[16518]), 242, y-2)
    parts["summary"] = caption(parts[16518], 7952,
                               ("⌄" if expanded else "›") + "   Keyboard shortcuts", 242, y+4, 420)
    if expanded:
        caption(parts[16518], 7951, "While Sideband is focused, outside text fields and dialogs.", 242, y+32, 454)
        for j, (action, key) in enumerate([("Mute", "M"), ("Deafen", "Alt+D"),
                                           ("Previous channel", "Up"), ("Next channel", "Down")]):
            offset = y + 67 + 34*j
            caption(parts[16518], 7952, action, 242, offset, 202)
            caption(parts[16518], 7951, "Ctrl/Cmd+Shift+"+key, 478, offset, 216)
    return parts


closed, opened = shortcuts(False, 40), shortcuts(True, 800)
for current, target in ((closed, opened), (opened, closed)):
    link(current["summary"], target[16518])
    current["summary"]["interactions"][0]["actions"][0]["type"] = "swapOverlay"
for pages in (desktop, compact, voice_desktop, voice_compact):
    for (_, seat), parts in pages.items():
        if seat:
            control = parts[44412 if 44412 in parts else 44178]
            link(control, closed[16518])
            control["interactions"][0]["actions"][0].update(
                type="openOverlay", position="center", close_on_outside=True,
                background=dict(r=0, g=0, b=0, a=.4))
flow(watch_source[44011], "Choose Audio in the dock, then expand Keyboard shortcuts. Close settings to return to the same room.")

def promote():
    # Keep the earlier designs and their review threads, without presenting
    # obsolete entry points in the active walkthroughs.
    chat = node(1)
    for key in (28179, 43677, 44425):
        node(key)["name"] = "Archive · " + node(key)["name"]
    retired = {*node(28179)["children"], *node(43677)["children"]}
    chat["flows"] = [f for f in chat["flows"] if f["start"] not in retired]
    chat["flows"][:0] = draft["flows"]
    for key in draft["children"]:
        group = node(key)
        title, label = group["name"][2:].split(" · ", 1)
        page = next(node(p) for p in doc["pages"] if node(p)["name"] == title)
        bottom = max(node(i)["transform"][5] + node(i)["height"] for i in page["children"])
        at(group, -40, bottom + 120)
        group.update(parent=page["id"], name=label)
        page["children"].append(key)
    draft["children"] = []
    doc["pages"].remove(draft["id"])
    doc["current_page"] = chat["id"]
    remove(draft["id"])

    # The #102 walkthrough used a temporary return-to-preview action.
    for key in node(1)["children"]:
        if node(key)["name"] == "Watching screen shares · #102":
            for frame in node(key)["children"][:2]:
                for child in node(frame)["children"]:
                    header = node(child)
                    if header["name"] == "Room header":
                        for entry in header["children"][:]:
                            if node(entry)["name"] == "Voice room":
                                header["children"].remove(entry)
                                remove(entry)
    link(node(8677), desktop["Welcome",None]["frame"])
    text(node(8679), "Chat and voice → Welcome · desktop")
    for control in (8295, 8324, 18049, 28292):
        link(node(control), compact["Welcome",None]["frame"])
    for control in (255, 360, 491, 602, 8515, 10047, 10127, 11019, 17549, 17663, 17771, 2716, 2757, 2798, 2943):
        link(node(control), desktop[green,green]["frame"])
    for control in (10428, 10534, 12799):
        link(node(control), desktop[green,None]["frame"])
    for control in (10666, 10772):
        link(node(control), compact[back,None]["frame"])
    link(node(12455), desktop[green,green]["frame"])
    link(node(12732), desktop[green,None]["frame"])
    for control in (2610, 2649, 2842, 2931):
        link(node(control), compact[green,green]["frame"])
    link(node(10316), compact[back,back]["frame"])
    for control in (28885, 28999, 29113):
        link(node(control), desktop[green,None]["frame"])
    for key, value in {
        1870: "Join voice or open chat",
        1871: "The room name joins voice and opens chat.",
        1872: "The chat bubble opens messages without changing audio. Show participants and the microphone mode in Channels.",
        1874: "Try both actions with the keyboard. Leave voice keeps the current page open.",
        1879: "Open Welcome on every fresh connection.",
        1880: "Show the server identity and how to use Channels. Keep conversations unselected and audio off. Use the same entry on voice-only servers.",
        1909: "Channels",
        1910: "The room name joins and opens its chat. Use the bubble to browse without switching calls.",
        1913: "Show Joining… and prevent duplicate joins. Keep messages visible while connecting.",
        10802: "Expand the destination category and focus the new conversation. Creating a voice room preserves the current call and microphone state.",
        3018: "Welcome leaves conversations unselected. The room name joins audio. Its chat bubble opens messages only. Leaving keeps the current page open.",
        3024: "Start at Join your first server. Fill each field and connect. Choose a chat or join Green Room from Welcome. Alternate starts cover trust, offline recovery and registration.",
        12978: "The locked room appears in Channels. Its name joins audio and opens chat. The chat bubble opens messages without joining.",
        17863: "Visit another room’s chat",
        17864: node(17864)["characters"].replace("enter a voice-room preview", "open another room’s chat"),
    }.items():
        text(node(key), value)


promote()

output = BytesIO()
with zipfile.ZipFile(output, "w") as archive:
    for entry, raw in entries:
        if entry.filename == "document.json":
            raw = json.dumps(doc, ensure_ascii=False, separators=(",", ":")).encode()
        archive.writestr(entry, raw)
with zipfile.ZipFile(output) as result:
    assert result.testzip() is None
WORKSPACE.write_bytes(output.getvalue())
