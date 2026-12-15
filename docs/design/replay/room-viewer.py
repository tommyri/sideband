"""Replay the in-room viewer in the shared FigCraft workspace."""
from copy import deepcopy
from io import BytesIO
import json
from pathlib import Path
from typing import NamedTuple
import zipfile

from display_settings import rgb
from welcome_art import cover, path

TITLE = "Drafts · In-room viewer (#104)"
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


assert not any(node(key)["name"] == "In-room viewer · #104"
               for key in node(1)["children"]), "Already promoted"
for page in doc["pages"][:]:
    if node(page)["name"] == TITLE:
        assert all(node(s)["name"].endswith(" · #104") for s in node(page)["children"])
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


def button(parent, title, x, y, width, target=None):
    obj = at(clone(43895, parent), x, y)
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
    group.update(name=f"→ {title} · #104", width=w, height=h)
    return group


def solid(obj, hex_color):
    obj.pop("bound", None)
    obj["fills"] = [dict(type="solid", color=rgb(hex_color), visible=True, opacity=1, blend="normal")]


def center(parent, title, y, width, source=38868, token="Secondary"):
    obj = label(parent, title, 0, y, width, source, token)
    obj.update(align_h="center", auto_resize="height")
    return obj


def glyph(parent, title, x, action, y=4, *, focus=False):
    lines = {
        "Fullscreen": [[(7,2),(2,2),(2,7)],[(13,2),(18,2),(18,7)],
                       [(2,13),(2,18),(7,18)],[(13,18),(18,18),(18,13)]],
        "Exit fullscreen": [[(2,7),(7,7),(7,2)],[(18,7),(13,7),(13,2)],
                            [(2,13),(7,13),(7,18)],[(13,18),(13,13),(18,13)]],
        "Pop out": [[(8,4),(3,4),(3,17),(16,17),(16,12)],[(9,11),(18,2)],[(11,2),(18,2),(18,9)]],
        "Stop watching": [[(4,4),(16,16)],[(16,4),(4,16)]],
        "Focus": [[(2,2),(18,2),(18,18),(2,18),(2,2)],[(7,7),(13,7),(13,13),(7,13),(7,7)]],
        "Grid": [[(x,y),(x+6,y),(x+6,y+6),(x,y+6),(x,y)] for x in (2,12) for y in (2,12)],
        "Return to room": [[(9,3),(2,10),(9,17)],[(2,10),(18,10)]],
    }[title]
    cell = link(box(parent, title, x, y, 34, 34, "Hover" if focus else "Panel",
                    edge="Focus" if focus else None), action)
    icon = path(clone, at, cell, title, lines, outline=True)
    at(icon, (34-icon["width"])/2, (34-icon["height"])/2)
    paint(icon, "Alert" if title == "Stop watching" else "Ink", "stroke")
    icon["stroke"]["weight"] = 1.6


def image(parent, x, y, width, height, who):
    area = box(parent, "Native video · "+who, x, y, width, height, radius=0)
    solid(area, "070a0e")
    w = min(width, height*16/9)
    h = w*9/16
    video = box(area, "Sample video · "+who, (width-w)/2, (height-h)/2, w, h, radius=0)
    if who == "Mina":
        # Crop the editable Night Shift scene to a 16:9 picture.
        full = h*920/232
        cover(clone, at, video, full)
        at(node(video["children"][0]), -(full-w)*.62, 0)
    else:
        solid(video, "202636")
        def marks(name, color, rectangles):
            shapes = [[(a*w,b*h),((a+c)*w,b*h),((a+c)*w,(b+d)*h),(a*w,(b+d)*h)]
                      for a,b,c,d in rectangles]
            solid(path(clone, at, video, name, shapes), color)
        marks("Console","334156",[(0,0,1,.1),(0,.11,.16,.89)])
        marks("Playback","121724",[(.4,.015,.2,.07)])
        marks("Timecode","90c3cf",[(.42+.016*i,.04,.009,.025) for i in range(10)])
        for i, color in enumerate(["8dc7d9","9dd3bc","bba3dc","e19b8c","e1ba86"]):
            y=.14+.17*i
            marks("Tracks",color,[(.028,y+.032,.073,.021),(.028,y+.077,.047,.014)]+[
                (.18+j*.27,y,.26,.14) for j in range(3) if (i+j)%5!=3])
            marks("Waveform","394357",[(.189+j*.27+k*.008,y+.07-.004*n,.004,.008*n)
                for j in range(3) if (i+j)%5!=3
                for k in range(30) for n in [1+(k*k+3*j+i*7)%15]])
        marks("Playhead","fff3da",[(.51,.1,.003,.9)])


def tab(parent, name, x, active, dest):
    cell = link(box(parent, name, x, 5, 77, 32, "Voice tint" if active else "Raised", radius=7), dest)
    center(cell, name, 6, 77, 8206, "Mint" if active else "Secondary")


