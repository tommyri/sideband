"""Replay the profile management and viewer flows on the shared workspace."""

import json
import zipfile
from copy import deepcopy
from hashlib import sha256
from io import BytesIO
from itertools import pairwise
from pathlib import Path

from display_settings import rgb

HERE = Path(__file__).resolve().parent
FILE = HERE.parent / "Sideband workspace.figcraft"
TITLE = "Drafts · Profiles and viewing (#197, #203, #206, #207, #210)"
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


for root in doc["pages"][:]:
    if node(root)["name"] == TITLE:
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


page = clone(None, 1964, True)
page.update(name=TITLE, flows=[])
doc["pages"].append(page["id"])
doc["current_page"] = page["id"]


frames, links, sections = {}, [], []
top = 0
MODES = ("desktop", "compact")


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


button_ids = set()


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
    button_ids.add(btn["id"])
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


def clear(p):
    for item in children(p):
        remove(item)
    p["children"] = []


def toggle(p, label, x, y, w, on, target):
    c = wire(box(p, label, x, y, w, 36), target)
    text(c, label, 0, 8, w - 56, 5)
    switch = box(
        c, "On" if on else "Off", w - 42, 6, 42, 24, "Mint" if on else "Edge", 12
    )
    box(switch, "Thumb", 21 if on else 3, 3, 18, 18, "Canvas" if on else "Ink", 9)


def avatar(p, x, y, kind="photo", size=42):
    if kind in ("initial", "pc"):
        a = box(p, "Initials", x, y, size, size, "Avatar sage", size / 2)
        text(
            a,
            "G" if kind == "pc" else "A",
            0,
            (size - 20) / 2,
            size,
            5,
            "Canvas",
            align="center",
        )
    else:
        icon(p, 18155 if kind == "photo" else 278054, x, y, size)


def row(p, y, title, info, action, target, kind=None, highlight=False):
    w = p["width"]
    a = box(
        p,
        title,
        0,
        y,
        w,
        72,
        "Voice tint" if highlight else "Raised",
        10,
        "Mint" if highlight else "Edge",
    )
    if kind:
        avatar(a, 14, 15, kind)
    x = 68 if kind else 14
    text(a, title, x, 13, w - x - 130, 5, "Mint" if highlight else "Ink")
    text(a, info, x, 38, w - x - 124, 6, "Secondary")
    if action:
        button(a, action, w - 110, 18, 96, target)
    else:
        wire(a, target)


def note(p, y, title, desc, caution=False, h=92):
    w = p["width"]
    a = box(p, title, 0, y, w, h, "Rose tint" if caution else "Voice tint", 10)
    text(a, title, 14, 12, w - 28, 5, "Alert" if caution else "Mint")
    text(a, desc, 14, 38, w - 28, 6, "Ink", int((h - 44) / 20))


def heading(p, title, description):
    text(p, title, 0, 0, p["width"], 2)
    text(p, description, 0, 40, p["width"], 6, "Secondary", 2)


def actions(p, label, target, cancel=None, back="Cancel", danger=False):
    w = p["width"]
    line(p, 0, 374, w)
    width = max(124, 24 + len(label) * 8)
    if cancel:
        button(p, back, w - 2 * width - 8, 396, width, cancel)
    b = button(p, label, w - width, 396, width, target, True)
    if danger:
        paint(b, "Alert")


def profile_screen(sec, row_index, key, title, mode, start, sync):
    desktop = mode == "desktop"
    x, y = (48 if desktop else 1552), 72 + row_index * 964
    w, h = (1440, 900) if desktop else (760, 600)
    root = register(sec, (key, mode), title + " · " + mode, x, y, w, h, start)
    place(clone(root, 373341 if desktop else 373769), 0, 0)
    box(root, "Backdrop", 0, 0, w, h, "05080c")["opacity"] = 0.68
    original = node(373677 if desktop else 374106)
    shell = clone(root, original["id"], True)
    for item in children(original)[:14]:
        it = clone(shell, item["id"])
        dest = {"Profile and devices": "both", "Sync servers": "two", "Audio": None}
        if it["name"] in dest:
            active = it["name"] == ("Sync servers" if sync else "Profile and devices")
            paint(it, "Voice tint" if active else "Panel")
            paint(children(it)[0], "Mint" if active else "Secondary")
            if dest[it["name"]] and not active:
                wire(it, (dest[it["name"]], mode))
    content = box(shell, title, 236, 96, shell["width"] - 260, 440)
    # Leave the 4 px focus ring visible inside the settings padding.
    content["clip"] = False
    return root, content


def peer_actions(p, y, choices, primary=False):
    """Equal columns or one stack. Never wrap just the last action."""
    gap, height = 8, 36
    count = len(choices)
    across = p["width"] >= count * 184 + gap * (count - 1)
    width = (p["width"] - gap * (count - 1)) / count if across else p["width"]
    buttons = []
    for i, (label, target) in enumerate(choices):
        x = i * (width + gap) if across else 0
        top = y if across else y + i * (height + gap)
        buttons.append(
            button(p, label, x, top, width, target, primary and i == 0, h=height)
        )
    return buttons


