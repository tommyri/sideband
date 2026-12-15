"""Replay live diagnostics and chat attachments in the shared FigCraft workspace."""
from copy import deepcopy
from io import BytesIO
import json
from pathlib import Path
import zipfile

from display_settings import LIGHT, rgb
from welcome_art import cover, path

TITLE = "Drafts · Diagnostics and attachments (#106, #112)"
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


assert not any(node(key)["name"] == "Chat attachments · #112"
               for key in node(1)["children"]), "Already promoted"
for page in doc["pages"][:]:
    if node(page)["name"] == TITLE:
        assert all(node(s)["name"].endswith((" · #106", " · #112")) for s in node(page)["children"])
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
    group.update(name=f"→ {title}", width=w, height=h)
    return group


def solid(obj, hex_color):
    obj.pop("bound", None)
    obj["fills"] = [dict(type="solid", color=rgb(hex_color), visible=True, opacity=1, blend="normal")]


def center(parent, title, y, width, source=38868, token="Secondary"):
    obj = label(parent, title, 0, y, width, source, token)
    obj.update(align_h="center", auto_resize="height")
    return obj


def light(item):
    for field, variable in list(item.get("bound", {}).items()):
        token = next((t for t in LIGHT if colors[t][0] == variable), None)
        if token:
            del item["bound"][field]
            item[field+"s"][0]["color"] = rgb(LIGHT[token])
    for child in item.get("children", []):
        light(node(child))


def line(parent, title, pts, color):
    shape = path(clone, at, parent, title, [pts], outline=True)
    paint(shape, color, "stroke")
    shape["stroke"]["weight"] = 2


def action(parent, title, x, y, w, target=None, primary=False):
    if not primary:
        return button(parent, title, x, y, w, target)
    obj = box(parent, title, x, y, w, 36, "Coral")
    center(obj, title, 8, w, 8206, "On coral")
    return link(obj, target)


# A native window has its own title bar. These are its content bounds.
diagnostics = section("Settings · Diagnostics · #106",0,3190,3150)
tabs = ["Overview","Connection","Voice","Screen sharing","Storage","Logs"]
states = tabs + ["Report preview","Report copied","Bundle saved","Offline",
                 "Logs copied","Overview · compact and light"]
