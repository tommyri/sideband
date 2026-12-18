"""Replay #181 on the pre-redesign base. Requires figcraft-cli and desktop node_modules."""
from base64 import b64encode
from copy import deepcopy
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory
import zipfile

from display_settings import LIGHT, rgb

HERE = Path(__file__).resolve().parent
WORKSPACE = HERE.parent / "Sideband workspace.figcraft"
PAGE = "Drafts · Workspace redesign (#181)"
APP = HERE.parents[2] / "apps/desktop"


def artwork():
    """Use the same Lucide paths as the desktop client. Import as editable geometry."""
    js = """
    import {createElement as h} from 'react'
    import {renderToStaticMarkup as render} from 'react-dom/server'
    import * as icons from 'lucide-react'
    const list = process.argv[1].split(' ')
    console.log(JSON.stringify(Object.fromEntries(list.map(name=>{
        if(!icons[name]) throw Error(name)
        return [name,render(h(icons[name],{color:'#86dac3'}))]
    }))))
    """
    names = ("Hash Volume2 VolumeX Headphones HeadphoneOff Mic MicOff Settings Users Search "
             "PanelLeftClose PanelLeftOpen PhoneOff ScreenShare Monitor Pause Play Square "
             "Smile Plus House ChevronDown ChevronRight ChevronUp ChevronLeft UserPlus Check "
             "MessageSquare Ellipsis X TriangleAlert Reply SendHorizontal SlidersHorizontal "
             "Maximize Minimize PictureInPicture2 Columns2 LayoutGrid PanelRight AudioLines "
             "Wifi Signal Bell CircleHelp Download ArrowUpRight ArrowLeft Clock CheckCheck "
             "GripVertical Eye EyeOff AppWindow Captions Radio Shield Moon ArrowRight "
             "AtSign CirclePlus UsersRound PanelsTopLeft GalleryHorizontalEnd Gamepad2 "
             "Music2 Mountain Trees Telescope BookOpen LifeBuoy ExternalLink Info RefreshCw")
    icons = json.loads(subprocess.check_output(
        ['node', '--input-type=module', '-e', js, names], cwd=APP))
    icons["Sideband"] = (APP / "public/brand/sideband-mark.svg").read_text()
    # Each portrait is deliberately legible down to the 24 px navigation size.
    portraits = {
        "Mina": """<circle cx="50" cy="50" r="50" fill="#a5e0c9"/>
        <circle cx="65" cy="33" r="16" fill="#fff2a9"/>
        <path fill="#468e81" d="M1 58L29 26L50 54L65 43L99 59A50 50 0 0 1 1 58Z"/>
        <path fill="#e9f7da" d="M17 40L29 26L40 41L32 37L27 42L24 38Z"/>
        <path fill="#194945" d="M4 69L36 51L57 66L84 46L99 56A50 50 0 0 1 4 69Z"/>
        <path fill="#93ddc0" d="M46 67Q78 68 55 77Q39 82 65 96L38 97Q19 85 48 76Q66 71 46 67Z"/>""",
        "Owen": """<circle cx="50" cy="50" r="50" fill="#b2a5ec"/>
        <circle cx="50" cy="50" r="41" fill="#4b427d"/>
        <path fill="#ffe5a8" d="M57 21A30 30 0 1 0 78 60A29 29 0 0 1 57 21Z"/>
        <path fill="#fff3da" d="M68 27L71 36L80 39L71 42L68 51L65 42L56 39L65 36Z"/>
        <circle cx="27" cy="33" r="3" fill="#ffffff"/>""",
        "Jules": """<circle cx="50" cy="50" r="50" fill="#ffb098"/>
        <path fill="#753e40" d="M17 56L20 19L40 33Q50 31 60 33L80 19L83 56Q84 81 50 81Q16 81 17 56Z"/>
        <ellipse cx="50" cy="64" rx="15" ry="11" fill="#ffd0ac"/>
        <path fill="none" stroke="#fff6df" stroke-width="4" stroke-linecap="round" d="M26 49Q31 57 37 49M63 49Q69 57 74 49"/>
        <path fill="#512c39" d="M44 60H56L50 66Z"/>""",
        "Alex": """<circle cx="50" cy="50" r="50" fill="#ffc378"/>
        <circle cx="50" cy="50" r="37" fill="#312a39"/>
        <path fill="#605060" d="M50 50L19 34Q29 16 45 16ZM50 50L80 68Q70 83 55 84Z"/>
        <circle cx="50" cy="50" r="16" fill="#ff836d"/>
        <circle cx="50" cy="50" r="5" fill="#ffead2"/>""",
    }
    for name, body in portraits.items():
        icons[name] = ('<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" '
                       'viewBox="0 0 100 100">' + body + '</svg>')
    with TemporaryDirectory() as tmp:
        commands = [dict(command='file.import', params=dict(
            data=b64encode(data.encode()).decode(), name=f"{name}.svg", x=0, y=0))
                    for name, data in icons.items()]
        Path(tmp, "paths.json").write_text(json.dumps(commands))
        subprocess.run(["figcraft-cli", "run", "paths.json", "--out", "vectors.json"],
                       cwd=tmp, stdout=subprocess.DEVNULL, check=True)
        shapes = json.loads(Path(tmp, "vectors.json").read_text())["nodes"]
    roots = shapes["1"]["children"]
    assert len(roots) == len(icons)
    return shapes, dict(zip(icons, roots))


vectors, roots = artwork()
digest = sha256(WORKSPACE.read_bytes()).digest()
with zipfile.ZipFile(WORKSPACE) as archive:
    entries = [(entry, archive.read(entry)) for entry in archive.infolist()]
doc = json.loads(next(raw for entry, raw in entries if entry.filename == "document.json"))
nodes = doc["nodes"]


def node(key):
    return nodes[str(key)]


def walk(item):
    yield item
    for key in item.get("children", []):
        yield from walk(node(key))


assert not any(n.get("name") == "Workspace · #181" for n in nodes.values()), "Already promoted"
for key in doc["pages"][:]:
    if node(key)["name"] == PAGE:
        assert key == doc["pages"][-1], "Replay from the approved base"
        assert node(node(key)["children"][0])["name"] == "→ Chat and voice · Workspace · #181"
        removed = {part["id"] for part in walk(node(key))}
        assert removed.isdisjoint(map(int, re.findall(r'\b\d+\b', json.dumps(doc["comments"])))), "Preserve review threads"
        for item in removed:
            del nodes[str(item)]
        doc["pages"].remove(key)
        if max(map(int, nodes)) < key:
            doc["next_id"] = key

colors = {v["name"]: (v["id"], next(iter(v["values"].values()))["value"])
          for v in doc["variables"]["variables"]
          if v["collection"] == "VariableCollectionId:1" and v["resolvedType"] == "color"}
frames, links, sections = {}, [], {}
light = False
scale = 1


def insert(p, it):
    k = doc['next_id']
    doc['next_id'] += 1
    it['id'] = k
    nodes[str(k)] = it
    if p:
        p['children'].append(k)
        it['parent'] = p['id']
    return it


page = insert(None, dict(deepcopy(node(1964)), name=PAGE, children=[], flows=[]))
doc["pages"].append(page["id"])
doc["current_page"] = page["id"]


def paint(it, color, field='fill'):
    if color is None:
        return
    if light and color in LIGHT:
        color = LIGHT[color]
    if color in colors:
        ref, value = colors[color]
        it.setdefault('bound', {})[field] = ref
    else:
        value = rgb(color)
    it[field+'s'] = [dict(type='solid', blend='normal', color=value, opacity=1, visible=True)]


def gradient(it, start, end, glow=False):
    stops = [dict(color=rgb(start), position=0), dict(color=rgb(end), position=1)]
    if glow:
        stops[1]['color']['a'] = 0
        it['opacity'] = .36
    it['fills'] = [dict(type="gradient", kind="radial" if glow else "linear", opacity=1,
                        visible=True, blend="normal", stops=stops, **{
                            "from": [.5, .5] if glow else [0, 0],
                            "to": [.5, 1] if glow else [1, 1],
                            "width": [1, .5] if glow else [-1, 1]})]


def link(it, target, trigger='onClick', fade=False, **params):
    if target:
        links.append((it, target, {'type': trigger, **params}, fade))
    return it


def box(p, name, x, y, w, h, bg=None, r=0, edge=None, target=None, weight=1):
    assert w > 0 and h > 0, (name, w, h)
    it = insert(p, dict(type="frame", name=name, children=[], clip=True,
                        corners=dict(radii=[r]*4, smoothing=0), width=w, height=h,
                        transform=[1, 0, 0, 1, x, y]))
    if isinstance(bg, tuple):
        gradient(it, *bg)
    else:
        paint(it, bg)
    if edge:
        paint(it, edge, 'stroke')
        it['stroke'] = dict(weight=weight, align='inside')
    return link(it, target)


def dot(p, name, x, y, size, color):
    return box(p, name, x, y, size, size, color, size/2)


def txt(p, label, x, y, w, typ=5, color='Ink', align='left', lines=1):
    sid = 'S:'+str(typ)
    style = deepcopy(doc['styles'][typ-1]['style'])
    style['style_id'] = sid
    h = style['line_height']['value']
    it = insert(p, dict(type='text', name=label, characters=label, width=w, height=h*lines,
                        style=style, transform=[1, 0, 0, 1, x, y], auto_resize='height',
                        align_h=align, styles=dict(text=sid, fill=None, stroke=None,
                                                   grid=None, effect=None)))
    paint(it, color)
    return it


def copy_tree(p, source, bank, color=None):
    it = deepcopy(bank[str(source)])
    for field in ('interactions', 'reactions'):
        it.pop(field, None)
    children = it.get('children', [])
    if 'children' in it:
        it['children'] = []
    insert(p, it)
    if color:
        for field in ('stroke', 'fill'):
            if it.get(field+'s'):
                paint(it, color, field)
    for k in children:
        copy_tree(it, k, bank, color)
    return it


def icon(p, name, x, y, s=18, color='Secondary'):
    it = copy_tree(p, roots[name], vectors, color)
    f = s / it['width']
    it.update(name=name, transform=[f, 0, 0, f, x, y])
    return it


def avatar(p, who, x, y, s):
    if who in roots:
        return icon(p, who, x, y, s, None)
    t = dot(p, who, x, y, s, '415160')
    txt(t, who[0], 0, (s-20)/2, s, 5, 'f2f5f6', 'center')
    return t


def art(p, who, x, y, w):
    source = {'Mina':119447, 'Owen':119492, 'Jules':166234}[who]
    it = copy_tree(p, source, nodes)
    f = w / it['width']
    it.update(name=f"Sample · {who}", transform=[f, 0, 0, f, x, y])
    return it


def ib(p, name, symbol, x, y, target=None, bg=None, fg='Secondary', s=36, focus=False):
    it = box(p, name, x, y, s, s, bg, 9, 'Focus' if focus else None, target, 2)
    size = 20 if s >= 36 else 17
    icon(it, symbol, (s-size)/2, (s-size)/2, size, fg)
    return it


