"""Replay from 5404401. Publish all approved sharing and voice flows."""

import json
import zipfile
from copy import deepcopy
from hashlib import sha256
from io import BytesIO
from pathlib import Path

from display_settings import rgb

HERE = Path(__file__).resolve().parent
FILE = HERE.parent / "Sideband workspace.figcraft"
TITLE = "Drafts · Sharing and voice (#198–202, #205)"
digest = sha256(FILE.read_bytes()).digest()
with zipfile.ZipFile(FILE) as z:
    entries = [(entry, z.read(entry)) for entry in z.infolist()]
doc = json.loads(
    next(data for entry, data in entries if entry.filename == "document.json")
)
nodes = doc["nodes"]
colors = {
    v["name"]: (v["id"], next(iter(v["values"].values()))["value"])
    for v in doc["variables"]["variables"]
    if v["collection"] == "VariableCollectionId:1" and v["resolvedType"] == "color"
}


def node(k):
    return nodes[str(k)]


def children(it):
    return [node(k) for k in it.get("children", [])]


def walk(it):
    yield it
    for c in children(it):
        yield from walk(c)


def named(p, label):
    return next(c for c in walk(p) if c["name"] == label and c["type"] != "text")


def remove(it):
    for c in list(walk(it)):
        del nodes[str(c["id"])]


previous_frames = {}
for root in doc["pages"][:]:
    if node(root)["name"] == TITLE:
        draft = node(root)
        assert root == doc["pages"][-1]
        # The first pass shipped quality separately. Reassemble that draft
        # before replay so links from published flows keep their frame IDs.
        if children(draft)[0]["name"].endswith("#199"):
            for page_id in doc["pages"][:-1]:
                parent = node(page_id)
                for sec in children(parent):
                    if sec["name"] not in {
                        "Video checks · #198, #200",
                        "Live quality · #200",
                        "Share quality · #198, #200",
                    }:
                        continue
                    parent["children"].remove(sec["id"])
                    draft["children"].append(sec["id"])
                    parent["flows"] = [
                        f for f in parent["flows"] if f["start"] not in sec["children"]
                    ]
            assert len(children(draft)) == 9
            previous_frames = {
                f["name"]: f["id"] for sec in children(draft) for f in children(sec)
            }
        else:
            assert children(draft)[0]["name"].endswith("#198, #200")
        threads = json.dumps(doc["comments"])
        assert all(str(i["id"]) not in threads for i in walk(node(root)))
        doc["pages"].remove(root)
        remove(node(root))
        if max(map(int, nodes)) < root:
            doc["next_id"] = root


def add(parent, it):
    k = doc["next_id"]
    doc["next_id"] += 1
    it["id"] = k
    nodes[str(k)] = it
    if parent:
        it["parent"] = parent["id"]
        parent["children"].append(k)
    return it


def clone(parent, key, empty=False):
    it = deepcopy(node(key))
    for field in ("interactions", "reactions", "flows"):
        it.pop(field, None)
    add(parent, it)
    copies[key] = it
    if "children" in it:
        it["children"] = []
        if not empty:
            for child in node(key)["children"]:
                clone(it, child)
    return it


def place(it, x, y, scale=1):
    it["transform"] = [scale, 0, 0, scale, x, y]
    return it


def paint(it, token, attr="fill"):
    if token in colors:
        ref, color = colors[token]
        it.setdefault("bound", {})[attr] = ref
    else:
        it.get("bound", {}).pop(attr, None)
        color = rgb(token)
    it[attr + "s"] = [
        {
            "type": "solid",
            "color": color,
            "opacity": 1,
            "visible": True,
            "blend": "normal",
        }
    ]


def box(p, name, x, y, w, h, fill=None, radius=0, border=None):
    assert min(w, h) > 0
    it = add(
        p,
        {
            "type": "frame",
            "name": name,
            "width": w,
            "height": h,
            "clip": True,
            "children": [],
            "corners": {"radii": [radius] * 4, "smoothing": 0},
        },
    )
    if fill:
        paint(it, fill)
    if border:
        paint(it, border, "stroke")
        it["stroke"] = {"weight": 2 if border == "Focus" else 1, "align": "inside"}
    return place(it, x, y)


def text(p, label, x, y, w, style=5, color="Ink", lines=1, align="left"):
    font = deepcopy(doc["styles"][style - 1]["style"])
    font["style_id"] = "S:" + str(style)
    it = add(
        p,
        {
            "name": label,
            "type": "text",
            "characters": label,
            "width": w,
            "height": font["line_height"]["value"] * lines,
            "auto_resize": "height",
            "align_h": align,
            "style": font,
            "styles": {"text": font["style_id"]},
        },
    )
    paint(it, color)
    return place(it, x, y)


copies = {}
page = clone(None, 1964, True)
page.update(name=TITLE, flows=[])
doc["pages"].append(page["id"])
doc["current_page"] = page["id"]


# The reference sizes are logical pixels. At 125% the 608 × 480 viewport
# is drawn inside a 760 × 600 presentation frame.
sizes = {"desktop": (1440, 900, 1), "compact": (760, 600, 1), "125%": (608, 480, 1.25)}
frames, links = {}, []
sections = []
top = 0


def section(title, height):
    global top
    sec = place(clone(page, 227366, True), 0, top)
    sec.update(name="→ " + title, width=3160, height=height)
    sections.append(sec)
    top += height + 128
    return sec


def register(sec, key, title, x, y, w, h, flow=True):
    f = box(sec, title, x, y, w, h, "Canvas")
    assert key not in frames
    frames[key] = f
    if flow:
        page["flows"].append(
            {"name": title, "start": f["id"], "description": sec["name"]}
        )
    return f


