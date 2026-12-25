"""Draft how to cancel a voice join (#311). Run with python3 -B.

Everything is built from approved frames: the room pages from Enter and switch
· #171, the voice bar and the open draft from Call recovery · #203, and the
server menu from Channel list · #168. Only the draft page changes.

Voice messages have their own row in the voice bar. The maintainer rejected
the first draft, which showed the app's floating box over the chat.
"""

from textwrap import wrap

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

page = new_page("Drafts · Cancel a voice join (#311)")
frames, sections = {}, []

GREEN, BACK = "Green Room", "Backstage"
JOINING = "Joining voice… · Mic off"
SLOW = "Taking longer than usual · Mic off"
MOVED = "Moved here · Joining voice… · Mic off"
MOVED_SLOW = "Moved here · Taking longer than usual · Mic off"
LATE = "Night Shift didn’t answer in time"
FAILED = f"Couldn’t join · {LATE}"
SWITCH_FAILED = f"{FAILED} · No\u00a0longer\u00a0in\u00a0voice"
MOVE_FAILED = f"Couldn’t move you here · {LATE} · No\u00a0longer\u00a0in\u00a0voice"
FULL = "Couldn’t join · The room is full"
UNMUTE = f"Couldn’t unmute. {LATE}."
UNPLUGGED = "Microphone disconnected. Reconnecting…"
NOT_MOVED = ("Couldn’t move Mina to Backstage. Mina has a higher role than yours. "
             "You can move members whose highest role is at your level or below.")
NOT_ALLOWED = ("Couldn’t ban Mina. You don’t have permission. "
               "Your roles or channel permissions may have changed.")
# 125% is the smallest window with the largest interface: 760 × 600 / 1.25.
SIZES = {"desktop": (1440, 900), "compact": (760, 600), "125%": (608, 480)}
COLUMNS = {"desktop": 48, "compact": 1536, "desktop · light": 2344, "125%": 3832}

# Approved frames, desktop and compact.
READ_GREEN = (669120, 669315)
READ_BACK = (669393, 669587)
SWITCH = (669664, 669902)
VOICE_ON = (670567, 670789)
DRAFT = (675618, 675825)
DRAFT_LEFT = (676559, 676749)
IN_VOICE = (674974, 675208)

# Parts of the approved voice bar.
MIC_OFF, LEAVE_LABEL, LEAVE_ICON = 675900, 675909, 669897
CONTROLS = (669877, 669882, 669885, 669892)
MENU, SCRIM, CLOSE = 291781, 494968, 675878
WARNING, INFO = 718673, 236833


# Small tools ----------------------------------------------------------------


def at(item, x, y):
    item["transform"] = [1, 0, 0, 1, x, y]
    return item


def drop(item):
    for gone in list(walk(item)):
        nodes.pop(str(gone["id"]))
    node(item["parent"])["children"].remove(item["id"])


def words(item, text, color=None):
    item.pop("runs", None)
    item.update(name=text, characters=text)
    return ink(item, color) if color else item


def txt(p, text, x, y, w, style=6, color="Secondary", align="left", lines=1):
    return label(p, text, x, y, w, style, color, lines, align)


def edge(item, token="Edge", weight=1):
    ink(item, token, "stroke")
    item["stroke"] = {"weight": weight, "align": "inside"}
    return item


def focus(parent, x, y, w, h):
    return edge(box(parent, "Keyboard focus", x - 4, y - 4, w + 8, h + 8, None, 12), "Focus", 2)


def light(item):
    """Use the approved light values. Pictures keep their own colors."""
    for field, variable in list(item.get("bound", {}).items()):
        token = next((t for t in LIGHT if colors[t][0] == variable), None)
        if token and item.get(field + "s"):
            del item["bound"][field]
            item[field + "s"][0]["color"] = rgb(LIGHT[token])
    for child in kids(item):
        light(child)
    return item


def lines_of(text, width):
    """How many lines the text takes in the Detail style."""
    return len(wrap(text, int(width / 6.2)))


