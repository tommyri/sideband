"""Draft what happens to administration edits when the connection drops (#267),
and the message for a damaged settings file (#273). Run with python3 -B.

Everything is built from approved frames: the administration window from
Find a section · #169, the role editor from Roles · #208, the Welcome form from
Welcome controls · #164, the review from Review Welcome changes · T-152 and the
connection messages from Call recovery · #203. Only the draft page changes.
"""

from display_settings import LIGHT, rgb
from voice_figcraft import (
    box,
    clone,
    colors,
    ink,
    kids,
    label,
    link,
    new_page,
    node,
    nodes,
    part,
    save,
    walk,
)

page = new_page("Drafts · Keep administration edits (#267, #273)")
frames, sections = {}, []
REMOVED = "Remove Kick members from Mod. Mina has this role."
LOST = "Connection lost · Your changes stay here."
WAITING = "Connection lost · Reconnecting to Night Shift."
ROLES, WELCOME = "Roles and permissions", "Welcome page"


# Small tools ----------------------------------------------------------------


def at(item, x, y):
    item["transform"] = [1, 0, 0, 1, x, y]
    return item


def shift(item, dy):
    item["transform"][5] += dy


def drop(item):
    for gone in list(walk(item)):
        nodes.pop(str(gone["id"]))
    parent = node(item["parent"])
    parent["children"].remove(item["id"])


def dim(item):
    item["opacity"] = 0.5
    return item


def words(item, text, color=None):
    item.pop("runs", None)
    item.update(name=text, characters=text)
    return ink(item, color) if color else item


def edge(item, token="Edge"):
    ink(item, token, "stroke")
    item["stroke"] = {"weight": 1, "align": "inside"}
    return item


def txt(p, text, x, y, w, style=6, color="Secondary", align="left", lines=1):
    return label(p, text, x, y, w, style, color, lines, align)


def button(p, title, x, y, w, kind="plain"):
    b = box(p, title, x, y, w, 36, "Coral" if kind.startswith("main") else "Raised", 8)
    if not kind.startswith("main"):
        edge(b)
    txt(b, title, 0, 8, w, 5, "On coral" if kind.startswith("main") else "Ink", "center")
    return dim(b) if kind.endswith("off") else b


def light(item):
    """Use the approved light values. Pictures keep their own colors."""
    for field, variable in list(item.get("bound", {}).items()):
        token = next((t for t in LIGHT if colors[t][0] == variable), None)
        if token and item.get(field + "s"):
            del item["bound"][field]
            item[field + "s"][0]["color"] = rgb(LIGHT[token])
    for child in kids(item):
        light(child)


def section(title, width, height):
    s = clone(page, node(223405), True)
    s.update(name="→ " + title, width=width, height=height)
    sections.append(s)
    return s


class Row:
    """Place frames from left to right, and start new rows."""

    def __init__(self, title, wide):
        self.wide, self.title = wide, title
        self.w, self.h = (1440, 900) if wide else (760, 600)
        self.group = section(title, 0, 0)
        self.x, self.y, self.right = 48, 48, 0

    def place(self, source, name):
        f = clone(self.group, node(source))
        name += " · desktop" if self.wide else " · compact"
        f["name"] = name
        assert name not in frames, name
        frames[name] = at(f, self.x, self.y)
        self.x += self.w + 60
        self.right = max(self.right, self.x)
        self.group.update(width=self.right - 12, height=self.y + self.h + 48)
        return f

    def next(self):
        self.x, self.y = 48, self.y + self.h + 72


# Notices --------------------------------------------------------------------


def strip(e, text, y, width, kind="lost", action=None):
    """The connection message people already know from chat."""
    s = clone(e, node(675550 if kind == "lost" else 675759))
    at(s, 28, y).update(name="Connection", width=width)
    words(kids(s)[1], text)["width"] = width - 58
    if action:
        kids(s)[1]["width"] = width - 170
        button(s, action, width - 108, 4, 104)
    return s


