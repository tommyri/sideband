"""Replay multi-stream focus in the shared FigCraft workspace."""
from copy import deepcopy
from io import BytesIO
import json
from pathlib import Path
import zipfile

from display_settings import LIGHT, rgb
from welcome_art import path

TITLE = "Drafts · Watching together (#200)"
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
assert not any(n.get("name") == "Watching together · #200" for n in nodes.values())
for page in doc["pages"][:]:
    if node(page)["name"] == TITLE:
        assert page == doc["pages"][-1], "Replay against the approved base"
        assert all(node(s)["name"].endswith(" · #200") for s in node(page)["children"])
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
    group.update(name=f"→ {title} · #200", width=w, height=h)
    return group


def light(item):
    if item["name"].startswith("Native video"):
        return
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


def children(item):
    return [node(key) for key in item.get("children", [])]


def walk(item):
    yield item
    for part in children(item):
        yield from walk(part)


def find(parent, title):
    return next(part for part in walk(parent) if part["name"] == title)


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


PEOPLE = ("Mina", "Owen", "Jules")
ROOM = "Chat and voice · Watching together"
MIX = "Chat and voice · Mixing shares"
QUALITY = "Chat and voice · Quality by size"
MOVES = "Chat and voice · Moving between players"


def solid(obj, code):
    obj.pop("bound", None)
    obj["fills"] = [dict(type="solid", color=rgb(code), visible=True, opacity=1, blend="normal")]


def scale(item, ratio):
    for attr in ("width", "height"):
        item[attr] *= ratio
    pos = item.get("transform")
    if pos:
        at(item, pos[4]*ratio, pos[5]*ratio)
    for v in item.get("network", {}).get("vertices", []):
        v["x"] *= ratio
        v["y"] *= ratio
    for child in children(item):
        scale(child, ratio)


def race(parent, width):
    """A third, original 16:9 sample. All geometry stays editable."""
    def layer(title, color, *loops):
        points = [[(x*width/320, y*width/320) for x, y in loop] for loop in loops]
        solid(path(clone, at, parent, title, points), color)

    def rect(x, y, w, h):
        return [(x,y), (x+w,y), (x+w,y+h), (x,y+h)]

    solid(parent, "83cbd5")
    layer("Haze", "bce5dc", rect(0, 48, 320, 50))
    layer("Clouds", "fff3d6", [(64,34),(99,32),(113,29),(160,34)], [(212,20),(241,14),(320,17),(320,20)])
    layer("Alpine pass", "638da5", [(0,10),(65,62),(109,17),(121,27),(129,24),(192,76),
          (249,31),(275,51),(320,6),(320,98),(0,98)])
    layer("Snow", "fff7db", [(89,38),(109,17),(121,27),(129,24),(160,50),(125,33),(130,45),(106,27)],
          [(229,47),(249,31),(275,51),(252,41),(246,45),(245,38)])
    layer("Foothills", "397785", [(0,6),(46,38),(99,60),(117,57),(176,85),(232,61),(276,56),(320,26),(320,102),(0,102)])
    layer("Forest", "195363", [(0,35),(32,48),(52,73),(160,88),(248,72),(320,40),(320,103),(0,103)],
          *[[(x-8,89),(x,30+(x*31)%45),(x+8,89)] for x in [2,12,17,31,38,54,68,258,275,284,299,311,317]])
    layer("Grass", "87ab62", rect(0,87,320,93))
    layer("Verge", "e4cc83", [(0,118),(137,90),(0,165)], [(320,105),(210,90),(320,132)])
    layer("Turn", "445165", [(0,164),(106,102),(173,87),(208,87),(202,95),(320,136),(320,180),(0,180)])
    layer("Asphalt", "323e55", [(0,180),(0,167),(137,102),(61,180)],[(320,180),(320,138),(202,99),(310,180)])
    layer("Road paint", "fff3d6", [(0,152),(114,99),(0,169)], [(320,130),(208,96),(320,140)],
          [(169,106),(181,95),(183,95),(174,106)],[(148,126),(160,112),(165,112),(156,126)])
    layer("Curbs", "f66a53", [(0,153),(27,140),(33,146),(0,165)],[(53,128),(71,119),(78,119),(61,129)],
          [(260,112),(289,120),(289,128),(260,117)])
    layer("Signs", "ffca62", rect(39,67,23,17),rect(76,76,13,10),rect(101,80,9,7))
    layer("Bends", "23344d", *[[(x,y),(x+7*s,y),(x+14*s,y+7*s),(x+7*s,y+14*s),(x,y+14*s),(x+7*s,y+7*s)]
           for x,y,s in [(44,68,1),(79,77,.58),(103,80,.42)]])
    layer("Shadow", "182437", [(89,156),(151,138),(210,145),(233,162),(110,165)])
    layer("Wheels", "152336", rect(119,132,15,28),rect(187,132,15,28))
    layer("Body", "e84540", [(116,129),(130,119),(138,104),(178,104),(193,118),(205,129),(202,151),(119,151)])
    layer("Paint", "ff8054", [(116,129),(130,119),(193,118),(205,129)], rect(138,104,40,3))
    layer("Windshield", "25364a", [(133,119),(140,107),(176,107),(186,119)],rect(122,132,78,10))
    layer("Reflections", "6491a2", [(139,116),(143,108),(174,108),(177,111)])
    layer("Spoiler", "1b2536", rect(117,119,88,4),rect(129,123,4,7),rect(186,123,4,7),rect(121,148,80,6))
    layer("Tail lights", "ffb770", rect(124,134,17,5),rect(181,134,17,5))
    layer("Plate", "f8e6c0",rect(154,141,14,5))
    layer("Speed marks", "c6eeee",[(10,118),(38,111),(26,116)],[(283,99),(320,101),(320,103)])
    layer("Lap progress", "244053", rect(12,11,80,4))
    layer("Lap two", "ffde88",rect(12,11,52,4))