def player(parent, x, y, width, height, who, mode, *, small=False):
    tile = box(parent, who+"’s screen", x, y, width, height, "Panel", edge="Edge", radius=10)
    grid = mode == "grid"
    focus = mode == "focus"
    full = mode == "full"
    def size_key(key):
        return "compact-" + key if small else key

    stop = "stopped" if who == "Mina" else "stopped-owen"
    if grid or focus:
        stop = "single" if who == "Owen" else "owen"
    if focus:
        tab(tile, "Mina", 8, who=="Mina", size_key("focus"))
        tab(tile, "Owen", 91, who=="Owen", size_key("other"))
    else:
        box(tile, "Streaming", 15, 17, 8, 8, "Mint", radius=4)
        label(tile, who+"’s screen", 33, 11, 135, 8206)
    if grid or focus:
        glyph(tile, "Focus" if grid else "Grid", width-158,
              size_key("grid" if focus else ("focus" if who=="Mina" else "other")), focus=small and grid and who=="Mina")
    glyph(tile, "Exit fullscreen" if full else "Fullscreen",width-120,
          "back" if full else ("fullscreen" if who=="Mina" else "full-owen"))
    glyph(tile, "Pop out",width-82,"pop" if who=="Mina" else "pop-owen")
    glyph(tile, "Stop watching",width-44,size_key(stop))
    if mode == "reconnecting":
        box(tile,"Waiting for picture",1,42,width-2,height-43,"Rail",radius=0)
        center(tile,"Reconnecting to "+who+"’s screen…",height/2,width,8206)
        link(tile,"single")
    else:
        image(tile,1,42,width-2,height-43,who)


class Mini(NamedTuple):
    who: str
    small: bool = False
    corner: bool = False
    menu: bool = False
    only: bool = False


def mini(frame, state):
    who, small, corner, menu, only = state
    # A walkthrough state includes the viewport, selected share, corner and
    # number of watched tracks. Moving the player must never start a share.
    def destination(person=who, *, moved=corner, choose=False, single=only):
        return Mini(person, small, moved, choose, single)

    other = "Owen" if who == "Mina" else "Mina"
    w = 288 if small else 368
    h = 42+w*9/16
    x = (20 if small else 324) if corner else frame["width"]-w-20
    y = (80 if small else 100) if corner else (424 if small else 711)-h
    tile = box(frame, "Mini player", x, y, w, h, "Panel",edge="Edge",radius=12)
    handle = link(box(tile,"Move mini player",2,3,32,36,"Panel"),destination(moved=not corner))
    for i in range(2):
        for j in range(3):
            box(handle,"Grip",11+i*6,10+j*6,3,3,"Secondary",radius=1.5)
    if only:
        label(tile,who+"’s screen",38,11,114,8206)
    else:
        selector = link(box(tile, "Choose share",34,5,96,32,"Raised"), destination(choose=not menu))
        label(selector,who,10,6,62,8206)
        paint(path(clone,at,selector,"Switch", [[(70,14),(75,19),(80,14)]], outline=True),"Ink","stroke")
    target = ("single" if who == "Mina" else "owen") if only else ("focus" if who == "Mina" else "other")
    if small:
        glyph(tile,"Return to room",w-119,"compact-" + target)
    else:
        action = link(box(tile,"Return to room",w-213,5,130,32,"Voice tint"), target)
        center(action,"Return to room",6,130,8206,"Mint")
    glyph(tile,"Pop out",w-80,"pop" if who=="Mina" else "pop-owen")
    glyph(tile,"Stop watching",w-43,("closed", small) if only else destination(other, single=True))
    image(tile,1,42,w-2,h-43,who)
    if menu:
        popup = box(frame,"Watched shares",x+34,y+h+4 if corner else y-96,224,92,"Panel",edge="Edge")
        for j,person in enumerate(["Mina","Owen"]):
            row = link(box(popup,person,6,6+40*j,212,38,"Voice tint" if person==who else "Panel"),
                       destination(person))
            label(row,person+"’s screen",12,9,128,8206)
            label(row,"Playing" if person==who else "Paused",146,9,60,token="Mint" if person==who else "Secondary")


def row(member, who, watched, dest):
    original = 47069 if watched else 46773
    owner = node(member["parent"])
    obj = at(clone(original,owner),*member["transform"][4:])
    owner["children"].remove(member["id"])
    remove(member["id"])
    if who=="Owen":
        avatar = node(obj["children"][0])
        paint(avatar,"Avatar lilac")
        text(node(avatar["children"][0]),"OW",22)
        text(node(obj["children"][1]),"Owen",54)
    text(node(obj["children"][2]),"@"+who.lower(),58)
    obj["name"]="Member · "+who
    for i in [-2,-1]:
        link(node(obj["children"][i]),dest)