def notice(e, title, body, x, y, width, action="Dismiss", lines=1):
    """The box that also says someone else changed the page."""
    h = 42 + 20 * lines
    n = edge(box(e, "Notice", x, y, width, h, "Panel", 8))
    room = width - 28 - (124 if action else 0)
    txt(n, title, 14, 10, room, 5, "Ink")
    txt(n, body, 14, 32, room, lines=lines)
    if action:
        button(n, action, width - 114, (h - 36) / 2, 100)
    return n


# The administration window --------------------------------------------------


def window(row, name, selected, dirty=(), closed=(), only=None):
    """An empty section. `closed` rows can't be opened, `only` hides the rest."""
    wide = row.wide
    f = row.place(708138 if wide else 684625, name)
    w = part(f, "Night Shift administration")
    e = part(w, "Editor")
    for child in kids(e):
        drop(child)
    if wide:
        rows = [c for c in kids(w) if c["name"] in SECTIONS and c["type"] == "frame"]
        choose(rows, selected, dirty, closed)
        if only:
            for r in rows:
                if r["name"] not in only:
                    drop(r)
            for c in kids(w):
                if c.get("characters") in ("Community", "Operations"):
                    drop(c)
            top = -222
            for c in kids(w):
                if c["name"] in (*only, "Access"):
                    shift(c, top)
            shift(next(c for c in kids(w) if c["name"] == "Invites"), -42)
    else:
        picker = part(w, WELCOME)
        words(kids(picker)[1], selected)
        picker["name"] = selected
    return f, w, e


SECTIONS = ("Server settings", WELCOME, "Manage channels", "Emoji", "Members", ROLES, "Invites",
            "Storage", "Webhooks", "Audit log")


def choose(rows, selected, dirty, closed):
    for r in rows:
        on = r["name"] == selected
        if on:
            ink(r, "Voice tint")
        else:
            r["fills"] = []
            r.get("bound", {}).pop("fill", None)
        ink(kids(r)[0], "Mint" if on else "Secondary")
        if r["name"] in dirty:
            box(r, "Unsaved changes", 189, 15.5, 7, 7, "Mint", 3.5)
        if r["name"] in closed:
            dim(r)


def others(*opened):
    return [s for s in SECTIONS if s not in opened]


# Roles ----------------------------------------------------------------------

KICK = ("Kick members", "Remove a lower-ranked member from the server.")
TIME = ("Time out members", "Temporarily restrict posting.")
DELETE = ("Manage messages", "Delete and pin messages. Skip slow mode.")


def permission(d, what, on, y, width, locked):
    r = clone(d, node(534392 if on else 534388))
    at(r, 0, y).update(name=what[0], width=width)
    check, *texts = kids(r)
    for item, text in zip(texts, what):
        words(item, text)["width"] = width - 52
    if locked:
        dim(check)


def footer(d, buttons, width, y):
    box(d, "Divider", 0, y - 13, width, 1, "Edge")
    x = width
    for title, kind, w in reversed(buttons):
        x -= w
        button(d, title, x, y, w, kind)
        x -= 8


SAVE = [("Cancel", "plain", 88), ("Save changes", "main", 132)]
WAIT = [("Cancel", "off", 88), ("Save changes", "main off", 132)]