def wire(it, dest, key=None):
    if dest:
        links.append(
            (it, dest, {"type": "keyPress", "key": key} if key else {"type": "onClick"})
        )
    return it


def icon(p, key, x, y, size):
    i = clone(p, key)
    return place(i, x, y, size / i["width"])


def line(p, x, y, w):
    return box(p, "Divider", x, y, w, 1, "Edge")


def focus(p, x, y, w, h):
    return box(p, "Keyboard focus", x - 4, y - 4, w + 8, h + 8, None, 11, "Focus")


def button(
    p, title, x, y, w, dest=None, main=False, h=36, active=False, disabled=False
):
    btn = box(
        p,
        title,
        x,
        y,
        w,
        h,
        "Coral" if main else "Raised",
        8,
        "Mint" if active else None if main else "Edge",
    )
    text(
        btn,
        title,
        1,
        h / 2 - 10,
        w - 2,
        5,
        "On coral" if main else "Ink",
        align="center",
    )
    if disabled:
        btn["opacity"] = 0.5
    return wire(btn, dest)


def field(p, label, value, x, y, w, h=40, select=False, state="", target=None):
    text(p, label, x, y, w, 5, "Secondary")
    ctrl = box(
        p, label, x, y + 24, w, h, "Canvas", 8, "Alert" if state == "error" else "Edge"
    )
    text(
        ctrl,
        value,
        x=10,
        y=h / 2 - 10,
        w=w - (40 if select else 20),
        style=5,
        color="Muted" if state == "empty" else "Ink",
    )
    if select:
        icon(ctrl, 227540, w - 26, h / 2 - 8, 16)
    if state == "focus":
        wire(focus(p, x, y + 24, w, h), target)
    return wire(ctrl, target)


def window(sec, key, title, row, mode, start=False):
    w, h, z = sizes[mode]
    x = {"desktop": 48, "compact": 1552, "125%": 2360}[mode]
    f = register(
        sec, (key, mode), title + " · " + mode, x, 72 + row * 972, w * z, h * z, start
    )
    return place(box(f, "Window", 0, 0, w, h, "Canvas"), 0, 0, z)


def overlay(p, w, h):
    box(p, "Backdrop", 0, 0, p["width"], p["height"], "05080c")["opacity"] = 0.68
    return (p["width"] - w) / 2, (p["height"] - h) / 2


def caption(it, value):
    it.update(name=value, characters=value)


def empty(it):
    for c in children(it):
        remove(c)
    it["children"] = []


def screen(p, mode, state):
    base = {
        "ready": (263989, 269180),
        "live": (261493, 267988),
        "paused": (262540, 268477),
    }
    return place(clone(p, base[state][int(mode == "compact")]), 0, 0)


def choices(p, x, y, mode, live=False, retry=False):
    menu = box(p, "Quality options", x, y, 364, 274, "Panel", 12, "Edge")
    text(menu, "Share quality", 16, 12, 320, 5)
    for i, (size, desc, cost, dest) in enumerate(
        [
            (
                "720p · 30 FPS",
                "Lower upload",
                2,
                "liveLow" if retry else "sending" if live else "lower",
            ),
            ("1080p · 30 FPS", "Recommended", 4, "live" if live else "ready"),
            ("1080p · 60 FPS", "Unavailable", 8, None),
            ("1440p · 30 FPS", "Unavailable", 8, None),
            ("1440p · 60 FPS", "Unavailable", 16, None),
        ]
    ):
        y0 = 42 + i * 38
        a = box(menu, size, 8, y0, 348, 36, "Voice tint" if i == 1 else "Panel", 6)
        if not i:
            focus(menu, 12, y0 + 3, 340, 30)
        if i == 1:
            text(a, "✓", 8, 8, 18, 5, "Mint")
        text(a, size, 28, 8, 114, 6, "Ink" if dest else "Secondary")
        text(a, desc, 148, 8, 120, 6, "Mint" if i == 1 else "Secondary")
        text(a, str(cost) + " Mb/s", 271, 8, 68, 7, "Secondary", align="right")
        if dest:
            wire(a, (dest, mode))
    line(menu, 16, 236, 332)
    text(menu, "Only available options can be selected.", 16, 245, 332, 6, "Secondary")