def shrink(item, by):
    """Make a compact frame narrower. Wide parts shrink, the right side moves."""
    full = item["width"]
    item["width"] -= by
    for c in kids(item):
        if c["width"] >= 0.6 * full:
            shrink(c, by) if c["type"] == "frame" else c.update(width=c["width"] - by)
        elif c["transform"][4] > full / 2:
            c["transform"][4] -= by


def section(title, width, height):
    s = clone(page, node(223405), True)
    s.update(name="→ " + title, width=width, height=height)
    sections.append(s)
    return s


# The voice bar --------------------------------------------------------------


def voice_bar(parent, y, room, status, action, focused=False):
    """The bar while a join waits. It has the size, place and text positions of
    the bar in voice. `action` is Cancel, or Leave for someone who was in voice."""
    w = parent["width"]
    wide = w > 760
    pad = 24 if wide else 16
    bar = box(parent, "Voice bar · joining", 0, y, w, 64, "Panel")
    box(bar, "Divider", 0, 0, w, 1, "Edge")
    at(clone(bar, node(MIC_OFF)), pad, 21)
    if action == "Cancel":
        right = w - 16 - 92
        b = edge(box(bar, "Cancel", right, 14, 92, 36, "Raised", 8))
        txt(b, "Cancel", 0, 8, 92, 5, "Ink", "center")
        if focused:
            focus(bar, right, 14, 92, 36)
    else:
        right = w - 60 - 4 * 46
        for i, source in enumerate(CONTROLS):
            at(clone(bar, node(source)), right + 46 * i, 12)["opacity"] = 0.5
        at(clone(bar, node(LEAVE_ICON)), w - 60, 12)
        if focused:
            focus(bar, w - 60, 12, 40, 40)
    room_for = right - pad - 34 - 16
    txt(bar, room, pad + 34, 11, room_for, 5, "Ink")
    txt(bar, status, pad + 34, 33, room_for, 6, "Mint")
    return bar


def dismiss(bar, x, y):
    b = box(bar, "Dismiss message", x, y, 40, 40, None, 8)
    at(clone(b, node(CLOSE)), 8, 8)


def failed_bar(parent, bottom, room, reason, focused=False):
    """The bar after a join that failed: the same bar, with what to do next."""
    w = parent["width"]
    pad = 24 if w > 760 else 16
    again = w - 60 - 8 - 100
    width = again - pad - 34 - 16
    lines = lines_of(reason, width)
    h = 44 + 20 * lines
    bar = box(parent, "Voice bar · failed", 0, bottom - h, w, h, "Panel")
    box(bar, "Divider", 0, 0, w, 1, "Edge")
    at(clone(bar, node(WARNING)), pad, 21)
    txt(bar, room, pad + 34, 11, width, 5, "Ink")
    txt(bar, reason, pad + 34, 33, width, 6, "Alert", lines=lines)
    b = edge(box(bar, "Try again", again, (h - 36) / 2, 100, 36, "Raised", 8))
    txt(b, "Try again", 0, 8, 100, 5, "Ink", "center")
    if focused:
        focus(bar, again, (h - 36) / 2, 100, 36)
    dismiss(bar, w - 60, (h - 40) / 2)
    return h


def message_row(parent, bottom, text, error=True):
    """A message in its own row: above the voice controls, or alone."""
    w = parent["width"]
    pad = 24 if w > 760 else 16
    width = w - 60 - pad - 34 - 12
    lines = lines_of(text, width)
    h = 28 + 20 * lines
    row = box(parent, "Voice message", 0, bottom - h, w, h, "Panel")
    box(row, "Divider", 0, 0, w, 1, "Edge")
    at(clone(row, node(WARNING if error else INFO)), pad, 12)
    txt(row, text, pad + 34, 14, width, 6, "Alert" if error else "Ink", lines=lines)
    dismiss(row, w - 60, (h - 40) / 2)
    return h


# Frames ---------------------------------------------------------------------


