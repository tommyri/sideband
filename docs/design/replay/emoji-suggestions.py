"""Draft which key picks an emoji suggestion on its own page. Run with python3 -B.

Since #264 Enter sends `:D` as typed, but the list still filled its first row.
The frames start from the approved suggestions (#78, #157). The matches are the
ones the app gives. (#309)
"""

from display_settings import LIGHT, rgb
from voice_figcraft import (
    box, clone, colors, ink, kids, label, link, new_page, node, nodes, save, walk,
)

page = new_page("Drafts · Emoji suggestions (#309)")
D = [("🫥", "dotted_line_face"), ("🤤", "drooling_face"), ("😵", "dizzy_face"), ("🥸", "disguised_face"),
     ("😥", "disappointed_relieved"), ("😞", "disappointed"), ("💫", "dizzy"), ("💨", "dash")]
DA = [("💨", "dash"), ("💃", "dancer"), ("👯", "dancers"), ("🍡", "dango"),
      ("🎯", "dart"), ("🕶️", "dark_sunglasses"), ("📅", "date"), ("🗡️", "dagger_knife")]
frames = {}


def section(title, x, y, w, h):
    s = clone(page, node(223405), True)
    s.update(name=title, width=w, height=h, transform=[1, 0, 0, 1, x, y])
    return s


def words(item, text, width=None):
    item.update(name=text, characters=text)
    item.pop("runs", None)
    if width:
        item["width"] = width
    return item


def drop(item):
    node(item["parent"])["children"].remove(item["id"])
    for old in list(walk(item)):
        del nodes[str(old["id"])]


def light(item):
    """Use the approved light values. Pictures keep their own colours."""
    for name, variable in list(item.get("bound", {}).items()):
        token = next((t for t in LIGHT if colors[t][0] == variable), None)
        if token and item.get(name + "s"):
            del item["bound"][name]
            item[name + "s"][0]["color"] = rgb(LIGHT[token])
    for child in kids(item):
        light(child)


def cap(row, key):
    """The key that picks this row, at its right edge."""
    w = {"Tab": 34, "Enter": 46}[key]
    c = box(row, "Key · " + key, row["width"] - 12 - w, 7, w, 22, "Raised", 4)
    ink(c, "Edge", "stroke")
    c["stroke"] = {"weight": 1, "align": "inside"}
    label(c, key, 0, 2, w, 7, "Secondary", align="center")
    for item in kids(row):
        if item["name"] == "Night Shift":
            item["transform"][4] -= w + 12


def suggestions(f, source, typed, emoji, selected):
    old = next(c for c in kids(f) if c["type"] == "frame" and any(
        k.get("characters", "").startswith("EMOJI MATCHING") for k in kids(c)))
    if emoji:
        shown = clone(f, old, True)
        words(clone(shown, kids(old)[0]), f"EMOJI MATCHING :{typed.upper()}", 160)
        pattern = kids(old)[2]
        for i, (glyph, name) in enumerate(emoji):
            row = clone(shown, pattern)
            row.update(name=f":{name}:")
            row["transform"][5] = 32 + 36 * i
            words(kids(row)[0], glyph)
            words(kids(row)[1], f":{name}:", 220)
        drop(old)
        old = shown
    rows = kids(old)[1:]
    label(old, "↑ ↓ to choose", old["width"] - 18 - 120, 8, 120, 7, "Muted", align="right")
    if selected is not None and emoji:
        ink(rows[selected], "Hover")
        rows[selected]["corners"] = {"radii": [6] * 4, "smoothing": 0}
    cap(rows[selected or 0], "Tab" if selected is None else "Enter")
    old["name"] = "Suggestions · " + ("nothing selected" if selected is None else "one row selected")


def screen(group, source, name, x, y, draft, caret, typed, emoji, selected, bright=False):
    f = clone(group, node(source))
    f.update(name=name, transform=[1, 0, 0, 1, x, y])
    if emoji:
        text = next(t for t in walk(f) if t.get("characters", "").endswith(":ta") and t["type"] == "text")
        words(text, draft)
        for point in walk(f):  # The compact frame has none.
            if point["name"] == "Insertion point":
                point["transform"][4] = text["transform"][4] + caret
    suggestions(f, source, typed, emoji, selected)
    if bright:
        light(f)
    frames[name] = f
    return f


