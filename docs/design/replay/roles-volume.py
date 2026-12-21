"""Replay the role management and live voice volume flows on the shared workspace."""

import json
import zipfile
from copy import deepcopy
from hashlib import sha256
from io import BytesIO
from pathlib import Path

from display_settings import rgb

HERE = Path(__file__).resolve().parent
FILE = HERE.parent / "Sideband workspace.figcraft"
TITLE = "Drafts · Roles and voice volume (#208, #193)"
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
        assert root == doc["pages"][-1] and children(node(root))[0]["name"].endswith(
            "#208"
        )
        comments = json.dumps(doc.get("comments", []))
        assert not any(str(it["id"]) in comments for it in walk(node(root))), (
            "Retain review threads"
        )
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


def clear(p):
    for c in children(p):
        remove(c)
    p["children"] = []


AV = {"Mina": 290284, "Owen": 290339, "Jules": 290275, "Alex": 290442}


def face(p, who, x, y, size=36):
    return icon(p, AV[who], x, y, size)


# Keep the actual administration shell, including the navigation for all ten tools.
TABS = ("Members", "Roles", "Channels")
MEMBERS = {
    "members": "Members",
    "find": "Search members",
    "owen": "Owen",
    "grant": "Add Mod",
    "access": "Check access",
    "voiceAccess": "Join Green Room",
    "current": "Current access",
    "assigned": "Saved access",
    "private": "Invitation needed",
    "saved": "Mod assigned",
    "remove": "Remove Mod",
    "discard": "Unsaved changes",
    "blocked": "Protected member",
    "stale": "Changed elsewhere",
    "failed": "Save failed",
}
ROLES = {
    "roles": "Roles",
    "findRole": "Search roles",
    "mod": "Mod permissions",
    "edit": "Review role change",
    "roleSaved": "Role saved",
    "legacy": "Existing server",
    "create": "Create Mod",
    "created": "Mod created",
    "locked": "Protected role",
}
CHANNELS = {
    "channels": "Channels",
    "findRoom": "Search channels",
    "staff": "Staff chat",
    "allow": "Allow posting",
    "deny": "Inherit posting",
    "who": "Choose a member",
    "checked": "Check Owen",
    "updated": "Exception saved",
    "conflict": "Exception changed",
}
VOLUME = {
    "people": "People",
    "tile": "Tile actions",
    "roster": "Members",
    "actions": "Member actions",
    "initial": "Mina at 100%",
    "live": "Adjust to 65%",
    "quiet": "Saved at 65%",
    "closed": "Back in voice",
    "muted": "Muted for me",
    "reset": "Reset while muted",
    "muteDefault": "Mute at 100%",
    "mutedAdjust": "Adjust while muted",
    "keys": "Keyboard at 105%",
    "error": "Save failed",
    "lost": "Disconnected",
    "restored": "Reset to 100%",
}


def start(sec, mode, i, prefix, name, key, flow):
    small = mode == "compact"
    w, h = (760, 600) if small else (1440, 900)
    return register(
        sec,
        (key, mode),
        f"{prefix} · {name} · {mode}",
        1550 if small else 48,
        80 + i * 980,
        w,
        h,
        flow,
    )


def message(p, y, body, tone="Mint", lines=1):
    text(p, body, 0, y, p["width"], 6, tone, lines)


def note(p, y, h, heading, detail, alert=False):
    w = p["width"]
    row = box(p, heading, 0, y, w, h, "Rose tint" if alert else "Voice tint", 8)
    text(row, heading, 14, 9, w - 28, 5, "Alert" if alert else "Mint")
    text(row, detail, 14, 33, w - 28, 6, "Ink", 2)
    return row


def footer(p, actions):
    w, h = p["width"], p["height"]
    line(p, 0, h - 49, w)
    x = w
    for name, width, dest, primary in reversed(actions):
        x -= width
        button(p, name, x, h - 36, width, dest, primary)
        x -= 8
    assert x >= -8


def heading(p, name, detail, person=None):
    left = 52 if person else 0
    if person:
        face(p, person, 0, 2, 40)
    text(p, name, left, 0, p["width"] - left, 3)
    text(p, detail, left, 27, p["width"] - left, 6, "Secondary")