for index, title in enumerate(states):
    w,h = (760,600) if index == 11 else (960,704)
    f = frames[title] = box(diagnostics, "Diagnostics · "+title, 50+1040*(index%3),
                            60+776*(index//3), w, h, "Canvas", radius=0)
    offline = title=="Offline"
    report = 6 <= index <= 8
    heading = title if index < 6 else "Support report" if report else "Logs" if index==10 else "Overview"
    label(f,"Diagnostics",24,19,206,62209,"Ink")
    label(f,"Offline" if offline else "Night Shift   /   Green Room",245,26,260,8206,"Secondary")
    if not offline:
        box(f,"Live samples",w-119,32,8,8,"Mint",radius=4)
        label(f,"Live · 1 s",w-102,26,91,8206,"Mint")
    box(f,"Rule",0,68,w,1,"Edge",radius=0)
    if report:
        button(f,"‹  Back",24,84,88,"Overview")
        label(f,"Support report",24,146,430,95)
        label(f,"Review this snapshot before sharing. Live measurements continue in the background.",
              24,182,w-48)
        pane=box(f,"Report preview",24,222,w-48,361,"Rail",edge="Edge")
        for j,t in enumerate(['{','    "testId": "diagnostics",','    "build": { "commit": "9a509b0", "os": "macos", "arch": "aarch64" },',
                    '    "privacy": { "identifyingDetailsOmitted": true },','    "finalContext": {',
                    '        "latest": {','            "transport": { "rttMs": 24, "lostPackets": 2, "sentPackets": 8246 },',
                    '            "voice": { "encoderBitrate": 64000, "underruns": 0, "overruns": 0 },',
                    '            "watching": [','                { "fps": 59.9, "droppedFrames": 0, "decodeErrors": 0 }','            ]',
                    '        }','    },','    "events": [']):
            label(pane,t,18,16+23*j,w-96,38868,"Ink")
        label(f,["Local preview only","Redacted diagnostics copied.","Saved to Downloads."][index-6],24,h-54,440,8206,"Mint")
        button(f,"Copy diagnostics",w-348,h-62,156,"Report copied")
        action(f,"Save log bundle",w-180,h-62,156,"Bundle saved",True)
        continue
    x=24
    for name,size in zip(tabs,[108,120,78,144,93,76]):
        active = heading==name
        cell=link(box(f,name,x,84,size,36,"Voice tint" if active else "Canvas"),name)
        center(cell,name,8,size,8206,"Mint" if active else "Secondary")
        x+=size+6
    label(f,heading,24,144,w-48,95)
    box(f,"Footer rule",0,h-80,w,1,"Edge",radius=0)
    label(f,"Reports omit server names, paths and device identities.",24,h-51,w-260)
    action(f,"Preview report",w-186,h-58,162,"Report preview",True)

    def group(y, name, items, *, action_name=None):
        panel=box(f,name,24,y,w-48,52+36*len(items),"Panel",edge="Edge",radius=10)
        label(panel,name,18,14,w-210,8206,"Mint")
        if action_name:
            button(panel,action_name,w-206,9,144,"Logs copied" if action_name=="Copy logs" else None)
        for j,(key,value) in enumerate(items):
            row_y=48+j*36
            label(panel,key,18,row_y,178)
            label(panel,value,196,row_y,w-267,8206,"Ink")
        return y+68+36*len(items)

    if heading=="Overview":
        for j,(key,value,delta) in enumerate([
             ("Network RTT","24 ms",[3,2,3,3,4,3,5,10,3,4,3,3,4,4,3,3,4,5,5,3,4]),
             ("Encoder bitrate","64 kbps",[2,3,3,4,3,4,6,6,6,5,6,6,6,6,6,6,6,6,6,6,6]),
             ("Speaker buffer","40 ms",[3,3,3,4,4,4,8,8,8,8,6,6,6,6,5,5,5,4,4,4,4])]):
            cw=(w-76)/3
            tile=box(f,key,24+(cw+14)*j,188,cw,116,"Panel",edge="Edge")
            label(tile,key,15,12,cw-26)
            label(tile,"Unavailable" if offline else value,15,36,cw-26,95)
            if offline:
                label(tile,"No server connected" if j==0 else "Outside voice",15,75,cw-26)
            else:
                line(tile,key,[(14+i*(cw-28)/20,103-v*3.4) for i,v in enumerate(delta)],"Mint")
        y=group(320,"Application", [("Sideband","Alpha   ·   9a509b0"),("System","macOS   ·   aarch64"),("Uptime","1 h 12 min")])
        if h>600:
            group(y,"Session",[("Connection","No server connected" if offline else "Connected   ·   Last 60 seconds"),
                               ("Screen sharing","No active streams" if offline else "Sending 1   ·   Watching 2")])
    elif heading=="Connection":
        y=group(188,"Night Shift",[("Host","voice.example.org"),("Transport","QUIC   ·   Protocol 1   ·   RTT 24 ms   ·   MTU 1,350 B"),
                                   ("Congestion window","42,080 B   ·   Max datagram 1,300 B"),("Reconnects","1   ·   Network interrupted")])
        group(y,"Traffic",[("Sent","8,246 packets   ·   1.4 GiB   ·   4.1 Mbps"),
                          ("Received","14,250 packets   ·   2.7 GiB   ·   8.5 Mbps"),
                          ("Packet loss","2 outbound   ·   1 inbound"),("Migrations","Unavailable   ·   Transport does not report migrations")])
    elif heading=="Voice":
        y=group(188,"Voice activation",[("Codec","Opus   ·   64 kbps   ·   20 ms   ·   FEC on"),
                          ("Devices","CoreAudio   ·   Input 48 kHz   ·   Output 48 kHz"),
                          ("Input","−24 dB   ·   Transmitting   ·   Global input listening"),
                          ("Processing","Echo cancellation, noise suppression and gain on"),
                          ("Audio buffers","0 underruns   ·   0 overruns")])
        group(y,"Speakers",[("Track 1","40 ms buffer   ·   1 lost   ·   0 late   ·   1 concealed"),
                            ("Track 2","20 ms buffer   ·   0 lost   ·   0 late   ·   0 concealed")])
    elif heading=="Screen sharing":
        y=group(188,"Sending  ·  Screen",[("Capture","1920 × 1080   ·   30 FPS   ·   Hardware encoder"),
                            ("Bitrate","4.1 Mbps   ·   Target 4.5 Mbps   ·   2 viewers"),
                            ("Renditions","1080p   ·   360p")])
        group(y,"Watching",[("Stream 1   /   Room","Full   ·   59.9 FPS   ·   6.2 Mbps"),
                        ("Playback","0 dropped   ·   0 decode errors   ·   Audio skew +4 ms"),
                        ("Stream 2   /   Pop-out","Low   ·   30 FPS   ·   2.3 Mbps"),
                        ("Playback","1 dropped   ·   0 decode errors   ·   Audio skew −6 ms")])
    elif heading=="Storage":
        y=group(188,"Device data",[("App data","24.6 MiB   ·   ~/Library/Application Support/Sideband"),("Database","Unavailable   ·   This app stores settings in files")],action_name="Open folder")
        y=group(y,"Cache",[("Night Shift","14.2 MiB   ·   Emoji cache"),("Attachments","Unavailable   ·   Previews are held in memory")],action_name="Open folder")
        group(y,"Logs",[("Location","Unavailable   ·   No file logs on this device")])
    else:
        group(188,"Recent events",[("19:47:23","Stream started"),("19:47:12","Voice connected"),
                     ("19:47:11","Connection restored"),("19:47:08","Connection interrupted"),
                     ("19:45:04","Voice connected"),("19:44:30","Server connected")],action_name="Copy logs")
        label(f,"Logs copied." if index==10 else "Only diagnostic events are recorded. No message text or recordings.",
              24,486,w-60,38868,"Mint" if index==10 else "Secondary")
    if index==11:
        light(f)

for key in ["Overview","Offline","Overview · compact and light"]:
    flow(key,"Open from Build → Diagnostics, Audio settings or Ctrl+Shift+D. Browse sections and preview the report.")

media = section("Chat and voice · Chat attachments · #112",3270,4640,5680)
viewer = section("Chat and voice · Image viewer · #112",9100,4640,4210)
settings = section("Settings · Automatic previews · #112",13440,1660,680)


def artwork(parent, index, x, y, w, h, scale=1):
    # Three photographs represented by editable vector illustrations in the prototype.
    crop=box(parent,["Night Shift","After the rain","Blue hour","Studio session"][index],x,y,w,h,"Rail")
    if index==0:
        full=h*920/232*scale
        cover(clone,at,crop,full)
        at(node(crop["children"][0]),-(full-w)*.62,-(scale-1)*h/2)
    else:
        sky,sun,ridge,foreground = [
            ("faaf82","fff1bd","985569","422944"),
            ("6784aa","dff0f1","345578","182944"),
            ("8278a8","f7d8b5","504878","202441"),
        ][index-1]
        solid(crop,sky)
        def point(a,b):
            return (w*(.5+(a-.5)*scale),h*(.5+(b-.5)*scale))
        def shape(name,color,points):
            solid(path(clone,at,crop,name,[[point(*p) for p in points]]),color)
        r=h*.11*scale
        cx,cy=point(.26 if index==1 else .66,.31)
        disc=at(clone(43845,crop),cx-r,cy-r)
        disc.update(name="Sun",width=2*r,height=2*r)
        solid(disc,sun)
        shape("Ridge",ridge,[(0,.62),(.21,.4),(.31,.55),(.54,.26),(.88,.62),(1,.5),(1,1),(0,1)])
        shape("Slope",foreground,[(0,.77),(.17,.69),(.36,.79),(.49,.75),(.89,.45),(1,.58),(1,1),(0,1)])
        for j in range(17):
            q=(j*7%17)/17
            e=.85-.12*(j%4)/4-.14*q
            shape("Fir",foreground,[(q-.045,.94),(q,e-.14),(q+.045,.94)])
    return crop


def file_card(frame, x, y, state, live=True):
    saved=state in ("Saved","Reveal only")
    busy=state=="Downloading"
    hidden=state=="Removed"
    restricted=state=="Reveal only"
    area=box(frame,"File attachment",x,y,552,92 if busy or state in ("Cancelled","Removed") else 76,
             "Panel",edge="Edge",radius=12)
    badge=box(area,"Document",14,16,44,44,"Rose tint")
    line(badge,"Page",[(14,32),(14,11),(24,11),(30,17),(30,32),(14,32)],"Alert")
    line(badge,"Fold",[(24,11),(24,17),(30,17)],"Alert")
    for top in (22,26):
        box(badge,"Line",18,top,8,1.5,"Alert",radius=0)
    label(area,"recordings.zip" if restricted else "Session notes.pdf",72,15,211,8206,"Ink")
    label(area,"ZIP   ·   8.4 MiB" if restricted else "PDF   ·   1.8 MiB",72,39,208)
    if busy:
        button(area,"Cancel",446,16,90,"Cancelled")
        meter=link(box(area,"Download progress",16,70,520,5,"Edge",radius=2),"Saved")
        box(meter,"Received",0,0,302,5,"Mint",radius=2)
        link(label(area,"58%",392,24,48,8206,"Mint"),"Saved")
    elif saved:
        if not restricted:
            button(area,"Open",294,20,76)
        button(area,"Show in folder",380,20,156)
    elif hidden:
        label(area,"This file has expired or was removed.",72,62,410,38868,"Alert")
    else:
        button(area,"Download",420,20,116,"Downloading" if live else None)
        if state=="Cancelled":
            label(area,"Download cancelled.",72,62,412)


def gallery(frame, x, y, small, state):
    images=box(frame,"Three images",x,y,552,174 if small else 266,"Canvas",radius=12)
    h=images["height"]
    for j,(left,top,w,height) in enumerate([(0,0,346,h),(350,0,202,h/2-2),(350,h/2+2,202,h/2-2)]):
        if state=="Loading":
            slot=box(images,"Loading preview",left,top,w,height,"Panel")
            center(slot,"Loading…",height/2-10,w)
            link(slot,"Gallery")
        elif state=="Manual":
            slot=box(images,"Load image",left,top,w,height,"Panel")
            button(slot,"Load image",w/2-63,height/2-18,126,"Gallery")
        else:
            photo=artwork(images,j,left,top,w,height)
            if state in ("Gallery","Compact","Focus"):
                link(photo,("compact-" if small else "")+"photo"+str(j))
    if state=="Focus":
        ring=box(frame,"Keyboard focus",x-5,y-5,356,h+10,"Focus",radius=10)
        ring["fills"]=[]
        ring["bound"].pop("fill",None)
        paint(ring,"Focus","stroke")
        ring["stroke"] = dict(node(39361)["stroke"], weight=3)


def video(frame,x,y,state):
    is_small = frame["width"] == 760
    w=440 if is_small else 512
    h=w*9/16
    if state in ("Unsupported","Large"):
        card=box(frame,"Video unavailable",x,y,552,112,"Panel",edge="Edge")
        label(card,"Rehearsal.mp4",16,14,260,8206)
        label(card,"This video can’t play on this device." if state=="Unsupported"
              else "14.2 MiB   ·   Above the 10 MiB automatic preview limit",16,38,510)
        if state=="Large":
            button(card,"Load video",16,66,128,"Video")
        button(card,"Download",156 if state=="Large" else 16,66,120)
        return
    pic=artwork(frame,3,x,y,w,h)
    if state!="Playing":
        play=link(box(pic,"Play Rehearsal.mp4",w/2-28,h/2-28,56,56,"Rail",radius=28),None if is_small else "Playing")
        paint(path(clone,at,play,"Play",[[(22,16),(40,28),(22,40)]]),"Ink")
    bar=box(pic,"Video controls",0,h-42,w,42,"Rail",radius=0)
    label(bar,"Ⅱ    0:12" if state=="Playing" else "▷    0:00",16,11,74,8206)
    box(bar,"Duration",94,20,w-171,3,"Edge")
    if state=="Playing":
        box(bar,"Played",94,20,74,3,"Mint")
        link(pic,"Video")
    full=link(box(bar,"Fullscreen",w-44,4,36,34,"Rail"),None if is_small else "Full video")
    for a,b in [(1,1),(1,-1),(-1,1),(-1,-1)]:
        line(full,"Corner",[(18+a*3,17+b*9),(18+a*9,17+b*9),(18+a*9,17+b*3)],"Ink")
    label(frame,"Rehearsal.mp4   ·   7.2 MiB",x,y+h+17,270)
    button(frame,"Download",x+w-116,y+h+8,116)


for i,state in enumerate(["Gallery","Downloading","Saved","Cancelled","Loading","Manual",
                          "Video","Playing","Large","Unsupported","Removed","Reveal only",
                          "Compact","Focus","Direct message","Single image","Image over limit","Compact video"]):
    compact=state in ("Compact","Focus","Compact video")
    dm=state=="Direct message"
    parts={}
    src=50650 if compact else 28613 if dm else 48126
    omit=[50666,50667,50668,50669,50676] if compact else (
        [28675,28656,28662,28763] if dm else [*range(48148,48188),48287,48288])
    f=frames[state]=at(clone(src,media,parts=parts,skip=omit),48+1528*(i%3),56+934*(i//3))
    f["name"]="Attachments · "+state
    if dm:
        text(parts[28657],"Mina",300)
        text(parts[28671],"Message Mina",760)
        paint(parts[28739],"Voice tint")
        parts[28739]["name"]="Mina"
        paint(parts[28648],"Panel")
    elif not compact:
        link(parts[48292],"Auto")
    x,y=(24,82) if compact else (364,114)
    video_page=state in ("Video","Playing","Unsupported","Large","Compact video")
    def message(top,copy,second=False):
        m={}
        post=at(clone(48158 if second else 48151,f,parts=m),x,top)
        post.update(width=700 if compact else 1016,height=49)
        text(m[48164 if second else 48157],copy,640)
        return top+60
    if video_page:
        top=message(y,"Here’s the take from last night.")
        video(f,x+50,top,state)
        if not compact:
            top=message(y+475,"I’ve attached the session notes.",True)
            file_card(f,x+50,top,state,False)
    elif state in ("Single image","Image over limit"):
        top=message(y,"I found the original cover.")
        if state=="Single image":
            artwork(f,0,x+50,top,552,363)
        else:
            slot=box(f,"Night Shift.png",x+50,top,552,363,"Panel")
            center(slot,"7.8 MiB   ·   Above the 5 MiB automatic preview limit",135,552)
            button(slot,"Load image",211,174,130,"Single image")
        label(f,"Night Shift.png   ·   7.8 MiB",x+50,top+384,295)
        button(f,"Download",x+482,top+375,120)
    else:
        top=message(y,"Which one should we use for the show cover?")
        gallery(f,x+50,top,compact,state)
        if not compact:
            top=message(top+310,"Here are the notes for tonight." if dm else "The first one! Here are the notes for tonight.",not dm)
        else:
            top+=188
        file_card(f,x+50,top,state,state in ("Gallery","Cancelled"))

f=frames["Full video"]=box(viewer,"Video · Fullscreen",3096,58,1440,900,"Rail",radius=0)
artwork(f,3,0,44,1440,810)
button(f,"Exit fullscreen",1258,785,150,"Playing")
for small in [False,True]:
    for idx in range(6):
        prefix="compact-" if small else ""
        j=idx%3
        zoom=idx>=3
        w,h=(760,600) if small else (1440,900)
        slot=idx if idx<2 else idx+1
        x,y=(46+idx%3*855,2910+idx//3*655) if small else (46+1524*(slot%3),58+952*(slot//3))
        key=prefix+"photo"+str(idx)
        title=["Night Shift.png","After the rain.jpg","Blue hour.jpg"][j]+(" · 150%" if zoom else "")
        f=frames[key]=box(viewer,"Viewer · "+title+(" · compact" if small else " · desktop"),x,y,w,h,"Rail",radius=0)
        label(f,["Night Shift.png","After the rain.jpg","Blue hour.jpg"][j],24,19,245,95)
        label(f,str(j+1)+" of 3",24,48,116)
        button(f,"Save",w-192,21,80)
        button(f,"Close",w-104,21,80,"Compact" if small else "Gallery")
        width=min(w-158,(h-180)*1.52)
        height=width/1.52
        artwork(f,j,(w-width)/2,(h-height)/2,width,height,1.5 if zoom else 1)
        for side,dx,step in [("Previous",18,-1),("Next",w-64,1)]:
            cell=link(box(f,side,dx,h/2-23,46,46,"Raised"),prefix+"photo"+str((j+step)%3))
            line(cell,side,[(23-step*3,15),(23+step*4,23),(23-step*3,31)],"Ink")
        button(f,"−",w/2-112,h-64,46,prefix+"photo"+str(j) if zoom else None)
        button(f,"150%" if zoom else "Fit",w/2-57,h-64,114,prefix+"photo"+str(j))
        button(f,"+",w/2+66,h-64,46,prefix+"photo"+str(j+3) if not zoom else None)

for idx in range(2):
    parts={}
    f=frames["Manual settings" if idx else "Auto"]=at(clone(62179,settings,parts=parts),48+810*idx,64)
    f["name"]="Display · Automatic previews "+("off" if idx else "on")
    link(parts[62182],"Manual" if idx else "Gallery")
    b=at(parts[62215],0,-90)
    b.update(height=592)
    label(b,"Automatically load media",4,492,374,8206,"Ink")
    label(b,"Images up to 5 MiB and videos up to 10 MiB in chat and DMs.\nVideos stay paused. Larger files load on request.",4,521,445)
    switch=at(clone(8208 if idx else 8213,b),412,488)
    switch["name"]="Automatically load media"
    link(switch,"Auto" if idx else "Manual settings")

for key in ["Gallery","Loading","Video","Large","Unsupported","Removed","Reveal only",
            "Compact","Focus","Direct message","Image over limit","Compact video","Auto"]:
    flow(key,"Try the pictures and Download. Select the progress bar to simulate completion, or Cancel to try again." if key=="Gallery" else frames[key]["name"])
rules = section("Interaction plan · Diagnostics · #106",14180,1870,660)
board(rules,48,62,"Inspect a live session",[
    ("Open and refocus","Build → Diagnostics, Audio settings and Ctrl+Shift+D open one resizable window. Keep chat and voice interactive. Follow the voice server, otherwise the selected server. Use Tab and the named sections. Scroll at larger text sizes."),
    ("Live samples","Refresh every second or faster. Graph the last minute with breaks for missing samples. Discard history on server changes. Keep one row per watched track through focus, mini player and pop-out. Stop sampling on close."),
    ("Missing values","Show a reason for unavailable counters. Show the host and paths locally. Scan storage separately from live samples. Open the selected app folder in the file manager. No delete or cache clearing actions."),
    ("Report preview","Freeze a redacted snapshot before Copy or Save. Omit server and device identities, messages, paths and credentials. Include only safe diagnostic events. Back returns to live samples. Keep the preview selectable if copying or saving fails."),
])
board(rules,958,62,"Read the measurements",[
    ("Overview and connection","Show version, commit, OS, uptime and trend graphs. Connection shows protocol, RTT, sent and received byte and packet totals, current rates, loss in both directions, reconnect count and last disconnect reason."),
    ("Voice","Show codec, bitrate, frame size, levels, input mode, processing, sample rates, devices and shortcuts. List jitter, missing, late and concealed frames for each speaker. Keep the existing processing and input details below."),
    ("Screen sharing","Separate capture and watching. Show source type, size, encoder, frame rate, target and measured bitrate, viewers and renditions. Label each watched stream with its location, frame rate, bitrate, drops, decode errors and audio skew."),
    ("Logs and storage","Use recent allowlisted events. Copy logs copies these lines alone. Never include arbitrary process logs. Distinguish actual folder sizes, in-memory previews and unavailable database or log files. No data leaves the app automatically."),
])
rules = section("Interaction plan · Chat attachments · #112",14920,1870,660)
board(rules,48,62,"Preview media in a conversation",[
    ("Settings → Display","Automatically load media starts on for this device. Only load visible chat attachments up to 5 MiB for images and 10 MiB for videos. Turning it off leaves manual Load actions. Keep external link images and audio opt-in."),
    ("Grid and viewer","Reserve a stable box before loading. Fit one picture to its aspect ratio. Use a grid for multiple pictures. Name every tile by filename. Enter opens the viewer. Use arrows to move, + and − to zoom, Fit to reset and Save to download."),
    ("Keyboard and focus","Keep focus in the viewer. Escape or Close returns to the picture. Reset zoom on a new picture. Arrow buttons wrap within the message. Keep the composer and voice dock clear at compact size. Use the same controls in DMs and rooms."),
    ("Video","Show the first frame locally. Never start playback automatically. Use inline playback controls and fullscreen. Escape returns to chat. Keep Download available if the device can’t play the format."),
])
board(rules,958,62,"Control a download",[
    ("Download","Name the file, display its type and size and show a type icon. Announce progress and Cancel. Select the progress bar in this prototype to simulate completion. The app updates from received bytes."),
    ("Cancellation","Cancel stops an in-flight transfer, removes partial data and restores Download. Leave an already completed download intact. Keep errors near their file and let a member retry a transient failure."),
    ("Saved files","Show in folder reveals the completed download. Only offer Open for verified document and media types. Use the file manager for archives and unknown content. Never automatically launch a downloaded file."),
    ("Limits and errors","Distinguish an expired or removed file, lost access, too large to preview and unsupported playback. Keep Load for eligible larger files and Download for playable or unsupported formats when permitted."),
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

# Approved 15 December 2026. Keep the invitation trial and earlier choices.
for key in draft["children"]:
    group = node(key)
    destination, title = group["name"].removeprefix("→ ").split(" · ", 1)
    page = next(node(page) for page in doc["pages"] if node(page)["name"] == destination)
    bottom = max(node(k)["transform"][5] + node(k)["height"] for k in page["children"])
    at(group, 0, bottom+120)
    group.update(parent=page["id"], name=title)
    page["children"].append(key)
    page.setdefault("flows", []).extend(f for f in draft["flows"] if f["start"] in group["children"])
doc["pages"].remove(draft["id"])
del nodes[str(draft["id"])]
doc["current_page"] = 8644

directory = node(8646)
directory["height"] = 1000
for x, title, subtitle, target in [
    (36,"Diagnostics","Inspect live measurements and preview a report","Overview"),
    (469,"Automatic previews","Load images and videos on this device","Auto"),
]:
    parts = {}
    row = at(clone(66186,directory,parts=parts),x,910)
    row["name"] = title
    text(parts[66187], title, 285)
    text(parts[66188], subtitle, 365)
    row["interactions"] = deepcopy(node(66186)["interactions"])
    row["interactions"][0]["actions"][0]["dest"] = frames[target]["id"]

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
print(f"Approved #106 and #112 · {len(frames)} screens, {len(links)} links, {len(draft['flows'])} flows")