def profiles(root, p, key, to):
    w = p["width"]
    if key in ("local", "both", "kept", "after", "pcKept"):
        single = key in ("local", "after")
        heading(
            p,
            "Profiles on this computer",
            "You can use a different account on each server. Linking a profile keeps your other accounts here.",
        )
        y = 96
        if key != "local":
            row(
                p,
                y,
                "Alex  ·  From MacBook",
                "Night Shift and Friday Games",
                "Manage",
                to("onlyAlex" if single else "manage"),
                "photo",
            )
            y += 82
        if key != "after":
            row(
                p,
                y,
                "Gaming PC   ·   Current",
                "Night Shift   ·   @alex.pc",
                "Manage",
                to("onlyPC" if single else "pc"),
                "pc",
            )
            y += 82
        if single:
            note(
                p,
                y + 6,
                "Gaming PC removed"
                if key == "after"
                else "Already have a profile on another computer?",
                "Alex is still here. Your accounts and other computers are unchanged."
                if key == "after"
                else "Choose Link this computer to bring it here. You can keep your Gaming PC profile.",
            )
        else:
            row(
                p,
                y + 8,
                "Night Shift",
                {
                    "kept": "Next connection   ·   @alex",
                    "pcKept": "Next connection   ·   @alex.pc",
                }.get(key, "Choose a profile for your next connection."),
                "Choose" if key == "both" else "Change",
                to("choose"),
                highlight=key != "both",
            )
        line(p, 0, 374, w)
        peer_actions(
            p,
            396,
            [
                ("Link this computer", to("link")),
                ("Restore from backup", to("restore")),
            ],
            primary=True,
        )
    elif key == "link":
        heading(
            p,
            "Link this computer",
            "On your Mac, open Profile and devices → Link a device. Use the private link or enter the code below.",
        )
        field(p, "Sync server or private link", "nightshift.example", 0, 96, w)
        field(p, "One-time code", "482 519", 0, 178, w)
        field(p, "Name this computer", "Gaming PC", 0, 260, w)
        actions(p, "Continue", to("compare"), to("local"))
    elif key in ("compare", "approved"):
        ready = key == "approved"
        heading(
            p,
            "Check the words",
            "Check these words on your Mac before you approve Gaming PC. If they differ, cancel on both computers.",
        )
        a = box(p, "Matching phrase", 0, 110, w, 82, "Raised", 10, "Edge")
        text(a, "maple   ·   lantern   ·   river", 0, 25, w, 2, "Ink", align="center")
        note(
            p,
            215,
            "MacBook approved" if ready else "Waiting for approval on MacBook",
            "Finish linking to add Alex alongside Gaming PC."
            if ready
            else "If all three words match, choose Allow on your Mac.",
        )
        if not ready:
            wire(children(p)[-1], to("approved"))
        if ready:
            actions(p, "Finish linking", to("both"), to("local"))
        else:
            button(p, "Cancel", w - 124, 396, 124, to("local"))
    elif key in ("duplicate", "expired", "restore"):
        if key == "restore":
            heading(
                p,
                "Restore from backup",
                "Choose the backup file and enter its 12 recovery words. This adds a separate profile without replacing Gaming PC.",
            )
            field(p, "Backup file", "Alex.sideband-backup", 0, 104, w)
            field(
                p,
                "Recovery words",
                "••••   •••••   ••••   •••••   ••••   •••••   …",
                0,
                190,
                w,
            )
            actions(p, "Restore profile", to("both"), to("local"))
        else:
            heading(
                p,
                "Link this computer",
                "Your profiles and server choices are unchanged.",
            )
            duplicate = key == "duplicate"
            note(
                p,
                98,
                "Alex is already here" if duplicate else "That code expired",
                "Choose Alex when you connect to Night Shift."
                if duplicate
                else "On your Mac, open Link a device to get a new code.",
                True,
            )
            actions(
                p,
                "View profiles" if duplicate else "Enter new code",
                to("both" if duplicate else "link"),
            )
    elif key in ("choose", "chosen"):
        sel = key == "chosen"
        heading(
            p,
            "Account for Night Shift",
            "Choose a profile for your next connection. Each account has its own permissions and history.",
        )
        row(
            p,
            98,
            "Alex",
            "@alex   ·   Admin",
            "Selected" if sel else "Choose",
            to("chosen"),
            "photo",
            sel,
        )
        row(p, 180, "Gaming PC", "@alex.pc   ·   User", "Choose", to("pcChoice"), "pc")
        text(
            p,
            "You can change this later in Profile and devices.",
            0,
            282,
            w,
            6,
            "Secondary",
        )
        if sel:
            actions(p, "Use Alex", to("kept"), to("both"))
        else:
            button(p, "Cancel", w - 124, 396, 124, to("both"))
    elif key == "pcChoice":
        heading(p, "Account for Night Shift", "Your current connection stays as it is.")
        row(p, 98, "Alex", "@alex   ·   Admin", "Choose", to("chosen"), "photo")
        row(p, 180, "Gaming PC", "@alex.pc   ·   User", "Selected", None, "pc", True)
        actions(p, "Use Gaming PC", to("pcKept"), to("both"))
    elif key in (
        "manage",
        "manageNew",
        "managePrivate",
        "manageInitial",
        "pc",
        "pcWithPhoto",
        "onlyPC",
        "onlyAlex",
    ):
        pc = key in ("pc", "onlyPC", "pcWithPhoto")
        image, editor = {
            "manageNew": ("custom", "editNew"),
            "managePrivate": ("photo", "private"),
            "manageInitial": ("initial", "initial"),
            "pcWithPhoto": ("custom", "pcEdit"),
        }.get(key, ("pc", "pcPhoto") if pc else ("photo", "edit"))
        avatar(p, 0, 0, image, 52)
        text(p, "Gaming PC" if pc else "Alex", 68, 0, w - 70, 2)
        text(
            p,
            "On this computer" if pc else "Gaming PC and MacBook",
            68,
            32,
            w - 70,
            6,
            "Secondary",
        )
        memberships = box(p, "Memberships", 0, 78, w, 72, "Raised", 10, "Edge")
        accounts = (
            [("Night Shift", "@alex.pc")]
            if pc
            else [("Night Shift", "@alex"), ("Friday Games", "@alex")]
        )
        for i, (server, username) in enumerate(accounts):
            y = 26 if pc else 12 + i * 28
            text(memberships, server, 14, y, w - 172, 5)
            text(memberships, username, w - 154, y, 140, 6, "Secondary", align="right")
        for i, (label, target) in enumerate(
            [
                ("Edit profile", editor),
                ("Link a device", None),
                ("Devices", None),
                ("Manage backup", "backupPc" if pc else "backupAlex"),
            ]
        ):
            y = 166 + 46 * i
            a = wire(box(p, label, 0, y, w, 44), to(target) if target else None)
            text(a, label, 2, 12, w - 30, 5)
            icon(a, 18172, w - 18, 16, 6)
            line(p, 0, y + 43, w)
        back = {"onlyPC": "local", "onlyAlex": "after"}.get(key, "both")
        removal = {"onlyPC": "last", "onlyAlex": "lastAlex"}.get(
            key, "remove" if pc else "removeAlex"
        )
        _, remove_button = peer_actions(
            p, 396, [("Back", to(back)), ("Remove from this computer", to(removal))]
        )
        paint(children(remove_button)[0], "Alert")
    elif key.startswith("backup"):
        src = {
            "backupPc": "remove",
            "backupAlex": "removeAlex",
            "backupSync": "off",
            "backupLast": "last",
            "backupLastAlex": "lastAlex",
        }[key]
        heading(
            p,
            "Back up " + ("Gaming PC" if src in ("remove", "last") else "Alex"),
            "Save a backup file and keep its 12 recovery words somewhere separate.",
        )
        note(
            p,
            102,
            "Keep both parts",
            "You’ll need the file and the words to restore this profile. Never share your recovery words.",
        )
        actions(p, "Save backup file", to("words"), to(src))
    elif key == "words":
        heading(
            p,
            "Keep your recovery words",
            "Write down all 12 words and keep them separate from your file. You’ll need both to restore access.",
        )
        words = "   ".join("•••••" for _ in range(12))
        a = box(p, "Sample recovery words", 0, 106, w, 124, "Raised", 8, "Edge")
        text(a, words, 16, 16, w - 32, 4, "Ink", 4)
        text(
            p,
            "Keep these words private. Never send them to another person.",
            0,
            258,
            w,
            6,
            "Secondary",
            2,
        )
        actions(p, "I saved my key", to("backedUp"))
    elif key == "backedUp":
        heading(
            p,
            "Backup saved",
            "Keep the file and recovery words safe. No profile was removed.",
        )
        note(p, 102, "Recovery words confirmed", "You can now return to your profiles.")
        actions(p, "View profiles", to("both"))
    elif key.removesuffix("Ready") in (
        "remove",
        "last",
        "blocked",
        "removeAlex",
        "lastAlex",
    ):
        ready = key.endswith("Ready")
        key = key.removesuffix("Ready")
        alex = key in ("removeAlex", "lastAlex")
        final = key in ("last", "lastAlex")
        name = "Alex" if alex else "Gaming PC"
        heading(
            p,
            "Remove " + name + " here?",
            "This removes the profile and its sign-in keys from this computer. It won’t delete your server accounts or stored copies.",
        )
        if key == "blocked":
            note(
                p,
                98,
                "Connected to Night Shift",
                "Disconnect before removing this profile. Your call stays active until you choose to leave.",
                True,
            )
            actions(p, "Back to profile", to("pc"))
            return
        note(
            p,
            94,
            "Last profile on this computer" if final else "Changes haven’t synced",
            "Without a backup or another linked device, you could lose access to this profile."
            if final
            else "Changes saved only here will be lost. This won’t revoke this device or remove a profile from your Mac.",
            True,
        )
        button(
            p,
            "Back up first",
            0,
            204,
            144,
            to(
                "backupLastAlex"
                if key == "lastAlex"
                else "backupLast"
                if final
                else "backupAlex"
                if alex
                else "backupPc"
            ),
        )
        field(
            p,
            "Type " + name + " to confirm",
            name if ready else "",
            0,
            282,
            w,
            state="focus",
            target=to(key if ready else key + "Ready"),
        )
        actions(
            p,
            "Remove locally",
            to("empty" if final else "local" if alex else "after") if ready else None,
            to(
                "onlyAlex"
                if key == "lastAlex"
                else "onlyPC"
                if final
                else "manage"
                if alex
                else "pc"
            ),
            danger=True,
        )
        if not ready:
            children(p)[-1]["opacity"] = 0.45
    elif key == "empty":
        heading(
            p,
            "Profile and devices",
            "Choose how to add a profile to this computer.",
        )
        peer_actions(
            p,
            82,
            [
                ("Link this computer", to("link")),
                ("Restore from backup", to("restore")),
                ("Create profile", None),
            ],
            primary=True,
        )
    else:
        raise ValueError(key)