# Keep the existing approved gallery thumbnails and app-sound controls.
def picker(p, mode, state):
    compact = mode == "compact"
    switch = state == "switch"
    link = lambda name: (name, mode)
    screen(p, mode, "paused" if switch else "ready")
    key = (110472 if compact else 107764) if switch else (110155 if compact else 107446)
    w, h = node(key)["width"], node(key)["height"]
    extra = 26 if state in ("timeout", "unavailable") else 10
    h += extra
    offset = overlay(p, w, h)
    a = place(clone(p, key), *offset)
    a["name"] = "Share picker"
    a["height"] = h
    for item in children(a):
        if item["transform"][5] >= h - extra - 56:
            item["transform"][5] += extra
    hint = next(it for it in children(a) if it["name"].startswith("Recommended for"))
    ctrl = named(a, "Quality")
    share = named(a, "Share")
    back = link("paused" if switch else "stopped")
    for label in ["Cancel", "Close screen picker"]:
        wire(named(a, label), back)
    if state != "options":
        wire(p, back, "Escape")
    bad = state in ("timeout", "unavailable", "checking")
    if switch:
        caption(children(a)[0], "Change source")
        s1, s2 = [c for c in children(a) if c["name"].startswith("Screen ")]
        for c in list(children(s1)):
            if c["name"] in ("Selected", "Checked"):
                s1["children"].remove(c["id"])
                s2["children"].append(c["id"])
                c["parent"] = s2["id"]
        for field_name in ("stroke", "strokes", "bound", "fills"):
            s1[field_name], s2[field_name] = (
                s2.pop(field_name, None),
                s1.pop(field_name, None),
            )
            for item in (s1, s2):
                if item[field_name] is None:
                    del item[field_name]
        caption(children(share)[0], "Resume")
    quality = {
        "checking": "Preparing…",
        "timeout": "Unavailable",
        "unavailable": "Unavailable",
        "only": "720p · 30 FPS",
        "lower": "720p · 30 FPS",
    }.get(state, "1080p · 30 FPS")
    caption(children(ctrl)[0], quality)
    label = {
        "timeout": "Couldn’t prepare screen sharing.",
        "checking": "Preparing screen sharing…",
        "unavailable": "Screen sharing is unavailable right now.",
        "only": "720p · 30 FPS is the only available quality.",
        "switch": "Screen 1 stays paused until you choose Resume.",
        "lower": "Uses less upload bandwidth.",
    }.get(state, "Recommended for this screen. Some qualities are unavailable.")
    caption(hint, label)
    paint(hint, "Alert" if bad and state != "checking" else "Secondary")
    hint["width"] = w - 44
    hint["transform"][5] = h - 90 - (8 if extra == 26 else 0)
    if state in ("timeout", "unavailable"):
        end = w - 22
        if state == "unavailable":
            button(a, "Get help", end - 92, h - 106, 92, "Diagnostics", h=36)
            end -= 100
        hint["width"] = end - 134
        button(a, "Try again", end - 96, h - 106, 96, link("checking"), h=36)
    if bad or state == "only":
        remove(node(ctrl["children"].pop()))
    if bad:
        share["opacity"] = 0.45
        ctrl["opacity"] = 0.55
        if state == "checking":
            wire(hint, link("ready"))
    else:
        wire(
            share,
            link(
                "failed"
                if switch
                else "liveLow"
                if quality.startswith("720")
                else "live"
            ),
        )
        if not switch and state != "only":
            wire(ctrl, link("options"))
    if state == "options":
        wire(p, link("ready"), "Escape")
        choices(a, 82, h - 338, mode)


def live_panel(p, mode, state):
    link = lambda name: (name, mode)
    compact = mode == "compact"
    waiting = state in ("failed", "missing", "paused")
    screen(p, mode, "paused" if waiting else "live")
    x, y = (338, 534) if compact else (10, 772)
    if waiting:
        wire(copies[268615 if compact else 262718], link("paused"))
        if state != "missing":
            wire(copies[268621 if compact else 262724], link("live"))
        else:
            copies[268621 if compact else 262724]["opacity"] = 0.38
        wire(copies[268624 if compact else 262727], link("stopped"))
        h = 234 if state != "missing" else 194
        a = box(p, "Sharing paused", x, y - h, 404, h, "Panel", 12, "Edge")
        text(
            a,
            {
                "failed": "Screen 2 couldn’t start",
                "missing": "Screen 1 is unavailable",
                "paused": "Screen 1 is paused",
            }[state],
            18,
            16,
            366,
            3,
        )
        text(
            a,
            "Picture and sound are paused. Your call is still connected."
            if state != "missing"
            else "Picture and sound are paused. Choose another source or stop sharing.",
            18,
            52,
            366,
            5,
            "Secondary",
            2,
        )
        if state != "missing":
            text(
                a,
                "Quality can be changed after you resume.",
                18,
                103,
                362,
                6,
                "Secondary",
            )
            button(a, "Resume Screen 1", 16, 138, 164, link("live"), True)
        button(
            a,
            "Choose another source",
            188 if state != "missing" else 16,
            h - 96,
            200,
            link("switch"),
            state == "missing",
        )
        button(a, "Stop sharing", 16, h - 52, 372, link("stopped"))
        return
    wire(
        copies[268124 if compact else 261671],
        link("liveLow" if state == "liveLow" else "live"),
    )
    wire(copies[268130 if compact else 261677], link("paused"))
    wire(copies[268134 if compact else 261681], link("stopped"))
    rejected = state == "rejected"
    low = state == "liveLow"
    x = 288 if compact else 10
    h = 192 if rejected else 152
    a = box(p, "Share details", x, y - h, 456, h, "Panel", 12, "Edge")
    text(a, "Screen 1", 16, 16, 212, 3)
    text(a, "LIVE   ·   2 watching", 240, 20, 200, 5, "Mint", align="right")
    text(
        a,
        ("720p" if low else "1080p")
        + "   ·   30 FPS   ·   "
        + ("2" if low else "4")
        + " Mb/s   ·   Computer audio",
        16,
        48,
        424,
        6,
        "Secondary",
    )
    line(a, 16, 84, 424)
    busy = state == "sending"
    if rejected:
        text(
            a,
            "Couldn’t switch to 720p. You’re still sharing at 1080p.",
            16,
            101,
            424,
            5,
            "Alert",
        )
    if busy:
        wire(a, link("rejected"))
    button(
        a,
        "Applying…" if busy else "Quality   ⌄",
        16,
        h - 52,
        136,
        None if busy else link("retryMenu" if rejected else "liveMenu"),
        disabled=busy,
        h=36,
    )
    button(
        a,
        "Change source",
        160,
        h - 52,
        136,
        None if busy else link("switch"),
        disabled=busy,
        h=36,
    )
    button(a, "Stop sharing", 304, h - 52, 136, link("stopped"), h=36)
    if state in ("liveMenu", "retryMenu"):
        choices(p, x + 16, y - 334, mode, True, state == "retryMenu")
        wire(p, link("live"), "Escape")