def choice(p, y, label, description, selected, dest=None, disabled=False):
    w = p["width"]
    row = box(
        p,
        label,
        0,
        y,
        w,
        52,
        "Voice tint" if selected and not disabled else "Raised",
        8,
    )
    chk = box(
        row,
        "Checkbox",
        12,
        17,
        18,
        18,
        "Mint" if selected else "Canvas",
        4,
        None if selected else "Muted",
    )
    if selected:
        text(chk, "✓", 0, -1, 18, 5, "On coral", align="center")
    if disabled:
        chk["opacity"] = 0.5
    text(row, label, 42, 5, w - 52, 5)
    text(row, description, 42, 26, w - 52, 6, "Secondary")
    wire(row, dest)


def browser(p, tab, state, go, selected):
    w, h = p["width"], p["height"]
    search = ("find", "findRole", "findRoom")[tab]
    base = ("members", "roles", "channels")[tab]
    filtered = state == search
    field = box(p, "Search", 0, 0, w, 40, "Rail", 8, "Focus" if filtered else "Edge")
    icon(field, 290270, 12, 11, 18)
    value = ("Owe", "Mo", "staff")[tab] if filtered else "Search " + TABS[tab].lower()
    text(field, value, 40, 10, w - 48, 6, "Ink" if filtered else "Muted")
    wire(field, go(base if filtered else search))
    mod = state in ("saved", "remove", "assigned")
    rows = [
        [
            ("Owen", "Mod · User" if mod else "User", "owen"),
            ("Mina", "Mod · User", None),
            ("Jules", "Admin · User", "blocked"),
            ("Alex", "User", None),
        ],
        [
            ("Admin", "Protected", "locked"),
            ("Mod", "1 member", "mod"),
            ("User", "Everyone", None),
        ],
        [
            ("#staff", "Text channel", "staff"),
            ("#general", "Text channel", None),
            ("Green Room", "Voice channel", None),
            ("Briefing", "Invite only", None),
        ],
    ][tab]
    if state in ("legacy", "create"):
        rows.pop(1)
    if state == "created":
        rows[1] = ("Mod", "Unassigned", "mod")
    if filtered:
        rows = [rows[1 if tab == 1 else 0]]
    y = 52
    if tab == 1:
        text(p, "HIGHEST ROLE FIRST", 4, y, w - 8, 7, "Muted")
        y += 26
    for label, detail, key in rows:
        on = selected and key == selected
        height = 48 if w > 300 else 56
        row = box(
            p,
            label,
            0,
            y,
            w,
            height,
            "Voice tint" if on else "Raised" if filtered else None,
            8,
        )
        x = 12
        if tab == 0:
            face(row, label, x, (height - 32) / 2, 32)
            x += 44
        if w > 300:
            text(row, label, x, 14, 195, 5, "Ink")
            text(row, detail, w - 244, 14, 228, 6, "Secondary", align="right")
        else:
            text(row, label, x, 7, w - x - 6, 5, "Mint" if on else "Ink")
            text(row, detail, x, 29, w - x - 6, 6, "Secondary")
        if key:
            wire(row, go(key))
        y += height + 4
    if tab == 1:
        if state == "legacy":
            button(p, "Create Mod", 0, h - 36, w, go("create"), True)
        elif state != "create":
            button(p, "Create role", 0, h - 36, w)