def role(e, wide, y, *, kick=False, locked=False, message=REMOVED, color="Mint", buttons=SAVE,
         bottom=None, lines=1):
    """The role editor, below a message that ends at `y`."""
    if wide:
        height = (bottom or 660) - y
        for i, tab in enumerate(("Members", "Roles", "Channels")):
            t = clone(e, node((534360, 534362, 534364)[i]))
            at(t, 28 + 251 * i, y)["width"] = 242
            kids(t)[0]["width"] = 240
            if locked:
                dim(t)
        side = at(clone(e, node(534366)), 28, y + 56)
        side["height"] = height - 56
        part(side, "Create role")["transform"][5] = height - 92
        if locked:
            for c in kids(side):
                if c["name"] != "Mod":
                    dim(c)
        box(e, "Divider", 254, y + 56, 1, height - 56, "Edge")
        d = box(e, "Details", 274, y + 56, 498, height - 56, None)
        width, height, first = 498, height - 56, 60
    else:
        back = at(clone(e, node(535108)), 28, y)
        if locked:
            dim(back)
        d = box(e, "Details", 28, y + 48, 656, 460 - y - 48, None)
        width, height, first = 656, 460 - y - 48, 54
    txt(d, "Mod", 0, 0, width, 3, "Ink")
    txt(d, "Role permissions  ·  1 member", 0, 27, width)
    room = height - 49 - 20 * lines - 12
    fields = d if wide else box(d, "Permissions", 0, first, width, room - first, None)
    step = first if wide else 0
    for i, (what, on) in enumerate(((KICK, kick), (TIME, True), (DELETE, True))):
        permission(fields, what, on, step + 60 * i, width, locked)
    txt(d, message, 0, 254 if wide else height - 49 - 20 * lines - 6, width, color=color, lines=lines)
    footer(d, buttons, width, height - 36)
    return d


# Welcome page ---------------------------------------------------------------


def welcome(e, wide, y, *, locked=False, blocked=False, review=False):
    """The Welcome form. `locked` is read-only, `blocked` waits for a review."""
    width = 744 if wide else 656
    more = width - 672
    status = txt(e, "Unpublished changes", 28 + width - 200, 28, 200, 5, "Mint", "right")
    status["name"] = "Status"
    x = 28
    for i, (tab, w) in enumerate((("Greeting and cover", 158), ("Announcement", 144),
                                  ("Shortcuts", 106), ("Layout", 84))):
        if not i:
            box(e, "Selected tab", x, y, w, 41, "Raised", 8)
        txt(e, tab, x, y + 10, w, 5, "Secondary" if i else "Mint", "center")
        x += w + 8
    box(e, "Divider", 28, y + 41, width, 1, "Edge")
    box(e, "Selected", 28, y + 40, 158, 2, "Mint")
    end = 600 if wide else 411
    view = box(e, "Form", 28, y + 50, width, end - y - 50 - (84 if review else 8), None)
    form = clone(view, node(342366))
    form["width"] = width
    for item in kids(form):
        if item["name"] in ("Markdown", "Expand"):
            item["transform"][4] += more
        if item["name"] == "Greeting editor" or item["type"] == "frame" and item["name"] == "Alt text":
            item["width"] += more
            for c in kids(item):
                if c["name"] == "Resize greeting vertically":
                    c["transform"][4] += more
                else:
                    c["width"] += more
            text = next(c for c in kids(item) if c["type"] == "text")
            if item["name"] == "Greeting editor":
                words(text, "Share your latest mix.")["height"] = 20
                if locked:
                    dim(part(item, "Formatting"))
        if locked and item["name"] in ("Replace image", "Remove"):
            dim(item)
    if not wide:
        seen = view["height"] / form["height"]
        bar = box(e, "Scroll form", 692, y + 50, 8, view["height"], "Edge", 4)
        box(bar, "Scroll thumb", 0, 0, 8, view["height"] * seen, "Muted", 4)
    if review:
        n = notice(e, "Mina changed the Welcome page at 14:32.",
                   "Your edits are still here. Compare them before publishing.",
                   28, end - 74, width, None)
        button(n, "Review changes", width - 168, 13, 154)
    box(e, "Divider", 28, end, width, 1, "Edge")
    y = 624 if wide else 424
    off = " off" if locked or blocked else ""
    button(e, "Reset to default", 28, y, 152, "plain" + off)
    button(e, "Preview", 28 + width - 232, y, 104)
    button(e, "Publish", 28 + width - 120, y, 120, "main" + off)


# Dialogs --------------------------------------------------------------------


def dialog(f, height, width=720):
    """A dialog in the middle of the window."""
    b = clone(f, node(351534))
    b.update(width=f["width"], height=f["height"])
    d = box(f, "Dialog", (f["width"] - width) / 2, (f["height"] - height) / 2, width, height, "Panel", 12)
    return edge(d)