def draw_shares():
    for title, rows in [
        (
            "Video checks · #198, #200",
            [
                ("timeout", "Couldn’t prepare"),
                ("checking", "Preparing screen sharing"),
                ("ready", "Quality ready"),
                ("options", "Choose quality"),
                ("lower", "720p selected"),
                ("only", "One quality"),
                ("unavailable", "Sharing unavailable"),
            ],
        ),
        (
            "Live quality · #200",
            [
                ("live", "Sharing Screen 1"),
                ("liveMenu", "Live options"),
                ("sending", "Applying 720p"),
                ("rejected", "Change rejected"),
                ("retryMenu", "Retry options"),
                ("liveLow", "Sharing at 720p"),
            ],
        ),
        (
            "Source recovery · #199",
            [
                ("switch", "Choose Screen 2"),
                ("failed", "Switch failed"),
                ("missing", "Original disconnected"),
                ("paused", "Paused details"),
                ("stopped", "Stopped"),
            ],
        ),
    ]:
        sec = section("Chat and voice · " + title, 100 + 972 * len(rows))
        for row, (key, name) in enumerate(rows):
            for mode in ("desktop", "compact"):
                p = window(
                    sec,
                    key,
                    name,
                    row,
                    mode,
                    not row or key in ("unavailable", "only", "missing", "failed"),
                )
                if key == "stopped":
                    base = screen(p, mode, "ready")
                    for item in walk(base):
                        if item["name"] == "Share screen" and item["type"] == "frame":
                            wire(item, ("ready", mode))
                elif key == "switch" or title.startswith("Video"):
                    picker(p, mode, key)
                else:
                    live_panel(p, mode, key)


draw_shares()


def devices(p, w, state, link):
    mic = state == "meter"
    text(p, "Devices", 0, 0, w, 3)
    field(p, "Microphone", "USB headset", 0, 36, w - 162, 36, True)
    button(
        p,
        "Stop test" if mic else "Test microphone",
        w - 152,
        60,
        152,
        link("devices" if mic else "meter"),
    )
    for i in range(30):
        box(
            p,
            "Input level",
            i * (w - 2) / 30,
            109,
            (w - 2) / 30 - 3,
            8,
            "Mint" if mic and i < 19 else "Edge",
            3,
        )
    tip = {
        "meter": "Good level. Only you can see this test.",
        "deviceLoss": "Headset disconnected. Choose another device.",
        "sound": "Playing a test sound in your headphones.",
    }
    text(
        p,
        tip.get(state, "Tests stay on this computer. Nothing is recorded."),
        0,
        125,
        w,
        6,
        "Alert" if state == "deviceLoss" else "Mint" if state in tip else "Secondary",
    )
    field(p, "Output device", "Headphones", 0, 160, w - 162, 36, True)
    button(
        p,
        "Playing…" if state == "sound" else "Play test sound",
        w - 152,
        184,
        152,
        link("devices" if state == "sound" else "sound"),
    )
    line(p, 0, 244, w)
    text(p, "Talking", 0, 263, w, 3)
    button(p, "Push-to-talk", 0, 301, 144, link("talk"), active=True)
    button(p, "Voice activation", 152, 301, 150, link("activation"))
    button(p, "Set up key", w - 134, 301, 134, link("talk"))


def talking(p, w, state, link):
    old = state == "confirm"
    ready = state in ("listening", "delay", "long", "applyFailed", "hover")
    vad = state == "activation"
    testing = state == "capture"
    pending = state in ("selected", "delay", "applyFailed", "activation")
    text(p, "Talking", 0, 0, w, 3)
    button(p, "Push-to-talk", 0, 40, (w - 8) / 2, link("talk"), active=not vad)
    button(
        p,
        "Voice activation",
        (w + 8) / 2,
        40,
        (w - 8) / 2,
        link("activation"),
        active=vad,
    )
    if vad:
        text(p, "Speak to transmit", 0, 103, w, 5)
        text(
            p,
            "When you apply, Sideband will send your voice when you speak. You can still mute your microphone.",
            0,
            133,
            w,
            4,
            "Secondary",
            3,
        )
        return
    status = {
        "talk": "Mic off  ·  Set up a shortcut to speak",
        "confirm": "Mic off  ·  Review your previous key",
        "selected": "Not listening yet  ·  Apply to use Mouse 4",
        "capture": "Listening for a new shortcut…",
        "conflict": "Mouse 4 is already assigned to Toggle mute.",
        "permission": "Mic off  ·  Input permission needed",
        "suspended": "Mic off  ·  Shortcuts paused",
        "system": "Your system manages this shortcut.",
        "applyFailed": "Changes failed  ·  Previous settings still active",
    }.get(state, "Listening  ·  Hold Mouse 4 to speak")
    text(
        p,
        status,
        0,
        94,
        w,
        5,
        "Alert"
        if state in ("conflict", "permission", "applyFailed")
        else "Mint"
        if ready and not pending
        else "Secondary",
    )
    title = {
        "confirm": "In-app key  ·  Space",
        "capture": "Press a key or mouse button",
        "talk": "No shortcut",
        "system": "System shortcut",
        "permission": "Mouse 4",
        "conflict": "Not assigned",
    }.get(state, "Mouse 4")
    key = box(
        p,
        "Global push-to-talk",
        0,
        126,
        w - 148,
        36,
        "Panel",
        8,
        "Focus" if testing else "Edge",
    )
    text(key, title, 12, 8, w - 172, 5)
    if testing:
        wire(key, link("selected"))
        wire(key, link("selected"), "Enter")
    label = {
        "talk": "Set up key",
        "confirm": "Use Space",
        "capture": "Cancel capture",
        "conflict": "Try again",
        "permission": "Open settings",
        "system": "Configure",
    }.get(state, "Change key")
    dest = {
        "confirm": "confirmed",
        "capture": "talk",
        "permission": None,
        "system": None,
    }.get(state, "capture")
    button(p, label, w - 140, 126, 140, link(dest) if dest else None)
    hint = {
        "permission": "Allow input access in system settings, then try again.",
        "suspended": "Listening resumes after you leave the password field.",
        "system": "Choose your key in system settings.",
        "capture": "Press Escape to cancel. Other shortcuts are paused.",
        "confirm": "Space could open your mic while typing in other apps.",
    }.get(state, "This shortcut works outside Sideband, including in games.")
    text(p, hint, 0, 174, w, 6, "Secondary", 2)
    if p["height"] < 240:
        return
    if old:
        button(p, "Choose another key", 0, 217, 182, link("capture"))
        return
    value = "350 ms" if state in ("delay", "long", "applyFailed") else "150 ms"
    text(p, "Release delay", 0, 223, w - 146, 5)
    wire(
        text(
            p,
            "Keep the end of a word after you let go.",
            0,
            250,
            w - 130,
            6,
            "Secondary",
            2,
        ),
        link("delay"),
    )
    button(p, value, w - 112, 221, 112, link("delay") if ready else None)
    if ready:
        button(p, "Advanced audio", 0, 302, 155, link("advanced"))
        a = button(p, "Keyboard shortcuts", 166, 302, 192, link("global"))
        if state == "hover":
            paint(a, "Hover")
    if state == "conflict":
        wire(p, link("talk"), "Escape")