def video(parent, who, width, height, target=None, *, paused=False, overlay=False):
    holder = at(clone(119446, parent, empty=True), 1, 42)
    holder.update(name="Native video · "+who, width=width-2, height=height-43)
    w, h = holder["width"], holder["height"]
    if paused:
        holder["name"] = "Privacy slate"
        for i, dx in enumerate((-8, 3)):
            at(clone(140044+i, holder), w/2+dx, h/2-21)
        text(at(clone(140046, holder), 0, h/2+6), "Sharing paused", w)
    elif not overlay:
        vw = min(w, h*16/9)
        if who == "Jules":
            art = box(holder, "Sample video · Jules", 0, 0, vw, vw*9/16, radius=0)
            race(art, vw)
        else:
            art = clone(119447 if who == "Mina" else 119492, holder)
            scale(art, vw/art["width"])
        at(art, (w-vw)/2, (h-art["height"])/2)
    else:
        holder["name"] = "Picture hidden under menu"
    return link(holder, target)


def keyboard(item):
    paint(item, "Focus", "stroke")
    item["stroke"] = dict(weight=2, align="outside")


def switcher(parent, who, x, selected, target, key=False, width=77):
    tab = at(clone(70498 if selected else 70500, parent),x,5)
    tab["name"] = "Choose "+who
    tab["width"] = width
    text(children(tab)[0],who,width)
    if key:
        keyboard(tab)
    link(tab,target)


def strip_button(parent, x, open_strip, target):
    title = "Hide thumbnails" if open_strip else "Show thumbnails"
    btn = link(box(parent, title, x, 4, 34, 34, "Voice tint" if open_strip else "Panel"),target)
    icon = path(clone, at, btn, title,
                [[(0,0),(18,0),(18,16),(0,16),(0,0)],[(12,0),(12,16)],[(12,8),(18,8)]],outline=True)
    paint(at(icon,8,9),"Mint" if open_strip else "Ink","stroke")
    icon["stroke"]["weight"] = 1.5


def title(view, who, compact=False, case=""):
    parts = [case, view, who, shape(compact)]
    return " · ".join(p for p in parts if p)