def button(p, label, x, y, w, target=None, symbol=None, bg='Raised', fg='Ink', h=36, edge=None):
    it = box(p, label, x, y, w, h, bg, 8, edge, target)
    if symbol:
        icon(it, symbol, 11, h/2-8, 16, fg)
    pad = 27 if symbol else 0
    txt(it, label, pad, h/2-10, w-pad-(5 if symbol else 0), 5, fg, 'center')
    return it


def primary(p, label, x, y, w, target, symbol=None):
    return button(p, label, x, y, w, target, symbol, 'Coral', 'On coral')


def line(p, x, y, w, h=1):
    return box(p, 'Divider', x, y, w, h, 'Edge')


def dim(p):
    box(p, 'Scrim', 0, 0, p['width'], p['height'], '05080c')['opacity'] = .62


# The same route definitions drive the artboards, prototype links and review index.
groups = [
    ("Chat and voice · Workspace · #181", [
        ("general", "Workspace · General"), ("welcome", "Workspace · Welcome"),
        ("nav", "Workspace · Channels"), ("wide", "Workspace · Resized"),
        ("hidden", "Workspace · Collapsed"), ("light", "Workspace · Light"),
        ("account", "Account · Profile"), ("mute", "Account · Mic off"),
        ("deaf", "Account · Deafened")]),
    ("Settings · One gear · #169", [
        ("prefs", "Settings · Notifications"), ("quiet", "Settings · Previews off"),
        ("updates", "Settings · Updates and build"), ("help", "Settings · Help"),
        ("audio", "Settings · Audio")]),
    ("Chat and voice · Enter and return · #171", [
        ("before", "Enter · Room chat"), ("draft", "Enter · Draft"),
        ("mutedjoin", "Enter · Mic off"), ("deafjoin", "Enter · Deafened"),
        ("browse", "Return · General"), ("other", "Return · Another room"),
        ("only", "Enter · Alone"), ("growing", "Enter · Friends arrive"),
        ("denied", "Enter · Chat only"), ("failed", "Enter · Could not join")]),
    ("Chat and voice · People · #181", [
        ("room", "People · Green Room"), ("speak", "People · Two speakers"),
        ("hover", "People · Tile actions"), ("crowd", "People · Larger group"),
        ("lightroom", "People · Light"), ("peek", "People · New message"),
        ("badge", "People · Unread"), ("chat", "Room chat · Draft"),
        ("sent", "Room chat · Sent"), ("chatwide", "Room chat · Resized"),
        ("away", "Room chat · Browse elsewhere"), ("navroom", "People · Channels")]),
    ("Chat and voice · Members · #175", [
        ("members", "Members · In voice"), ("actions", "Members · Actions"),
        ("roster", "Members · In general"), ("dm", "Members · Direct message"),
        ("scroll", "Members · Scrolled")]),
    ("Chat and voice · Search · #182", [
        ("search", "Search · Results"), ("filters", "Search · Filters"),
        ("result", "Search · General match"), ("second", "Search · Music match"),
        ("loading", "Search · Loading"), ("empty", "Search · No results"),
        ("error", "Search · Retry")]),
    ("Chat and voice · Room controls · #183", [
        ("timer", "Controls · Three seconds"), ("idle", "Controls · At rest"),
        ("focus", "Controls · Keyboard"), ("more", "Controls · More"),
        ("muted", "Controls · Mic off"), ("deafened", "Controls · Deafened")]),
    ("Chat and voice · Broadcast · #184", [
        ("picker", "Broadcast · Choose source"), ("source", "Broadcast · Screen"),
        ("window", "Broadcast · Window"), ("live", "Broadcast · Live"),
        ("preview", "Broadcast · Local preview"), ("private", "Broadcast · Badge only"),
        ("paused", "Broadcast · Paused"), ("switch", "Broadcast · Change source"),
        ("lost", "Broadcast · Source lost"), ("sending", "Broadcast · Browsing"),
        ("ended", "Broadcast · Stopped"), ("both", "Broadcast · Also watching")]),
    ("Chat and voice · Watching · #185", [
        ("watch", "Watch · Mina"), ("strip", "Watch · People hidden"),
        ("watchchat", "Watch · Room chat"), ("larger", "Watch · Wider chat"),
        ("mini", "Watch · Browse with chat"), ("miniclosed", "Watch · Browse without chat"),
        ("multi", "Watch · Two shares"), ("three", "Watch · Three shares"),
        ("big", "Watch · Focus Mina"), ("owen", "Watch · Focus Owen"),
        ("bigchat", "Watch · Focus and chat"), ("gridchat", "Watch · Grid and chat"),
        ("nostrip", "Watch · Focus without people"), ("mix", "Watch · Sound"),
        ("slate", "Watch · Mina paused"), ("popup", "Watch · Pop out")]),
    ("Chat and voice · Cinema · #185", [
        ("cinema", "Cinema · Mina"), ("cinemachat", "Cinema · From chat"),
        ("cinemagrid", "Cinema · Grid"), ("cinemafocus", "Cinema · Focus"),
        ("cinemaowen", "Cinema · Owen"), ("full", "Fullscreen · Mina"),
        ("fullfocus", "Fullscreen · From focus")]),
]
desktop_only = {'wide', 'hidden', 'chatwide', 'larger'}
mobile_only = {'nav', 'navroom'}
# Additional states are created for destinations with remembered panels and drawers.


def drawer(key):
    return ('nav' if key == 'general' else 'navroom' if key == 'room' else 'nav:'+key) if small else key


def dest(key):
    if key == 'nav':
        return 'general'
    if key == 'navroom':
        return 'room'
    return key.split(':')[-1]


def room_flags(k):
    global joined, viewing, sharing, panel, solo, conversation, room, watching, paused
    global muted, deaf, cinema, full, strip, many, selected, live, compact_bar
    global nav, return_to, in_chat, source, chat_target, account, member_target, studio
    studio = key.startswith('studio:')
    panel = {'members':'Members', 'scroll':'Members', 'actions':'Members', 'wider':'Members',
             'dm':'Members', 'roster':'Members'}
    panel.update({s:'Room chat' for s in 'chat sent chatwide watchchat larger bigchat gridchat'.split()})
    panel.update({s:'Search' for s in 'search filters result second loading empty error widersearch'.split()})
    panel = panel.get(k)
    if small and k in ('result', 'second'):
        panel = None
    nav = key.startswith('nav:') or key in ('nav', 'navroom') or (
        small and (k == 'account' or key in ('mute','deaf')))
    conversation = k in ('before', 'draft', 'mutedjoin', 'deafjoin', 'other', 'denied', 'failed')
    solo = k == 'only'
    room = 'Backstage' if solo or k in ('other', 'denied') else 'Green Room'
    joined = k not in ('general welcome wide hidden light account mute deaf before draft '
                       'mutedjoin deafjoin denied failed roster dm prefs quiet updates help').split()
    if key.startswith('read:'):
        joined = False
    if key.startswith('call:'):
        joined = True
    watching = k in ('mini', 'miniclosed')
    cinema = k.startswith('cinema')
    full = k.startswith('full')
    viewing = cinema or full or k in (
        'watch videotimer videoidle strip watchchat larger multi three big owen bigchat gridchat nostrip mix slate both').split()
    many = k in ('multi three big owen bigchat gridchat nostrip cinemagrid cinemafocus cinemaowen').split()
    selected = k in ('big owen bigchat nostrip cinemafocus cinemaowen').split()
    if key.startswith('view:'):
        viewing = True
    strip = k not in ('strip', 'nostrip') and not cinema and not full
    sharing = k in ('live preview private paused switch lost sending both').split()
    paused = k in ('paused', 'lost', 'switch')
    live = k not in ('before draft mutedjoin deafjoin only growing').split()
    deaf = k in ('deaf', 'deafjoin', 'deafened')
    muted = deaf or k in ('mute', 'mutedjoin', 'muted')
    in_chat = conversation or k in ('general wide hidden light account mute deaf prefs quiet '
                                     'updates help roster dm browse away result second mini '
                                     'miniclosed sending').split()
    return_to = dict(away='chat', mini='watchchat', miniclosed='watch', sending='private',
                     other='room', browse='room', result='search', second='search').get(k, 'room')
    member_target = 'roster' if not joined else 'members'
    chat_target = 'bigchat' if selected else 'gridchat' if many else 'watchchat' if viewing else 'chat'
    if key.startswith('read:'):
        in_chat = True
    if key.startswith('call:'):
        in_chat = False
    source = k in ('picker', 'source', 'window', 'switch')
    account = k == 'account'
    compact_bar = (small or k == 'hidden') and joined and not (cinema or full)


def go_back(target):
    link(frame, target, 'keyPress', key='Escape')


def badge(p, text, x, y, w, paused=False):
    b = box(p, text, x, y, w, 22, '384657' if paused else 'Coral', 6)
    txt(b, text, 0, 2, w, 7, 'f2f5f6' if paused else 'On coral', 'center')
    return b


def status(p, x, y, bg='Raised'):
    dot(p, 'Status surround', x, y, 13, bg)
    dot(p, 'Online', x+2, y+2, 9, 'Mint')


def personal(p, w, y):
    a = box(p, 'Account and devices · #167', 0, y, w, 60)
    avatar(a, 'Alex', 12, 11, 38)
    status(a, 39, 38)
    txt(a, 'Alex', 61, 10, w-190)
    txt(a, 'In voice' if joined else 'Online', 61, 30, w-190, 7, 'Mint')
    box(a, 'Your account', 4, 4, w-126, 52, target='account')
    controls(a, w-120, 12)
    ib(a, 'Settings · update available', 'Settings', w-42, 12, 'prefs')
    dot(a, 'Available update', w-17, 14, 8, 'Coral')


def controls(p, x, y):
    mic = ('room' if muted else 'muted') if joined else ('general' if muted else 'mute')
    headphones = ('room' if deaf else 'deafened') if joined else ('general' if deaf else 'deaf')
    ib(p, 'Unmute' if muted else 'Mute microphone', 'MicOff' if muted else 'Mic', x, y,
       mic, 'Rose tint' if muted else None, 'Alert' if muted else 'Ink')
    ib(p, 'Undeafen' if deaf else 'Deafen', 'HeadphoneOff' if deaf else 'Headphones',
       x+39, y, headphones, 'Rose tint' if deaf else None, 'Alert' if deaf else 'Ink')


def privacy(p, x, y):
    ib(p, 'Resume' if paused else 'Pause sharing', 'Play' if paused else 'Pause', x, y,
       'switch' if k == 'lost' else 'live' if paused else 'paused', 'Voice tint', 'Mint')
    ib(p, 'Stop sharing', 'Square', x+41, y, 'watch' if k == 'both' else 'ended',
       'Rose tint', 'Alert')