def sync_servers(root, p, key, to):
    w = p["width"]
    if key in ("two", "one", "none", "deleted", "oneGone"):
        off = key in ("none", "deleted")
        heading(p, "Sync servers", "Alex   ·   Gaming PC and MacBook")
        if off:
            note(
                p,
                84,
                "Sync is off on this computer",
                "Your local profile and memberships are still here. Check your MacBook separately before relying on this change.",
            )
            text(p, "Stored copies", 0, 204, w, 3)
            if key == "deleted":
                text(
                    p,
                    "Night Shift confirmed deletion of its copy.",
                    0,
                    244,
                    w,
                    6,
                    "Secondary",
                )
            else:
                row(
                    p,
                    236,
                    "Night Shift",
                    "nightshift.example   ·   Copy retained",
                    "Details",
                    to("storedLast"),
                )
            text(p, "Friday Games   ·   Check stored copy", 0, 332, w, 6, "Mint")
            wire(children(p)[-1], to("storedOff"))
        else:
            row(
                p,
                80,
                "Night Shift",
                "nightshift.example   ·   Up to date",
                "Manage",
                to("night" if key == "two" else "off"),
            )
            if key == "two":
                row(
                    p,
                    162,
                    "Friday Games",
                    "fridaygames.example   ·   Waiting to sync",
                    "Manage",
                    to("friday"),
                )
                text(
                    p,
                    "One change is waiting for Friday Games. Night Shift is up to date.",
                    0,
                    256,
                    w,
                    6,
                    "Secondary",
                    2,
                )
            else:
                text(p, "Syncing through Night Shift only.", 0, 172, w, 6, "Mint")
                text(p, "Stored copies", 0, 218, w, 3)
                if key == "oneGone":
                    text(
                        p,
                        "Friday Games confirmed deletion of its copy.",
                        0,
                        260,
                        w,
                        6,
                        "Secondary",
                    )
                else:
                    row(
                        p,
                        260,
                        "Friday Games",
                        "fridaygames.example   ·   No longer syncing",
                        "Details",
                        to("stored"),
                    )
        line(p, 0, 374, w)
        choice = (
            "Choose server"
            if off
            else "Replace a sync server"
            if key == "two"
            else "Add a second server"
        )
        peer_actions(p, 396, [("View sync activity", None), (choice, None)])
    elif key in ("night", "friday", "off"):
        last = key == "off"
        name = "Friday Games" if key == "friday" else "Night Shift"
        heading(
            p,
            "Turn off sync here?" if last else "Remove " + name + "?",
            "Alex   ·   "
            + name
            + "   ·   "
            + name.lower().replace(" ", "")
            + ".example",
        )
        if last:
            note(
                p,
                84,
                "This is your last sync server",
                "Sync stops here immediately. You’ll need a sync server to link another device. MacBook may keep syncing until you turn it off there.",
                True,
                112,
            )
            text(
                p,
                "Your local profile, account and stored copy stay in place. You can delete that copy separately.",
                0,
                214,
                w,
                6,
                "Secondary",
                2,
            )
            button(p, "Back up first", 0, 288, 150, to("backupSync"))
        else:
            if key == "friday":
                note(
                    p,
                    84,
                    "Night Shift stays connected",
                    "Night Shift has your latest changes. MacBook will learn about the removal when it syncs with Night Shift.",
                )
            else:
                note(
                    p,
                    84,
                    "Friday Games is offline",
                    "We can’t check your remaining copy yet. Reconnect Friday Games or replace it before removing Night Shift.",
                    True,
                )
            text(
                p,
                "You’ll stay a member of "
                + name
                + ". Its encrypted copy will remain until you delete it separately.",
                0,
                208,
                w,
                6,
                "Secondary",
                3,
            )
        if key == "night":
            actions(p, "Back to servers", to("two"))
        else:
            actions(
                p,
                "Turn off sync" if last else "Remove server",
                to("none" if last else "one"),
                to("one" if last else "two"),
            )
    else:
        last = key.endswith("Last")
        name = "Night Shift" if last else "Friday Games"
        back = "none" if last or key.endswith("Off") else "one"
        stored = (
            "storedLast" if last else "storedOff" if key.endswith("Off") else "stored"
        )
        confirm = (
            "eraseLast" if last else "eraseOff" if key.endswith("Off") else "erase"
        )
        heading(
            p,
            "Stored copy" if key.startswith("stored") else "Delete this stored copy?",
            "Alex   ·   "
            + name
            + "   ·   "
            + name.lower().replace(" ", "")
            + ".example",
        )
        if key.startswith("stored"):
            note(
                p,
                86,
                "Sync is off here",
                "This server may still have an encrypted copy of Alex. Deleting it won’t remove your local profile or leave the server.",
            )
            text(
                p,
                "Check your other devices. A computer still syncing here could upload a new copy.",
                0,
                207,
                w,
                6,
                "Secondary",
                2,
            )
            actions(p, "Delete stored copy…", to(confirm), to(back), "Back", True)
        elif key.startswith("offline"):
            note(
                p,
                86,
                "Deletion not confirmed",
                "We couldn’t reach "
                + name
                + ". Its copy may still exist. Sync stays off here. Try again when the server is available.",
                True,
                112,
            )
            actions(p, "Try again", to(confirm), to(back), "Done")
        else:
            note(
                p,
                86,
                "This can’t be undone",
                "Delete Alex’s encrypted copy from "
                + name
                + " only. Other devices and backups are unchanged. Make sure you can recover your profile.",
                True,
                112,
            )
            text(
                p,
                "Other computers still using this server may upload a new copy.",
                0,
                220,
                w,
                6,
                "Secondary",
                2,
            )
            actions(
                p,
                "Delete copy",
                to(
                    "deleted"
                    if last
                    else "offlineOff"
                    if key.endswith("Off")
                    else "oneGone"
                ),
                to(stored),
                danger=True,
            )