def discard(f):
    d = dialog(f, 226, 484)
    d["name"] = "Discard your changes?"
    txt(d, "Discard your changes?", 24, 22, 436, 3, "Ink")
    txt(d, "You’re offline, so nothing can be saved yet. Closing this window will discard unsaved "
        "changes in Welcome page and Roles and permissions.", 24, 65, 436, 4, lines=3)
    button(d, "Cancel", 152, 166, 100)
    button(d, "Discard changes", 260, 166, 200, "main")
    ring = box(d, "Keyboard focus", 148, 162, 108, 44, None, 10)
    ink(ring, "Focus", "stroke")["stroke"] = {"weight": 2, "align": "inside"}


def review_welcome(f):
    b = clone(f, node(351534))
    b.update(width=f["width"], height=f["height"])
    d = clone(f, node(54843))
    return at(d, (f["width"] - 720) / 2, (f["height"] - 556) / 2)


def review_role(f):
    d = dialog(f, 420)
    d["name"] = "Review role changes"
    txt(d, "Review Mod", 25, 21, 670, 3, "Ink")
    txt(d, "Choose what to keep. You can save after reviewing your draft.", 25, 55, 670)
    y = 98
    for name, who, mine, server, own in (
        ("Kick members", "You changed · Was On", "Off", "On", True),
        ("Time out members", "Server changed · Was On", "On", "Off", False),
    ):
        txt(d, name, 25, y, 670, 5, "Ink")
        txt(d, who, 25, y + 22, 670)
        for x, text, on in ((25, "Mine · " + mine, own), (367, "Server · " + server, not own)):
            o = clone(d, node(54867 if on else 54849))
            at(o, x, y + 50)["name"] = text
            words(kids(o)[-1], text)
        y += 121
    button(d, "Cancel", 405, 356, 116)
    button(d, "Apply choices", 537, 356, 158, "main")


# Frames ---------------------------------------------------------------------


def titled(row, name, title, **kw):
    f, w, e = window(row, name, title, **kw)
    if row.wide or title != ROLES:
        txt(e, title, 28, 22, 400, 2, "Ink")
    return f, w, e


BOTH = {"dirty": (WELCOME, ROLES), "closed": others(WELCOME, ROLES)}


def top(row, title=None):
    """Where the first message starts, and where content continues after it."""
    if row.wide:
        return 68, 128
    return (16, 72) if title == ROLES else (62, 114)


def offline_role(row, name, connection=LOST, kind="lost", action=None, **kw):
    f, w, e = titled(row, name, ROLES, **(BOTH if kind == "lost" else {"dirty": (WELCOME, ROLES)}))
    first, then = top(row, ROLES)
    strip(e, connection, first, 744 if row.wide else 656, kind, action)
    role(e, row.wide, then, **kw)
    return f


def offline_welcome(row, name, connection=LOST, kind="lost", **kw):
    f, w, e = titled(row, name, WELCOME, **(BOTH if kind == "lost" else {"dirty": (WELCOME, ROLES)}))
    first, then = top(row)
    strip(e, connection, first, 744 if row.wide else 656, kind)
    welcome(e, row.wide, then, **kw)
    return f


def members(e, wide, dy, locked):
    source = part(part(node(684358 if wide else 684459), "Night Shift administration"), "Editor")
    for c in kids(source)[1:]:
        c = clone(e, c)
        shift(c, dy)
        if locked and c["name"] in ("More", "Ellipsis", "Member actions"):
            dim(c)