class Screen:
    def __init__(self, group, source, name, y, size):
        self.wide = size == "desktop"
        self.w, self.h = SIZES[size]
        self.name = f"{name} · {size}"
        self.f = at(clone(group, node(source[0 if self.wide else 1])), COLUMNS[size], y)
        self.f["name"] = self.name
        self.main = part(self.f, "Workspace") if self.wide else self.f
        if size == "125%":
            shrink(self.f, 152)
            self.f["height"] = 480
            for c in kids(self.f):
                if c["name"].startswith(("Message ", "Persistent")):
                    c["transform"][5] -= 120
            self.settle()
        assert self.name not in frames, self.name
        frames[self.name] = self.f

    def without_bar(self):
        for c in kids(self.main):
            if c["name"] == "Persistent call controls":
                drop(c)
        return self

    def raise_chat(self, by, messages=True):
        """Make the chat shorter, as joining does today."""
        for c in kids(self.main):
            if c["transform"][5] > 70 and (messages or c["name"].startswith("Message ")):
                if not c["name"].startswith(("Persistent", "Voice")):
                    c["transform"][5] -= by
        return self.settle()

    def settle(self):
        """Keep the last message above the message box. Older ones scroll away."""
        parts = [c for c in kids(self.main) if c["transform"][5] > -200]
        field = next(c for c in parts if c["name"].startswith("Message "))
        strips = [c for c in parts if c["name"] == "What joining does"]
        fixed = [field, *strips]
        chat = [c for c in parts if c not in fixed and c["transform"][5] > 61
                and not c["name"].startswith(("Persistent", "Voice"))]
        names = [c for c in chat if c["type"] == "text" and c["width"] == 60]
        if not names:
            return self
        over = max(c["transform"][5] for c in names) + 47 + 16 - field["transform"][5]
        top = 118 if strips else 68
        rows = [(n["transform"][5], [c for c in chat if -4 < c["transform"][5] - n["transform"][5] < 40])
                for n in names]
        for y, row in rows:
            for c in row:
                if y - max(over, 0) < top:
                    drop(c)
                else:
                    c["transform"][5] -= max(over, 0)
        return self

    def bar(self, room, status, action, lift=False, **kw):
        """Show the bar while a join waits."""
        self.without_bar()
        if lift:
            self.raise_chat(64)
        if self.wide:
            account = part(self.f, "Alex · Account")
            for c in kids(account):
                if c["name"] in ("Mic", "Headphones"):
                    drop(c)
        voice_bar(self.main, self.h - 64, room, status, action, **kw)
        return self

    def failed(self, room, reason, open_bar=0):
        """The bar with a failed join. `open_bar` is the height the page
        already leaves for a bar."""
        self.without_bar()
        h = failed_bar(self.main, self.h, room, reason)
        return self.raise_chat(h - open_bar, messages=not open_bar)

    def message(self, text, error=True, in_voice=True):
        h = message_row(self.main, self.h - (64 if in_voice else 0), text, error)
        return self.raise_chat(h, messages=False)

    def button(self):
        return next(c for c in kids(self.main) if c["name"] in ("Join voice", "Switch voice to Backstage"))

    def pending(self, room, width=None):
        """The room's own button and message while it is being joined."""
        b = self.button()
        if width:
            b["transform"][4] -= width - b["width"]
            text = next(c for c in kids(b) if c["type"] == "text")
            text["width"] += width - b["width"]
            b["width"] = width
        words(next(c for c in kids(b) if c["type"] == "text"), "Joining…")
        b.update(name="Joining…", opacity=0.55)
        return self.says(f"Joining {room}…")

    def says(self, text):
        strip = part(self.main, "What joining does")
        words(next(c for c in kids(strip) if c["type"] == "text"), text)
        return self

    def focus_join(self):
        b = self.button()
        focus(self.main, *b["transform"][4:], b["width"], b["height"])
        return self

    def draft(self):
        """The page with an unsent reply, without the note about chat."""
        for c in kids(self.main):
            if c["name"] == "Chat availability":
                drop(c)
            elif 120 < c["transform"][5] < 260 and not c["name"].startswith("Message "):
                c["transform"][5] -= 60
        return self

    def menu(self):
        """The server menu, with Disconnect from server chosen."""
        if not self.wide:
            source = node(READ_BACK[0])
            s = at(clone(self.f, node(SCRIM)), 0, 0)
            s["height"] = self.h - 64
            for name, x in (("Servers", 0), ("Channels", 66)):
                c = at(clone(self.f, part(source, name)), x, 0)
                c["height"] = self.h - 64
            a = at(clone(self.f, part(source, "Alex · Account")), 8, self.h - 64 - 68)
            for c in kids(a):
                if c["name"] in ("Mic", "Headphones"):
                    drop(c)
        m = clone(self.f, node(MENU))
        old, new = part(m, "Create channel"), part(m, "Disconnect from server")
        ink(new, "Hover")["corners"] = {"radii": [5] * 4, "smoothing": 0}
        old["fills"] = []
        old.get("bound", {}).pop("fill", None)
        return self