def photo(root, p, key, to):
    w = p["width"]
    if key == "existing":
        heading(
            p,
            "Share your existing photo?",
            "You chose this photo when it was private. Sideband will keep it private unless you choose to share it.",
        )
        avatar(p, 0, 96, "photo", 64)
        text(p, "Alex", 80, 103, w - 80, 3)
        text(p, "Visible only to you", 80, 133, w - 80, 6, "Secondary")
        text(
            p,
            "If you share it, members of every server you connect to as Alex will see this photo, including servers you join later.",
            0,
            186,
            w,
            6,
            "Ink",
            2,
        )
        peer_actions(
            p,
            250,
            [
                ("Use everywhere", to("saved")),
                ("Choose another…", to("replacement")),
                ("Keep initials", to("private")),
            ],
            primary=True,
        )
        text(p, "You can change this later in Edit profile.", 0, 396, w, 6, "Secondary")
        wire(named(node(p["parent"]), "Close"), to("private"))
        wire(root, to("private"), "Escape")
        return

    pc = key.startswith("pc")
    name = "Gaming PC" if pc else "Alex"
    if key in ("saved", "newSaved", "removed", "failed", "pcSaved", "removeFailed"):
        removing = key in ("removed", "removeFailed")
        failed = key in ("failed", "removeFailed")
        heading(
            p,
            "Profile saved",
            name + "   ·   " + ("Initials" if removing else "Profile photo"),
        )
        kind = "initial" if removing else "photo" if key == "saved" else "custom"
        avatar(p, 0, 82, kind, 52)
        text(
            p,
            "Using initials" if removing else "One photo across all servers",
            68,
            84,
            w - 68,
            3,
        )
        text(p, "Applies only to " + name + ".", 68, 114, w - 68, 6, "Secondary")
        if pc:
            note(
                p,
                170,
                "Night Shift updated",
                "Members now see this photo for @alex.pc. The Alex profile hasn’t changed.",
            )
        else:
            if failed:
                note(
                    p,
                    154,
                    "Night Shift couldn’t update",
                    "Members may still see the previous photo. Try again or reconnect to Night Shift.",
                    True,
                )
            else:
                note(
                    p,
                    154,
                    "Night Shift updated",
                    "Members now see your initials."
                    if removing
                    else "Members now see your profile photo.",
                )
            text(p, "Friday Games   ·   Offline", 0, 268, w, 5)
            text(
                p,
                "Your previous photo may still be visible there. It will be removed when you next connect."
                if removing
                else "Your latest photo will appear there the next time you connect as Alex.",
                0,
                296,
                w,
                6,
                "Secondary",
                3,
            )
        manage = {
            "saved": "manage",
            "newSaved": "manageNew",
            "removed": "manageInitial",
            "pcSaved": "pcWithPhoto",
        }
        if failed:
            actions(
                p,
                "Try again",
                to("removed" if removing else "newSaved"),
                to("manageInitial" if removing else "manageNew"),
                "Done",
            )
        else:
            actions(p, "Done", to(manage[key]))
        return

    private = key == "private"
    removing = key in ("removePhoto", "removeNew", "pcRemove")
    has_image = key in ("edit", "editNew", "pcEdit", "private")
    pending = key in (
        "replacement",
        "chosenPhoto",
        "firstPhoto",
        "pcChosen",
        "shareExisting",
    )
    kind = (
        ("pc" if pc else "initial")
        if removing or key in ("initial", "pcPhoto")
        else "photo"
        if key in ("edit", "private", "shareExisting")
        else "custom"
    )
    heading(
        p,
        "Edit profile",
        name + "   ·   " + ("On this computer" if pc else "Gaming PC and MacBook"),
    )
    avatar(p, 0, 76, kind, 60)
    if private:
        text(
            p,
            "Private photo   ·   Members see initials",
            78,
            70,
            w - 78,
            6,
            "Secondary",
        )
        button(p, "Share photo…", 78, 97, 160, to("shareExisting"))
        button(p, "Choose another…", 246, 97, 160, to("replacement"))
    elif removing:
        text(p, "Your initials will replace this photo.", 78, 94, w - 80, 5)
    elif has_image:
        button(p, "Change photo…", 78, 88, 160, to("pcChosen" if pc else "chosenPhoto"))
        button(
            p,
            "Remove photo",
            246,
            88,
            160,
            to(
                {"edit": "removePhoto", "editNew": "removeNew", "pcEdit": "pcRemove"}[
                    key
                ]
            ),
        )
    elif pending:
        text(p, "New profile photo", 78, 94, w - 80, 5)
    else:
        button(p, "Choose photo…", 78, 88, 160, to("pcChosen" if pc else "firstPhoto"))
    field(p, "Profile name", name, 0, 162, w)
    if private:
        note(
            p,
            246,
            "Your photo stays private",
            "You won’t be asked again. Choose Share photo to use it on every server you join as Alex.",
        )
    elif removing:
        note(
            p,
            246,
            "Remove from all servers",
            "Connected servers will show your initials when you save. Others may still show your photo until you reconnect.",
            True,
            106,
        )
    else:
        note(
            p,
            246,
            "Who can see your photo?",
            "Members of every server you join as "
            + name
            + " can see it. Connected servers update when you save. Others update when you reconnect.",
            h=110,
        )
    back = {
        "private": "managePrivate",
        "edit": "manage",
        "editNew": "manageNew",
        "pcEdit": "pcWithPhoto",
        "initial": "manageInitial",
        "pcPhoto": "pc",
    }
    if pending or removing:
        previous = {
            "chosenPhoto": "edit",
            "replacement": "private",
            "firstPhoto": "initial",
            "shareExisting": "private",
            "removePhoto": "edit",
            "removeNew": "editNew",
            "pcChosen": "pcPhoto",
            "pcRemove": "pcEdit",
        }
        target = {
            "shareExisting": "saved",
            "pcChosen": "pcSaved",
            "pcRemove": "pc",
            "removePhoto": "removed",
            "removeNew": "removed",
        }.get(key, "newSaved")
        actions(
            p,
            "Remove photo" if removing else "Save profile",
            to(target),
            to(previous[key]),
            danger=removing,
        )
    else:
        actions(p, "Save profile", None, to(back[key]))
        children(p)[-1]["opacity"] = 0.5


def check_action_layout(p):
    """Check the actual controls, including buttons drawn without peer_actions."""
    controls = [child for child in children(p) if child["id"] in button_ids]
    for item in controls:
        x, y = item["transform"][4:]
        assert (
            item["height"] == 36
            and 0 <= x <= p["width"] - item["width"]
            and 0 <= y <= p["height"] - 36
        ), (p["name"], item["name"])
    # Compare adjacent actions in a row or a stack. A wider break separates
    # unrelated actions (e.g. Back up first and the confirmation footer).
    direction = None
    for a, b in pairwise(controls):
        ax, ay = a["transform"][4:]
        bx, by = b["transform"][4:]
        if by - ay > 60:
            direction = None
            continue
        assert a["width"] == b["width"], (p["name"], a["name"], b["name"])
        step = (bx - ax, by - ay)
        assert step in ((a["width"] + 8, 0), (0, 44)), (p["name"], step)
        assert direction is None or step == direction, (p["name"], "partial wrap")
        direction = step


def draw_settings(name, group, draw, starts):
    sec = section("Settings · " + name, 136 + 964 * len(group))
    for row_index, (state, title) in enumerate(group.items()):
        for mode in MODES:

            def to(s, mode=mode):
                return (s, mode)

            root, p = profile_screen(
                sec,
                row_index,
                state,
                title,
                mode,
                state in starts,
                draw == sync_servers,
            )
            draw(root, p, state, to)
            check_action_layout(p)