def audio(sec, row, state, name, mode):
    p = window(
        sec,
        state,
        name,
        row,
        mode,
        state
        in (
            "devices",
            "confirm",
            "permission",
            "global",
            "headset",
            "first",
            "listening",
            "talk",
            "delay",
            "conflict",
            "applyFailed",
            "deviceLoss",
        ),
    )
    link = lambda s: (s, mode)
    small = mode == "125%"
    desktop = mode == "desktop"
    w, h = p["width"], p["height"]
    if state in ("first", "headset", "dock"):
        if state == "headset":
            place(clone(p, 290041 if desktop else 296364), 0, 0)
            overlay(p, 1, 1)
            a = place(clone(p, 206126), (w - 544) / 2, (h - 556) / 2)
            r = copies[206182]
            empty(r)
            text(r, "Push-to-talk", 16, 16, 288, 5)
            text(
                r, "Mic off until you set up a global key.", 16, 44, 312, 6, "Secondary"
            )
            button(r, "Set up key", 342, 26, 136, link("talk"))
            for k in (206128, 206189, 206191):
                wire(copies[k], link("devices"))
        else:
            screen(p, mode, "ready")
            if state == "first":
                a = box(
                    p,
                    "Join silently",
                    18 if desktop else 348,
                    h - (310 if desktop else 212),
                    390,
                    146,
                    "Panel",
                    12,
                    "Edge",
                )
                text(a, "You joined with your mic off", 16, 14, 360, 3)
                text(
                    a,
                    "Set up push-to-talk to speak in this room.",
                    16,
                    50,
                    360,
                    5,
                    "Secondary",
                )
                button(a, "Set up key", 16, 92, 142, link("talk"), True)
                button(a, "Later", 168, 92, 100, link("dock"))
                wire(p, link("dock"), "Escape")
            else:
                for it in walk(p):
                    if (
                        it["name"] in ("Voice settings", "Microphone")
                        and it["type"] == "frame"
                    ):
                        wire(it, link("talk"))
        return
    # Use the existing settings shell through its last navigation item.
    background, shell, count = {
        "desktop": (337049, 337385, 14),
        "compact": (337433, 337770, 14),
        "125%": (337818, 338155, 4),
    }[mode]
    place(clone(p, background), 0, 0)
    W, H = node(shell)["width"], node(shell)["height"]
    offset = overlay(p, W, H)
    a = place(clone(p, shell, True), *offset)
    for c in children(node(shell))[:count]:
        m = clone(a, c["id"])
        if m["name"] == "Close":
            wire(m, link("devices"))
        elif m["name"] in ("Global shortcuts", "Audio"):
            selected = m["name"] == (
                "Global shortcuts" if state == "global" else "Audio"
            )
            paint(m, "Voice tint" if selected else "Panel")
            paint(children(m)[0], "Mint" if selected else "Secondary")
            wire(m, link("global" if m["name"] == "Global shortcuts" else "devices"))
    if mode == "desktop":
        # Match the compact theme. The desktop shell was drawn in light mode.
        reference = node(337770)
        parts = [a] + children(a)[:count]
        samples = [reference] + children(reference)[:count]
        for part, sample in zip(parts, samples, strict=True):
            assert part["name"] == sample["name"]
            if part["name"] in ("Audio", "Global shortcuts"):
                continue  # already painted for this selection
            pairs = (
                [(part, sample)]
                if part is a
                else zip(walk(part), walk(sample), strict=True)
            )
            for actual, source in pairs:
                for attr in ("fills", "strokes", "bound"):
                    if attr in source:
                        actual[attr] = deepcopy(source[attr])
    x, y = (18, 139) if small else (236, 94)
    width = W - x - (18 if small else 24)
    if small:
        y = 145
    is_device = state in ("devices", "meter", "sound", "deviceLoss")
    global_page = state == "global"
    heading = (
        "Global shortcuts"
        if global_page
        else "Advanced audio"
        if state == "advanced"
        else "Audio"
    )
    if not small:
        text(a, heading, x, y, width - 185, 2)
        if not global_page:
            button(a, "Check your headset", W - 200, y - 2, 176, link("headset"))
        y += 46
    body = box(a, "Scroll area", x, y, width, H - y - 72)
    if global_page:
        text(body, "Push-to-talk", 0, 8, width - 164, 5)
        text(body, "Set up once in Audio.", 0, 36, width, 6, "Secondary")
        button(body, "Open Audio", width - 142, 6, 142, link("talk"))
        for i, label in enumerate(["Toggle mute", "Toggle deafen"]):
            line(body, 0, 80 + i * 70, width)
            text(body, label, 0, 103 + i * 70, width - 165, 5)
            button(body, "Set shortcut", width - 142, 94 + i * 70, 142)
    elif state == "advanced":
        for i, label in enumerate(
            ["Microphone processing", "Network and playback", "Keyboard shortcuts"]
        ):
            button(
                body,
                label,
                0,
                12 + i * 56,
                width,
                link("global" if i == 2 else "listening"),
            )
        button(body, "Back to Audio", 0, 181, 144, link("listening"))
    elif state in ("space", "vad", "confirmed", "delayBottom") or (
        small and state in ("long", "delay")
    ):
        pass
    elif is_device:
        devices(body, width, state, link)
    else:
        talking(body, width, state, link)
    # At enlarged scale, present the lower settings as the next scroll position.
    if small:
        if global_page:
            caption(children(named(a, "Settings section"))[0], "Global shortcuts")
        if is_device:
            button(body, "Talking ↓", width - 118, 0, 118, link("talk"))
        elif state == "listening":
            button(body, "Release delay ↓", width - 162, 0, 162, link("delayBottom"))
        if state in ("delayBottom", "delay", "long"):
            empty(body)
            text(body, "Release delay", 0, 12, 320, 5)
            text(
                body,
                "Keep the end of a word after you let go.",
                0,
                40,
                width - 142,
                6,
                "Secondary",
            )
            button(
                body,
                "150 ms" if state == "delayBottom" else "350 ms",
                width - 112,
                12,
                112,
                link("delay"),
            )
            button(body, "Advanced audio", 0, 90, 166, link("advanced"))
            button(body, "Keyboard shortcuts", 178, 90, 202, link("global"))
            button(body, "↑ Talking", 0, 156, 128, link("listening"))
    if not global_page:
        lower = not is_device
        scroll = box(
            a, "Scroll thumb", W - 10, H - 139 if lower else y, 4, 62, "Muted", 2
        )
        wire(scroll, link("devices" if lower else "talk"))
        wire(p, link("devices"), "ArrowUp")
        wire(p, link("delayBottom" if small and lower else "talk"), "ArrowDown")
    line(a, x, H - 66, width)
    if state == "confirmed":
        empty(body)
        text(body, "Use Space outside Sideband?", 0, 0, width, 3)
        text(
            body,
            "While in voice, pressing Space in another app can open your mic. Apply only if you want to use it in games and other apps.",
            0,
            44,
            width,
            4,
            "Secondary",
            4,
        )
        button(body, "Choose another key", 0, 153, 184, link("capture"))
    changes = state in ("selected", "confirmed", "delay", "applyFailed", "activation")
    if changes:
        text(a, "Not applied", x, H - 43, width - 264, 6, "Secondary")
    button(
        a,
        "Cancel",
        W - 253,
        H - 51,
        96,
        link(
            "listening"
            if state in ("delay", "applyFailed")
            else "confirm"
            if state == "confirmed"
            else "devices"
        ),
    )
    next_state = {
        "selected": "listening",
        "confirmed": "space",
        "delay": "long",
        "delayBottom": "long",
        "applyFailed": "long",
        "activation": "vad",
    }.get(state)
    button(
        a,
        "Retry" if state == "applyFailed" else "Apply",
        W - 149,
        H - 51,
        125,
        link(next_state) if next_state else None,
        True,
        disabled=not changes,
    )
    if state in ("space", "vad"):
        empty(body)
        text(body, "Talking", 0, 0, width, 3)
        text(
            body,
            "Listening  ·  Hold Space to speak"
            if state == "space"
            else "Voice activation is on",
            0,
            48,
            width,
            4,
            "Mint",
        )
        text(body, "Your voice settings are active.", 0, 85, width, 5, "Secondary")
        button(body, "Change talking mode", 0, 132, 192, link("talk"))
    if state != "conflict":
        wire(p, link("talk" if state == "capture" else "devices"), "Escape")