def sections_for(wide):
    size = "desktop" if wide else "compact"
    w = 744 if wide else 656

    # Offline with edits, and back again.
    row = Row(f"Server administration · Edits while offline · #267 · {size}", wide)
    offline_role(row, "Offline · Role edit", locked=True, buttons=WAIT)
    offline_welcome(row, "Offline · Welcome edit", locked=True)
    if not wide:
        f = row.place(685222, "Offline · Choose a section")
        win = part(f, "Night Shift administration")
        words(kids(part(win, "Server settings"))[1], ROLES)
        picker = [c for c in kids(win) if c["name"] in SECTIONS and c["height"] == 38]
        choose(picker, ROLES, *BOTH.values())
        button(win, "Cancel", 580, 492, 104)
    f = offline_role(row, "Offline · Close with edits", locked=True, buttons=WAIT)
    discard(f)
    row.next()
    offline_role(row, "Back online · Role edit", "Connected again. You can save your changes.", "back")
    offline_welcome(row, "Back online · Welcome edit", "Connected again. You can publish your changes.", "back")
    offline_role(row, "Offline · Couldn’t reconnect", "Couldn’t reconnect. Your changes stay here.",
                 action="Try again", locked=True, buttons=WAIT)
    row.next()
    f, _, e = titled(row, "Offline · Nothing to save", "Members",
                     closed=others("Members", "Invites"))
    first, then = top(row)
    strip(e, WAITING, first, w)
    members(e, wide, 62 if wide else 52, True)
    light(offline_role(row, "Offline · Role edit · light", locked=True, buttons=WAIT))
    light(offline_welcome(row, "Offline · Welcome edit · light", locked=True))

    # Someone else changed the same thing.
    row = Row(f"Server administration · Changed while offline · #267 · {size}", wide)
    y = 72 if wide else 62
    _, _, e = titled(row, "Changed · Welcome edit", WELCOME, dirty=(WELCOME,))
    welcome(e, wide, y, blocked=True, review=True)
    f, _, e = titled(row, "Changed · Review Welcome changes", WELCOME, dirty=(WELCOME,))
    welcome(e, wide, y, blocked=True, review=True)
    review_welcome(f)
    _, _, e = titled(row, "Changed · Role · A · Reload", ROLES, dirty=(ROLES,))
    role(e, wide, 72 if wide else 24, locked=True, color="Alert",
         message="This role changed on the server. Reload before saving.",
         buttons=[("Cancel", "plain", 88), ("Reload roles", "main", 132)])
    f, _, e = titled(row, "Changed · Role · B · Compare", ROLES, dirty=(ROLES,))
    role(e, wide, 72 if wide else 24, locked=True, color="Alert",
         message="This role changed on the server. Review changes before saving.",
         buttons=[("Cancel", "plain", 88), ("Review changes", "main", 154)])
    review_role(f)

    # Content that can't stay.
    row = Row(f"Server administration · Cleared when offline · #267 · {size}", wide)
    if wide:
        gone = ("The URL for Jellyfin is no longer shown.",
                "Sideband hides it when the connection drops. If you didn’t save it, revoke Jellyfin and "
                "create a new webhook.")
        _, _, e = titled(row, "Webhook URL · Offline", "Webhooks", closed=others("Webhooks"))
        strip(e, WAITING, 68, w)
        notice(e, *gone, 28, 128, w, None)
        f = row.place(708138, "Webhook URL · Back online")
        e = part(part(f, "Night Shift administration"), "Editor")
        for c in kids(e):
            if c["transform"][5] > 90:
                shift(c, 98)
        words(next(c for c in kids(e) if c["name"].startswith("By Mina   ·   12")), "By Alex   ·   24 December")
        notice(e, *gone, 28, 94, w, "Dismiss", 2)
    else:
        gone = ("Your new invite is no longer shown.",
                "Sideband hides it when the connection drops. If you didn’t share it, revoke it and "
                "create a new one.")
        _, _, e = titled(row, "Invite · Offline", "Invites")
        strip(e, WAITING, 62, w)
        notice(e, *gone, 28, 118, w, None)
        _, _, e = titled(row, "Invite · Back online", "Invites")
        notice(e, *gone, 28, 66, w, "Dismiss", 2)
        invites(e, w)
    row.next()
    saving = "The connection dropped while saving."
    _, _, e = titled(row, "Interrupted save · A · Offline", ROLES, closed=others(ROLES))
    first, then = top(row, ROLES)
    strip(e, WAITING, first, w)
    notice(e, saving, "Your changes to Mod may have been saved. You’ll see the role as it is on the server "
           "when you’re back online.", 28, then, w, None, 1 if wide else 2)
    _, _, e = titled(row, "Interrupted save · A · Back online", ROLES)
    y = 68 if wide else 16
    notice(e, "Check whether your changes to Mod were saved.",
           "You were saving: Remove Kick members from Mod. This is the role as it is now.",
           28, y, w)
    role(e, wide, y + (78 if wide else 74), kick=True, message="Scroll for more permissions", color="Secondary",
         buttons=[("Back to roles", "plain", 132)])
    row.next()
    offline_role(row, "Interrupted save · B · Offline", locked=True, buttons=WAIT, color="Alert", lines=2,
                 message="The connection dropped while saving. Your changes may have been saved. Sideband "
                 "checks when you’re back online.")
    _, _, e = titled(row, "Interrupted save · B · Not saved", ROLES, dirty=(ROLES,))
    role(e, wide, 72 if wide else 24, color="Alert",
         message="Couldn’t save. Your changes are still here.",
         buttons=[("Cancel", "plain", 88), ("Try again", "main", 132)])
    _, _, e = titled(row, "Interrupted save · B · Saved", ROLES)
    role(e, wide, 72 if wide else 24, message="Permissions saved.",
         buttons=[("Back to roles", "plain", 132)])

    # No longer allowed to see it.
    row = Row(f"Server administration · Access lost · #267 · {size}", wide)
    _, _, e = titled(row, "Access lost · Next section", "Members", only=("Members", "Invites"))
    y = 68 if wide else 62
    notice(e, "You can no longer manage roles on Night Shift.",
           "Your unsaved changes were discarded.", 28, y, w)
    members(e, wide, 80 if wide else 74, False)
    for name, message in (
        ("Access lost · Window closed", "You can no longer manage Night Shift. Your unsaved changes were discarded."),
        ("Account changed · Window closed",
         "You switched account. Your unsaved changes to Night Shift were discarded."),
    ):
        f = row.place(667885 if wide else 668155, name)
        toast(f, message)