def member(p, state, go, small):
    w = p["width"]
    if state == "blocked":
        heading(p, "Jules", "@jules  ·  Admin", "Jules")
        note(
            p,
            66,
            86,
            "Protected member",
            "Jules has a higher role than you. Only someone above Jules can change these roles.",
        )
        choice(p, 164, "Admin", "Full server access", True, disabled=True)
        footer(p, [("Back to members", 154, go("members"), False)])
        return
    if state in ("current", "assigned"):
        assigned = state == "assigned"
        heading(
            p,
            "Owen’s access",
            "Saved roles  ·  " + ("Mod and User" if assigned else "User"),
            "Owen",
        )
        button(p, "#staff", 0, 60, w)
        note(
            p,
            108,
            86,
            "Can view" if assigned else "Hidden",
            "Mod allows Owen to see this channel. It takes priority over User."
            if assigned
            else "User denies viewing this channel. Owen has no higher role that allows access.",
        )
        message(
            p,
            206,
            "Can’t post  ·  Mod denies posting."
            if assigned
            else "Can’t post in a hidden channel.",
            "Secondary",
        )
        footer(p, [("Back to Owen", 136, go("saved" if assigned else "owen"), False)])
        return
    if state == "voiceAccess":
        heading(p, "Owen’s access", "After saving  ·  Mod and User", "Owen")
        ctrl = button(p, "Green Room", 0, 60, w, go("access"))
        icon(ctrl, 227540, w - 28, 10, 16)
        note(
            p,
            108,
            86,
            "Can join and speak",
            "User allows both. Green Room has no rule that changes those permissions.",
        )
        message(p, 206, "Mod adds the ability to move people in voice.", "Secondary")
        footer(p, [("Back to Owen", 136, go("grant"), False)])
        return
    if state in ("access", "private"):
        private = state == "private"
        heading(p, "Owen’s access", "After saving  ·  Mod and User", "Owen")
        control = button(
            p,
            "Briefing" if private else "#staff",
            0,
            60,
            w,
            go("voiceAccess" if private else "private"),
        )
        icon(control, 227540, w - 28, 10, 16)
        if private:
            note(
                p,
                108,
                86,
                "Owen needs an invitation",
                "Adding Mod won’t open this invite-only room. Use Room settings → Access to invite Owen.",
            )
            message(p, 206, "Can’t see the room, post or join voice.", "Secondary")
        else:
            note(
                p,
                108,
                86,
                "Hidden → Can view",
                "Mod allows viewing #staff. It ranks above User, which denies viewing this channel.",
            )
            message(
                p,
                206,
                "Can’t post  ·  Mod denies sending messages in #staff.",
                "Secondary",
            )
        footer(p, [("Back to Owen", 136, go("grant"), False)])
        return
    saved = state in ("saved", "remove")
    pending = state in ("grant", "remove", "failed", "stale", "discard")
    checked = (saved and state != "remove") or (pending and state != "remove")
    heading(p, "Owen", "@owen  ·  " + ("Mod and User" if saved else "User"), "Owen")
    first = 58 if small else 68
    choice(p, first, "Admin", "Protected by your role level", False, disabled=True)
    choice(
        p,
        first + 60,
        "Mod",
        "Moderate messages and voice. Can kick members.",
        checked,
        go(
            "remove"
            if state == "saved"
            else "saved"
            if state == "remove"
            else "owen"
            if checked
            else "grant"
        ),
    )
    choice(p, first + 120, "User", "Automatic for everyone", True, disabled=True)
    y = first + 182
    if state == "stale":
        message(p, y, "Roles changed on the server. Reload to review them.", "Alert")
        footer(
            p,
            [
                ("Cancel", 86, go("members"), False),
                ("Reload roles", 132, go("owen"), True),
            ],
        )
        return
    if state == "failed":
        message(p, y, "Couldn’t save. Your changes are still here.", "Alert")
    elif state == "saved":
        message(p, y, "Saved. Owen can now moderate chat and voice.")
    elif pending:
        message(
            p,
            y,
            "Remove Mod · Owen will lose access to #staff."
            if state == "remove"
            else "Add Mod · Owen will be able to see #staff.",
        )
    else:
        message(p, y, "Select a role to change Owen’s access.", "Secondary")
    if pending:
        acts = [("Cancel", 78, go("saved" if state == "remove" else "owen"), False)]
        if state != "remove":
            acts.append(("Check access", 124, go("access"), False))
        acts.append(
            (
                "Try again" if state == "failed" else "Save changes",
                126,
                go("owen" if state == "remove" else "saved"),
                True,
            )
        )
        footer(p, acts)
    else:
        footer(
            p,
            [
                ("Check access", 124, go("assigned" if saved else "current"), False),
                ("Done", 90, go("members"), False),
            ],
        )