def draw_voice():
    for title, rows in [
        (
            "Audio · #205",
            [
                ("devices", "Audio setup"),
                ("sound", "Test sound"),
                ("meter", "Input level"),
                ("deviceLoss", "Headset disconnected"),
                ("advanced", "Advanced audio"),
                ("hover", "Keyboard shortcuts hover"),
                ("global", "Global shortcut entry"),
            ],
        ),
        (
            "One shortcut · #201",
            [
                ("first", "First join"),
                ("dock", "Voice dock"),
                ("headset", "Check headset"),
                ("talk", "Set up push-to-talk"),
                ("capture", "Capture key"),
                ("selected", "Mouse 4 selected"),
                ("listening", "Mouse 4 active"),
                ("confirm", "Review Space"),
                ("confirmed", "Global confirmation"),
                ("space", "Space active"),
                ("activation", "Choose voice activation"),
                ("vad", "Voice activation active"),
                ("conflict", "Shortcut conflict"),
                ("permission", "Permission needed"),
                ("suspended", "Listening paused"),
                ("system", "System shortcuts"),
            ],
        ),
        (
            "Release delay · #202",
            [
                ("delay", "350 ms pending"),
                ("long", "350 ms active"),
                ("applyFailed", "Apply failed"),
                ("delayBottom", "Release delay enlarged"),
            ],
        ),
    ]:
        sec = section("Settings · " + title, 100 + 972 * len(rows))
        for row, (key, name) in enumerate(rows):
            modes = ("desktop", "compact")
            if key in (
                "devices",
                "talk",
                "capture",
                "selected",
                "listening",
                "delay",
                "long",
                "activation",
                "advanced",
                "global",
                "meter",
                "sound",
                "vad",
            ):
                modes += ("125%",)
            if key == "delayBottom":
                modes = ("125%",)
            for mode in modes:
                audio(sec, row, key, name, mode)