def control(tile, source, pos, dest, name):
    button = at(clone(source, tile),pos,4)
    button["name"] = name
    return link(button,dest)


def shell(group, key, pos, compact, case):
    source, skip = (124194,(124258,124303)) if compact else (119292,(119435,119480))
    frame, parts = scene(group, source, key, *pos, skip=skip)
    text(parts[124216 if compact else 119327], "Jules is on the last lap. Watch the turn after the bridge.", 634)
    if compact:
        text(parts[124225],"Go Jules! You’ve got this.",508)
    else:
        text(parts[119320], "One more run. I can get it under two minutes.", 640)
        sidebar(parts[119338],case)
    return frame


def sidebar(side,case):
    text(find(side,"3"),"4",21)
    for name in ("Member · Alex Morgan","Backstage · voice and chat","Switching rooms disconnects you from Green Room."):
        find(side,name)["transform"][5] += 44
    row = at(clone(119395,side),14,376)
    row["name"] = "Member · Jules"
    text(find(row,"Owen"),"Jules",52)
    text(find(row,"@owen"),"@jules",58)
    paint(children(row)[0],"Avatar clay")
    text(find(row,"OW"),"JU",22)
    if case == "Paused":
        roster(side,"Mina")
    if case=="Stopped":
        member=find(side,"Member · Mina")
        find(member,"Watching")["visible"]=False
        clone(120346,member)
    if case == "Ended":
        for item in children(find(side,"Member · Mina")):
            if item["name"] in ("LIVE","Watching"):
                item["visible"] = False
        at(find(side,"@mina"),48,24)


def quality_button(tile,x,width,choice,action):
    trigger = at(clone(104263,tile,skip=(104264,) if width==34 else ()),x,4)
    trigger["width"] = width
    at(children(trigger)[-1],12 if width==34 else width-21,15)
    if width!=34:
        text(children(trigger)[0],choice,width-30)
    return link(trigger,action)