def role(p, state, go):
    if state == "locked":
        heading(p, "Admin", "Protected role")
        note(
            p,
            66,
            90,
            "You can’t edit this role",
            "You can only edit roles below your highest role. Ask a higher-ranked admin for help.",
        )
        footer(p, [("Back to roles", 130, go("roles"), False)])
        return
    if state == "create":
        heading(p, "Create Mod?", "Optional role for this server")
        note(
            p,
            62,
            86,
            "Chat and voice moderation",
            "Kick, time out, delete and pin messages, skip slow mode, mute and move people in voice.",
        )
        message(
            p,
            164,
            "No bans or server management. Nobody gets this role until you assign it.",
            "Secondary",
            2,
        )
        footer(
            p,
            [
                ("Cancel", 90, go("legacy"), False),
                ("Create Mod", 124, go("created"), True),
            ],
        )
        return
    changed = state == "edit"
    heading(
        p,
        "Mod",
        "Role permissions  ·  " + ("Unassigned" if state == "created" else "1 member"),
    )
    choice(
        p,
        60,
        "Kick members",
        "Remove a lower-ranked member from the server.",
        state not in ("edit", "roleSaved"),
        go("mod" if changed else "edit"),
    )
    choice(p, 120, "Time out members", "Temporarily restrict posting.", True)
    choice(p, 180, "Manage messages", "Delete and pin messages. Skip slow mode.", True)
    if changed:
        message(p, 254, "Remove Kick members from Mod. Mina has this role.", "Mint", 2)
    else:
        msg = {
            "created": "Mod created. No members assigned.",
            "roleSaved": "Saved. Mod no longer grants Kick members.",
        }
        message(
            p,
            254,
            msg.get(state, "Scroll for more permissions"),
            "Mint" if state in msg else "Secondary",
        )
    footer(
        p,
        [("Cancel", 88, go("mod"), False), ("Save changes", 132, go("roleSaved"), True)]
        if changed
        else [("Back to roles", 128, go("roles"), False)],
    )


def channel(p, state, go):
    w = p["width"]
    if state == "who":
        heading(
            p, "Check access in #staff", "Preview your changes for a member with Mod."
        )
        field = box(p, "Find a member", 0, 62, w, 40, "Rail", 8, "Focus")
        icon(field, 290270, 12, 11, 18)
        text(field, "Search members", 40, 10, w - 50, 6, "Muted")
        row = box(p, "Owen", 0, 114, w, 58, "Raised", 8)
        face(row, "Owen", 12, 11)
        text(row, "Owen", 62, 8, w - 74, 5)
        text(row, "@owen  ·  Mod and User", 62, 30, w - 74, 6, "Secondary")
        wire(row, go("checked"))
        footer(p, [("Back to #staff", 146, go("allow"), False)])
        return
    if state == "checked":
        heading(p, "Owen’s access", "After saving  ·  #staff  ·  Mod and User", "Owen")
        note(
            p,
            66,
            90,
            "Can’t post → Can post",
            "Mod will allow sending messages here. This exception applies to every member with Mod.",
        )
        message(p, 173, "Can view  ·  Mod allows access to #staff.", "Secondary")
        footer(p, [("Back to #staff", 146, go("allow"), False)])
        return
    heading(p, "#staff", "Channel exceptions  ·  Text channel")
    ctrl = button(p, "Mod", 0, 56, w)
    icon(ctrl, 227540, w - 28, 10, 16)
    allowed = state in ("allow", "updated", "conflict")
    for i, label in enumerate(("View channel", "Send messages")):
        y = 106 + i * 72
        text(p, label, 0, y, w, 5)
        picked = 1 if not i or allowed else 0 if state == "deny" else 2
        for j, name in enumerate(("Inherit", "Allow", "Deny")):
            dest = go(("deny", "allow", "staff")[j]) if i == 1 else None
            size = (w - 16) / 3
            ctrl = button(
                p, name, j * (size + 8), y + 23, size, dest, active=j == picked
            )
            if j == picked:
                paint(ctrl, "Voice tint")
                paint(children(ctrl)[0], "Mint")
    info = {
        "allow": "Mod will allow posting here. Other channels stay the same.",
        "deny": "Inherit removes Mod’s posting exception in #staff.",
        "updated": "Saved. Mod allows posting in #staff.",
        "conflict": "Another admin changed #staff. Reload before saving.",
    }
    message(
        p,
        249,
        info.get(state, "Mod can see this channel but can’t post here."),
        "Alert" if state == "conflict" else "Secondary" if state == "staff" else "Mint",
        2,
    )
    if state == "conflict":
        acts = [
            ("Cancel", 84, go("channels"), False),
            ("Reload exceptions", 164, go("staff"), True),
        ]
    elif state in ("allow", "deny"):
        acts = [("Cancel", 80, go("staff"), False)]
        if state == "allow":
            acts.append(("Check access", 124, go("who"), False))
        acts.append(
            ("Save changes", 130, go("updated" if allowed else "channels"), True)
        )
    else:
        acts = [("Done", 90, go("channels"), False)]
    footer(p, acts)