def group(title, rows):
    """One row for each state: desktop, compact, and desktop in light. States
    with a message also have the smallest window at 125%."""
    zoomed = any(len(row) > 3 for row in rows)
    g = section(title, 4488 if zoomed else 3832, len(rows) * 964 + 32)
    for i, (name, source, draw, *zoom) in enumerate(rows):
        y = 48 + 964 * i
        for size in ("desktop", "compact", *zoom):
            draw(Screen(g, source, name, y, size))
        lit = at(clone(g, frames[f"{name} · desktop"]), COLUMNS["desktop · light"], y)
        lit["name"] = f"{name} · desktop · light"
        frames[lit["name"]] = light(lit)


group("Chat and voice · Join your first room · #311", [
    ("First room · Before joining", READ_GREEN, lambda s: s),
    ("First room · Just pressed", READ_GREEN, lambda s: s.pending(GREEN)),
    ("First room · Joining", READ_GREEN, lambda s: s.pending(GREEN).bar(GREEN, JOINING, "Cancel", lift=True)),
    ("First room · Slow answer", READ_GREEN, lambda s: s.pending(GREEN).bar(GREEN, SLOW, "Cancel", lift=True)),
    ("First room · In voice", VOICE_ON, lambda s: s),
])
group("Chat and voice · Cancelled or failed · #311", [
    ("After · Cancelled", READ_GREEN, lambda s: s.focus_join()),
    ("After · Could not join", READ_GREEN, lambda s: s.failed(GREEN, FAILED), "125%"),
    ("After · Failed at once", READ_GREEN, lambda s: s.failed(GREEN, FULL), "125%"),
])
group("Chat and voice · Switch rooms · #311", [
    ("Switch · In Green Room", SWITCH, lambda s: s),
    ("Switch · Joining Backstage", READ_BACK,
     lambda s: s.pending(BACK, 236).bar(BACK, JOINING, "Leave", lift=True)),
    ("Switch · Slow answer", READ_BACK, lambda s: s.pending(BACK, 236).bar(BACK, SLOW, "Leave", lift=True)),
    ("Switch · Left voice", READ_BACK, lambda s: s.focus_join()),
    ("Switch · Could not join", READ_BACK,
     lambda s: s.failed(BACK, SWITCH_FAILED), "125%"),
])
group("Chat and voice · Moved by a moderator · #311", [
    ("Moved · Joining Backstage", DRAFT, lambda s: s.draft().bar(BACK, MOVED, "Leave")),
    ("Moved · Slow answer", DRAFT, lambda s: s.draft().bar(BACK, MOVED_SLOW, "Leave")),
    ("Moved · Left voice", DRAFT_LEFT, lambda s: s.draft()),
    ("Moved · Could not move you", DRAFT, lambda s: s.draft().failed(BACK, MOVE_FAILED, 64), "125%"),
])
group("Chat and voice · The last choice wins · #311", [
    ("Last choice · Another room open", READ_BACK,
     lambda s: s.says(f"This cancels joining {GREEN}. Your mic transmits when you speak.")
     .bar(GREEN, JOINING, "Cancel", lift=True)),
    ("Last choice · Joining it instead", READ_BACK,
     lambda s: s.pending(BACK).bar(BACK, JOINING, "Cancel", lift=True)),
    ("Last choice · Disconnect from server", READ_BACK,
     lambda s: s.says(f"This cancels joining {GREEN}. Your mic transmits when you speak.")
     .bar(GREEN, JOINING, "Cancel", lift=True).menu()),
])
group("Chat and voice · Other voice messages · #311", [
    ("Message · Unmute refused", IN_VOICE, lambda s: s.message(UNMUTE), "125%"),
    ("Message · Microphone disconnected", IN_VOICE, lambda s: s.message(UNPLUGGED, error=False), "125%"),
    ("Message · Long reason", IN_VOICE, lambda s: s.message(NOT_MOVED), "125%"),
    ("Message · Not in voice", DRAFT_LEFT, lambda s: s.draft().message(NOT_ALLOWED, in_voice=False), "125%"),
])