draw_settings(
    "Local profiles · #206",
    {
        "local": "Profiles · Gaming PC",
        "link": "Link this computer",
        "compare": "Check the words",
        "approved": "Mac approved",
        "both": "Profiles · Both accounts",
        "choose": "Account for Night Shift",
        "chosen": "Alex selected",
        "kept": "Alex remembered",
        "pcChoice": "Gaming PC selected",
        "pcKept": "Gaming PC remembered",
        "manage": "Manage Alex",
        "manageNew": "Manage Alex · New photo",
        "managePrivate": "Manage Alex · Private photo",
        "manageInitial": "Manage Alex · Initials",
        "pcWithPhoto": "Manage Gaming PC · Photo",
        "pc": "Manage Gaming PC",
        "duplicate": "Already linked",
        "expired": "Expired code",
        "restore": "Restore another profile",
    },
    profiles,
    {"local", "both", "duplicate", "expired"},
)
draw_settings(
    "Remove a profile · #206",
    {
        "remove": "Remove Gaming PC",
        "removeReady": "Gaming PC · Name confirmed",
        "after": "Gaming PC removed",
        "removeAlex": "Remove Alex",
        "removeAlexReady": "Alex · Name confirmed",
        "blocked": "Still connected",
        "last": "Remove last profile",
        "onlyPC": "Manage only Gaming PC",
        "onlyAlex": "Manage only Alex",
        "lastAlex": "Remove last profile · Alex",
        "lastAlexReady": "Last profile · Alex confirmed",
        "backupLastAlex": "Backup · Last profile Alex",
        "lastReady": "Last profile · Name confirmed",
        "empty": "No profiles left",
        "backupPc": "Backup · Gaming PC",
        "backupAlex": "Backup · Alex",
        "backupSync": "Backup · Before turning off sync",
        "backupLast": "Backup · Last profile",
        "words": "Keep recovery words",
        "backedUp": "Backup confirmed",
    },
    profiles,
    {"remove", "blocked", "last", "empty"},
)
draw_settings(
    "Sync and stored copies · #207",
    {
        "two": "Two sync servers",
        "friday": "Remove Friday Games",
        "night": "Remaining server offline",
        "one": "One sync server",
        "stored": "Friday Games · Stored copy",
        "erase": "Friday Games · Confirm deletion",
        "offline": "Friday Games · Unconfirmed",
        "oneGone": "Friday Games · Deleted",
        "off": "Turn off sync",
        "none": "Sync off here",
        "storedLast": "Night Shift · Stored copy",
        "eraseLast": "Night Shift · Confirm deletion",
        "offlineLast": "Night Shift · Unconfirmed",
        "deleted": "Night Shift · Deleted",
        "storedOff": "Sync off · Friday Games",
        "eraseOff": "Sync off · Delete Friday Games copy",
        "offlineOff": "Sync off · Friday Games offline",
    },
    sync_servers,
    {"two", "off", "offline", "offlineLast"},
)
draw_settings(
    "Profile photo · #203",
    {
        "existing": "Existing private photo",
        "private": "Keep initials",
        "shareExisting": "Share existing photo",
        "replacement": "Choose a different photo",
        "edit": "Edit Alex",
        "chosenPhoto": "New photo · All servers",
        "saved": "Shared photo · One server offline",
        "newSaved": "Photo changed · One server offline",
        "editNew": "Edit updated photo",
        "failed": "Photo update delayed",
        "removePhoto": "Remove photo everywhere",
        "removeNew": "Remove updated photo",
        "removed": "Initials · One server offline",
        "removeFailed": "Removal delayed",
        "initial": "Alex · Initials",
        "firstPhoto": "Alex · Add a photo",
        "pcPhoto": "Gaming PC · Initials",
        "pcChosen": "Gaming PC · Add a photo",
        "pcSaved": "Gaming PC · Photo saved",
        "pcEdit": "Gaming PC · Edit photo",
        "pcRemove": "Gaming PC · Remove photo",
    },
    photo,
    {"existing", "edit", "failed", "removeFailed", "pcPhoto"},
)


def stage(sec, key, title, row, mode, template, start=False):
    w, h = node(template)["width"], node(template)["height"]
    frame = register(
        sec,
        (key, mode),
        title + " · " + mode,
        48 if mode == "desktop" else 1552,
        72 + row * 964,
        w,
        h,
        start,
    )
    return place(clone(frame, template), 0, 0)


def bind(root, label, dest):
    for it in walk(root):
        if it["name"] == label and it["type"] == "frame":
            wire(it, dest)


def picture_size(pic, h):
    pic["height"] = h
    sample = children(pic)[0]
    z = min(pic["width"] / sample["width"], h / sample["height"])
    place(
        sample,
        (pic["width"] - sample["width"] * z) / 2,
        (h - sample["height"] * z) / 2,
        z,
    )


bases = {
    "Room": (270884, 277298),
    "Cinema": (280159, 281152),
    "Mini player": (272852, 278029),
    "Fullscreen": (280546, 281489),
    "Pop out": (121350, 121350),
}


def member_preview():
    sec = section("Chat and voice · Published photos · #203", 2064)
    for j, mode in enumerate(MODES):
        for i, (key, title) in enumerate(
            [
                ("memberInitial", "Jules sees initials"),
                ("memberPhoto", "Jules sees the new photo"),
            ]
        ):
            root = stage(sec, key, title, i, mode, (240889, 244655)[j], True)
            person = named(root, "Alex · Listening")
            wire(person, ("memberInitial" if i else "memberPhoto", mode))
            for n in list(walk(root)):
                if n.get("characters") == "Alex (you)":
                    n.update(name="Alex", characters="Alex")
                if n.get("characters") == "Jules" and n["width"] > 250:
                    n.update(name="Jules (you)", characters="Jules (you)")
                if n["name"] == "Alex" and n["width"] == 100:
                    clear(n)
                    n.pop("fills", None)
                    if n["transform"][4] == 12:
                        icon(n, 241162, 0, 0, 100)
                        for q in children(node(n["parent"])):
                            if q.get("characters") == "Alex":
                                q.update(name="Jules", characters="Jules")
                    elif i:
                        icon(n, 18155, 0, 0, 100)
                    else:
                        box(n, "Initials", 0, 0, 100, 100, "Avatar sage", 50)
                        text(n, "A", 0, 27, 100, 1, "Canvas", align="center")


member_preview()


def watching():
    states = {
        "watch": "Watch Mina",
        "first": "Connecting",
        "retry": "Reconnecting",
        "paused": "Sharing paused",
        "ended": "Ended before first picture",
        "error": "Couldn’t connect",
    }
    sec = section("Chat and voice · First picture · #197", 136 + 964 * len(states))
    for i, (key, title) in enumerate(states.items()):
        for j, mode in enumerate(MODES):
            base = (
                (240889, 244655)[j]
                if key in ("watch", "ended", "error")
                else bases["Room"][j]
            )
            root = stage(
                sec,
                key,
                title,
                i,
                mode,
                base,
                key in ("watch", "ended", "error", "paused"),
            )
            if key in ("watch", "ended", "error"):
                person = named(root, "Mina · Speaking")
                if key == "ended":
                    for it in (person,) + tuple(
                        c
                        for c in walk(root)
                        if c["name"] == "Mina" and c["width"] == 225
                    ):
                        for c in children(it):
                            if c["name"] in ("LIVE", "Watch"):
                                c["visible"] = False
                else:
                    wire(person, ("first", mode))
                    for it in walk(root):
                        if (
                            it["name"] == "Watch"
                            and node(it["parent"])["name"] == "Mina"
                        ):
                            wire(it, ("first", mode))
                if key != "watch":
                    layer = named(root, "Conversation")
                    w = layer["width"]
                    alert = box(
                        layer,
                        "Viewing notice",
                        w / 2 - 193,
                        layer["height"] / 2 - 34,
                        386,
                        68,
                        "Raised",
                        12,
                        "Edge",
                    )
                    text(
                        alert,
                        "Mina stopped sharing."
                        if key == "ended"
                        else "Couldn’t open Mina’s stream.",
                        16,
                        24,
                        248,
                        5,
                    )
                    button(
                        alert,
                        "Close" if key == "ended" else "Try again",
                        268,
                        16,
                        102,
                        ("watch" if key == "ended" else "first", mode),
                    )
                continue
            pic = named(root, "Mina · Picture")
            clear(pic)
            x, y = pic["width"] / 2, pic["height"] / 2
            icon(pic, 278054, x - 32, y - 59, 64)
            label = {
                "first": "Connecting to Mina’s stream…",
                "retry": "Reconnecting to Mina’s stream…",
                "paused": "Sharing paused",
            }[key]
            text(pic, label, 0, y + 23, 2 * x, 3, "Ink", align="center")
            wire(pic, (("Room", initial_mix), mode))
            bind(root, "Stop watching", ("watch", mode))
            wire(root, ("watch", mode), "Escape")