def admin(f, tab, state, mode):
    small = mode == "compact"
    go = lambda key: (key, mode) if key else None
    shell = clone(f, 355406 if small else 354757)
    p = named(shell, "Section content")
    clear(p)
    if small:
        place(shell, 76, 44)
        shell["height"] = 512
        place(p, 24, 88)
        p["height"] = 400
    w, h = p["width"], p["height"]
    base = ("members", "roles", "channels")[tab]
    listing = state in (base, "find", "findRole", "findRoom", "legacy")
    left = listing or not small
    if left:
        for i, label in enumerate(TABS):
            action = ("members", "roles", "channels")[i]
            if state in ("grant", "discard"):
                action = "discard" if i == 1 else None
            tabw = (w - 16) / 3
            b = button(p, label, i * (tabw + 8), 0, tabw, go(action), active=tab == i)
            if i == tab:
                paint(b, "Voice tint")
                paint(children(b)[0], "Mint")
        col = box(p, "Searchable list", 0, 56, w if small else 208, h - 56)
        selected = (
            None
            if listing
            else "blocked"
            if state == "blocked"
            else "locked"
            if state == "locked"
            else ("owen", "mod", "staff")[tab]
        )
        browser(col, tab, state, go, selected)
        if small:
            return
        box(p, "Divider", 226, 56, 1, h - 56, "Edge")
    else:
        button(
            p,
            "‹   " + TABS[tab],
            0,
            0,
            136,
            go("discard" if state == "grant" else base),
        )
    x = 0 if small else 246
    body = box(p, "Details", x, 52 if small else 56, w - x, h - (52 if small else 56))
    if listing:
        messages = [
            (
                "Select a member",
                "Assign roles or check what someone can do in a channel.",
            ),
            (
                "Select a role",
                "Review permissions and see who has this role. Drag a role to change its rank.",
            ),
            (
                "Select a channel",
                "Review where a role has different permissions in this channel.",
            ),
        ]
        title, desc = messages[tab]
        text(body, title, 16, 134, 386, 3, align="center")
        text(body, desc, 40, 174, 338, 4, "Secondary", 3, align="center")
    elif tab == 0:
        member(body, state, go, small)
    elif tab == 1:
        role(body, state, go)
    else:
        channel(body, state, go)
    if state == "grant":
        wire(named(shell, "Close"), go("discard"))
        wire(f, go("discard"), "Escape")
    if state == "discard":
        box(f, "Dimmer", 0, 0, f["width"], f["height"], "05080c")["opacity"] = 0.72
        modal = box(
            f,
            "Discard changes?",
            (f["width"] - 440) / 2,
            (f["height"] - 200) / 2,
            440,
            200,
            "Panel",
            14,
            "Edge",
        )
        text(modal, "Discard changes to Owen’s roles?", 22, 20, 400, 3)
        text(
            modal,
            "Owen won’t get Mod if you leave without saving.",
            22,
            63,
            390,
            4,
            "Secondary",
            2,
        )
        button(modal, "Keep editing", 122, 140, 148, go("grant"))
        button(
            modal, "Discard", 278, 140, 140, go("members" if small else "roles"), True
        )
        wire(f, go("grant"), "Escape")


for tab, (name, states) in enumerate(zip(TABS, (MEMBERS, ROLES, CHANNELS))):
    sec = section("Server administration · " + name + " · #208", len(states) * 980 + 64)
    for mode in MODES:
        for i, (key, label) in enumerate(states.items()):
            f = start(
                sec,
                mode,
                i,
                "Access",
                label,
                key,
                i == 0 or key in ("legacy", "failed", "stale", "conflict"),
            )
            admin(f, tab, key, mode)