# The bar by itself ----------------------------------------------------------

LONG = "Friday night listening party and after-show"
BARS = (
    ("Joining a first room, after 0.5 seconds", GREEN, JOINING, "Cancel", False),
    ("No answer after 4 seconds", GREEN, SLOW, "Cancel", False),
    ("Keyboard focus on Cancel", GREEN, JOINING, "Cancel", True),
    ("Switching rooms", BACK, JOINING, "Leave", False),
    ("Moved by a moderator, no answer after 4 seconds", BACK, MOVED_SLOW, "Leave", False),
    ("Long room name", LONG, SLOW, "Cancel", False),
    ("Long room name, moved", LONG, MOVED_SLOW, "Leave", False),
)
CLUB = "Couldn’t join · The Thursday Evening Listening Club didn’t answer in time"
MESSAGES = (
    ("A join that failed", lambda b, h: failed_bar(b, h, GREEN, FAILED)),
    ("Keyboard focus on Try again", lambda b, h: failed_bar(b, h, GREEN, FAILED, True)),
    ("A switch that failed", lambda b, h: failed_bar(b, h, BACK, SWITCH_FAILED)),
    ("Long room and server names", lambda b, h: failed_bar(b, h, LONG, CLUB)),
    ("An error in voice", lambda b, h: in_voice(b, h, UNMUTE)),
    ("A notice in voice", lambda b, h: in_voice(b, h, UNPLUGGED, False)),
    ("A long reason in voice", lambda b, h: in_voice(b, h, NOT_MOVED)),
    ("An error when you’re not in voice", lambda b, h: message_row(b, h, NOT_ALLOWED)),
)


def in_voice(parent, bottom, text, error=True):
    w = parent["width"]
    bar = at(clone(parent, node(675168 if w > 760 else 675277)), 0, bottom - 64)
    if w == 608:
        shrink(bar, 152)
    message_row(parent, bottom - 64, text, error)


def messages(g):
    b = box(g, "Voice message rows", 48, 1072, 2612, 1540, "Canvas")
    txt(b, "Voice message rows", 40, 32, 1000, 2, "Ink")
    for w, x in ((1118, 40), (760, 1184), (608, 1970)):
        txt(b, WINDOWS[w], x, 72, w, 6, "Muted")
        for i, (title, draw) in enumerate(MESSAGES):
            y = 110 + 176 * i
            if w == 1118:
                txt(b, title, x, y, w, 6)
            draw(box(b, title, x, y + 26, w, 136, None), 136)
    return b


WINDOWS = {1118: "1440 px window", 760: "760 px window", 608: "760 px window at 125%"}


def bars():
    g = section("Design system · Voice bar while joining · #311", 48 + 2 * 2660, 2660)
    b = box(g, "Voice bar while joining", 48, 48, 2612, 976, "Canvas")
    txt(b, "Voice bar while joining", 40, 32, 1000, 2, "Ink")
    for w, x in ((1118, 40), (760, 1184), (608, 1970)):
        txt(b, WINDOWS[w], x, 72, w, 6, "Muted")
        for i, (title, room, status, action, focused) in enumerate(BARS):
            y = 110 + 120 * i
            if w == 1118:
                txt(b, title, x, y, w, 6)
            holder = box(b, title, x, y + 26, w, 64, None)
            shown = "Friday night listening party and afte…" if room == LONG and w == 608 and action == "Leave" else room
            voice_bar(holder, 0, shown, status, action, focused)
    for board, y in ((b, 48), (messages(g), 1072)):
        lit = at(clone(g, board), 48 + 2660, y)
        lit["name"] += " · light"
        frames[board["name"]], frames[lit["name"]] = board, light(lit)


