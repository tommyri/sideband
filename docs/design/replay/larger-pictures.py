"""Build the "Drafts · Larger profile pictures" page in the Sideband workspace.

Run: python3 docs/design/replay/larger-pictures.py

Copies the approved member card from Live voice volume · #193 and adds the
larger view of a member's picture. Running it again rebuilds the page.
"""

from copy import deepcopy

from voice_figcraft import (
    add,
    box,
    caption,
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
)

CARD = (538494, 543674)
EXPAND = 258613
for key, size in zip(CARD, ("desktop", "compact")):
    assert node(key)["name"] == f"Volume · Mina at 100% · {size}", key
assert node(EXPAND)["name"] == "Maximize"

page = new_page("Drafts · Larger profile pictures")


def remove(parent, item):
    parent["children"].remove(item["id"])
    for child in kids(item):
        remove(item, child)
    del nodes[str(item["id"])]


def section(title, x, y, w, h):
    it = clone(page, node(486797), True)
    it.update(name=title, transform=[1, 0, 0, 1, x, y], width=w, height=h)
    return it


def outline(it, color, weight):
    ink(it, color, "stroke")
    it["stroke"] = {"weight": weight, "align": "inside"}
    return it


def polygon(parent, name, points, paint):
    """A flat shape in the same paint as an existing layer."""
    xs, ys = zip(*points)
    x, y = min(xs), min(ys)
    count = len(points)
    return add(
        parent,
        {
            "type": "vector",
            "name": name,
            "width": max(xs) - x,
            "height": max(ys) - y,
            "fills": deepcopy(paint),
            "network": {
                "vertices": [{"x": a - x, "y": b - y, "radius": 0.0} for a, b in points],
                "segments": [
                    {"a": i, "b": (i + 1) % count, "ta": [0, 0], "tb": [0, 0]}
                    for i in range(count)
                ],
                "regions": [{"loops": [list(range(count))], "winding": "nonZero"}],
            },
        },
        x,
        y,
    )


def picture(parent, x, y, size):
    """Mina's whole square picture. The avatar shows the circle inside it."""
    sky, sun, back, snow, front, river = kids(node(538823))
    it = box(parent, "Mina’s picture", x, y, 100, 100, None)
    it["transform"] = [size / 100, 0, 0, size / 100, x, y]
    it["fills"] = deepcopy(sky["fills"])
    clone(it, sun)
    polygon(
        it, "Far hills", [(0, 59), (29, 26), (50, 54), (65, 43), (100, 60), (100, 100), (0, 100)],
        back["fills"],
    )
    clone(it, snow)
    polygon(
        it, "Near hills", [(0, 71), (36, 51), (57, 66), (84, 46), (100, 57), (100, 100), (0, 100)],
        front["fills"],
    )
    clone(it, river)
    polygon(it, "River bank", [(38, 97), (45, 90), (60, 91), (65, 96), (73, 100), (43, 100)], river["fills"])
    return it


def card(parent, source, title, x, y):
    root = clone(parent, node(source))
    root.update(name=title, transform=[1, 0, 0, 1, x, y])
    return root, part(root, "Mina · member actions")


def ring(dialog, color):
    """A 2 px ring, 2 px outside the 44 px picture."""
    it = box(dialog, "Picture ring", 18, 16, 52, 52, None, 26)
    it["fills"] = []
    return outline(it, color, 2)


def hovered(dialog):
    shade = box(dialog, "Picture hover", 22, 20, 44, 44, "Canvas", 22)
    shade["opacity"] = 0.62
    icon = clone(dialog, node(EXPAND))
    icon["transform"] = [0.75, 0, 0, 0.75, 35, 33]
    for line in kids(icon):
        ink(line, "Ink", "stroke")


def initials(dialog):
    old = part(dialog, "Mina")
    avatar = old if old["type"] == "frame" else None
    assert avatar
    remove(dialog, avatar)
    it = box(dialog, "Mina · initials", 22, 20, 44, 44, "Avatar sage", 22)
    label(it, "M", 0, 9, 44, 3, "On coral", align="center")