# Use the approved voice stage and Members panel as context for the existing member dialog.
def voice(f, state, mode):
    small = mode == "compact"
    go = lambda key: (key, mode)
    W, H = f["width"], f["height"]
    source = {"roster": (246546, 248919), "actions": (246980, 249155)}.get(
        state, (240889, 244655)
    )
    for child in children(node(source[int(small)])):
        clone(f, child["id"])
    if not small:
        # Keep Welcome and Direct messages consistent with the new channel list.
        nav = next((n for n in walk(f) if n["name"] == "Scrollable channels"), None)
        if nav:
            for child in children(nav)[1:]:
                child["transform"][5] += 86
            dm = box(nav, "Direct messages", 8, 46, nav["width"] - 16, 36, None, 8)
            icon(dm, 227436, 10, 9, 18)
            text(dm, "Direct messages", 38, 8, 160, 5, "Secondary")
            line(nav, 16, 94, nav["width"] - 32)
            text(nav, "CHANNELS", 18, 108, 164, 7, "Muted")
    if state in ("people", "closed", "tile"):
        wire(
            named(f, "Mina · Speaking"),
            go(
                "tile"
                if state == "people"
                else "quiet"
                if state == "closed"
                else "initial"
            ),
        )
        wire(
            box(
                f,
                "Open Members",
                W - (54 if small else 124),
                6,
                48 if small else 118,
                48,
            ),
            go("roster"),
        )
        if state == "tile":
            parent = node(249155 if small else 246980)
            menu = named(parent, "Mina · Member actions")
            popup = place(
                clone(f, menu["id"]), 64 if small else 532, 164 if small else 278
            )
            wire(
                box(popup, "View profile action", 8, 96, popup["width"] - 16, 44),
                go("initial"),
            )
            wire(f, go("people"), "Escape")
        return
    if state in ("roster", "actions"):
        if state == "actions":
            menu = named(f, "Mina · Member actions")
            wire(
                box(menu, "View profile action", 8, 96, menu["width"] - 16, 44),
                go("initial"),
            )
        else:
            wire(
                box(f, "Mina’s actions", 384 if small else 1138, 106, 146, 54),
                go("actions"),
            )
        wire(box(f, "Close Members", W - 50, 7, 44, 44), go("people"))
        wire(f, go("people"), "Escape")
        return
    gain = {
        "keys": 105,
        "initial": 100,
        "restored": 100,
        "reset": 100,
        "error": 100,
        "muteDefault": 100,
    }.get(state, 65)
    mute = state in ("muted", "reset", "muteDefault", "mutedAdjust")
    lost = state == "lost"
    close = go("closed" if gain == 65 and not mute else "people")
    shade = box(f, "Backdrop", 0, 0, W, H, "05080c")
    shade["opacity"] = 0.7
    wire(shade, close)
    wire(f, close, "Escape")
    height = 550
    modal = box(
        f,
        "Mina · member actions",
        (W - 440) / 2,
        (H - height) / 2,
        440,
        height,
        "Panel",
        14,
        "Edge",
    )
    face(modal, "Mina", 22, 20, 44)
    text(modal, "Mina", 78, 17, 242, 3)
    text(modal, "@mina", 78, 44, 242, 6, "Secondary")
    wire(copy_at(modal, 11230, 384, 26), close)
    line(modal, 0, 83, 440)
    p = box(modal, "Member actions", 20, 100, 400, height - 120)
    text(
        p,
        "Admin  ·  " + ("Disconnected" if lost else "In voice"),
        0,
        0,
        400,
        6,
        "Secondary",
    )
    button(p, "Copy user ID", 0, 32, 196)
    button(p, "Message", 204, 32, 196, disabled=lost)
    line(p, 0, 86, 400)
    text(p, "Playback volume", 0, 104, 230, 5)
    text(
        p,
        str(gain) + "%",
        280,
        101,
        120,
        3,
        "Secondary" if lost else "Mint",
        align="right",
    )
    rail = box(p, "Playback volume slider", 0, 134, 400, 36)
    x = 10 + 380 * gain / 200
    box(rail, "Track", 10, 15, 380, 6, "Edge", 3)
    box(rail, "Local gain", 10, 15, x - 10, 6, "Mint", 3)
    box(rail, "Handle", x - 9, 9, 18, 18, "Ink", 9)
    if lost:
        rail["opacity"] = 0.5
    else:
        wire(
            rail, go("mutedAdjust" if mute else "quiet" if state == "live" else "live")
        )
        if state in ("initial", "restored"):
            wire(f, go("keys"), "ArrowRight")
        if state == "keys":
            focus(p, 4, 134, 392, 36)
    text(p, "0%", 0, 172, 80, 7, "Muted")
    text(p, "100%", 150, 172, 100, 7, "Muted", align="center")
    text(p, "200%", 320, 172, 80, 7, "Muted", align="right")
    msgs = {
        "error": "Couldn’t save. Restored Mina’s volume to 100%.",
        "lost": "Disconnected. Rejoin voice to adjust the volume.",
        "live": "Adjusting Mina’s voice for you only.",
        "quiet": "Mina’s voice is at 65% for you.",
        "reset": "Volume reset. Mina is still muted for you.",
        "muted": "Mina is muted for you. Her volume stays at 65%.",
        "muteDefault": "Mina is muted for you. Her volume stays at 100%.",
        "mutedAdjust": "Mina stays muted until you unmute her.",
        "restored": "Mina’s volume is back at 100%.",
    }
    text(
        p,
        msgs.get(state, "Only you hear this change."),
        0,
        204,
        400,
        6,
        "Alert" if lost or state == "error" else "Secondary",
    )
    button(
        p,
        "Reset to 100%",
        0,
        238,
        196,
        go("reset" if mute else "restored") if not lost and gain != 100 else None,
        disabled=lost or gain == 100,
    )
    dest = (
        ("restored" if gain == 100 else "quiet")
        if mute
        else ("muteDefault" if gain == 100 else "muted")
    )
    button(
        p,
        "Unmute for me" if mute else "Mute for me",
        204,
        238,
        196,
        None if lost else go(dest),
        active=mute,
        disabled=lost,
    )
    line(p, 0, 294, 400)
    button(p, "Server mute", 0, 314, 400, disabled=True)
    text(p, "Mina has a higher role than you.", 0, 358, 400, 6, "Secondary")
    button(p, "Kick…", 0, 394, 196, disabled=True)
    button(p, "Ban…", 204, 394, 196, disabled=True)