def voice_dock(p, w, slim=False):
    t = return_to if in_chat else k
    if slim:
        a = box(p, 'Voice bar', 0, H-54, w, 54, 'Panel')
        line(a, 0, 0, w)
        icon(a, 'Signal', 16, 17, 20, 'Mint')
        txt(a, 'Backstage' if solo else 'Green Room', 46, 8, 141)
        txt(a, 'Connected', 46, 28, 120, 7, 'Mint')
        box(a, 'Return to room', 4, 4, 175, 46, target=t)
        controls(a, w-138, 9)
        ib(a, 'Leave voice', 'PhoneOff', w-48, 9, 'before', 'Rose tint', 'Alert')
        if sharing:
            button(a, 'PAUSED' if paused else 'LIVE', w-353, 9, 104, 'preview' if not paused else 'switch',
                   'Monitor', 'Raised', 'Mint' if paused else 'Alert')
            privacy(a, w-242, 9)
        else:
            ib(a, 'Share screen', 'ScreenShare', w-182, 9, 'picker')
        return
    icon(p, 'Signal', 13, 16, 20, 'Mint')
    txt(p, 'Voice connected', 41, 7, 145, 7, 'Mint')
    txt(p, 'Backstage' if solo else 'Green Room', 41, 25, 144)
    box(p, 'Return to room', 6, 4, w-100, 46, target=t)
    ib(p, 'Voice settings', 'AudioLines', w-88, 8, 'audio')
    ib(p, 'Leave voice', 'PhoneOff', w-46, 8, 'before', 'Rose tint', 'Alert')
    if sharing:
        button(p, 'PAUSED' if paused else 'LIVE · Studio' if studio else 'LIVE · Screen 1', 10, 54, w-106,
               'switch' if paused else 'preview', 'Monitor', 'Panel', 'Alert')
        privacy(p, w-87, 54)
    else:
        button(p, 'Share screen', 10, 54, w-20, 'picker', 'ScreenShare', 'Panel', 'Ink')
    line(p, 10, 100, w-20)


def navigation(p, w):
    ch = box(p, 'Server rail and channels', 0, 0, w, H, 'Panel')
    rail = box(ch, 'Servers', 0, 0, 66, H, 'Rail')
    ib(rail, 'Sideband', 'Sideband', 11, 10, 'welcome', None, 'Mint', 44)
    line(rail, 15, 64, 36)
    for i, (name, sym, start, end) in enumerate([
        ('Night Shift','Telescope','29555a','1d383e'), ('Highland','Mountain','665483','39324a'),
        ('Camp','Trees','73604c','453734')]):
        a = box(rail, name, 11, 78+i*55, 44, 44, (start, end), 14 if not i else 22,
                'Mint' if not i else None, 'welcome' if not i else None)
        icon(a, sym, 10, 10, 24, ['a9f3d9','e3d8ff','ffce9a'][i])
    box(rail, 'Current server', 0, 86, 4, 28, 'Mint', 2)
    ib(rail, 'Join a server', 'Plus', 11, 243, None, 'Panel', 'Secondary', 44)
    if w == 66:
        ib(rail, 'Expand Channels', 'PanelLeftOpen', 12, H-56, 'wide', 'Raised', s=42)
        return
    b = box(ch, 'Night Shift · Channels', 66, 0, w-66, H)
    cw = w-66
    txt(b, 'Night Shift', 17, 17, 120, 3)
    icon(b, 'ChevronDown', 135, 21, 17)
    ib(b, 'Close Channels' if small else 'Collapse Channels',
       'X' if small else 'PanelLeftClose', cw-45, 12, k if small else 'hidden')
    line(b, 0, 59, cw)
    dock_h = 161 if joined else 60
    content = box(b, 'Scrollable channels', 0, 60, cw, H-dock_h-76)
    y = 8

    def channel(label, sym, target, active=False, connected=False, count=None):
        nonlocal y
        row = box(content, label, 8, y, cw-16, 34, 'Voice tint' if connected else
                  'Hover' if active else None, 8, target=target)
        fg = 'Mint' if connected else 'Ink' if active else 'Secondary'
        icon(row, sym, 10, 8, 18, fg)
        txt(row, label, 37, 7, cw-90, 5, fg)
        if count:
            txt(row, str(count), cw-51, 8, 20, 7, fg, 'right')
        y += 36

    def heading(label):
        nonlocal y
        y += 9
        icon(content, 'ChevronDown', 12, y+3, 14, 'Muted')
        txt(content, label, 33, y+1, cw-77, 7, 'Muted')
        icon(content, 'Plus', cw-34, y+3, 15, 'Muted')
        y += 27

    channel('Welcome', 'House', 'welcome', k == 'welcome')
    heading('THE CLUB')
    elsewhere = ('mini' if panel == 'Room chat' else 'miniclosed') if viewing else (
        'sending' if sharing else 'away' if panel == 'Room chat' else 'browse' if joined else 'general')
    channel('general', 'Hash', elsewhere, in_chat and not conversation and k != 'second')
    if not small or not joined:
        channel('music', 'Hash', 'second' if joined else 'read:second', k == 'second')
    action = return_to if joined and not solo else {
        'mute':'mutedjoin', 'deaf':'deafjoin', 'mutedjoin':'muted', 'deafjoin':'deafened'
    }.get(k, 'room' if conversation and not small else 'before')
    channel('Green Room', 'Volume2', action, conversation and room == 'Green Room',
            joined and not solo, 2 if k=='growing' else 4 if joined and not solo else 3)
    people = ['Mina', 'Owen', 'Jules'] + (['Alex'] if joined and not solo else [])
    if k == 'growing':
        people = ['Mina', 'Alex']
    for who in people:
        row = box(content, who, 23, y, cw-31, 31)
        avatar(row, who, 8, 4, 23)
        txt(row, who, 40, 5, 70, 5, 'Mint' if who == 'Mina' else 'Secondary')
        if who == 'Jules':
            icon(row, 'MicOff', cw-63, 7, 16, 'Muted')
        if (who == 'Mina' and live) or (who == 'Owen' and joined and live) or (who == 'Alex' and sharing):
            if who == 'Alex' or not joined:
                badge(row, 'PAUSED' if paused else 'LIVE', cw-108, 4, 68 if paused else 48, paused)
            else:
                seen = (viewing or watching) and (who == 'Mina' or many)
                link(badge(row, 'LIVE', cw-149, 4, 43), 'watch' if who == 'Mina' else 'multi')
                txt(row, 'Watching' if seen else 'Watch', cw-102, 6, 62, 7, 'Mint', 'right')
                link(row, 'both' if sharing else 'multi' if who == 'Owen' else 'watch')
        y += 32
    channel('Backstage', 'Volume2', 'only' if k == 'other' and not small else 'other' if joined else 'denied',
            k in ('other','denied'), solo)
    if not small:
        heading('GAME NIGHT')
        channel('looking-for-group', 'Hash', None)
        channel('Arcade', 'Volume2', None)
        channel('screenshots', 'Hash', None)
    dock = box(ch, 'Account and voice', 8, H-dock_h-8, w-16, dock_h, 'Raised', 14, 'Edge')
    if joined:
        voice_dock(dock, w-16)
    personal(dock, w-16, dock_h-60)
    line(ch, w-1, 0, 1, H)
    if not small:
        grip = box(ch, 'Resize Channels', w-6, 74, 6, H-265, target='general' if k == 'wide' else 'wide')
        box(grip, 'Handle', 2, 145, 3, 42, 'Muted', 2)
        link(grip, 'wide', 'onDrag')


def header(p, w):
    h = box(p, 'Conversation header', 0, 0, w, 60, 'Canvas')
    x = 18
    if small or k == 'hidden':
        ib(h, 'Channels', 'PanelLeftOpen', 8, 12, drawer(k) if small else 'wide')
        x = 54
    name = room if conversation or not in_chat else 'music' if k == 'second' else 'general'
    if k == 'dm':
        name = 'Mina'
    if k == 'welcome':
        name = 'Welcome'
    icon(h, 'House' if k == 'welcome' else 'AtSign' if k == 'dm' else
         'Volume2' if name in ('Green Room','Backstage') else 'Hash', x, 19, 22,
         'Mint' if joined and not in_chat else 'Muted')
    txt(h, name, x+32, 17, min(166,w-x-36), 3)
    if k == 'welcome' or (small and viewing and panel):
        line(h, 0, 59, w)
        return
    pos = w-12
    opts = [('Members', 'Users', member_target), ('Search', 'Search', 'search')]
    if not in_chat:
        opts.append(('Room chat', 'MessageSquare', chat_target))
    icon_only = small or w < 820
    for label, symbol, target in opts:
        active = label == panel
        width = 38 if icon_only else (110 if label != 'Search' else 97)
        pos -= width
        close = 'general' if k == 'roster' else 'watch' if viewing else 'room'
        a = box(h, label, pos, 11, width, 38, 'Voice tint' if active else None,
                8, target=close if active else target)
        fg = 'Mint' if active else 'Secondary'
        icon(a, symbol, 9, 9, 20, fg)
        if not icon_only:
            txt(a, label, 36, 9, width-37, 5, fg)
        if label == 'Room chat' and k in ('peek','badge','private','paused','ended'):
            badge(h, '1', pos+width-11, 5, 20)
        pos -= 6
    if conversation:
        if k == 'denied':
            txt(h, 'Chat only', pos-100, 20, 90, 5, 'Muted')
        else:
            primary(h, 'Join voice', pos-136, 12, 132, {
                'mutedjoin':'muted','deafjoin':'deafened','other':'only'}.get(k, 'room'), 'Headphones')
    elif not in_chat and not small and w > 680:
        line(h, x+170, 20, 1, 20)
        icon(h, 'UsersRound', x+188, 21, 17, 'Muted')
        txt(h, '1' if solo else '9' if k == 'crowd' else '2' if k == 'growing' else '4',
            x+212, 20, 30, 6, 'Muted')
    line(h, 0, 59, w)


def composer(p, w, y, side=False):
    draft = k in ('draft','chat','chatwide','watchchat','larger','bigchat','gridchat')
    a = box(p, 'Composer', 12, y, w-24, 52, 'Panel' if not side else 'Canvas', 12,
            'Focus' if k == 'draft' else 'Edge')
    width = w-24
    ib(a, 'Add a file', 'CirclePlus', 4, 8)
    label = ('Count me in!' if draft else 'Message Green Room' if side or conversation
             else 'Message Mina' if k == 'dm' else 'Message #music' if k == 'second' else 'Message #general')
    txt(a, label, 45, 16, width-134, 5 if draft else 6, 'Ink' if draft else 'Muted')
    ib(a, 'Emoji', 'Smile', width-83, 8)
    ib(a, 'Send', 'SendHorizontal', width-42, 8, 'sent' if draft and side else None,
       'Coral' if draft else 'Raised', 'On coral' if draft else 'Muted')
    if conversation and not draft:
        link(a, 'draft')


def message(p, who, time, body, y, side=False, match=False, indent=0):
    w = p['width']
    x = (16 if side else 24) + indent
    if match:
        box(p, 'Selected result', x-10, y-8, w-2*x+20, 64, 'Voice tint', 9)
    avatar(p, who, x, y+1, 32 if side else 38)
    tx = x+(43 if side else 52)
    txt(p, who, tx, y, 54, 5)
    txt(p, time, tx+56, y+1, 83, 7, 'Muted')
    txt(p, body, tx, y+23, w-tx-10, 6 if side else 4, 'Secondary' if side else 'Ink', lines=2)