def strip(parent, x, y, width, state, go, mini):
    height = 132 if mini else 64
    p = box(parent, "Mina · Sound controls", x, y, width, height, "Panel", 10, "Edge")
    level, muted, lowered, _ = state
    slider_w = width - 108 if mini else min(width - 544, 190)
    cx = 14
    cy = 24 if mini else 32
    slider = wire(
        box(p, "Share volume", cx, cy - 18, slider_w, 36),
        go((75 - level, muted, lowered, True)),
    )
    box(slider, "Track", 0, 16, slider_w, 4, "Edge", 2)
    offset = slider_w * level / 100
    box(slider, "Level", 0, 16, offset, 4, "Muted" if muted else "Mint", 2)
    box(slider, "Thumb", offset - 8, 10, 16, 16, "Muted" if muted else "Mint", 8)
    if level == 25 and not muted:
        focus(p, cx, cy - 16, slider_w, 32)
    text(p, str(level) + "%", cx + slider_w + 10, cy - 10, 42, 5, "Secondary")
    if mini:
        button(
            p,
            "Unmute" if muted else "Mute",
            12,
            44,
            92,
            go((level, not muted, lowered, True)),
        )
        toggle(
            p,
            "Lower during speech",
            12,
            88,
            width - 24,
            lowered,
            go((level, muted, not lowered, True)),
        )
    else:
        button(
            p,
            "Unmute" if muted else "Mute",
            cx + slider_w + 60,
            14,
            96,
            go((level, not muted, lowered, True)),
        )
        toggle(
            p,
            "Lower sound during conversation",
            width - 352,
            14,
            284,
            lowered,
            go((level, muted, not lowered, True)),
        )
    closer = wire(
        box(p, "Close sound controls", width - 42, 6 if mini else 14, 36, 36),
        go((level, muted, lowered, False)),
    )
    icon(closer, 279623, 8, 8, 20)


def player(sec, view, state, title, i, mode, j):
    def go(s, v=view):
        return ((v, s), "desktop" if v == "Pop out" else mode)

    floating = view == "Mini player"
    popup = view == "Pop out"
    full = view == "Fullscreen"
    level, muted, lowered, opened = state
    shown = (level, muted, lowered, False)
    root = stage(
        sec,
        (view, state),
        view + " · " + title,
        i,
        mode,
        bases[view][j],
        state == initial_mix,
    )
    holder = (
        named(root, "Mini player")
        if floating
        else root
        if popup
        else named(root, "Conversation")
    )
    pic = named(holder, "Native video · Mina" if popup else "Mina · Picture")
    x, y = pic["transform"][4:]
    w, h = pic["width"], pic["height"]
    if floating:
        trigger = box(holder, "Volume", w - 156, h + 6, 36, 36, None, 8)
        for item in children(holder):
            if item["name"] == "Mina":
                item["width"] = 56
    else:
        trigger = named(
            holder, "Volume" if full else "Share volume" if popup else "Sound · 50%"
        )
        clear(trigger)
    icon(trigger, 279741 if muted else 277352, 7, 7, 20)
    if opened:
        paint(trigger, "Voice tint")
        wire(trigger, go(shown))
        wire(root, go(shown), "Escape")
        if floating:
            holder["transform"][5] -= 132
            holder["height"] += 132
            strip(holder, 0, h + 48, w, state, go, True)
        else:
            # Fit the entire picture above both the sound strip and any fullscreen controls.
            space = 154 if full else 72
            picture_size(pic, h - space)
            bar_width = min(w, 720)
            strip(
                holder,
                x + (w - bar_width) / 2,
                y + h - space + 8,
                bar_width,
                state,
                go,
                False,
            )
    else:
        wire(trigger, go((level, muted, lowered, True)))
        if full:
            wire(root, go(shown, "Room"), "Escape")
        if view == "Room":
            if state == initial_mix:
                wire(pic, ("retry", mode))
            bind(root, "general", go(shown, "Mini player"))
    for label, destination in [
        ("Cinema", "Cinema"),
        ("Exit cinema", "Room"),
        ("Exit fullscreen", "Room"),
        ("Fullscreen", "Fullscreen"),
        ("Return to room", "Room"),
        ("Pop out", "Pop out"),
    ]:
        bind(root, label, go(shown, destination))
    bind(root, "Stop watching", ("watch", mode))


initial_mix = (50, False, False, False)
watching()
mixes = {}
for lowered in (False, True):
    for muted in (False, True):
        for level in (50, 25):
            for opened in (False, True):
                title = ("Sound at " if opened else "Playing at ") + str(level) + "%"
                if muted:
                    title += " · Muted"
                if lowered:
                    title += " · Conversation"
                if (level, muted, lowered, opened) == initial_mix:
                    title = "Playing"
                mixes[level, muted, lowered, opened] = title
for view in bases:
    sec = section("Chat and voice · " + view + " sound · #210", 136 + 964 * len(mixes))
    for i, (key, title) in enumerate(mixes.items()):
        for j, mode in enumerate(MODES if view != "Pop out" else ["desktop"]):
            player(sec, view, key, title, i, mode, j)


def plan(title, groups):
    sec = section("Interaction plan · " + title, 1020)
    for col, (subject, content) in enumerate(groups):
        f = register(sec, subject, subject, 50 + col * 1510, 75, 1420, 875)
        text(f, subject, 42, 38, 1300, 1)
        for i, (label, body, dest) in enumerate(content):
            y = 115 + 144 * i
            line(f, 42, y, 1336)
            text(f, label, 42, y + 26, 270, 3, "Ink", 2)
            text(f, body, 320, y + 26, 730, 4, "Secondary", 4)
            for j, mode in enumerate(MODES):
                button(f, mode.capitalize(), 1086 + j * 142, y + 26, 132, (dest, mode))