def viewer(parent, source, title, x, y, w, h, size, older=False):
    root, dialog = card(parent, source, title, x, y)
    head = 84
    dialog.update(name="Mina · picture", width=size, height=head + size)
    dialog["transform"] = [1, 0, 0, 1, (w - size) / 2, (h - head - size) / 2]
    remove(dialog, part(dialog, "Member actions"))
    remove(dialog, next(k for k in kids(dialog) if k["name"] == "Mina" and k["type"] == "frame"))
    for item in kids(dialog):
        if item["type"] == "text":
            item["transform"][4] = 22
    part(dialog, "Divider")["width"] = size
    close = part(dialog, "Close member actions")
    close["name"] = "Close picture"
    close["transform"][4] = size - 56
    if older:
        box(dialog, "Picture area", 0, head, size, size, "Rail")
        picture(dialog, (size - 256) / 2, head + (size - 256) / 2, 256)
    else:
        picture(dialog, 0, head, size)
    return root, close


starts = []
for source, size, w, h, x, big in (
    (CARD[0], "desktop", 1440, 900, 0, 512),
    (CARD[1], "compact", 760, 600, 4704, 440),
):
    board = section(
        f"→ Chat and voice · Larger profile pictures · {size}",
        x,
        0,
        3 * w + 192,
        2 * h + 144,
    )
    at = [48 + i * (w + 48) for i in range(3)]
    low = 96 + h
    rest, dialog = card(board, source, f"Picture · Member card · {size}", at[0], 48)
    hover, over = card(board, source, f"Picture · Hover · {size}", at[1], 48)
    hovered(over)
    large, close = viewer(board, source, f"Picture · Larger · {size}", at[2], 48, w, h, big)
    focus, focused = card(board, source, f"Picture · Keyboard focus · {size}", at[0], low)
    ring(focused, "Focus")
    older, shut = viewer(
        board, source, f"Picture · Older small picture · {size}", at[1], low, w, h, big, True
    )
    none, plain = card(board, source, f"Picture · Initials only · {size}", at[2], low)
    initials(plain)
    for root, menu in ((rest, dialog), (hover, over), (focus, focused)):
        link(next(k for k in kids(menu) if k["name"] == "Mina" and k["type"] == "frame"), large)
    link(part(over, "Picture hover"), large)
    link(focus, large, "Enter")
    for root, button in ((large, close), (older, shut)):
        link(button, focus)
        link(root, focus, "Escape")
    starts.append({"start": rest["id"], "name": f"Larger picture · {size}"})

plan = section("→ Interaction plan · Larger profile pictures", 0, 2104, 1100, 660)
caption(label(plan, "Larger profile pictures", 40, 36, 1000, 3), "Larger profile pictures", "Canvas")
for i, line in enumerate(
    (
        "Pending review. Nothing here is implemented in the app yet.",
        "Select the picture on a member’s card to see it larger. It works for everyone, including you.",
        "Hover dims the picture and shows an expand icon. Keyboard focus draws the usual 2 px ring.",
        "The larger view shows the whole square picture: 512 px, or 440 px in a compact window.",
        "Close or Escape returns to the member’s card with focus on the picture.",
        "New pictures are kept at 512 × 512. Today they are reduced to 128 × 128 when chosen.",
        "Pictures chosen before this change stay small, so they show at 256 px until chosen again.",
        "Someone without a picture has initials, which cannot be opened or focused.",
        "If the picture is removed while it is open, the view closes and the card shows initials.",
        "Screen readers hear “View Mina’s picture, button”, then “Mina’s picture, dialog”.",
    )
):
    caption(label(plan, line, 40, 92 + i * 52, 1020, 4), line, "Canvas")

page["flows"] = starts
save()
print("Built", page["name"], page["id"])