bars()


# Interaction plan -----------------------------------------------------------

PLAN = {
    "Cancel a voice join": [
        ("At once", "Join voice changes to Joining… and keeps its width. It can’t be pressed again but keeps the keyboard focus. A screen reader says “Joining Green Room”, on any page. An ordinary join ends here: the voice bar opens once, already complete, as today."),
        ("After 0.5 s", "The voice bar opens in its usual place with the room, Mic off and Cancel. Once you’re in, the same bar gets the voice controls. Cancel waits so that it doesn’t flash by, and so that a double-click on Join voice can’t cancel."),
        ("After 4 s", "The status says that it takes longer than usual. A screen reader hears that once, and that Cancel is in the voice bar. The app doesn’t blame the server, because a slow headset looks the same. After about 10 seconds the join fails."),
        ("Cancel", "Ends the join without waiting for the server. The bar closes and nothing else is shown. Focus on Cancel moves to Join voice, or to the message box on another page; focus elsewhere stays. A screen reader says “Cancelled. You’re not in voice.”"),
        ("Pressed late", "Cancel always ends voice, also when the join is done at the same moment. For 0.3 seconds after the bar changes or closes, a click where Cancel was does nothing, so that it can’t open More or send a draft."),
        ("It failed", "The same bar shows the room, the reason, Try again and Dismiss. It grows only if the reason needs two lines. Try again shows Joining voice… at once. A join that you cancelled, or replaced with another room, never shows a message."),
    ],
    "Switch, move and last choice": [
        ("Switch rooms", "The bar is open already, so it changes at once: the new room, Mic off and dimmed controls in the same places. Leave voice stays where it was. It doesn’t say Cancel, because that could mean going back to the old room."),
        ("Switch failed", "The old room is gone, so the message also says that you’re no longer in voice. A failed move says the same. Channels doesn’t show you in the old room while you join, even if the server hasn’t answered yet."),
        ("Moved", "The same bar with Moved here. The page that is open and its draft stay. A screen reader says “A moderator moved you to Backstage. Joining.” Leave voice ends the move. You arrive muted, as today."),
        ("Another room", "Join voice, a double-click in Channels and dragging your own row work while a join waits. The last choice wins, and the bar changes room at once. The page says which join it cancels."),
        ("Disconnect", "Disconnect from server works while a join waits and ends a join on that server. A join on another server goes on."),
        ("Not changed", "Mute, Deafen and sharing wait until you’re in the room, and so do the actions in a member’s menu."),
    ],
    "Voice messages": [
        ("Their own row", "Every voice message is a row in the voice bar, below the message box. The chat gets shorter, so no message covers anything at any size. Text wraps and the row grows. The floating box is removed."),
        ("Not in voice", "A failed join uses the bar itself. If it fails before the bar has opened, the bar opens like this at once. Try again isn’t shown if you may no longer join that room. Another error, such as a refused ban, is a row by itself."),
        ("In voice", "The room and its controls keep their places, and the message gets a row above them. That also holds while you join or reconnect."),
        ("Kinds", "An error has a warning triangle and starts with what failed. A notice has an info sign and plain text. One shows at a time: the latest error first, then the notice."),
        ("Goes away", "Never by a timer. An error closes with Dismiss, Try again or the next voice action. A device notice also closes when the device works again."),
        ("Focus", "A message never takes the focus. If Cancel or Leave voice had it when the join failed, it moves to Try again. After Dismiss it goes to Join voice, or to the message box on another page."),
        ("Screen reader", "Hears an error at once, with the room: “Couldn’t join Green Room. Night Shift didn’t answer in time.” A notice waits until the current speech ends. Each is read once. The cross is called Dismiss message."),
    ],
}