plan(
    "Profiles · #206",
    [
        (
            "Keep both accounts",
            [
                (
                    "Find your account",
                    "List the profiles on this computer, the current profile and each server username. Distinguish identical names by account and server. Keep unsaved profile edits safe when switching.",
                    "both",
                ),
                (
                    "Receive a profile",
                    "Link this computer accepts a private link or a sync server and code. Link a device on the trusted computer creates the invitation. Check all three words before approval. Never log codes or links.",
                    "link",
                ),
                (
                    "Confirm on the Mac",
                    "Click the waiting message to simulate approving the request on the Mac. Finish linking adds a separate profile. Cancel, denial and expiry leave the existing device unchanged.",
                    "compare",
                ),
                (
                    "Check before adding",
                    "Pairing and backup restore check the identity against every local profile. A duplicate offers the existing profile. An unavailable key or invalid backup offers retry without replacing anything.",
                    "duplicate",
                ),
                (
                    "Next connection",
                    "Choose the server account explicitly. Keep the current call, conversation and draft. Remember the choice for the next connection, including after restart. Preserve the existing conflict review on other computers.",
                    "choose",
                ),
            ],
        ),
        (
            "Remove only a local profile",
            [
                (
                    "Before removal",
                    "Show the exact profile, local memberships and any unsynced changes. Require disconnection from its active servers first. Leave all unrelated calls, profiles and settings alone.",
                    "blocked",
                ),
                (
                    "Keep access",
                    "Offer a backup, especially for the last profile. Complete the existing file and recovery words flow. Never treat starting a backup as proof of recovery. Return without deleting anything.",
                    "backupLast",
                ),
                (
                    "Confirm the name",
                    "The field starts empty. Select it to simulate typing the name. Only an exact match enables Remove locally. Cancel or Escape keeps the profile. Confirm again after any intervening changes.",
                    "last",
                ),
                (
                    "Local effect",
                    "Remove only that profile’s local data, credentials, cached account choices and startup preference. Keep server accounts, remote copies and paired devices. Revocation is a separate action.",
                    "remove",
                ),
                (
                    "After removal",
                    "Never auto-connect after removal. If no profiles remain, show three equal actions in one row or one stack with 8 px gaps. Recover unfinished cleanup on restart and report any problems.",
                    "empty",
                ),
            ],
        ),
    ],
)

plan(
    "Sync servers · #207",
    [
        (
            "Choose where to sync",
            [
                (
                    "See pending changes",
                    "Show the profile, chosen servers, addresses and latest sync result. Keep activity and replacement accessible. Updating the profile’s sync choices must never leave a community.",
                    "two",
                ),
                (
                    "Keep one server",
                    "Check the remaining server holds the latest changes before switching. Save and verify the new choice there. Linked computers adopt it when they next sync through that server.",
                    "friday",
                ),
                (
                    "Offline devices",
                    "A removed server can be offline. If the retained server is offline or a write fails, keep the old choice and unsent changes. A stale copy must never silently restore a removed server.",
                    "night",
                ),
                (
                    "Last server",
                    "Offer backup first. Turn off sync immediately here, even offline. Keep local edits. Explain that linking needs a sync server. Other computers may continue using their own last choice until changed there.",
                    "off",
                ),
                (
                    "No automatic restart",
                    "Keep sync off on this computer after a restart, reconnect or delayed response until explicitly enabled. Show known stored copies separately from active servers. Never assume the old server erased data.",
                    "none",
                ),
            ],
        ),
        (
            "Delete a stored copy",
            [
                (
                    "Separate decision",
                    "Open Details after stopping sync. Name the exact profile and server. Do not request deletion as part of stopping sync, leaving a server, removing a device or removing a profile.",
                    "stored",
                ),
                (
                    "Before sending",
                    "Explain that the action affects only this server’s encrypted copy. A device still syncing could recreate it. Offer Cancel. Escape cancels without sending a request.",
                    "erase",
                ),
                (
                    "Confirm ownership",
                    "Require the correct signed-in account. Check the selected profile and current copy again. If the copy changed, stop for fresh review. Never erase another account’s copy or overwrite newer edits.",
                    "eraseLast",
                ),
                (
                    "Failed or offline",
                    "No automatic retries. A timeout or lost connection leaves deletion unconfirmed. Try again reopens confirmation. A failure never enables sync.",
                    "offline",
                ),
                (
                    "Confirmed",
                    "Report deletion only after the server confirms the target copy is gone. Keep local profiles, memberships and backups. Make no claim about other devices, server backups or future uploads.",
                    "deleted",
                ),
            ],
        ),
    ],
)

plan(
    "Profile photo · #203",
    [
        (
            "One photo per profile",
            [
                (
                    "One place to edit",
                    "Open Profile and devices, pick a profile and choose Edit profile. Keep the server usernames in the membership list. No server has a separate image override or update switch.",
                    "manage",
                ),
                (
                    "Previously private",
                    "Ask once for an existing private photo. Use everywhere shares this photo. Choosing another opens a preview. Keep initials, Close or Escape leaves it private and does not block sign-in.",
                    "existing",
                ),
                (
                    "Keep initials",
                    "Remember the choice for this profile. Opening the editor, changing just the name, linking a computer or restoring a backup must never silently publish a private photo. Allow an explicit choice later.",
                    "private",
                ),
                (
                    "Save a photo",
                    "Show the audience before saving. Every server this profile connects to, including future servers, gets the same photo. Cancel preserves the previous image. Keep other profiles independent.",
                    "chosenPhoto",
                ),
                (
                    "Remove everywhere",
                    "Preview initials before confirming. Clear the photo for this profile. Connected servers update now. Others can still show their last copy until the next connection. Never imply remote deletion before confirmation.",
                    "removePhoto",
                ),
            ],
        ),
        (
            "What other people see",
            [
                (
                    "Live updates",
                    "Update chat, member lists, profile cards and voice participants for authorized members without restarting. Select Alex in Jules’s view to compare the picture and initials.",
                    "memberPhoto",
                ),
                (
                    "One server offline",
                    "Apply the latest saved choice on each connection, including the first visit to a new server. Skip superseded updates. Keep sign-in independent of photo transfer.",
                    "newSaved",
                ),
                (
                    "Update delayed",
                    "Show the server that could not update and offer retry. Keep its previous photo until the upload succeeds. Never reuse a private message attachment. Validate ownership, image limits and metadata.",
                    "failed",
                ),
                (
                    "Removal delayed",
                    "If removal fails, show where the old image may remain. Retry only the latest change for the correct membership. Invalidate cached images after removal and show initials when a photo cannot load.",
                    "removeFailed",
                ),
                (
                    "Other profiles",
                    "Keep photos and permissions separate for different profiles, even on the same server. Check with two installed clients, two servers, reconnection, stale devices and switching accounts.",
                    "pcSaved",
                ),
            ],
        ),
    ],
)