def invites(e, w):
    """The invite form and history, as the app has them."""
    y = 166
    txt(e, "Maximum uses", 28, y, 200, 5, "Ink")
    txt(e, "Expires after", 244, y, 200, 5, "Ink")
    for x, text in ((28, "1"), (244, "1 day")):
        field = edge(box(e, text, x, y + 26, 200, 40, "Raised", 8))
        txt(field, text, 12, 10, 160, 5, "Ink")
    button(e, "Create invite", 28 + w - 140, y + 28, 140, "main")
    box(e, "Divider", 28, y + 88, w, 1, "Edge")
    txt(e, "Invite history", 28, y + 106, 300, 3, "Ink")
    button(e, "Refresh", 28 + w - 92, y + 100, 92)
    for x, text in ((28, "Invite"), (250, "Uses"), (330, "Expires"), (460, "Status")):
        txt(e, text, x, y + 150, 120, 7, "Muted")
    box(e, "Divider", 28, y + 174, w, 1, "Edge")
    for i, (code, by, uses, until, status) in enumerate((
        ("8f2c41d0", "By Alex   ·   Just now", "0 / 1", "Tomorrow", "Active"),
        ("51be07aa", "By Mina   ·   20 December", "1 / 1", "21 December", "Used"),
    )):
        r = y + 186 + 66 * i
        txt(e, code, 28, r, 200, 5, "Ink")
        txt(e, by, 28, r + 21, 210, 7, "Muted")
        for x, text in ((250, uses), (330, until), (460, status)):
            txt(e, text, x, r + 10, 120, color="Mint" if text == "Active" else "Secondary")
        if status == "Active":
            button(e, "Revoke", 28 + w - 92, r + 2, 92)
        box(e, "Divider", 28, r + 54, w, 1, "Edge")


def toast(f, message):
    t = clone(f, node(35747))
    at(t, f["width"] - 464, f["height"] - 24 - 66)
    text = next(c for c in walk(t) if c["type"] == "text")
    words(text, message)