def plan():
    g = section("Interaction plan · Cancel a voice join · #311", 3516, 1028)
    for x, (title, rows) in zip((48, 1208, 2368), PLAN.items()):
        b = clone(g, node(359122), True)
        at(b, x, 48).update(name=title, height=120 + 116 * len(rows))
        txt(b, title, 40, 32, 1000, 2, "Ink")
        for i, (head, body) in enumerate(rows):
            y = 100 + 116 * i
            box(b, "Divider", 40, y, 1020, 1, "Edge")
            txt(b, head, 40, y + 20, 190, 3, "Mint")
            txt(b, body, 240, y + 20, 820, 4, lines=3)
        frames[title] = b


plan()


# Prototype ------------------------------------------------------------------

y = 0
for s in sections:
    at(s, 0, y)
    y += s["height"] + 180


def press(source, names, dest):
    for item in walk(frames[source]):
        if item["name"] in names and item["type"] == "frame":
            link(item, frames[dest])


WALK = {
    "Join and cancel": ["First room · Before joining", "First room · Just pressed", "First room · Joining",
                        "First room · Slow answer", "After · Cancelled", "After · Could not join",
                        "After · Failed at once"],
    "Switch rooms": ["Switch · In Green Room", "Switch · Joining Backstage", "Switch · Slow answer",
                     "Switch · Left voice", "Switch · Could not join"],
    "Moved by a moderator": ["Moved · Joining Backstage", "Moved · Slow answer", "Moved · Left voice",
                             "Moved · Could not move you"],
    "The last choice wins": ["Last choice · Another room open", "Last choice · Joining it instead",
                             "Last choice · Disconnect from server"],
    "Other voice messages": ["Message · Unmute refused", "Message · Microphone disconnected",
                             "Message · Long reason", "Message · Not in voice"],
}
PRESS = [
    ("First room · Before joining", ("Join voice",), "First room · Just pressed"),
    ("First room · Joining", ("Cancel",), "After · Cancelled"),
    ("First room · Slow answer", ("Cancel",), "After · Cancelled"),
    ("First room · In voice", ("Leave voice",), "First room · Before joining"),
    ("After · Cancelled", ("Join voice",), "First room · Just pressed"),
    ("After · Could not join", ("Join voice",), "First room · Just pressed"),
    ("After · Could not join", ("Try again",), "First room · Joining"),
    ("After · Could not join", ("Dismiss message",), "After · Cancelled"),
    ("After · Failed at once", ("Join voice",), "First room · Just pressed"),
    ("After · Failed at once", ("Try again",), "First room · Joining"),
    ("After · Failed at once", ("Dismiss message",), "After · Cancelled"),
    ("Switch · Could not join", ("Dismiss message",), "Switch · Left voice"),
    ("Moved · Could not move you", ("Dismiss message",), "Moved · Left voice"),
    ("Message · Not in voice", ("Dismiss message",), "Moved · Left voice"),
    ("Switch · In Green Room", ("Switch voice to Backstage",), "Switch · Joining Backstage"),
    ("Switch · Joining Backstage", ("Leave voice",), "Switch · Left voice"),
    ("Switch · Slow answer", ("Leave voice",), "Switch · Left voice"),
    ("Moved · Joining Backstage", ("Leave voice",), "Moved · Left voice"),
    ("Moved · Slow answer", ("Leave voice",), "Moved · Left voice"),
    ("Last choice · Another room open", ("Join voice",), "Last choice · Joining it instead"),
]
for size in ("desktop", "compact", "desktop · light"):
    for source, names, dest in PRESS:
        press(f"{source} · {size}", names, f"{dest} · {size}")
    for title, names in WALK.items():
        path = [frames[f"{n} · {size}"] for n in names]
        for i, f in enumerate(path):
            link(f, path[i - 1], "ArrowLeft")
            link(f, path[(i + 1) % len(path)], "ArrowRight")
        page["flows"].append({"name": title + size.removeprefix("desktop").replace("compact", " · compact"),
                              "start": path[0]["id"], "description": size.capitalize()})

save()
for name, f in frames.items():
    print(f["id"], name)