plan(
    "Watching · #197, #210",
    [
        (
            "First picture and recovery",
            [
                (
                    "Watch",
                    "Choose Mina’s LIVE badge. An explicit Watch starts one session. A new Watch after Stop starts fresh. A move between views keeps the existing session.",
                    "watch",
                ),
                (
                    "Connecting",
                    "Until the first picture reaches the display, use Connecting. Audio arriving, decoded frames, keyframe requests and startup delays do not count as earlier playback. Select the slate to simulate the first picture.",
                    "first",
                ),
                (
                    "Reconnecting",
                    "Select the playing picture to simulate interruption. Use Reconnecting only after real playback. Restore the picture without resubscribing when possible. Announce each transition once in the active player.",
                    "retry",
                ),
                (
                    "Pause and privacy",
                    "Sharing paused overrides both waiting states. Immediately clear stale picture and sound. Never call hidden video, source changes or a minimized player a network interruption.",
                    "paused",
                ),
                (
                    "Failed or ended",
                    "If starting fails, offer Try again while the share exists. If sharing ends before the first picture, clear the subscription and return to the people view. Keep the voice session.",
                    "ended",
                ),
            ],
        ),
        (
            "Mix sound without hiding video",
            [
                (
                    "Room and Cinema",
                    "Open the speaker control. Fit the complete picture above the sound strip. Keep the native surface visible and subscribed. Never lift general overlay protection. Adjusting sound must not restart playback.",
                    ("Room", (50, False, False, True)),
                ),
                (
                    "Keyboard",
                    "Focus the slider when opening. Use arrows or Home and End for volume. Tab to Mute, conversation mix and Close. Escape closes just the strip and returns focus to the speaker. Changes apply immediately.",
                    ("Cinema", (25, False, False, True)),
                ),
                (
                    "Mini player",
                    "Expand away from the composer. Keep the grip and return controls reachable. Reposition within the workspace after resizing. Keep all controls clear of the picture and other active players.",
                    ("Mini player", (50, False, False, True)),
                ),
                (
                    "Other views",
                    "Preserve each mix across views. In fullscreen keep controls visible during interaction. In pop-out use space below the picture. Keep Deafen and privacy gates authoritative.",
                    ("Fullscreen", (50, False, False, True)),
                ),
                (
                    "Verify on Windows",
                    "Use a moving share on Windows. Test mute, volume, multiple shares, source loss, pause, permission loss and menus. Hide stale content immediately. The draft uses static sample art and simulated slider steps.",
                    ("Room", (25, True, False, True)),
                ),
            ],
        ),
    ],
)

cancels = {it["id"]: dest for it, dest, _ in links if it["name"] == "Cancel"}
for frame in frames.values():
    if any(item["name"] == "Settings" for item in children(frame)):
        cancel = next(
            (cancels[it["id"]] for it in walk(frame) if it["id"] in cancels), None
        )
        if cancel:
            wire(frame, cancel, "Escape")
for it, key, trigger in links:
    assert str(it["id"]) in nodes and key in frames, (key, it["name"])
    it.setdefault("interactions", []).append(
        {
            "trigger": trigger,
            "actions": [{"type": "navigate", "dest": frames[key]["id"]}],
            "transition": {"type": "instant"},
            "duration_ms": 300,
            "easing": "easeOut",
        }
    )
for it in walk(page):
    assert all(n["parent"] == it["id"] for n in children(it))
starts = {flow["start"] for flow in page["flows"]}
routes = {
    f["id"]: {
        a["dest"]
        for it in walk(f)
        for i in it.get("interactions", [])
        for a in i["actions"]
    }
    for f in frames.values()
}
reachable = starts.copy()
while extra := set().union(*(routes[k] for k in reachable)) - reachable:
    reachable.update(extra)
assert set(routes) == reachable, [node(k)["name"] for k in set(routes) - reachable]
assert len({f["name"] for f in frames.values()}) == len(frames)
print(TITLE, len(frames), "frames,", len(links), "links")
for f in frames.values():
    print(f["id"], f["name"])
pages = {node(k)["name"]: node(k) for k in doc["pages"]}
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


# Keep the old decision boards and task examples reachable while directing
# the Settings directory and account entry points to the current screens.
def update_entries():
    targets = {
        "Profile and devices": "Profiles · Both accounts · compact",
        "Sync servers": "Two sync servers · compact",
        "Nested page headings": "Manage Alex · compact",
        "Unsaved profile edits": "Manage Alex · compact",
    }
    starts = {
        n["name"]: n["id"]
        for n in nodes.values()
        if n["type"] == "frame" and n["name"] in targets.values()
    }
    directory = node(8646)
    assert directory["name"] == "Settings directory"
    for label, dest in targets.items():
        item = next(n for n in children(directory) if n["name"] == label)
        item["interactions"][0]["actions"][0]["dest"] = starts[dest]
    for n in nodes.values():
        if n["name"] in (
            "Settings wide",
            "Open personal settings",
            "Account",
            "Profile settings",
            "Profile and devices",
        ):
            for event in n.get("interactions", []):
                for action in event.get("actions", []):
                    if action.get("dest") in (7473, 8382):
                        action["dest"] = starts[targets["Profile and devices"]]
    for page_id in doc["pages"]:
        for flow in node(page_id).get("flows", []):
            if flow["start"] in (7473, 7528, 8382) and not flow["name"].startswith(
                "Archive · "
            ):
                flow["name"] = "Archive · " + flow["name"]


update_entries()

result = BytesIO()
with zipfile.ZipFile(result, "w") as target:
    for entry, data in entries:
        if entry.filename == "document.json":
            data = json.dumps(doc, separators=(",", ":"), ensure_ascii=False).encode()
        target.writestr(entry, data)
assert zipfile.ZipFile(result).testzip() is None
assert sha256(FILE.read_bytes()).digest() == digest, "Workspace changed during replay"
FILE.write_bytes(result.getvalue())

guide = """# Profiles and viewing

Open [Sideband workspace](../Sideband%20workspace.figcraft) on **Settings**, **Chat and voice** or **Interaction plan**. Each section below names the frames exactly as shown in Layers. The interaction plans link to the relevant desktop and compact examples.

## Review paths

- **Link your Mac profile on Windows (#206)**. Start in **Profiles · Gaming PC**. Select **Link this computer → Continue**, then the waiting message to simulate approval on the Mac. Select **Finish linking → Choose → Choose beside Alex → Use Alex**. The next connection uses that account. Try **Manage** beside Gaming PC to review local removal. Click the empty confirmation field to simulate typing the name. **Back up first** simulates the file dialog and recovery words.
- **Choose sync servers (#207)**. Start in **Two sync servers**. Choose **Manage** beside Friday Games, then **Remove server**. Review the stored copy under **Details**. To turn off the last server, choose **Manage** beside Night Shift. Compare **Friday Games · Unconfirmed** with **Friday Games · Deleted**. No real data is deleted.
- **Use one photo everywhere (#203)**. Start at **Manage Alex → Edit profile → Change photo… → Save profile**. Check the offline example, then try **Done → Edit profile → Remove photo**. For a previously private picture, start at **Existing private photo**. Try **Keep initials** or **Use everywhere**. In **Jules sees initials**, select Alex to compare what another member sees. **Photo update delayed** and **Removal delayed** demonstrate retry.
- **Check equal actions (#206)**. Compare **No profiles left** at both sizes. Link, restore and create share the same width and height. They form one row when all three fit or a single column when space is tight.
- **See the first picture (#197)**. Start in **Watch Mina**, select Mina’s LIVE badge, then the waiting picture to simulate reception. Click the playing room picture at its initial 50% setting to simulate an interruption. Click again for recovery. The separate ending and failed-start examples start from the interaction plan or the flow list.
- **Adjust volume (#210)**. Start in **Room · Playing**. Select the speaker, then the slider, Mute, Unmute and Close. Compare Cinema, fullscreen and pop-out. On desktop, select **#general** for the mini player. On compact screens start in **Mini player · Playing**. Escape closes the mix strip.

The prototype simulates device approval, typed input, saving, deletion, audio and playback. The controls demonstrate preset steps. Existing settings outside these review paths provide context. Replay with `python3 docs/design/replay/profiles-viewer.py` from the repository root. Start from the base workspace or its review draft. The script checks navigation and promotes the approved sections, keeping links across pages."""
index = [guide, "", "## Frames by section", ""]
for sec in sections:
    index += ["### " + node(sec["parent"])["name"] + " · " + sec["name"], ""]
    index.extend("- " + f["name"] for f in children(sec))
    index.append("")
(HERE / "profiles-viewer.md").write_text("\n".join(index))