# Damaged settings -----------------------------------------------------------

RESET = "The file was damaged. Sideband is using the defaults."


def startup(row, name, title, action, wide):
    f = row.place(667885 if wide else 668155, name)
    for c in kids(f):
        if c["name"] != "Alex · Account":
            shift(c, 68)
    bar = clone(f, node(525751 if wide else 529344))
    bar["name"] = "Settings were reset"
    first, second = kids(bar)[:2]
    words(first, title)
    words(second, RESET)
    main = part(bar, "Rejoin muted")
    main["name"] = action
    words(kids(main)[0], action)
    return f


def settings(row, name, wide, selected):
    f = row.place(683625 if wide else 683689, name)
    w = part(f, "Personal settings")
    p = part(w, "Preferences")
    rows = [c for c in kids(w) if c["name"] in ("Audio", "Global shortcuts")]
    choose(rows, selected, (), ())
    width = 686 if wide else 486
    limit = next(c for c in kids(p) if c["name"] == "Divider" and c["width"] == p["width"])["transform"][5]
    words(kids(p)[0], selected)
    notice(p, ("Audio settings were" if selected == "Audio" else "Shortcuts were") + " reset.",
           "The file was damaged. These are the defaults.", 24, 66, width, "Got it")
    body = [c for c in kids(p)[1:-1] if 60 < c["transform"][5] < limit]
    if selected == "Audio":
        for c in body:
            if c["name"] in ("USB microphone", "Headphones"):
                words(kids(c)[1], "System default")
                c["name"] = "System default"
            elif c["name"] == "Voice activation":
                words(c, "Push-to-talk")
            elif c["name"].startswith("Your mic transmits"):
                words(c, "Your mic stays off until you apply a key and hold it.")
        view = box(p, "Page", 0, 140, p["width"], limit - 140, None)
        for c in body:
            p["children"].remove(c["id"])
            c["parent"] = view["id"]
            view["children"].append(c["id"])
            shift(c, -72)
        return
    for c in body:
        drop(c)
    y = 152
    for title, detail, action in (("Push-to-talk", "Set up once in Audio.", "Open Audio"),
                                  ("Toggle mute", None, "Set shortcut"),
                                  ("Toggle deafen", None, "Set shortcut")):
        h = 68 if detail else 60
        txt(p, title, 24, y + (12 if detail else 20), 280, 5, "Ink")
        if detail:
            txt(p, detail, 24, y + 34, 280)
        button(p, action, 24 + width - 128, y + (h - 36) / 2, 128)
        box(p, "Divider", 24, y + h, width, 1, "Edge")
        y += h
    txt(p, "Shortcuts work outside Sideband when your system allows it.", 24, y + 18, width)


def damaged(wide):
    row = Row("Settings · Settings were reset · #273 · " + ("desktop" if wide else "compact"), wide)
    startup(row, "Reset · Audio and shortcuts", "Audio settings and shortcuts were reset.", "Open Audio", wide)
    startup(row, "Reset · Audio", "Audio settings were reset.", "Open Audio", wide)
    startup(row, "Reset · Shortcuts", "Shortcuts were reset.", "Set shortcuts", wide)
    row.next()
    settings(row, "Reset · Audio page", wide, "Audio")
    settings(row, "Reset · Global shortcuts page", wide, "Global shortcuts")


# Interaction plan -----------------------------------------------------------


def board(group, title, rows, x):
    b = clone(group, node(359122), True)
    at(b, x, 48).update(name=title, height=100 + 116 * len(rows) + 20)
    txt(b, title, 40, 32, 1000, 2, "Ink")
    for i, (head, body) in enumerate(rows):
        y = 100 + 116 * i
        box(b, "Divider", 40, y, 1020, 1, "Edge")
        txt(b, head, 40, y + 20, 190, 3, "Mint")
        txt(b, body, 240, y + 20, 820, 4, lines=3)
    frames[title] = b
    return b