draw_voice()


def plan(title, groups):
    sec = section("Interaction plan · " + title, 1020)
    for col, (subject, content) in enumerate(groups):
        f = register(sec, subject, subject, 50 + col * 1510, 75, 1420, 875)
        text(f, subject, 42, 38, 1300, 1)
        for i, (label, body, dest) in enumerate(content):
            y = 121 + 142 * i
            line(f, 42, y, 1336)
            text(f, label, 42, y + 28, 277, 3)
            text(f, body, 320, y + 28, 730, 4, "Secondary", 4)
            for j, mode in enumerate(("desktop", "compact")):
                button(f, mode.capitalize(), 1086 + j * 142, y + 28, 132, (dest, mode))


plan(
    "Share quality · #198, #200",
    [
        (
            "Find a working quality",
            [
                (
                    "Prepare sharing",
                    "Reuse recent working qualities in memory. Always check the current source and upload speed. Try alternatives automatically. Keep technical details in Diagnostics.",
                    "timeout",
                ),
                (
                    "Try again",
                    "Try again bypasses the cache. Keep the chosen source. Offer Get help for Diagnostics after repeated failure. Never silently select a different display or begin sharing. A disconnected source requires a fresh selection. The draft simulates completion when you click the checking message.",
                    "checking",
                ),
                (
                    "Choose quality",
                    "Mark unavailable options. With one working choice, show it directly. With several choices, support arrows, Enter and Escape. Preserve supported manual choices and remember them on this server only after success.",
                    "options",
                ),
                (
                    "Apply while live",
                    "Show the resolution in the summary. Keep the old quality until a new picture arrives. An error restores the last working setting. Retry without restarting. Ignore late completions after Stop or source change. In the prototype click Applying to simulate failure.",
                    "sending",
                ),
                (
                    "Privacy",
                    "Pause always wins. Quality cannot start or resume capture. Do not change microphone state, shared sound consent or viewers when changing quality. Show current quality when possible.",
                    "paused",
                ),
            ],
        ),
    ],
)
plan(
    "Source recovery · #199",
    [
        (
            "Recover a paused share",
            [
                (
                    "Change source",
                    "Pause picture and sound before opening the picker. Explain what Resume would share. Keep sound off for a different app or display. Never change the original source on Cancel.",
                    "switch",
                ),
                (
                    "Switch failed",
                    "Keep the original paused. Show the attempted source and offer explicit recovery. Resume rechecks the original source and sound scope. The draft simulates failure on Screen 2.",
                    "failed",
                ),
                (
                    "Original lost",
                    "When the original is gone, remove Resume from recovery and disable it in the dock. Offer another source and Stop sharing. Never publish a replacement just because it became available.",
                    "missing",
                ),
                (
                    "Stop safely",
                    "Stop must release capture resources and invalidate delayed work, including pending quality changes. A new share starts from a fresh picker. Never end the voice call.",
                    "stopped",
                ),
                (
                    "Keyboard",
                    "Return focus to the initiating control on dismiss. Escape cancels picking and leaves the source paused. A failure notice remains available until recovery or Stop.",
                    "paused",
                ),
            ],
        ),
    ],
)
plan(
    "Voice setup · #201, #202, #205",
    [
        (
            "One shortcut in every game",
            [
                (
                    "First join",
                    "Join silently with no key. Set up key opens Audio at Talking. Later leaves the mic off. The headset check, voice settings in the dock and Global shortcuts all lead to this editor.",
                    "first",
                ),
                (
                    "Keep existing choices",
                    "Preserve the existing global binding when both keys are set. Never widen an in-app key silently. Explain use outside Sideband and confirm on Apply. Let the user choose a different key or Voice activation.",
                    "confirm",
                ),
                (
                    "Capture",
                    "Allow a key or supported mouse button. Pause other shortcuts during capture. Escape cancels. This draft simulates Mouse 4 when the field is selected. Keep the old working setup until Apply succeeds.",
                    "capture",
                ),
                (
                    "Unavailable",
                    "Explain the conflicting action, OS permission or suspended listener. Keep the mic off if the shortcut cannot run. Retain the system shortcut route on managed desktops.",
                    "permission",
                ),
                (
                    "Release delay",
                    "Save 0–2,000 ms in 10 ms steps. Default to 150 ms. Only normal release uses the delay. A new press continues talking. Mute, deafen, suspension, lost rights or leaving cancel transmission immediately.",
                    "delay",
                ),
            ],
        ),
        (
            "Devices and talking",
            [
                (
                    "Local tests",
                    "Start tests only on request. Never record, join voice or send test input. Stop on exit, timeout or device loss. Show actionable failures. The draft simulates the level and sound.",
                    "meter",
                ),
                (
                    "One Audio page",
                    "Devices and Talking scroll together. Arrow down or the scrollbar shows the next position in the prototype. Keep Apply and Cancel visible, including at 760 × 600 and 125%.",
                    "devices",
                ),
                (
                    "Changes",
                    "Show pending changes until Apply succeeds. Preserve old settings on failure and allow retry. Cancel discards the draft. Respect the existing unsaved changes guard. Stop any local test before applying.",
                    "applyFailed",
                ),
                (
                    "More controls",
                    "Keep processing, network tuning and other shortcuts reachable. Use spaced controls with a full pointer and keyboard focus area. Do not duplicate push-to-talk settings.",
                    "hover",
                ),
                (
                    "Check in game",
                    "Check the listening state after Apply. Verify a keyboard and mouse button while playing, Alt+Tab and key-up outside Sideband, reconnect and restart. The operating system still receives the key.",
                    "listening",
                ),
            ],
        ),
    ],
)