def notice(parent, message, action=None):
    if parent["width"] == 760:
        bar = box(parent, "Share status", 24, 370, 712, 54, "Panel", edge="Edge")
        label(bar, message, 16, 17, 600, 8206)
        return
    y = 632 if action else 660
    bar = box(parent, "Share status", 364,y,1016,54,"Panel",edge="Edge")
    label(bar,message,16,17,720,8206)
    if action:
        button(bar,"Return to room",856,9,148,action)


def room(group, key, name, x, y, mode, *, small=False):
    closed = mode == "closed"
    browse = isinstance(key, Mini) or closed
    original = (50650 if small else 48680) if browse else (50074 if small else 47487)
    active = mode in ("single","owen","focus","other","grid","reconnecting")
    skip = ([50090,50091,50092,50093,50107,50111,50112] if small else
            [*range(47509,47529),47543,47547,47548]) if active else []
    parts={}
    frame = frames[key] = at(clone(original, group,parts=parts,skip=skip),x,y)
    frame["name"]=name
    if not small:
        mina, owen, room_id = (48859,48865,48852) if browse else (48091,48097,48084)
        both = mode in ("grid","focus","other","mini")
        if mode!="ended":
            row(parts[mina],"Mina", both or mode in ("single","reconnecting","detached","solo"),
                "focus" if both else "pop" if mode=="detached" else "grid" if mode in ("owen","last") else "single")
        row(parts[owen],"Owen",both or mode in ("owen","last"),"other" if both else "grid" if mode in ("single","solo") else "owen")
        if browse:
            link(parts[room_id], {"solo":"single", "last":"owen", "closed":"start"}.get(mode, "grid"))
        elif mode in ("single","owen","focus","other","grid"):
            selected = "Mina" if mode in ("single","focus") else "Owen"
            link(parts[48080], Mini(selected, only=mode in ("single","owen")))
    if browse:
        if small:
            text(parts[50682],"The notes are in the shared folder.",365)
        if closed:
            notice(frame, "You stopped watching.")
        else:
            mini(frame, key)
    elif active:
        if small:
            at(parts[50100],24,355)
        else:
            at(parts[47529],364,549)
            at(parts[47536],364,627)
        left,top,w,h=(18,80,724,250) if small else (332,96,1080,423)
        if mode=="grid":
            for i,who in enumerate(["Mina","Owen"]):
                player(frame,left+i*(w+12)/2,top,(w-12)/2,h,who,mode,small=small)
        else:
            player(frame,left,top,w,h,"Owen" if mode in ("owen","other") else "Mina",
                   "focus" if mode=="other" else mode,small=small)
    elif mode=="detached":
        notice(frame,"Mina’s screen is in a separate window.","single")
    elif mode in ("ended","stopped","stopped-owen"):
        owner = "Owen" if mode == "stopped-owen" else "Mina"
        message = "Mina stopped sharing." if mode == "ended" else f"You stopped watching {owner}’s screen."
        notice(frame, message)
    return frame