def plan():
    group = section("Interaction plan · Keep administration edits · #267, #273", 2296, 1064)
    a = board(group, "Keep administration edits", [
        ("Connection lost", "Keep every section that was open and make it read-only. Text can still be selected, scrolled and previewed. Only sections that were open can be chosen. Keep the focus where it is."),
        ("Back online", "Read the open sections again before Save or Publish turns on. Show the green message for five seconds. If the server’s version changed, show the existing message about it instead."),
        ("Reconnecting stops", "Try again uses the saved sign-in and keeps the window open. If a password or a new choice of profile is needed, say so and keep the edits until the window closes."),
        ("Shown once", "Clear a new webhook URL or invite at once, also from memory. Say so in the same place until Dismiss or until the section is left. Creating one is never repeated automatically."),
        ("Interrupted save", "Never send it again without a click. A: clear the section and name the change. B: keep the edits, compare with the server’s version, then show Saved, Try again or the changed message."),
        ("Access lost", "Discard at once when a permission, the server or the account changes, also when that is found after reconnecting. Mention discarded changes only if there were any, and never quote them. After a change of server, the message says server instead of account."),
        ("Leave", "Closing asks first, as it does online. Escape and Cancel keep the edits. A chosen disconnect or quitting the app does not keep them, and nothing is written to disk."),
    ], 48)
    b = board(group, "Settings were reset", [
        ("When", "The audio or shortcut settings can’t be read when Sideband starts. Set the damaged file aside, start with the defaults and write a new file only after the next change."),
        ("Where", "Show the bar at the top of the window, as for Rejoin. It stays until Dismiss or until the page is opened. The rejoin question comes first if both apply."),
        ("In Settings", "The page that was reset says so until Got it or Apply. Audio and Global shortcuts are separate. One bar covers both, and its button opens Audio."),
        ("Defaults", "System devices, normal levels, push-to-talk without a key and no shortcuts. The microphone stays off until a key is set."),
    ], 1208)
    return a, b


# Build ----------------------------------------------------------------------

for wide in (True, False):
    sections_for(wide)
for wide in (True, False):
    damaged(wide)
plan()

# Desktop on the left, compact on the right, the plan below.
order = sections[:-1]
pairs = [(order[i], order[i + 4]) for i in range(4)] + [(order[8], order[9])]
y = 0
for left, right in pairs:
    at(left, 0, y)
    at(right, left["width"] + 160, y)
    y += max(left["height"], right["height"]) + 180
at(sections[-1], 0, y)

WALK = {
    "Keep edits while offline": ["Offline · Role edit", "Offline · Welcome edit", "Offline · Close with edits",
                                 "Offline · Couldn’t reconnect", "Back online · Role edit",
                                 "Back online · Welcome edit", "Offline · Nothing to save"],
    "Changed while offline": ["Changed · Welcome edit", "Changed · Review Welcome changes",
                              "Changed · Role · A · Reload", "Changed · Role · B · Compare"],
    "Interrupted save": ["Interrupted save · A · Offline", "Interrupted save · A · Back online",
                         "Interrupted save · B · Offline", "Interrupted save · B · Not saved",
                         "Interrupted save · B · Saved"],
    "Access lost": ["Access lost · Next section", "Access lost · Window closed", "Account changed · Window closed"],
    "Settings were reset": ["Reset · Audio and shortcuts", "Reset · Audio", "Reset · Shortcuts",
                            "Reset · Audio page", "Reset · Global shortcuts page"],
}
for title, names in WALK.items():
    for size in ("desktop", "compact"):
        path = [frames[f"{n} · {size}"] for n in names]
        for i, f in enumerate(path):
            link(f, path[i - 1], "ArrowLeft")
            link(f, path[(i + 1) % len(path)], "ArrowRight")
            other = "compact" if size == "desktop" else "desktop"
            link(f, frames[f"{names[i]} · {other}"], "ArrowDown" if size == "desktop" else "ArrowUp")
        page["flows"].append({"name": title + (" · compact" if size == "compact" else ""),
                              "start": path[0]["id"], "description": size.capitalize()})

save()
for name, f in frames.items():
    print(f["id"], name)