def copy_at(p, key, x, y):
    return place(clone(p, key), x, y, node(key)["transform"][0])


sec = section("Chat and voice · Live voice volume · #193", len(VOLUME) * 980 + 64)
for mode in MODES:
    for i, (key, label) in enumerate(VOLUME.items()):
        f = start(
            sec,
            mode,
            i,
            "Volume",
            label,
            key,
            key in ("people", "roster", "keys", "error", "lost"),
        )
        voice(f, key, mode)


plan(
    "Roles and permissions · #208",
    [
        (
            "Give someone a role",
            [
                (
                    "Find a member",
                    "Open Members first. Search by name or username. Desktop keeps the list beside the details. On compact screens, Back returns to the same search and position.",
                    "find",
                ),
                (
                    "Assign Mod",
                    "Select Owen, then Mod. Keep automatic membership checked. Protected roles explain what prevents a change. Show additions and removals before saving.",
                    "grant",
                ),
                (
                    "Check access",
                    "Compare saved and proposed permissions for the selected member. Explain the decisive role, channel rule or invitation. Only show channels the admin can see.",
                    "access",
                ),
                (
                    "Save or cancel",
                    "Save the complete assignment once. Cancel returns to saved roles. On refusal, retain the edits for retry. Only a confirmed save changes what other members see.",
                    "failed",
                ),
                (
                    "Leave the draft",
                    "Changing a target, backing out or closing with unsaved edits offers Keep editing or Discard. Escape keeps the draft in that confirmation. Restore focus on return.",
                    "discard",
                ),
            ],
        ),
        (
            "Understand channel access",
            [
                (
                    "Manage roles",
                    "Search roles in rank order. Show who uses the role and what changes. Keep existing creation, rank controls, keyboard moves and deletion confirmation. Older servers may create Mod explicitly.",
                    "legacy",
                ),
                (
                    "Choose a channel",
                    "Pick an accessible channel and a role. Inherit removes that role’s exception. Allow and Deny apply only here. Explain role order and admin bypass without leaking hidden grants.",
                    "staff",
                ),
                (
                    "Explain the result",
                    "Choose a visible member to check the effect. Calculate it on the server. The example uses Owen after assigning Mod. An invite-only room still requires access through Room settings.",
                    "checked",
                ),
                (
                    "When access changes",
                    "Refresh clean views. Keep edits visible if the underlying data changes, block stale saves and offer reload. Check before discarding. Remove inaccessible details immediately.",
                    "conflict",
                ),
                (
                    "Use a keyboard",
                    "Tab through search, results and controls. Space toggles a role. Arrow keys move within a choice. Keep the selected name and Save reachable while scrolling long lists.",
                    "blocked",
                ),
            ],
        ),
    ],
)
plan(
    "Voice volume · #193",
    [
        (
            "Adjust one voice",
            [
                (
                    "Find a friend",
                    "Open Mina’s actions from her voice tile or from Members. Choose View profile. Right-click opens member controls directly. Own microphone controls stay separate.",
                    "people",
                ),
                (
                    "Listen as you adjust",
                    "Use the slider from 0 to 200% in 5% steps. Only this friend’s voice changes. Keep other voices, screen-share audio and master output untouched.",
                    "live",
                ),
                (
                    "Keep the last level",
                    "Save on pointer release, after a keyboard pause, or when closing with the last adjustment. Escape closes and keeps the change. Avoid disk writes for every step.",
                    "keys",
                ),
                (
                    "Reset just one voice",
                    "Reset to 100% leaves Mute for me unchanged. Unmuting restores the selected level. Silence at 0% does not change mute state.",
                    "reset",
                ),
                (
                    "Apply locally",
                    "Remember each friend on this server for this listening profile and device. Migrate an old level only for an unambiguous listener. Otherwise start at 100%.",
                    "quiet",
                ),
            ],
        ),
        (
            "Recover a volume change",
            [
                (
                    "Save failure",
                    "Restore the last saved level in the slider and mixer. Explain what happened even if the menu closed. Adjusting again retries with the new value.",
                    "error",
                ),
                (
                    "Connection loss",
                    "Disable controls while disconnected. Keep the last confirmed value. Ignore late results from another voice session or profile. Changes never open a microphone.",
                    "lost",
                ),
                (
                    "Reopen",
                    "Return focus to the original tile or member. Reopening the same friend shows the saved level after a room switch or reconnect. Other members keep their own settings.",
                    "closed",
                ),
                (
                    "Moving a member",
                    "Drag a member to a voice room in Channels. Keep the existing permission and role checks. The member dialog keeps Server mute, Kick and Ban with no room selector.",
                    "initial",
                ),
            ],
        ),
    ],
)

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
    theme, section_title = sec["name"].removeprefix("→ ").split(" · ", 1)
    dest = pages[theme]
    assert all(c["name"] != section_title for c in children(dest)), (
        "Replay on the base workspace"
    )
    bottom = max(c["transform"][5] + c.get("height", 0) for c in children(dest))
    page["children"].remove(sec["id"])
    dest["children"].append(sec["id"])
    sec.update(name=section_title, parent=dest["id"])
    place(sec, 0, bottom + 200)