def thread(p, w, h):
    y = h-94
    if k == 'failed':
        button(p, 'Couldn’t join. Try again', 24, 80, 230, 'room', 'TriangleAlert', 'Rose tint','Alert')
    if k in ('dm','second'):
        message(p, 'Mina', '19:34', 'I put the tracks in our set list.', y-170)
        message(p, 'Owen', '19:38', 'The sunset mix is ready for tonight.', y-86, match=True)
    elif conversation:
        txt(p, 'Today', 24, y-264, 164, 7, 'Muted')
        message(p,'Mina','19:44','We’re testing the new map tonight.', y-230)
        message(p,'Jules','19:45','I’ll grab my headset.', y-148)
        message(p,'Owen','19:47','One more for the first run?', y-66)
    else:
        # Keep the latest reply and composer stationary when opening a side panel.
        pic = min(478, w-120, max(128,(h-417)*16/9))
        py = y-185-pic*9/16
        if py > 192:
            message(p,'Jules','19:28','Did anyone find a way over the ridge?', py-149)
        if py >= 130:
            message(p,'Mina','19:32','Made it just in time for sunset.', py-60, match=k == 'result')
        surface = box(p, 'Attached photo · Over the ridge', 76, py, pic, pic*9/16, None, 12)
        art(surface, 'Mina', 0, 0, pic)
        button(p,'3',76,y-176,62,None,'Smile','Voice tint','Mint',32)
        ib(p,'Add reaction','Plus',144,y-176,None,'Raised',s=32)
        message(p,'Owen','19:38','That light! Can you show us the route?', y-130)
        message(p,'Mina','19:44','Sure, I’m in Green Room now.', y-62)
    composer(p, w, h-66)
    if k in ('result','second') and small:
        button(p,'Back to results',w-182,90,164,'search','ArrowLeft', 'Raised', 'Ink',edge='Edge')


def welcome(p, w, h):
    width = min(720, w-56)
    x = (w-width)/2
    a = box(p, 'Welcome · Cover', x, 88, width, 160, None, 14)
    art(a, 'Mina', 0, -width*.16, width)
    txt(p,'Night Shift',x,275,width,1)
    txt(p,'A place to catch up after hours.',x,330,width,4,'Secondary')
    primary(p,'Open #general',x,384,166,'general','Hash')
    button(p,'Green Room chat',x+178,384,190,'before','MessageSquare')


def account_card(p):
    a = box(p, 'Your account', 12, H-331, 304, 248, 'Raised', 16, 'Edge')
    avatar(a,'Alex',18,20,50)
    txt(a,'Alex',82,20,146,3)
    txt(a,'@alex · Night Shift',82,48,188,6,'Secondary')
    ib(a,'Close','X',256,12,'navroom' if small and joined else 'room' if joined else 'nav' if small else 'general')
    line(a,16,86,272)
    txt(a,'Device profile',18,102,124,6,'Muted')
    txt(a,'Alex Morgan',139,102,144,5,'Ink','right')
    button(a,'Manage profile',16,136,272,None,'AtSign','Panel')
    button(a,'Linked devices',16,184,272,None,'Monitor','Panel')
    go_back('navroom' if small and joined else 'room' if joined else 'nav' if small else 'general')


def settings(p):
    dim(p)
    w, h = min(W-40, 800), min(H-40, 584)
    a = box(p, 'Settings', (W-w)/2, (H-h)/2, w, h, 'Panel', 18, 'Edge')
    txt(a, 'Settings', 24, 22, 240, 2)
    to = 'room' if k == 'audio' and joined else 'navroom' if small and joined else 'room' if joined else 'nav' if small else 'general'
    ib(a,'Close','X',w-54,20,to)
    go_back(to)
    line(a,0,74,w)
    for i, (name, icon_name, target) in enumerate([
        ('Audio','Headphones','audio'),('Display','Monitor',None),
        ('Notifications','Bell','prefs'), ('Updates and build','Download','updates'),
        ('Help','CircleHelp','help')]):
        on = k == target or (target == 'prefs' and k == 'quiet')
        item = box(a, name, 12, 92+i*46, 202, 42, 'Voice tint' if on else None, 9, target=target)
        icon(item,icon_name,12,12,18,'Mint' if on else 'Secondary')
        txt(item,name,40,11,150,5,'Mint' if on else 'Secondary')
        if target == 'updates':
            dot(item,'Update available',184,17,8,'Coral')
        if on:
            txt(a,name,246,102,w-280,3)
    line(a,226,75,1,h-75)
    if k in ('prefs','quiet','audio'):
        rows = [('Input device','System default'),('Output device','System default'),
                ('Microphone mode','Voice activation')] if k == 'audio' else [
            ('Desktop notifications',True),('Room message previews',k == 'prefs'),
            ('Notification sounds',True)]
        for i,(name,value) in enumerate(rows):
            y = 153+i*74
            txt(a,name,246,y,w-345,5)
            if isinstance(value,str):
                txt(a,value,246,y+24,220,6,'Muted')
            else:
                switch = box(a,name,w-72,y-3,44,26,'Mint' if value else 'Edge',13,
                             target=('quiet' if value else 'prefs') if i == 1 else None)
                dot(switch,'Switch',21 if value else 3,3,20,'Canvas')
            line(a,246,y+50,w-274)
        txt(a, 'Check your headset before joining voice.' if k == 'audio' else
            'Unread badges stay on. Sharing a screen or window always hides message previews.',
            246,382,w-274,6,'Secondary',lines=3)
        primary(a,'Save settings',w-176,h-64,149,to)
    elif k == 'updates':
        txt(a,'An update is available',246,162,w-282,4)
        txt(a,'Installed · 0.1.4-alpha.3',246,202,w-282,6,'Muted')
        primary(a,'Download update',246,254,182,None,'Download')
        button(a,'Build details',246,312,152,None,'Info')
    else:
        for i, label in enumerate(['Join a server','Fix a microphone','Link another computer',
                                   'User guide','Report a problem','Guided voice tests']):
            button(a,label,246,149+55*i,w-274,None,'ArrowUpRight')


def tile(p, who, x, y, w, h, speaking=False, actions=False, broad=False):
    area = {
        'Mina':('23413f','152a2e'), 'Owen':('37314f','211f36'),
        'Alex':('49382d','282128'), 'Jules':('4a3036','2f222d')
    }.get(who, ('273948','1a2733'))
    a = box(p, who+' · '+('Speaking' if speaking else 'Listening'), x, y, w, h,
            area, 15, '86dac3' if speaking else None, weight=2)
    s = min(114, h*.37, w*.32)
    cx, cy = w/2, h/2-3
    if speaking:
        g = s*1.75
        gradient(box(a,'Voice halo',cx-g/2,cy-g/2,g,g), '8effd7','74e6ce', True)
    avatar(a,who,cx-s/2,cy-s/2,s)
    name = 'Alex (you)' if who == 'Alex' else who
    if len(name) > 15:
        name = 'Frederick…'
    tx = 11 if h < 180 else 17
    ty = h-32 if h < 180 else h-40
    if speaking:
        icon(a,'AudioLines',tx,ty,20,'86dac3')
        tx += 26
    txt(a,name,tx,ty,w-tx-8,5,'f2f5f6')
    if who == 'Jules' or (who == 'Alex' and muted) or who == 'Kai':
        icon(a,'HeadphoneOff' if who == 'Kai' or (who == 'Alex' and deaf) else 'MicOff',
             w-36,ty,19,'ffaba5')
    broadcasting = ((who == 'Alex' and sharing) or
                    (who in ('Mina','Owen') and live and k not in ('only','growing')))
    if broadcasting:
        stopped = who == 'Alex' and paused
        flag = badge(a,'PAUSED' if stopped else 'LIVE',12,12,68 if stopped else 46,stopped)
        target = ('switch' if paused else 'preview') if who == 'Alex' else (
            'both' if sharing else 'watch' if who == 'Mina' else 'multi')
        link(flag, target)
        if actions or (who == 'Alex' and sharing and w > 195):
            label = ('Change source' if stopped else 'Preview') if who == 'Alex' else 'Watch'
            size = 138 if stopped else 100 if who == 'Alex' else 92
            button(a,label,w-size-11,10,size,target,'Eye','151c24','f2f5f6',32,'586571')
    if who == 'Alex' and k == 'preview':
        preview = box(a,'Local preview',0,0,w,h,'11161c',15)
        picture(preview,'Owen' if studio else 'Jules',0,0,w,h)
        badge(preview,'LIVE',12,12,46)
        button(preview,'Only you · '+('Studio' if studio else 'Screen 1'),10,h-46,172,None,
               'Eye','171e26','f2f5f6')
        ib(preview,'Close preview','X',w-48,9,'private','171e26','f2f5f6')
        go_back('private')
        return
    if who == 'Mina':
        link(a,'watch' if actions else 'hover' if k in ('room','speak') else 'speak')
    elif who == 'Owen':
        link(a,'multi')
    elif who == 'Jules':
        link(a,'peek' if not sharing else 'private')
    elif who == 'Alex':
        link(a, 'growing' if solo else 'speak' if k == 'growing' else 'timer')