rooms = section("Chat and voice · In-room viewer",0,4600,5380)
for index,(key,title) in enumerate([
    ("start","Watch a share"),("single","One share"),("grid","Two shares"),
    ("focus","Focus Mina"),("other","Focus Owen"),("owen","Owen only"),
    ("reconnecting","Reconnecting"),("stopped","Stopped watching"),("ended","Share ended"),
    ("detached","In a separate window"),("stopped-owen","Stopped watching Owen"),
]):
    room(rooms,key,title+" · desktop",40+1520*(index%3),55+980*(index//3),key)
for index, (key, title) in enumerate([
    ("single", "One share"), ("grid", "Two shares"), ("focus", "Focus Mina"),
    ("other", "Focus Owen"), ("owen", "Owen only"), ("stopped", "Stopped watching"),
    ("stopped-owen", "Stopped watching Owen"),
]):
    room(rooms, "compact-"+key, title+" · compact", 40+840*(index%5), 3980+680*(index//5), key, small=True)

floating = section("Chat and voice · Mini player",5500,4600,6910)
for small in [False, True]:
    # Each corner has a second menu state so Playing follows the selected name.
    states = []
    for corner in [False, True]:
        for person in ["Mina", "Owen"]:
            for only, menu, title in [
                (False, False, "Browsing #general" if person == "Mina" else "Watching Owen"),
                (False, True, "Choose share" if person == "Mina" else "Choose share from Owen"),
                (True, False, person+" only"),
            ]:
                mode = ("solo" if person == "Mina" else "last") if only else "mini"
                key = Mini(person, small, corner, menu, only)
                states.append((key, mode, title + (" · Top left" if corner else "")))
    states.append((("closed", small), "closed", "Stopped watching"))
    for i, (key, mode, title) in enumerate(states):
        if small:
            x, y = 40+840*(i%5), 4870+680*(i//5)
            title += " · compact"
        else:
            x, y = 40+1520*(i%3), 55+960*(i//3)
        room(floating, key, "Mini player · "+title, x, y, mode, small=small)

outside = section("Chat and voice · Fullscreen and pop-out",12520,3160,1730)
for i,who in enumerate(["Mina","Owen"]):
    key = "fullscreen" if not i else "full-owen"
    frame = frames[key] = box(outside,"Fullscreen · "+who,44+1520*i,58,1440,900,"Canvas")
    player(frame,0,0,1440,900,who,"full")
    frame = frames["pop" if not i else "pop-owen"] = box(outside,"Pop out · "+who,44+1060*i,1030,960,600,"Panel")
    label(frame,who+"’s screen",16,14,290,8206)
    button(frame,"Return to room",716,4,154,"single" if not i else "owen")
    glyph(frame,"Fullscreen",878,"fullscreen" if not i else "full-owen")
    glyph(frame,"Stop watching",920,"stopped" if not i else "stopped-owen")
    image(frame,0,46,960,554,who)

for key,desc in [
    ("start","Choose Watch beside Mina, then Owen. Focus a share, go fullscreen, or open #general."),
    (Mini("Mina"),"Open the name to switch pictures. Select the grip to try a different corner."),
    ("compact-single","Watch in the smaller room layout."),
    ("compact-grid","Keyboard focus on the first share in the compact grid."),
    (Mini("Mina", small=True),"A mini player above the compact composer."),
    ("reconnecting","The video area while frames are missing."),
    ("ended","When the sender stops, release their picture and announce the change."),
    ("detached","Return the picture from a pop-out without starting another subscription."),
]:
    flow(key,desc)

rules = section("Interaction plan · In-room viewer",14360,1860,650)
board(rules,48,56,"Watching in a room",[
    ("Watch and Watching", "Watch in Channels or Members opens that voice room’s chat and the player. Never join voice automatically. Watching locates the existing player or brings its pop-out forward. Keep the chat draft."),
    ("Layout and focus", "One share fills the stage. Several shares use a grid. Focus enlarges one and shows the others by name. Grid restores the tiles. Fullscreen shows only the chosen picture and controls. Escape exits and restores focus."),
    ("Pop out and return", "Pop out moves the same playback session to a separate window. Return to room moves it back. Closing a pop-out or Stop watching ends only that share. Keep the audio clock and statistics across moves."),
    ("Video and controls", "Keep named keyboard controls outside the native picture. Hide or clip it before a menu, dialog or toast can overlap. When frames stall, clear stale pixels and announce reconnection. Show errors in place and allow retry."),
])
board(rules,954,56,"Browsing with a mini player",[
    ("Away from the room", "On another conversation show the focused or most recently watched share above the composer. Keep pop-outs independent. Pause delivery for other hidden shares. Never open a new window automatically."),
    ("Move and switch", "Drag the grip to any corner of the conversation. Focus the grip and use the arrow keys to move it by keyboard. Stay clear of the header, composer and voice dock. Select a name to resume a different watched share."),
    ("Return or stop", "Return to room opens the original chat with the selected share in focus. Pop out moves only that share. Stop watching reveals the next eligible share, or removes the mini player when none remain."),
    ("When access changes", "On share end, leaving, disconnect or lost access, remove affected pictures, stop delivery and announce why. Restore a sensible focus target. Dismissing an overlay must never restore a revoked picture."),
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


# Approved 15 December 2026. Retain the original #102 row specimens.
for section_obj, page in ((rooms, node(1)), (floating, node(1)), (outside, node(1)), (rules, node(1849))):
    bottom = max(node(k)["transform"][5] + node(k)["height"] for k in page["children"])
    at(section_obj, 0, bottom + 120)
    section_obj.update(parent=page["id"], name=section_obj["name"].split(" · ", 1)[1])
    page["children"].append(section_obj["id"])
node(1)["flows"].extend(draft["flows"])
doc["pages"].remove(draft["id"])
del nodes[str(draft["id"])]
doc["current_page"] = 1
node(46603)["name"] = "Archive · Watching · Channels · separate window"
for key in (46599, 46601, 46834, 46836):
    node(key)["interactions"][0]["actions"][0]["dest"] = frames["single"]["id"]
for entry in node(1)["flows"]:
    if entry["start"] == 46441:
        entry["description"] = "Watch in Channels or Members opens the share above room chat. Watching locates the player or brings a pop-out forward."
text(node(47348), "Watching returns to the room or raises a pop-out. Stop watching or close the pop-out to stop one share. When sharing ends, remove the badge and action.", 776)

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
print(f"Approved #104 · {len(frames)} screens, {len(links)} links, {len(draft['flows'])} flows")