for theme in ("Chat and voice", "Server administration", "Interaction plan"):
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
doc["current_page"] = pages["Server administration"]["id"]


# Keep earlier role workflows and their internal links for decision history.
admin_page = pages["Server administration"]
old_starts = {}
for sec in children(admin_page):
    if sec["name"] in (
        "Default roles · #178",
        "Role spacing · #177, #179",
        "Create and assign a Moderator · #66",
    ):
        sec["name"] = "Archive · " + sec["name"]
        for f in children(sec):
            mode = "compact" if "compact" in f["name"] else "desktop"
            key = "legacy" if "Existing server" in f["name"] else "members"
            old_starts[f["id"]] = frames[(key, mode)]["id"]
admin_page["flows"] = [
    item for item in admin_page["flows"] if item["start"] not in old_starts
]
for root in pages.values():
    for sec in children(root):
        if sec["name"].startswith("Archive · "):
            continue
        for layer in walk(sec):
            for interaction in layer.get("interactions", []):
                for action in interaction["actions"]:
                    if action.get("dest") in old_starts:
                        action["dest"] = old_starts[action["dest"]]

notes = node(29201)
notes["characters"] = notes["characters"].replace(
    "The member menu's Move to does the same without a mouse.",
    "Since #193, move members in Channels. The profile dialog contains no room selector.",
)

result = BytesIO()
with zipfile.ZipFile(result, "w") as target:
    for entry, data in entries:
        if entry.filename == "document.json":
            data = json.dumps(doc, separators=(",", ":"), ensure_ascii=False).encode()
        target.writestr(entry, data)
assert zipfile.ZipFile(result).testzip() is None
assert sha256(FILE.read_bytes()).digest() == digest, "Workspace changed during replay"
FILE.write_bytes(result.getvalue())
for sec in sections:
    print(node(sec["parent"])["name"], sec["name"], len(children(sec)))