def people(p, w, h):
    ids = ['Mina','Owen','Jules','Alex']
    if solo:
        ids = ['Alex']
    if k == 'growing':
        ids = ['Mina','Alex']
    if k == 'crowd':
        ids += ['Bea','Kai','Eli','Ada','Frederick Waters']
    cols = 3 if k == 'crowd' else 1 if solo else 2
    rows = len(ids)//cols
    gap = 10 if small else 14
    side = 14 if small else 22
    top = 74 if small else 82
    bottom = 81 if small else 102
    totalw = min(w-2*side, 680 if solo else w)
    totalh = h-top-bottom-(44 if solo else 0)
    th = min((totalh-gap*(rows-1))/rows, totalw/cols*.78)
    tw = (totalw-gap*(cols-1))/cols
    sy = top+(totalh-(rows*th+(rows-1)*gap))/2
    for i, who in enumerate(ids):
        tile(p,who,(w-totalw)/2+(i%cols)*(tw+gap),sy+(i//cols)*(th+gap),tw,th,
             who == 'Mina' or (k in ('speak','crowd') and who == 'Owen'), k == 'hover' and who == 'Mina')
    if solo:
        button(p,'Invite friends',(w-162)/2,sy+th+9,162,None,'UserPlus')
    if k == 'hover':
        link(frame, 'room', 'keyPress', key='Escape')
    if k == 'peek':
        a = box(p,'Incoming message',w-310,74,294,76,'Raised',13,'Edge','chat')
        avatar(a,'Owen',14,19,36)
        txt(a,'Owen · Green Room',62,12,212)
        txt(a,'One more for the first run?',62,37,216,6,'Secondary')
        link(frame, 'badge', 'afterDelay', True, ms=3000)


def toolbar(p, w, h):
    if k in ('idle','videoidle'):
        a = box(p,'Move pointer or tap',0,h-80,w,80,target='videotimer' if viewing else 'timer')
        link(a,'videotimer' if viewing else 'timer','mouseEnter')
        link(frame,'focus','keyPress',key='Tab')
        return
    compact = small
    width = 268 if compact else 302
    x, y = (w-width)/2, h-(68 if compact else 82)
    bar = box(p,'Room controls',x,y,width,56,'Raised',20,'Edge')
    for i,(name,sym,target,on) in enumerate([
        ('Microphone','MicOff' if muted else 'Mic','room' if muted else 'muted',muted),
        ('Deafen','HeadphoneOff' if deaf else 'Headphones','room' if deaf else 'deafened',deaf),
        ('Share screen','ScreenShare','preview' if sharing else 'picker',sharing),
        ('More','Ellipsis','focus' if k == 'more' else 'more',k == 'more'),
        ('Leave voice','PhoneOff','before',False)]):
        bx = 10+i*(width-60)/4
        ib(bar,name,sym,bx,8,target,'Coral' if i==4 else 'Rose tint' if on and i<2 else
           'Voice tint' if on else 'Panel','On coral' if i==4 else 'Alert' if on and i<2 else
           'Mint' if on else 'Ink',40,k=='focus' and i==3)
    link(frame,'focus','keyPress',key='Tab')
    if k in ('timer','videotimer'):
        link(frame,'videoidle' if viewing else 'idle','afterDelay',True,ms=3000)
    if k == 'focus':
        button(p,'More', x+width-139,y-42,74,'more', h=32)
    if k == 'more':
        a = box(p,'More actions',x+width-212,y-106,210,98,'Raised',12,'Edge')
        button(a,'Audio settings',8,8,194,'audio','AudioLines','Hover')
        button(a,'Invite friends',8,52,194,None,'UserPlus')
        go_back('focus')


PANEL_EXIT = {'watchchat':'watch', 'larger':'watch', 'bigchat':'big',
              'gridchat':'multi', 'roster':'general','dm':'general',
              'result':'browse','second':'browse', 'actions':'members', 'filters':'search'}


def sidebar(p, w):
    close = PANEL_EXIT.get(k, 'room')
    h = H-(54 if compact_bar else 0)
    if small and not viewing:
        box(p,'Drawer background',0,0,W-w,h,'05080c',target=close)['opacity'] = .58
    a = box(p,panel,W-w,0,w,h,'Panel')
    line(a,0,0,1,h)
    txt(a,panel,18,17,w-130,3)
    ib(a,'Close '+panel,'X',w-48,12,close)
    go_back(close)
    if small:
        for i,(name,sym,target) in enumerate([
            ('Room chat','MessageSquare',chat_target), ('Search','Search','search'),
            ('Members','Users',member_target)]):
            if name != 'Room chat' or joined:
                ib(a,name,sym,w-172+i*39,12,target,
                   'Voice tint' if panel == name else None,'Mint' if panel == name else 'Secondary')
    line(a,0,59,w)
    if panel == 'Room chat':
        y = h-92
        if k == 'sent':
            message(a,'Alex','19:48','Count me in!',y-56,True)
            y -= 68
        for j, (who,time,body) in enumerate([
            ('Owen','19:47','One more for the first run?'),
            ('Jules','19:45','I’ll grab my headset.'),
            ('Mina','19:44','We’re testing the new map tonight.')]):
            message(a,who,time,body,y-56-72*j,True)
        txt(a, 'Today', 17, y-239, w-34, 7, 'Muted', 'center')
        composer(a,w,h-66,True)
    elif panel == 'Members':
        members(a,w,h)
    else:
        search(a,w,h)
    if not small:
        resize = {'chat':'chatwide','chatwide':'chat','watchchat':'larger','larger':'watchchat',
                  'members':'wider','wider':'members','search':'widersearch','widersearch':'search'}.get(k)
        grip = box(a,'Resize '+panel,0,66,8,h-75,target=resize)
        box(grip,'Handle',1,h/2-86,3,46,'Muted',2)
        link(grip,resize,'onDrag')


def members(p,w,h):
    people = [('Admins',['Mina']),('Members',['Owen','Jules','Alex','Noah','Bea','Sam','Liv','Kai','Eli','Ada'])]
    if k == 'dm':
        people = [('Participants',['Mina','Alex'])]
    if k == 'scroll':
        people = [('Members',['Jules','Alex','Noah','Bea','Sam','Liv','Kai','Eli','Ada'])]
    y = 78
    for role,names in people:
        txt(p,role.upper()+'   '+str(len(names)),18,y,w-42,7,'Muted')
        y += 29
        for who in names:
            if y+53 > h:
                break
            row = box(p,who,9,y,w-20,52,'Hover' if k == 'actions' and who == 'Mina' else None,
                      9,target='actions' if who=='Mina' else 'scroll' if who=='Jules' else None)
            avatar(row,who,8,8,36)
            status(row,34,32,'Panel')
            txt(row,who,56,5,96)
            txt(row,'In voice' if who in ('Mina','Owen','Jules') or (who=='Alex' and joined)
                else 'Online',56,26,98,7,'Muted')
            if who in ('Mina','Owen'):
                badge(row,'LIVE',w-155,15,45)
                if joined:
                    button(row,'Watch',w-103,10,75,'watch' if who == 'Mina' else 'multi',
                           bg='Voice tint',fg='Mint',h=32)
            y += 54
        y += 15
    if k == 'actions':
        menu = box(p,'Mina · Member actions',18,164,w-36,147,'Raised',12,'Edge')
        for j,(text,sym,act) in enumerate([('Message Mina','MessageSquare','dm'),
                                           ('Watch screen','Monitor','watch'),
                                           ('View profile','AtSign',None)]):
            button(menu,text,9,8+j*45,w-54,act,sym,'Hover' if j==0 else 'Raised')
    if k not in ('actions','dm'):
        sc = box(p,'Roster scroll',w-7,69,6,h-74,target='members' if k=='scroll' else 'scroll')
        box(sc,'Position',0,h-219 if k=='scroll' else 5,4,138,'Muted',3)


def search(p,w,h):
    txt(p,'This server · Visible conversations',17,74,w-34,6,'Muted')
    q = box(p,'Search words',16,104,w-83,42,'Canvas',9,'Focus' if k=='search' else 'Edge','loading')
    icon(q,'Search',11,12,18,'Muted')
    txt(q,'sunsets' if k=='empty' else 'sunset',40,10,w-146,4)
    ib(p,'Filters','SlidersHorizontal',w-58,104,'search' if k=='filters' else 'filters',
       'Voice tint' if k=='filters' else 'Raised','Mint' if k=='filters' else 'Ink',42)
    if k == 'filters':
        for j,(name,hint) in enumerate([('Channel','All conversations'),('From','Anyone'),
                ('After (UTC)','Choose date'),('Before (UTC)','Choose date'),('Contains','Any content')]):
            x, y = 16+(j%2)*(w-20)/2, 161+j//2*70
            txt(p,name,x,y,155,6,'Secondary')
            b = box(p,name,x,y+23,(w-44)/2,39,'Canvas',8,'Edge')
            txt(b,hint,9,9,(w-44)/2-30,6,'Ink')
            icon(b,'ChevronDown',b['width']-24,11,15)
        primary(p,'Search',w/2+5,302,w/2-22,'loading')
        return
    if k in ('empty','loading','error'):
        text = {'empty':'No results for “sunsets”','loading':'Searching…','error':'Couldn’t load results'}[k]
        txt(p,text,20,214,w-40,5,'Secondary','center')
        if k == 'loading':
            link(frame,'search','afterDelay',False,ms=850)
        else:
            button(p,'Try again' if k == 'error' else 'Edit search',w/2-73,261,146,'loading','RefreshCw')
        return
    txt(p,'2 results · Newest first',17,165,w-32,6,'Muted')
    for j,(name,who,time,body,action) in enumerate([
            ('music','Owen','19:38','The sunset mix is ready for tonight.','second'),
            ('general','Mina','19:32','Made it just in time for sunset.','result')]):
        card = box(p,'Result · '+name,15,199+120*j,w-30,110,
                   'Voice tint' if k==action else 'Raised',11,
                   'Focus' if k=='search' and j==0 else 'Mint' if k==action else None,action)
        icon(card,'Hash',12,11,16,'Muted')
        txt(card,name,34,9,w-94,5,'Secondary')
        message(card,who,time,body,41,True)
    link(frame,'second','keyPress',key='Enter')


CINEMA = {'watch':'cinema','watchchat':'cinemachat','multi':'cinemagrid',
          'big':'cinemafocus','owen':'cinemaowen','bigchat':'cinemabigchat',
          'gridchat':'cinemagridchat','strip':'cinemastrip','nostrip':'cinemahidden',
          'larger':'cinemawide','three':'cinemathree'}
RESTORE = {v:t for t,v in CINEMA.items()}


def picture(p, who, x, y, w, h, target=None, tag=False, inactive=False):
    film = box(p,who+' · Picture',x,y,w,h,'090e14',10,target=target)
    fw = min(w,h*16/9)
    fh = fw*9/16
    if inactive:
        avatar(film,who,w/2-24,h/2-47,48)
        txt(film,'Sharing paused',0,h/2+13,w,5,'f2f5f6','center')
    else:
        art(film,who,(w-fw)/2,(h-fh)/2,fw)
    if tag:
        badge(film,who,(w-fw)/2+9,(h+fh)/2-32,58,True)
    return film


def participants(p,w,y):
    margin = 12 if small else 18
    tw = min(218,(w-2*margin-24)/4)
    th = 50 if small else 68
    for i,who in enumerate(('Mina','Owen','Jules','Alex')):
        tile = box(p,who+' · Participant',(w-tw*4-24)/2+i*(tw+8),y,tw,th,
                   'Voice tint' if i==0 else 'Panel',11,'Mint' if not i else None,
                   'multi' if who=='Owen' and not many else None)
        s = 30 if small else 38
        avatar(tile,who,10,(th-s)/2,s)
        txt(tile,who,s+19,th/2-10,tw-s-37,5,'Mint' if not i else 'Ink')
        if i==2 and k=='multi':
            link(tile,'three')
        if i in (0,2):
            icon(tile,'AudioLines' if not i else 'MicOff',tw-29,th/2-9,18,'Mint' if not i else 'Alert')


def player(p,w,h):
    if small and panel:
        # Keep video clear of the drawer, including at 125%. The voice bar
        # stays below the drawer. Attached playback regains its controls on close.
        space = w-12
        txt(p,'Mina',14,78,w-62)
        ib(p,'Sound','Volume2',w-50,68,'mix')
        ib(p,'Cinema','PanelsTopLeft',w-94,68,CINEMA[k],'Raised')
        picture(p,'Mina',6,112,space,space*9/16,'watch')
        if selected:
            button(p,'Owen',12,128+space*9/16,102,'owen','Monitor')
        elif many:
            picture(p,'Owen',6,126+space*9/16,space,space*9/16,'big')
        else:
            for i,name in enumerate(('Mina','Owen','Jules','Alex')):
                avatar(p,name,14+i*43,130+space*9/16,34)
        return
    if full:
        target = 'big' if k=='fullfocus' else 'watch'
        picture(p,'Mina',0,0,w,h,target)
        bar = box(p,'Fullscreen controls',(w-318)/2,h-74,318,54,'Panel',18,'Edge')
        txt(bar,'Mina',20,16,86)
        ib(bar,'Volume','Volume2',116,9,'mix')
        button(bar,'Exit fullscreen',162,9,146,target,'Minimize')
        go_back(target)
        return
    origin = RESTORE.get(k,k)
    other = origin == 'owen'
    focus = 'Owen' if other else 'Mina'
    secondary = 'Mina' if other else 'Owen'
    three = origin == 'three'
    more = origin in ('three','big','owen','multi','gridchat','bigchat','nostrip')
    focused = origin in ('big','owen','bigchat','nostrip')
    mini = small and focused
    sy = 8 if cinema else 66
    toggle = ('gridchat' if origin=='bigchat' else 'multi') if focused else (
        'bigchat' if origin=='gridchat' else 'big')
    if cinema:
        toggle = CINEMA[toggle]
    margin = 12 if small else 18
    right = w-margin
    tools = [('Stop watching','X','room'),('Fullscreen','Maximize','fullfocus' if focused else 'full'),
             ('Pop out','PictureInPicture2','popup')]
    for name,sym,target in tools:
        right -= 38
        ib(p,name,sym,right,sy,target)
    right -= 128
    button(p,'Exit cinema' if cinema else 'Cinema',right,sy,122,
           origin if cinema else CINEMA.get(k,'cinema'),'PanelsTopLeft')
    if cinema:
        go_back(origin)
    else:
        right -= 45
        ib(p,'Hide people' if strip else 'Show people','UsersRound',right,sy,
           ('nostrip' if focused else 'strip') if strip else 'big' if focused else 'watch',
           'Voice tint' if strip else 'Raised','Mint' if strip else 'Secondary')
    if more:
        right -= 86
        button(p,'Grid' if focused else 'Focus',right,sy,80,toggle,
               'LayoutGrid' if focused else 'Maximize')
    title = focus if not more or focused else '3 shares' if three else '2 shares'
    txt(p,title,margin+2,sy+8,76)
    ib(p,'Sound · 50%','Volume2',margin+80,sy,'mix')
    if mini:
        button(p,secondary,margin+128,sy,94,('cinemafocus' if other else 'cinemaowen')
               if cinema else 'big' if other else 'owen')
    x, y = margin, sy+44
    bottom = h-(12 if cinema else 78 if small else 96)
    if strip:
        bottom -= 60 if small else 80
        participants(p,w,bottom+(10 if small else 12))
    fw, fh = w-2*x, bottom-y
    if more and not focused:
        tw = (fw-10)/2
        th = (fh-10)/2 if three else min(fh,tw*9/16)
        if not three:
            y += (fh-th)/2
        for i,who in enumerate(('Mina','Owen','Jules')[:3 if three else 2]):
            target = 'owen' if i == 1 else 'bigchat' if origin=='gridchat' else 'big'
            picture(p,who,x+(tw/2 if i==2 else i*(tw+10)),y+(th+10 if i==2 else 0),tw,
                    th,CINEMA[target] if cinema else target,True)
    else:
        rail = (min(208,w*.21)+10) if focused and not small else 0
        picture(p,focus,x,y,fw-rail,fh,toggle if focused else CINEMA.get(k,'cinema') if not cinema else origin,
                inactive=k=='slate')
        if rail:
            pic = rail-10
            target = 'big' if other else 'owen'
            picture(p,secondary,x+fw-pic,y+(fh-min(fh,(fw-rail)*9/16))/2,pic,pic*9/16,CINEMA[target] if cinema else target,True)
    if k == 'mix':
        a = box(p,'Mina · Sound',x+22,sy+43,276,167,'Raised',13,'Edge')
        txt(a,'Mina · Sound',16,16,160)
        txt(a,'50%',201,16,56,5,'Mint','right')
        box(a,'Track',20,60,236,5,'Edge',3)
        box(a,'Volume',20,60,118,5,'Mint',3)
        dot(a,'50%',129,54,17,'Mint')
        button(a,'Mute',16,85,106,'watch','VolumeX','Panel')
        txt(a,'Lower sound during conversation',16,132,220,6)
        box(a,'Off',239,132,23,20,'Panel',5,'Edge')
        go_back('watch')


def mini_player(p,w,h):
    tw = 254 if small else 318
    th = tw*9/16
    target = 'watchchat' if k == 'mini' else 'watch'
    a = box(p,'Mini player',w-tw-18,h-th-139,tw,tw*9/16+48,'Panel',13,'Edge')
    picture(a,'Mina',0,0,tw,th,target)
    icon(a,'GripVertical',9,th+13,18)
    txt(a,'Mina',33,th+12,63)
    ib(a,'Return to room','Maximize',tw-117,th+5,target)
    ib(a,'Pop out','PictureInPicture2',tw-78,th+5,'popup')
    ib(a,'Stop watching','X',tw-40,th+5,'browse')


def picker(p):
    dim(p)
    w, h = min(W-40,644),min(H-32,528)
    a = box(p,'Share screen',(W-w)/2,(H-h)/2,w,h,'Panel',16,'Edge')
    change = k == 'switch'
    cancel = 'paused' if change else 'room'
    txt(a,'Change source' if change else 'Share screen',22,17,w-99,2)
    ib(a,'Cancel','X',w-53,16,cancel)
    go_back(cancel)
    window = k == 'window' or change
    for j,label in enumerate(('Screens','Windows')):
        on = j == window
        button(a,label,22+j*117,66,110,'window' if j else 'picker',None,
               'Voice tint' if on else 'Raised','Mint' if on else 'Secondary')
    button(a,'Refresh',w-140,66,118,None,'RefreshCw')
    for j,who in enumerate(('Owen','Jules') if window else ('Jules',)):
        tw = (w-58)/2
        x = 22+j*(tw+14)
        name = ('Studio','Rally')[j] if window else 'Screen 1'
        chosen = j==0 and k!='picker'
        b = box(a,name,x,119,tw,tw*9/16+42,'Canvas',11,
                'Mint' if chosen else 'Edge','window' if window else 'source',2 if chosen else 1)
        picture(b,who,5,5,tw-10,(tw-10)*9/16)
        txt(b,name,14,b['height']-33,tw-54)
        if chosen:
            icon(b,'Check',tw-33,b['height']-32,18,'Mint')
    txt(a,'Share sound',22,346,150)
    toggle = box(a,'Off' if change else 'On',145,344,42,24,'Edge' if change else 'Mint',12)
    dot(toggle,'Switch',3 if change else 21,3,18,'Canvas')
    txt(a,'Other Studio windows may also be audible.' if window else
        'Computer audio includes other apps and alerts. Sideband is excluded.',
        22,377,w-44,6,'Secondary')
    if change:
        txt(a,'Sharing stays paused until you resume.',22,404,w-44,6,'Mint')
    line(a,0,h-77,w)
    button(a,'1080p · 60 FPS',22,h-57,169,None,'ChevronDown')
    button(a,'Cursor on',202,h-57,118,None,'Check')
    button(a,'Cancel',w-247,h-57,96,cancel)
    button(a,'Resume' if change else 'Share',w-138,h-57,116,'live' if k!='picker' else None,
           bg='Raised' if k=='picker' else 'Coral',fg='Muted' if k=='picker' else 'On coral')


def extras(p,w,h):
    if source:
        picker(frame)
    if watching:
        mini_player(p,w,h)
    if k in ('paused','lost') and not viewing:
        a = box(p,'Private',w/2-185,76,370,56,'Panel',11,'Edge')
        txt(a,'Source unavailable' if k=='lost' else 'Sharing paused',16,17,176)
        button(a,'Change source',190,10,169,'switch','RefreshCw')

    if k == 'popup':
        dim(frame)
        a = box(frame,'Separate viewer',W*.09,H*.09,W*.82,H*.82,'Panel',13,'Edge')
        txt(a,'Mina · Green Room',19,17,230)
        button(a,'Return to room',a['width']-230,9,168,'watch','ArrowLeft')
        ib(a,'Close viewer','X',a['width']-49,9,'room')
        picture(a,'Mina',5,54,a['width']-10,a['height']-60,'watch')
        go_back('watch')


# Keep presentations finite. Model explicit return paths instead of sending
# someone into voice when selecting a search result or a menu in General.
groups[0][1].extend([('prepared:mute','Account · Prepared mic off'),('prepared:deaf','Account · Prepared deafen')])
mobile_only.update(('prepared:mute','prepared:deaf'))
groups[1][1].append(('read:audio','Settings · Before joining'))
groups[4][1].append(('wider', 'Members · Resized'))
groups[5][1].append(('widersearch', 'Search · Resized'))
desktop_only.update(('wider','widersearch'))
groups[6][1].extend([('videotimer','Controls · Watching'),('videoidle','Controls · Video at rest')])
groups[7][1].extend(('view:'+s,'While watching · '+title) for s,title in
                    [('picker','Choose source'), ('source','Screen'), ('paused','Paused')])
groups[7][1].extend(('studio:'+s,'Window · '+title) for s,title in
                    [('live','Live'),('preview','Local preview'),('private','Badge only'),('paused','Paused')])
groups[5][1].extend(('read:'+s, 'Text search · '+n) for s,n in (
    ('search','Results'), ('filters','Filters'), ('loading','Loading'), ('result','General match'),
    ('second','Music match')))
groups[1][1].extend(('call:'+s, 'In voice · '+n) for s,n in (
    ('prefs','Settings'), ('quiet','Previews off'), ('updates','Updates and build'),
    ('help','Help'), ('account','Account')))
groups[-1][1].extend([
    ('cinemabigchat','Cinema · From focus and chat'),
    ('cinemagridchat','Cinema · From grid and chat'),
    ('cinemastrip','Cinema · From hidden strip'),
    ('cinemahidden','Cinema · From focus without people'),
    ('cinemawide','Cinema · From wider chat'), ('cinemathree','Cinema · Three shares')])
desktop_only.add('cinemawide')
drawers = ['welcome','before','draft','browse','away','other','chat','watch','watchchat',
           'mini','miniclosed','live','private','sending','muted','deafened','multi','big']
labels = dict(s for _, batch in groups for s in batch)
groups.append(('Chat and voice · Compact navigation · #181',
               [('nav:'+s,'Channels · '+labels[s]) for s in drawers]))
mobile_only.update('nav:'+s for s in drawers)
zoom = ['crowd','private','watchchat','filters','sending','members']
groups.append(('Chat and voice · Larger interface · #181',
               [('125:'+s,'125% · '+labels[s]) for s in zoom]))
mobile_only.update('125:'+s for s in zoom)


def destination(mobile, src, target, action):
    cur = dest(src)
    if cur == 'watch' and target == 'picker':
        return 'view:picker'
    if src.startswith('view:') and cur in ('picker','source') and not target.startswith('nav:'):
        return {'source':'view:source', 'picker':'view:picker','room':'watch','live':'both'}.get(target,target)
    if cur == 'both' and target == 'paused':
        return 'view:paused'
    if src == 'view:paused' and target in ('live','ended'):
        return 'both' if target == 'live' else 'watch'
    if (src.startswith('studio:') or cur in ('window','switch')) and target in ('live','preview','private','paused'):
        return 'studio:'+target
    if src in ('mute','deaf') and mobile and target==cur:
        return 'prepared:'+cur
    if src.startswith('prepared:') and target.startswith('nav:'):
        return cur
    if src in ('prefs','quiet','updates','help') and target == 'audio':
        return 'read:audio'
    if target.startswith('nav:') and target not in mobile_only:
        return 'navroom' if connected[mobile,src] else 'nav'
    if src in ('muted','deafened','nav:muted','nav:deafened') and target == 'before':
        return 'deafjoin' if cur=='deafened' else 'mutedjoin'
    if not connected[mobile,src]:
        if target in ('search','filters','loading','second','result'):
            return 'read:'+target
        if target == 'audio':
            return 'read:audio'
        if target == 'widersearch':
            return 'read:search'
        if target == 'browse':
            return 'general'
        if target == 'members':
            return 'roster'
        if target == 'room' and cur not in ('before','draft','failed','mutedjoin','deafjoin'):
            return 'general'
        if target in ('watch','multi','scroll','actions'):
            return None
    elif target in ('account','prefs','quiet','help','updates'):
        return 'call:'+target
    if connected[mobile,src] and target in ('welcome','general','wide','hidden','dm'):
        return None
    if cur in ('live','private','preview','paused','lost','switch','sending','both'):
        if cur == 'both' and action=='Stop watching':
            return 'private'
        if target in ('watch','multi') and action != 'Stop sharing':
            return 'both'
        if target in ('muted','deafened','room','search','members','chat','timer','speak','hover'):
            return None
    if cur in ('watchchat','larger','bigchat','gridchat') and target=='watch' and action=='Room chat':
        return PANEL_EXIT[cur]
    if cur == 'other' and target == 'other' and not mobile:
        return 'only'
    return target


def guide(y):
    name = '→ Interaction plan · Workspace redesign · #181'
    sec = insert(page,dict(deepcopy(node(18068)),name=name,children=[],width=5064,
                           height=1540,transform=[1,0,0,1,0,y]))
    sections[name] = []
    for j,(title,number,start,items) in enumerate(PLANS):
        a = box(sec,title,72+1240*(j%4),75+725*(j//4),1170,654,'Panel',20)
        sections[name].append(title)
        txt(a,number,38,30,1000,5,'Mint')
        txt(a,title,38,66,1068,1)
        for i,(label,body) in enumerate(items):
            top = 146+i*97
            line(a,38,top-12,1094)
            txt(a,label,38,top+6,234,3)
            txt(a,body,275,top+6,854,4,'Secondary',lines=3)
        for idx,mobile in enumerate((False,True)):
            t = button(a,'Try compact' if mobile else 'Try desktop',38+idx*199,574,186,
                       None,'ArrowRight','Raised' if mobile else 'Coral',
                       'Ink' if mobile else 'On coral')
            owner[t['id']] = (mobile,start)
            link(t,start)


PLANS = [
    ('The workspace','#181   /   #167   /   #169','general',[
        ('Open a server','Start on Welcome with no voice connection. Text and voice rooms share the server’s order. The speaker and hash symbols identify the room type.'),
        ('Make space','Drag the channel divider or adjust it by keyboard. Collapse and reopen at the preferred width. Scroll both lists clear of the dock. Keep desktop widths on this device.'),
        ('One account','Open the avatar for profile and device actions. The gear opens Settings, including Notifications, Updates and build, and Help. Announce the update dot. Escape restores focus.'),
        ('Narrow windows','Use Channels for the account dock. A call adds a persistent bar below the conversation. Keep Send visible and preserve voice, drafts and playback when resizing.')]),
    ('Join and return','#171   /   #181','before',[
        ('Read first','Select any unjoined room once to read its chat. Stay in the current call. Keep the room being read distinct from the connected room.'),
        ('Join deliberately','Choose Join voice or double-click the same row in the persistent list. Compact Channels closes on the first selection. Never pass that click through to Join voice.'),
        ('Fresh connection','Show people with chat closed and preserve the message draft. Carry over mute and deafen. On a failed switch show the real connection state. Preserve access restrictions.'),
        ('Come back','Select the active room or the connected-room label once. Restore the people or watched streams and the last panel, including a closed panel. Start fresh after leaving.')]),
    ('People in the room','#181   /   #183','only',[
        ('Alone','Show a solo tile and Invite friends only with permission. Show a grid as friends arrive. Equal tiles reflow for membership and available space.'),
        ('Recognize voices','Keep names readable at rest. Use the avatar colors or fallback initials. Give each speaker a mint outline and a soft glow without moving, enlarging or reordering tiles.'),
        ('Stay informed','Keep mute, deafen, LIVE and PAUSED visible. Hover or focus to reveal participant actions. Retain them during interaction. Watching always requires a choice.'),
        ('Test the room','Check several simultaneous speakers, long names, missing pictures and keyboard navigation. At 125% keep everyone reachable and the voice bar clear of names.')]),
    ('One right panel','#175   /   #181','chat',[
        ('Choose a panel','Room chat, Members and Search replace one another. Switch without losing the draft, reply, reading position, roster position, selection or search filters.'),
        ('Remember widths','Drag each divider or adjust with the keyboard. Save a separate width per panel locally. Use a dismissible drawer on compact screens. Keep the desktop widths.'),
        ('Keep context','Group members by role in channels. List participants in a DM. Preserve presence, actions and Watch. Clear inaccessible data on permission loss or account changes.'),
        ('Dismiss','Escape closes menus first, then the panel. Close restores focus to its opener. Respect reduced motion. Keep native playback out of the drawer and below controls.')]),
    ('Search across chats','#182   /   #175','search',[
        ('Find a message','Search visible conversations on this server. Filter by words, channel, author, date range in UTC and content. Show the newest results first.'),
        ('Read a match','Activate a result by click or Enter. Keep results alongside the highlighted message when they fit. On compact screens go back to results without retyping.'),
        ('Interrupt safely','Switch panels or close Search while waiting. Late results cannot reopen it or cross a server, profile or visibility boundary. Show loading, retry and empty states.'),
        ('Preserve the call','Do not switch voice when navigating to a message. Return via the dock or active room. Keep the query and selected result until the context changes.')]),
    ('Controls at rest','#183   /   #181','timer',[
        ('Reveal','Pointer movement, tap or keyboard focus reveals the floating controls. Center them on the available room, including while a panel is open.'),
        ('Three seconds','Restart the idle timer on activity. Hold while hovering, focusing, using a control or showing a menu. After three idle seconds fade out. Skip the fade with reduced motion.'),
        ('Keyboard','Tab reveals the same actions. Escape returns focus from More. Hidden controls do not intercept clicks. Keep the dock and live privacy controls available.'),
        ('One voice state','Synchronize the toolbar, dock, shortcuts and tray. Respect moderator mute and speaking rights. Deafen silences shared sound too. Voice mute leaves shared audio alone.')]),
    ('Share privately','#184   /   #181','picker',[
        ('Start','Keep the grid or current viewing session. Label your own tile LIVE. No automatic self-view. Preview is local, silent and optional. It never starts a second capture or watch.'),
        ('Unread messages','When chat is closed, incoming messages normally show a brief preview and badge without taking focus or marking read. Disable content in Notifications. Keep the badge.'),
        ('Hide previews','Before sending any frames remove automatic message previews. Keep them hidden while paused, changing source or browsing. This cannot hide apps or chats you open yourself.'),
        ('Stay in control','Keep Pause and Stop one click away. Clear stale pictures on source loss, switch or pause. Only explicit Resume can restart. On stop restore the preference without replaying alerts.')]),
    ('Watch together','#185   /   #104   /   #200','watch',[
        ('Watch','Give the full picture the available space. Resize with the chat panel without cropping. The people strip collapses independently. Preserve per-stream quality and audio choices.'),
        ('Grid and Focus','Start multiple shares in an equal grid. Double-click or use Focus and Grid. Switch streams via live thumbnails or compact names. Participant tiles stay distinct below.'),
        ('Cinema','Hide both sidebars within the window. Restore the prior view, panel, widths and draft on exit. Fullscreen is separate. Escape exits the current mode. Pop out keeps its own window.'),
        ('Browse','Keep the mini player when reading another conversation. Return via the player, active room or dock. Respect paused and ended streams. Never duplicate playback or capture.')])
]



STARTS = [
    ('Workspace','PanelLeftOpen','general','Open Green Room, write a draft and join voice.'),
    ('People','Users','room','Choose Mina’s tile or open Room chat.'),
    ('Panels','MessageSquare','chat','Switch to Members, then search for sunset.'),
    ('Controls','Mic','timer','Wait three seconds. Move to the lower edge.'),
    ('Share a screen','ScreenShare','picker','Pick Screen 1, share and try Preview on Alex.'),
    ('Watch together','Monitor','watch','Watch Owen too, focus a stream and try Cinema.'),
]


def start_board(sec):
    a = box(sec,'Start here · Workspace review',72,80,1440,900,'Canvas')
    sections[sec['name']].append(a['name'])
    page['flows'].append(dict(name=a['name'],start=a['id'],description='Choose a route and size.'))
    icon(a,'Sideband',58,39,55,'Mint')
    txt(a,'SIDEBAND    /    DESIGN REVIEW     181',128,57,550,5,'Mint')
    txt(a,'A night in Green Room',65,117,823,1)
    txt(a,'Follow Alex and friends across chat, voice and screen sharing.',67,176,960,4,'Secondary')
    for i,who in enumerate(('Mina','Owen','Jules','Alex')):
        avatar(a,who,1080+72*i,100,64)
    for i,(name,symbol,start,body) in enumerate(STARTS):
        y = 235+96*i
        line(a,66,y,1306)
        icon(a,symbol,72,y+36,24,'Mint')
        txt(a,name,120,y+34,244,3)
        txt(a,body,378,y+34,560,4,'Secondary')
        for j,mobile in enumerate((False,True)):
            btn = button(a,'Compact' if mobile else 'Desktop',990+194*j,y+29,180,None,
                         'ArrowRight','Coral' if not j and not i else 'Raised',
                         'On coral' if not j and not i else 'Ink',40)
            entrypoints.append((btn,mobile,start))
    line(a,66,810,1306)
    txt(a,'Desktop 1440 × 900     /     Compact 760 × 600',67,841,477,5,'Mint')
    txt(a,'Sample messages and media. Select a picture to simulate a double-click.',560,841,803,6,'Secondary','right')


def build():
    global key, k, W, H, small, frame, light, scale
    pos_y = 0
    for title, states in groups:
        sec = insert(page,dict(deepcopy(node(18068)),name='→ '+title,children=[],
                               transform=[1,0,0,1,0,pos_y]))
        sections[sec['name']] = []
        yy = 80
        if len(sections)==1:
            start_board(sec)
            yy += 996
        for small in (False,True):
            usable = [(s, name) for s,name in states if s not in (desktop_only if small else mobile_only)]
            if not usable:
                continue
            cols = 6 if small else 3
            for i,(key, name) in enumerate(usable):
                k = dest(key)
                light = k in ('light','lightroom')
                scale = 1.25 if key.startswith('125:') else 1
                W,H = (760/scale,600/scale) if small else (1440,900)
                room_flags(k)
                label = name + (' · compact' if small else ' · desktop')
                frame = box(sec,label,72+(i%cols)*(832 if small else 1664),
                            yy+(i//cols)*(696 if small else 996), W,H,'Canvas')
                frames[small,key] = frame
                sections[sec['name']].append(label)
                connected[small,key] = joined
                render()
                if scale != 1:
                    frame['width'],frame['height'] = 760,600
                    for c in frame['children']:
                        node(c)['transform'] = [a*scale for a in node(c)['transform']]
                if i == 0 or key in ('room','watch','live','chat','bigchat','only'):
                    page['flows'].append(dict(name=label,start=frame['id'],description=title))
            yy += ((len(usable)+cols-1)//cols)*(696 if small else 996)
        sec.update(width=5064, height=yy)
        pos_y += yy + 164
    return pos_y


def render():
    left = 0 if small or cinema or full else 66 if k == 'hidden' else 418 if k == 'wide' else 322
    rw = {'Room chat':386, 'Members':314, 'Search':414}.get(panel,0)
    if k in ('chatwide','larger','wider','widersearch'):
        rw = 490
    if small and panel:
        rw = min(382,W-62)
    width = W-left-(rw if panel and (not small or viewing) else 0)
    height = H-(54 if compact_bar else 0)
    if left:
        navigation(frame,left)
    main = box(frame,'Conversation',left,0,width,height,'Canvas')
    if not (full or cinema):
        header(main,width)
    if k == 'welcome':
        welcome(main,width,height)
    elif in_chat:
        thread(main,width,height)
    elif viewing:
        player(main,width,height)
    else:
        people(main,width,height)
    if joined and not in_chat and not (cinema or full or (viewing and small and panel)):
        toolbar(main,width,height)
    if compact_bar:
        voice_dock(frame,W,True)
    if panel:
        sidebar(frame,rw)
    if small and nav:
        dim(frame)
        box(frame,'Dismiss Channels',330,0,W-330,H,target=k)
        navigation(frame,330)
        go_back(k)
    if account:
        account_card(frame)
    if k in ('audio','prefs','quiet','help','updates'):
        settings(frame)
    extras(main,width,height)


def wire():
    for it,target,trigger,fade in links:
        mobile,src = owner[it['id']]
        target = destination(mobile, src, target, it['name'])
        if not target:
            continue
        if (mobile,target) not in frames:
            raise ValueError((it['name'],mobile,target))
        it.setdefault('interactions',[]).append(dict(trigger=trigger,
            actions=[dict(type='navigate',dest=frames[mobile,target]['id'])],
            transition={'type':'dissolve' if fade else 'instant'},
            duration_ms=150 if fade else 300,easing='easeOut'))


def promote():
    """Keep reviewed IDs, prototype destinations and the other page contents intact."""
    destinations = {node(i)['name']:node(i) for i in doc['pages']}
    next_y = {}
    locations = {}
    for group_id in page['children']:
        group = node(group_id)
        theme, name = group['name'].removeprefix('→ ').split(' · ', 1)
        target = destinations[theme]
        if theme not in next_y:
            next_y[theme] = max(node(k).get('transform', [0]*6)[5]+node(k)['height']
                                for k in target['children']) + 200
        group.update(name=name, parent=target['id'],transform=[1,0,0,1,0,next_y[theme]])
        next_y[theme] += group['height'] + 180
        target['children'].append(group_id)
        for child in group['children']:
            locations[child] = target['id']
    # Preserve historical states and comments but retire their old starting points.
    past = {11807,47355,47359,47360,47362,47358,69735,77080,165980,202115}
    retired = set()
    for k in past:
        old = node(k)
        if not old['name'].startswith('Archive · '):
            old['name'] = 'Archive · '+old['name']
        retired.update(i['id'] for i in walk(old))
    for name in next_y:
        target = destinations[name]
        new = [dict(f,name=f['name'].replace('Workspace review','Workspace'),
                    description=f['description'].removeprefix('→ '))
               for f in page['flows'] if locations[f['start']] == target['id']]
        target['flows'] = new+[f for f in target['flows'] if f['start'] not in retired]
    doc['pages'].remove(page['id'])
    del nodes[str(page['id'])]
    doc['current_page'] = destinations['Chat and voice']['id']


def write():
    result = BytesIO()
    with zipfile.ZipFile(result,'w') as archive:
        for entry,raw in entries:
            if entry.filename == 'document.json':
                raw = json.dumps(doc,ensure_ascii=False,separators=(',',':')).encode()
            archive.writestr(entry,raw)
    assert zipfile.ZipFile(result).testzip() is None
    assert sha256(WORKSPACE.read_bytes()).digest() == digest, 'Workspace changed while building'
    WORKSPACE.write_bytes(result.getvalue())
    print(len(nodes),'nodes in workspace')



def validate():
    paths = {f['id']:path for path,f in frames.items()}
    assert len(paths)==len(frames)
    assert len(set(f['name'] for f in frames.values()))==len(frames)
    paths_in_doc = set(it['id'] for it in walk(page) if it['type']=='frame')
    assert all(flow['start'] in paths_in_doc for flow in page['flows'])
    interactions = 0
    routes = {path:set() for path in frames}
    for item in walk(page):
        for c in item.get('children',[]):
            assert node(c)['parent'] == item['id']
        for action in item.get('interactions',[]):
            interactions += 1
            target = paths[action['actions'][0]['dest']]
            src = owner[item['id']]
            assert src[0] == target[0]
            routes[src].add(target[1])
            if not connected[src] and connected[target]:
                assert item['name'] in ('Green Room','Join voice','Couldn’t join. Try again'), (src,item['name'],target)
    for mobile in (False,True):
        nav = 'nav ' if mobile else ''
        drawer = 'nav:watchchat ' if mobile else ''
        back = 'nav:mini ' if mobile else ''
        for route in [
            'general '+nav+'before draft room chat members search second search result',
            'room '+('navroom ' if mobile else '')+'browse '+('nav:browse ' if mobile else '')+'room',
            'room timer idle timer more focus',
            'room picker source live preview private paused live ended',
            'watch view:picker view:source both view:paused both watch',
            'room picker window studio:live studio:preview studio:private studio:paused',
            'watch watchchat '+drawer+'mini '+back+'watchchat watch',
            'watch multi three',
            'watch multi big bigchat cinemabigchat bigchat big multi cinemagrid multi',
            'general '+nav+'prefs quiet updates help',
            'general '+nav+'mute mutedjoin muted',
            'general '+nav+'deaf deafjoin deafened',
            'room peek badge chat',
        ]:
            steps = route.split()
            for a,b in zip(steps,steps[1:]):
                assert b in routes[mobile,a], (mobile,a,b,routes[mobile,a])
    print(len(frames),'UI states,',interactions,'wired interactions')


entrypoints = []
connected = {}
bottom = build()
owner = {it['id']:path for path,f in frames.items() for it in walk(f)}
guide(bottom)
wire()
for btn,mobile,target in entrypoints:
    btn['interactions'] = [dict(trigger=dict(type='onClick'),
        actions=[dict(type='navigate',dest=frames[mobile,target]['id'])],
        transition=dict(type='instant'), duration_ms=300, easing='easeOut')]
    owner[btn['id']] = (mobile,target)
validate()
promote()
write()


def index():
    guide = """# Workspace redesign review

Open the [Sideband workspace](../Sideband%20workspace.figcraft) in FigCraft. Choose **Chat and voice**, expand **Workspace · #181** and select **Start here · Workspace review**. Use Shift+2 to fit the selection, then Present. Choose a row and Desktop or Compact. To examine one state directly, use the section and full layer name below.

The approved designs span Chat and voice, Settings and Interaction plan. Each heading below gives the page and section.

## Suggested walkthrough

1. From General, open Green Room once. On compact screens open Channels first. Select the composer to enter “Count me in!”, then Join voice. Open Room chat to recover the draft. On desktop, selecting the same room again simulates double-clicking the persistent row.
2. Try the avatar, gear and pre-join controls from General. Use the channel divider to widen the list, collapse it and reopen. Open Backstage while talking in Green Room, then use Join voice to see the solo state. Select Alex twice to simulate people arriving and speaking.
3. In People, select Mina for tile actions, Jules for an incoming message or Alex for the idle timer. The preview expires with a badge. Open Room chat, Members and Search in turn. Choose a sunset result, then the other. Compact uses Back to results. Try Escape and the close controls.
4. In Controls, wait three seconds and point to or tap the lower edge. Try Tab and More. The timed transitions run on the two timer examples. The remaining frames hold still for inspection.
5. In Share a screen, select Screen 1 and Share. On Alex’s tile select Preview, then close it to simulate a private incoming message. The badge remains. Try Pause, Change source, Resume and Stop sharing. Repeat with the Studio window.
6. In Watch together, open chat, then general. Return from the mini player or connected-room label. Choose Watch beside Owen or select him in the people strip. Select Jules in the strip for the third stream example. Use Focus, try the other picture, open chat, enter Cinema and exit. Compare separate fullscreen and pop-out examples.

## How to read the prototype

Desktop is 1440 × 900. Compact is 760 × 600. The larger-interface section shows 125% at the same window size. A click on a grid picture stands in for a double-click. The divider demonstrates preset widths. Typing, roster scrolling, device and permission changes, updates, audio, playback, native windows, external notifications and system shortcuts are simulated. Use the named frames for alternate states. Only the illustrated routes are connected. Settings and the source picker show relevant controls and example content. No microphone, capture, download, installation or server action occurs.

## Replay

On the pre-redesign workspace at 0dcca8d with the desktop dependencies installed and FigCraft CLI 0.18.1 on PATH, run [the replay script](workspace-redesign.py) with `python3 docs/design/replay/workspace-redesign.py`. It builds the approved frames, checks the example routes and promotes the sections to the themed pages. Retain review threads and follow the [draft workflow](../README.md#one-workspace-file-and-draft-pages).

## Frame index
"""
    lines = [guide]
    for title,names in sections.items():
        lines += ['### '+title.removeprefix('→ ').replace(' · ', ' → ', 1),'']+['- '+n for n in names]+['']
    (HERE/'workspace-redesign.md').write_text('\n'.join(lines))


index()