def draw_room(group, pos, view, current, compact=False, case="", menu=None, entry=""):
    """One subscription per person. Occluded video and a hidden share are distinct."""
    key = title(menu or view,current,compact,case)
    frame = shell(group,key,pos,compact,case)
    if entry:
        flow(key,entry)
    grid = view.startswith("Grid")
    names = view in ("Names","Grid after names") or compact
    private = case=="Paused"
    mixed = case in ("Mix at 25%","Mix at 50%")
    keyboard_case = case=="Keyboard"
    pref = case if case in ("Prefer full quality","Data saver") else "Auto"
    manual_mute = case.startswith("Muted at")
    people = PEOPLE[1:] if case in ("Ended","Stopped") else PEOPLE
    regular = case in ("","Keyboard")
    demo = regular and current=="Mina" and view in ("Focus","Grid")
    def to(mode,who):
        keep = case if not keyboard_case else ""
        if case in ("Slow connection","One quality") or (pref!="Auto" and who!="Mina"):
            return None
        return title(mode,who,compact,keep)
    def focus(who):
        return to("Names" if names and not compact else "Focus",who)
    def grid_for(who):
        return to("Grid after names" if names and not compact else "Grid",who)
    x,y,w,h = (18,80,724,250) if compact else (332,96,1080,423)
    if not compact and regular:
        for person in people:
            link(find(find(frame,"Member · "+person),"Watching"),focus(person))
        if demo:
            link(find(find(frame,"Member · Mina"),"LIVE"),title("Grid","",False,"Ended"))
        if demo and not grid:
            link(find(frame,"Channel / general"),"Mini player · Mina · desktop")

    def tile(who,left,top,width,height,thumb=False):
        main = not grid and not thumb
        paused = private and who=="Mina"
        audible = not paused and not (manual_mute and who=="Owen") and (who==current or
                   (mixed and who=="Owen" and (grid or not names)))
        sound_open = menu=="Owen’s volume" and who=="Owen"
        small = not main and not (who=="Mina" and pref=="Prefer full quality")
        quality_open = menu=="Playback quality" and who=="Mina"
        reduced = small or (who=="Mina" and case in ("Data saver","Slow connection"))
        actual = "360p · 15 FPS" if reduced else "1080p · 30 FPS"
        pane = at(clone(119435,frame,empty=True),left,top)
        pane.update(width=width,height=height,name=("Thumbnail · " if thumb else "Player · ")+who)
        swap = grid_for(who) if main else focus(who)
        if main and names:
            for i,p in enumerate(people):
                switcher(pane,p,8+(68 if compact else 83)*i,who==p,focus(p) if who!=p else None,
                         keyboard_case and p=="Owen",62 if compact else 77)
        else:
            dot = clone(139969 if paused else 119436,pane)
            name = label(pane,who,33,11,72,119437)
            if thumb:
                link(name,swap)
            if who=="Mina" and current=="Mina" and (demo or private):
                link(dot, title(view,"Mina",compact,"" if private else "Paused"))
        if thumb and keyboard_case and who=="Owen":
            keyboard(pane)
        right = width-44
        if not thumb:
            can_move = demo and who=="Mina" and not compact and not grid
            control(pane,119444,right,
                    title("Grid","",compact,"Stopped") if demo and who=="Mina" else None,
                    "Stop watching "+who)
            control(pane,119442,right-38,"Pop out · Mina" if can_move else None,"Pop out "+who)
            control(pane,119440,right-76,"Fullscreen · Mina" if can_move else None,"Fullscreen "+who)
            control(pane,70502 if main else 119438,right-114,swap,"Grid" if main else "Focus "+who)
            right-=152
            if main and not compact:
                strip_button(pane,right,not names,to("Focus" if names else "Names",current))
                right-=38
        if not paused:
            sound_target = None
            if who=="Owen" and current=="Mina" and not names and not grid and (regular or mixed or manual_mute):
                sound_target = title("Owen’s volume","Mina",False,case if mixed or manual_mute else "")
            if who=="Owen" and current=="Mina" and grid and compact and (regular or mixed or manual_mute):
                sound_target = title("Owen’s volume","Mina",True,case if mixed or manual_mute else "")
            control(pane,119507 if audible else 119509,right,sound_target,"Volume · "+who)
            if thumb:
                label(pane,actual,101,12,110,47510,"Secondary")
            elif not (main and case=="One quality"):
                choice = pref if who=="Mina" else "Auto"
                size = 34 if width < 380 else 94 if choice=="Auto" else 118 if choice=="Data saver" else 166
                q_target = None
                if who=="Mina" and current=="Mina" and (regular or pref!="Auto") and view=="Grid":
                    q_target = title("Playback quality","Mina",compact,"" if regular else case)
                quality_button(pane,right-5-size,size,choice,q_target)
                right-=size+9
                if main:
                    rate = label(pane,actual,right-114,11,110,104266,"Secondary")
                    if demo or case=="Slow connection":
                        link(rate,title("Focus","Mina",compact,"" if case=="Slow connection" else "Slow connection"))
            else:
                label(pane,actual,right-116,11,110,104266,"Secondary")
        if grid and menu=="Owen’s volume":
            covered = who=="Owen"
        elif grid and menu=="Playback quality":
            covered = who!="Owen" or compact
        else:
            covered = sound_open or quality_open
        video(pane,who,width,height,None if menu else swap,paused=paused,overlay=covered)
        if main and case=="Slow connection":
            label(frame,"Slow connection · retrying full quality",left+10,top+height+2,420,38868,"Alert")
    if grid:
        ww, hh = (w-12)/2, (h-12)/2 if len(people)==3 else h
        for i,who in enumerate(people):
            tile(who,x+(ww+12)*(i%2),y+(hh+12)*(i//2),ww,hh)
    else:
        strip = not names and len(people)>1
        tile(current,x,y,w-286 if strip else w,h)
        if strip:
            for i,who in enumerate(p for p in people if p!=current):
                tile(who,x+w-274,y+217*i,274,206,True)
    if menu=="Owen’s volume":
        volume(frame,compact,case)
    if menu=="Playback quality":
        quality(frame,compact,pref)
    if keyboard_case:
        light(frame)
    return frame


def volume(frame, compact, case):
    muted = not case or case.startswith("Muted at")
    quiet = case.endswith("25%")
    base = "Grid" if compact else "Focus"
    def panel(state):
        return title("Owen’s volume","Mina",compact,state)
    pop = at(clone(119731 if muted else 120189,frame),414 if compact else 1138,126 if compact else 142)
    header,close,_,toggle,_,amount,slider,*rest = children(pop)
    close["name"] = "Close volume"
    link(close, title(base,"Mina",compact,case))
    link(toggle, panel(("Mix at " if muted else "Muted at ")+("25%" if quiet else "50%")))
    if not muted:
        link(slider,panel("Mix at 50%" if quiet else "Mix at 25%"))
    # Keep the menu within the strip so the focused native picture stays visible.
    if not compact:
        pop["width"]=274
        at(close,232,4)
        at(amount,202,66)
        at(children(pop)[4],135,66)
        slider["width"]=246
        for item in children(pop):
            if item["name"]=="Divider":
                item["width"]=242
        at(rest[2],212,148)
        rest[1].update(width=185,height=38)
        at(rest[1],16,140)
        at(rest[-1],16,182)
        pop["height"]=211
    reach = 276 if compact else 230
    level = reach*(0.25 if quiet else 0.5)
    children(slider)[0]["width"]=reach
    children(slider)[1]["width"]=level
    at(children(slider)[2],level,8)
    text(amount,"25%" if quiet else "50%",65)
    text(rest[-1], "Unmute to hear Owen alongside Mina." if muted else "Owen stays audible while visible.",reach+12)


def quality(frame, compact, pref):
    source={"Auto":104268,"Data saver":104476,"Prefer full quality":104841}[pref]
    if pref!="Auto":
        source=next(i["id"] for i in children(node(source)) if i["name"]=="Playback quality")
    pop = at(clone(source,frame),16 if compact else 459,126 if compact else 142)
    _,close,received,_,auto,saver,prefer,_,note = children(pop)
    close["name"]="Close quality"
    def dest(choice):
        return title("Grid","Mina",compact,choice if choice!="Auto" else "")
    link(close,dest(pref))
    for item,choice in zip([auto,saver,prefer],["Auto","Data saver","Prefer full quality"]):
        link(item,dest(choice))
    detail={"Auto":"360p · 15 FPS for this tile size","Data saver":"360p · 15 FPS with Data saver",
            "Prefer full quality":"1080p · 30 FPS"}[pref]
    text(received,"Receiving "+detail,365)
    text(children(auto)[-1],"Adjust to picture size and connection speed.",344)
    text(children(prefer)[-1],"Try 1080p · 30 FPS first, even in small tiles.",344)


def rooms(category, y, variants):
    desktop, compact = variants
    offset = (len(desktop)+3)//4*978
    height = offset + (len(compact)+3)//4*670 + 48
    group = section(category,y,6104,height)
    for is_small,states in enumerate(variants):
        for i,state in enumerate(states):
            view,person,case,menu,description=state
            draw_room(group,position(i,is_small,offset),view,person,is_small,case,menu,description)
    return y+height+120,group


def states(category,compact):
    modes = ["Grid","Focus"] if compact else ["Grid","Focus","Names","Grid after names"]
    def all_views(case,people=PEOPLE):
        for mode in modes:
            for who in people:
                yield mode,who,case,None,""
    if category==ROOM:
        for mode,person,case,menu,_ in all_views(""):
            description = ""
            if person=="Mina" and mode=="Grid":
                description = "Focus a share, switch by name or thumbnail and return to Grid. Select a picture to simulate a double-click."
            yield mode,person,case,menu,description
        yield "Focus","Mina","Keyboard",None,"Owen has keyboard focus. Activate to switch."
    elif category==MIX:
        for case in ("","Mix at 50%","Mix at 25%","Muted at 25%","Muted at 50%"):
            yield "Grid" if compact else "Focus","Mina",case,"Owen’s volume","Unmute, adjust the slider and close." if not case else ""
            if case:
                yield from all_views(case)
    elif category==QUALITY:
        for case in ("","Data saver","Prefer full quality"):
            yield "Grid","Mina",case,"Playback quality","Compare Auto with a manual preference." if not case else ""
            if case:
                yield from all_views(case,("Mina",))
        yield "Focus","Mina","Slow connection",None,"Select the resolution to simulate recovery."
        yield "Focus","Mina","One quality",None,"Mina offers one level. No quality menu is available for this picture."
    else:
        yield from all_views("Paused")
        for case in ("Ended","Stopped"):
            yield "Grid","",case,None,"Mina ends her share. Choose another picture." if case=="Ended" and compact else ""
            yield from all_views(case,PEOPLE[1:])


y=0
for category in (ROOM,MIX,QUALITY,MOVES):
    y,group=rooms(category,y,[list(states(category,c)) for c in (False,True)])

# Return to the same watch session after moving the player.
y-=120
extra=group["height"]+20
group["height"]+=1000
dest=title("Focus","Mina")
mini,parts=scene(group,120208,"Mini player · Mina · desktop",44,extra)
sidebar(parts[120280],"")
parts[120346]["visible"]=False
clone(119404,parts[120337])
text(parts[120385],"Mina ▾",72)
link(parts[120386],dest)
link(parts[120296],dest)
link(parts[120388],"Pop out · Mina")
full,parts=scene(group,121126,"Fullscreen · Mina",1564,extra)
link(parts[121130],dest)
link(parts[121132],"Pop out · Mina")
pop,parts=scene(group,121350,"Pop out · Mina",3084,extra)
link(parts[121352],dest)
link(parts[121354],"Fullscreen · Mina")

rules=section("Interaction plan · Watching together",y+1120,3672,646)
board(rules,44,56,"Switch focus",[
    ("Three friends in Grid","Focus enlarges a share. Double-click a picture to switch between Grid and Focus. The buttons do the same thing. Grid keeps the most recent selection. Changing focus never opens a second copy of a share."),
    ("On desktop","Choose a thumbnail to focus it. Scroll the strip if there are more shares. Hide thumbnails switches to names. Pause delivery for hidden pictures. Show thumbnails brings them back. Remember that choice while watching."),
    ("Compact and keyboard","Use names at compact sizes. Keep the selected name visible if the list scrolls. Tab to a control and press Enter or Space. Restore keyboard focus after switching. Keep chat, the composer and the dock reachable."),
    ("Try it","Start at Grid · Mina. Choose Jules, Owen and Mina. Use the side panel icon to hide or show thumbnails. Return to Grid. Select a main picture once to simulate double-clicking it in the app."),
])
board(rules,940,56,"Choose what to hear",[
    ("One share by default","The first share with sound starts at 50%. Selecting a picture moves automatic sound to it. Grid keeps the last choice. A silent, paused or ended share never turns on another person’s sound."),
    ("Respect the listener","Remember manual mute, volume and Lower sound during conversation separately for each person. An explicit unmute lets that person play alongside the focused share while visible. Deafen silences the entire mix."),
    ("One output per share","Stop hidden delivery and discard queued sound. Keep preferences for the next visible frame. Moving to a pop-out keeps the mix independent. A menu covering a picture keeps sound playing."),
    ("Try it","In Owen’s volume, choose Unmute. Select 25% and close. Focus Jules. Owen stays audible in the strip. Hide it to silence Owen. Show it to restore his mix. Compact Focus plays only the visible share."),
])
board(rules,1836,56,"Choose the right picture",[
    ("Auto","Prioritize the main picture. For a thumbnail or small grid tile, request the lower version if it fits the physical picture. Use the actual received resolution and FPS. Keep the existing connection recovery behavior."),
    ("A deliberate reduction","Open the quality menu in a small grid tile. Explain when the tile size accounts for a lower level. Only show a slow connection warning when delivery is constrained by the connection."),
    ("Keep manual choices","Prefer full quality tries the larger version even in small tiles. Data saver retains the lower version in Focus. Respect both after moving. With one version, omit the selector. Avoid repeated requests while resizing."),
    ("Try it","Choose Data saver on Mina in Grid and focus her share. Compare with Prefer full quality. In the regular Focus · Mina example select the resolution to simulate a slowdown and recovery."),
])
board(rules,2732,56,"Move or pause a share",[
    ("Fullscreen and browsing","Fullscreen and the mini player show one picture. Pause hidden room deliveries. Leave independent pop-outs alone. Returning to the room restores the arrangement, volume and playback choices."),
    ("Keep private pictures private","Show Sharing paused everywhere, including in thumbnails. Clear audio and the last picture. Never change the sender’s privacy state from a viewer. Keep viewing choices for the next valid route."),
    ("When a share ends","Remove only the ended player. Return to the remaining grid when the focused share ends. Keep any deliberate mix playing. Never start a different person’s audio. Restore focus to a remaining control."),
    ("Try it","In Grid · Mina, select her dot to simulate a pause. Focus Owen to check the slate. Use Mina’s dot in Grid · Mina to restore her share. Select LIVE by Mina in Channels to simulate her leaving."),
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

# Test the links as a reviewer uses them, including the choices that should
# survive a round trip. No UI action can reach an approved page.
def follow(screen, control):
    def actions():
        for obj in walk(frames[screen]):
            if obj["name"] == control and obj.get("interactions"):
                yield obj["interactions"][0]["actions"][0]["dest"]
    targets = list(actions())
    assert len(targets) == 1, (screen, control, targets)
    return node(targets[0])["name"]


def speakers(screen):
    return {item["name"].split(" · ")[1] for item in walk(frames[screen])
            if item["name"].startswith("Volume · ") and children(item)[0]["name"] == "Sound on"}


for compact in (False, True):
    grid = title("Grid", "Mina", compact)
    main = follow(grid, "Focus Mina")
    assert speakers(main) == {"Mina"}
    assert follow(main, "Grid") == grid
    next_share = "Choose Jules" if compact else "Native video · Jules"
    jules = follow(main, next_share)
    assert speakers(jules) == speakers(follow(jules, "Grid")) == {"Jules"}
    if not compact:
        hidden = follow(jules, "Hide thumbnails")
        assert follow(hidden, "Show thumbnails") == jules
        assert follow(follow(hidden, "Grid"), "Focus Jules") == hidden
    muted = follow(grid if compact else main, "Volume · Owen")
    quiet = follow(follow(muted, "Unmute"), "Volume")
    assert quiet.startswith("Mix at 25%")
    assert follow(follow(quiet,"Mute"),"Unmute") == quiet
    mixed = follow(quiet, "Close volume")
    assert speakers(mixed) == {"Mina", "Owen"}
    focus = follow(mixed, "Focus Jules" if compact else next_share)
    if compact:
        assert speakers(focus) == {"Jules"}
        assert speakers(follow(focus, "Grid")) == {"Owen", "Jules"}
    else:
        assert speakers(focus) == {"Owen","Jules"}
        assert speakers(follow(focus,"Hide thumbnails")) == {"Jules"}
    for choice in ("Data saver","Prefer full quality"):
        limited = follow(title("Playback quality","Mina",compact),choice)
        assert follow(follow(limited,"Focus Mina"),"Grid") == limited
    paused = title("Grid","Mina",compact,"Paused")
    assert not speakers(paused)
    assert not speakers(follow(grid,"Stop watching Mina"))
    assert not speakers(title("Grid","",compact,"Ended"))

for item in frames.values():
    for layer in walk(item):
        if layer["name"]=="Privacy slate":
            assert not any("Sample video" in n["name"] for n in walk(layer))
        if layer["name"].startswith("Player · "):
            # Name tabs and quality text must never collide, even when the
            # selected setting has a longer label than Auto.
            tabs = [n for n in children(layer) if n["name"].startswith("Choose ")]
            rates = [n for n in children(layer) if n["name"].endswith(" FPS")]
            for tab in tabs:
                for rate in rates:
                    assert tab["transform"][4]+tab["width"]+6 <= rate["transform"][4],item["name"]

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
print(f"Approved #200 · {len(frames)} frames, {len(links)} actions")