pages = {node(k)["name"]: node(k) for k in doc["pages"]}
diagnostics = named(pages["Settings"], "Diagnostics · Overview")
destinations = {**frames, "Diagnostics": diagnostics}
for it, key, trigger in links:
    assert str(it["id"]) in nodes and key in destinations, (key, it["name"], it["id"])
    it.setdefault("interactions", []).append(
        {
            "trigger": trigger,
            "actions": [{"type": "navigate", "dest": destinations[key]["id"]}],
            "transition": {"type": "instant"},
            "duration_ms": 300,
            "easing": "easeOut",
        }
    )
for it in walk(page):
    assert all(n["parent"] == it["id"] for n in children(it))
    assert all(
        a["dest"] in {f["id"] for f in destinations.values()}
        for e in it.get("interactions", [])
        for a in e["actions"]
    )
assert len({f["name"] for f in frames.values()}) == len(frames)
# Keep cross-page links, including Change source, on their original frame IDs.
if previous_frames:
    assert previous_frames == {f["name"]: f["id"] for f in frames.values()}
for sec in sections:
    theme, title = sec["name"].removeprefix("→ ").split(" · ", 1)
    dest = pages[theme]
    assert all(c["name"] != title for c in children(dest)), (
        "Replay on the base workspace"
    )
    bottom = max(c["transform"][5] + c.get("height", 0) for c in children(dest))
    page["children"].remove(sec["id"])
    dest["children"].append(sec["id"])
    sec.update(name=title, parent=dest["id"])
    place(sec, 0, bottom + 200)

for theme in ("Chat and voice", "Settings", "Interaction plan"):
    dest = pages[theme]
    starts = [
        f for f in page["flows"] if node(f["start"])["parent"] in dest["children"]
    ]
    page["flows"] = [f for f in page["flows"] if f not in starts]
    for f in starts:
        f["description"] = f["description"].removeprefix("→ ")
    dest["flows"] = starts + dest.get("flows", [])
assert not page["children"] and not page["flows"]
doc["pages"].remove(page["id"])
remove(page)
doc["current_page"] = pages["Settings"]["id"]

result = BytesIO()
with zipfile.ZipFile(result, "w") as target:
    for entry, data in entries:
        if entry.filename == "document.json":
            data = json.dumps(doc, separators=(",", ":"), ensure_ascii=False).encode()
        target.writestr(entry, data)
assert zipfile.ZipFile(result).testzip() is None
assert sha256(FILE.read_bytes()).digest() == digest, "Workspace changed during replay"

assert all(node(sec["id"])["id"] in node(sec["parent"])["children"] for sec in sections)
FILE.write_bytes(result.getvalue())
print(page["id"], len(frames), len(links))
for key in (
    ("timeout", "compact"),
    ("unavailable", "compact"),
    ("rejected", "desktop"),
    ("live", "compact"),
    ("switch", "compact"),
    ("failed", "desktop"),
    ("talk", "compact"),
    ("devices", "compact"),
    ("delay", "125%"),
    ("listening", "desktop"),
    ("liveMenu", "compact"),
):
    print(key, frames[key]["id"])
index = [
    "# Sharing and voice on Windows",
    "",
    "Open [Sideband workspace](../Sideband%20workspace.figcraft) on **Chat and voice** for screen sharing and **Settings** for voice setup. **Interaction plan** covers quality, recovery and voice setup.",
    "",
    "Replay with `python3 docs/design/replay/windows-sharing-voice.py` against the workspace at `5404401` or the partial promotion at `910eeb5`. The script checks the existing frame IDs before publishing the remaining sections.",
    "",
    "- In Couldn’t prepare, choose Try again. Click the checking message to simulate completion. Select Quality, try 720p or start at 1080p. In the live panel select 720p, click Applying to simulate failure and choose 720p again.",
    "- In Sharing Screen 1 choose Change source and Resume to simulate a failed switch. Try Resume Screen 1 or Stop sharing. Original disconnected shows the case where only a replacement or Stop is possible.",
    "- In First join choose Set up key. Click the capture field to simulate Mouse 4. Apply, select 150 ms and Apply again. In Review Space try Use Space or choose a different shortcut.",
    "- In Audio setup try each local test. Arrow down and Arrow up simulate scrolling between Devices and Talking. The prototype simulates capture, permissions, disconnected devices, audio and video. Buttons outside the illustrated paths are visual context.",
    "",
]
for sec in sections:
    index += (
        [
            "## " + node(sec["parent"])["name"] + " · " + sec["name"],
            "",
        ]
        + ["- " + f["name"] for f in children(sec)]
        + [""]
    )
(HERE / "windows-sharing-voice.md").write_text("\n".join(index))