WIDE, SMALL = 83916, 37716
ONE = ("Nice one :D", 88, "D", D, None)
ARROW = ("Nice one :D", 88, "D", D, 0)
TWO = ("Nice one :da", 95, "da", DA, 0)
STATES = (("One letter", ONE), ("Arrow key", ARROW), ("Two letters", TWO))
for row, bright in enumerate((False, True)):
    theme = "light" if bright else "dark"
    s = section(f"→ Chat and voice · Emoji suggestions · #309 · {theme}", 0, row * 1130, 4520, 980)
    for i, (name, state) in enumerate(STATES):
        screen(s, WIDE, f"Suggestions · {name} · {theme}", 40 + i * 1500, 40, *state, bright)
    for i, (name, _) in enumerate(STATES):
        here = frames[f"Suggestions · {name} · {theme}"]
        link(here, frames[f"Suggestions · {STATES[(i + 1) % 3][0]} · {theme}"], "ArrowRight")
        link(here, frames[f"Suggestions · {STATES[i - 1][0]} · {theme}"], "ArrowLeft")
    link(frames[f"Suggestions · One letter · {theme}"], frames[f"Suggestions · Arrow key · {theme}"], "ArrowDown")

s = section("→ Chat and voice · Emoji suggestions · #309 · compact", 0, 2260, 1640, 680)
screen(s, SMALL, "Suggestions · One letter · compact", 40, 40, *ONE)
screen(s, SMALL, "Suggestions · Server emoji · compact", 840, 40, None, 0, "ta", None, 0)

RULES = [
    ("One rule", "A row is filled only when Enter picks it. The key cap sits on the row that a key picks: Tab while nothing is selected, Enter once a row is. The cap, the fill and the screen reader always agree."),
    ("One letter: nothing is selected", "“:D” can be an emoticon, so Enter sends the text as typed. Tab picks the first row. Arrow down selects the first row and arrow up the last."),
    ("Two letters or an arrow key: one row is selected", "Enter and Tab both pick the selected row. The arrows move the fill and the cap together. Deleting back to one letter clears the selection."),
    ("The same in every state", "Escape closes the list and keeps the text. A click picks any row. Rows keep their size and place when the selection changes. The @ list stays as it is: Enter always picks there."),
    ("Screen reader, nothing selected", "The message box has no aria-activedescendant and every option has aria-selected=“false”. A polite status says once, when the list opens: “8 emoji suggestions. Press Tab for :dotted_line_face:, or use the arrow keys to choose.”"),
    ("Screen reader, one row selected", "aria-activedescendant names the row, and only that row has aria-selected=“true”. The reader says the row, such as “:dash:, selected, 1 of 8”; the exact words differ between readers. The caps and the arrow hint are hidden from it."),
]
s = section("→ Interaction plan · Emoji suggestions · #309", 1790, 2260, 920, 790)
board = box(s, "Interaction · Emoji suggestions · #309", 40, 40, 840, 710, "Canvas", 12)
ink(board, "Edge", "stroke")
board["stroke"] = {"weight": 1, "align": "inside"}
label(board, "Which key picks an emoji", 28, 24, 784, 2, "Ink")
for i, (head, body) in enumerate(RULES):
    y = 77 + i * 104
    box(board, "Divider", 28, y, 784, 1, "Edge")
    label(board, head, 28, y + 12, 784, 3, "Ink")
    label(board, body, 28, y + 42, 784, 6, "Secondary", lines=3)

page["flows"] = [
    {"name": "Emoji suggestions", "start": frames["Suggestions · One letter · dark"]["id"],
     "description": "Dark. Arrow down selects the first row; Right and Left step through the states."},
    {"name": "Emoji suggestions · light", "start": frames["Suggestions · One letter · light"]["id"],
     "description": "Light"},
]
save()
print({name: f["id"] for name, f in frames.items()}, page["id"])
