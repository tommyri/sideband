"""Build the "Drafts · Link images in the viewer (#218)" page in the Sideband workspace.

Run: python3 -B docs/design/replay/link-image-viewer.py

Copies the approved link cards (#204) and the approved image viewer (#112), then
adds opening a card's image in that viewer. Running it again rebuilds the page.
"""

from voice_figcraft import (
    add,
    box,
    caption,
    clone,
    doc,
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

SIZES = {"desktop": (1440, 900), "compact": (760, 600)}
EXPAND = 258613
assert node(EXPAND)["name"] == "Maximize"

chat = next(node(i) for i in doc["pages"] if node(i)["name"] == "Chat and voice")
approved = {}
for area in kids(chat):
    if area["name"].endswith(("· #204", "· #112")) and not area["name"].startswith("Archive"):
        for item in kids(area):
            approved[item["name"]] = item

page = new_page("Drafts · Link images in the viewer (#218)")
frames, sections = {}, []


def at(item, x, y, scale=1):
    item["transform"] = [scale, 0, 0, scale, x, y]
    return item


def pos(item):
    return item["transform"][4:]


def remove(item):
    node(item["parent"])["children"].remove(item["id"])
    for piece in list(walk(item)):
        del nodes[str(piece["id"])]


def edge(item, color="Edge", weight=1):
    ink(item, color, "stroke")
    item["stroke"] = {"weight": weight, "align": "inside"}
    return item


def section(title, w, h):
    s = clone(page, node(8816), True)
    y = sections[-1]["transform"][5] + sections[-1]["height"] + 150 if sections else 0
    at(s, 0, y).update(name=title, width=w, height=h)
    sections.append(s)
    return s


def txt(p, words, x, y, w, style=6, color="Secondary", lines=1, align="left"):
    return label(p, words, x, y, w, style, color, lines, align)


def within(root, name):
    return next(it for it in walk(root) if it["name"] == name)


# ---------------------------------------------------------------- Chat


def scene(board, source, title, size, row):
    """A copy of an approved chat frame."""
    f = clone(board, approved[f"{source} · {size}"])
    at(f, 48 if size == "desktop" else 1544, 48 + 960 * row)
    f["name"] = f"{title} · {size}"
    frames[title, size] = f
    return f


def card_of(frame, name):
    return next(it for it in walk(frame) if it["name"] == name and it["type"] == "frame")


def expand(image, small=False):
    """Marks an image that opens in the viewer. Shown on hover and focus."""
    side, inset = (28, 6) if small else (36, 8)
    b = edge(box(image, "Enlarge image", inset, image["height"] - side - inset, side, side, "Raised", 8))
    icon = clone(b, node(EXPAND))
    at(icon, side / 2 - 9, side / 2 - 9, 0.75)
    for stroke in kids(icon):
        ink(stroke, "Ink", "stroke")
    return b


def pointer(frame, item, dx, dy):
    """Show where the pointer is. A review aid, not part of the app."""
    x, y = dx, dy
    while item["id"] != frame["id"]:
        scale = item["transform"][0]
        x, y = x * scale + pos(item)[0], y * scale + pos(item)[1]
        item = node(item["parent"])
        if item["id"] != frame["id"]:
            assert item["transform"][0] == 1
    points = [(0, 0), (0, 17), (4, 13.4), (6.8, 19.6), (9.6, 18.4), (6.9, 12.3), (12.2, 12)]
    shape = add(
        frame,
        {
            "type": "vector",
            "name": "Pointer",
            "width": 12.2,
            "height": 19.6,
            "network": {
                "vertices": [{"x": a, "y": b, "radius": 0.0} for a, b in points],
                "segments": [
                    {"a": i, "b": (i + 1) % 7, "ta": [0, 0], "tb": [0, 0]} for i in range(7)
                ],
                "regions": [{"loops": [list(range(7))], "winding": "nonZero"}],
            },
        },
        x,
        y,
    )
    ink(shape, "Ink")
    ink(shape, "Rail", "stroke")
    shape["stroke"] = {"weight": 1.25, "align": "outside"}


def hide_button(card, size):
    """The approved Hide link preview button, as it looks under the pointer."""
    source = within(approved[f"Pointer over card · {size}"], "Hide link preview")
    return at(clone(card, source), card["width"] - 40, 4)


def ring(item, radius=8):
    r = box(item, "Focus ring", 0, 0, item["width"], item["height"], None, radius)
    r["fills"] = []
    return edge(r, "Focus", 2)


# ---------------------------------------------------------------- Viewer


def art_from(source, name, size="desktop"):
    """The artwork inside an approved card, without its crop."""
    crop = card_of(approved[f"{source} · {size}"], name)
    return next(it for it in kids(crop) if it["type"] == "frame")


ARTS = {
    "Harbour": lambda: art_from("Featured article", "Harbour"),
    "Fjord": lambda: art_from("Photos from last year", "Fjord"),
    "Northern lights": lambda: art_from("Photos from last year", "Northern lights"),
}
ARTICLE = ("A walk along the old wharf", "visitbergen.com/bryggen")
ALBUM = ("A weekend in Bergen", "photos.app.goo.gl/vQ8t…")
FERRY = ("Bergen to Flåm by boat", "skyss.no/boat")


def viewer(board, title, size, row, about, image, count="", note="", zoom=100, width=None):
    w, h = SIZES[size]
    f = clone(board, approved[f"Viewer · Night Shift.png · {size}"])
    at(f, 48 if size == "desktop" else 1544, 48 + 960 * row)
    f["name"] = f"{title} · {size}"
    frames[title, size] = f
    heading, address = about
    name, line = kids(f)[:2]
    caption(name, heading, "Ink")
    caption(line, "   ·   ".join(p for p in (count, address, note) if p), "Secondary")
    name["width"] = line["width"] = w - 24 - 254
    # Open link takes the place of Save.
    button = part(f, "Save")
    at(button, w - 24 - 80 - 8 - 118, 21).update(width=118, name="Open link")
    button.get("props", {}).update(Label="Open link ↗")
    words = kids(button)[0]
    words["width"] = 118
    caption(words, "Open link ↗", "Ink")
    remove(part(f, "Night Shift"))
    if not count:
        remove(part(f, "Previous"))
        remove(part(f, "Next"))
    # The approved image area: 158 px of side controls, 180 px above and below.
    area_w, area_h = w - 158, h - 180
    if image:
        fit = min(area_w / 480, area_h / 270)
        shown = width / 480 if width else fit
        iw, ih = 480 * shown, 270 * shown
        # A zoomed image scrolls inside the frame it had at Fit.
        frame = box(f, "Image", (w - iw) / 2, 90 + (area_h - ih) / 2, iw, ih, "Rail", 8)
        k = shown * zoom / 100
        at(clone(frame, ARTS[image]()), (iw - 480 * k) / 2, (ih - 270 * k) / 2, k)
    if zoom != 100:
        caption(kids(part(f, "Fit"))[0], f"{zoom}%", "Ink")
        part(f, "Fit").get("props", {}).update(Label=f"{zoom}%")
        part(f, "Fit")["name"] = f"{zoom}%"
    else:
        part(f, "−")["opacity"] = 0.6
    return f


def notice(f, size, *parts):
    """Loading and unavailable use the wording of the card."""
    w, h = SIZES[size]
    area_w, area_h = min(w - 158, (h - 180) * 16 / 9), 0
    area_h = area_w * 9 / 16
    b = box(f, "Image", (w - area_w) / 2, 90 + (h - 180 - area_h) / 2, area_w, area_h, "Canvas", 8)
    part(f, "+")["opacity"] = 0.6
    mid = area_h / 2
    if len(parts) == 1:
        txt(b, parts[0], 0, mid - 10, area_w, 6, "Muted", align="center")
        return b
    txt(b, parts[0], 0, mid - 54, area_w, 5, "Ink", align="center")
    txt(b, parts[1], 0, mid - 30, area_w, 6, align="center")
    retry = edge(box(b, "Try again", area_w / 2 - 52, mid + 6, 104, 36, "Raised", 8))
    txt(retry, "Try again", 0, 8, 104, 5, "Ink", align="center")
    return b


# ---------------------------------------------------------------- Frames

cards = section("→ Chat and voice · Link images in chat · #218", 2352, 48 + 960 * 8)
view = section("→ Chat and voice · Link image viewer · #218", 2352, 48 + 960 * 9)
gone = section("→ Chat and voice · Missing and restricted link images · #218", 2352, 48 + 960 * 6)

for size, (w, h) in SIZES.items():
    small = size == "compact"

    # One image, then the three places the pointer or keyboard can be.
    rest = scene(cards, "Featured article", "One image", size, 0)
    over = scene(cards, "Pointer over card", "Pointer over the image", size, 1)
    pic = card_of(over, "Harbour")
    pointer(over, pic, pic["width"] * 0.56, pic["height"] * 0.55)
    expand(pic)
    text = scene(cards, "Pointer over card", "Pointer over the text", size, 2)
    head = within(text, "A walk along the old wharf")
    head["style"]["decoration"] = "underline"
    pointer(text, head, 150, 15)
    focus = scene(cards, "Pointer over card", "Keyboard focus on the image", size, 3)
    focused = card_of(focus, "Harbour")
    expand(focused)
    ring(focused)

    # Several images from one link.
    album = scene(cards, "Photos from last year", "Several images", size, 4)
    surface = card_of(album, "Google Photos · Shared album")
    edge(surface, "Muted")
    hide_button(surface, size)
    cover = part(surface, "Album cover")
    third = part(cover, "Northern lights")
    expand(third)
    pointer(album, third, third["width"] * 0.42, third["height"] * 0.12)

    # Several links in one message.
    links = scene(cards, "Three links in one message", "Several links", size, 5)
    guide = card_of(links, "Compact · visitbergen.com")
    edge(guide, "Muted")
    hide_button(guide, size)
    remove(next(it for it in kids(guide) if it["name"] == "↗"))
    thumb = part(guide, "Harbour")
    expand(thumb, True)
    pointer(links, thumb, 64, 30)

    # A video plays and an invitation is reviewed, as today.
    film = scene(cards, "YouTube at 2:14", "Video keeps Play", size, 6)
    clip = card_of(film, "Video · YouTube")
    edge(clip, "Muted")
    hide_button(clip, size)
    play = within(clip, "Play")
    play["opacity"] = 1
    pointer(film, play, 30, 30)
    invite = scene(cards, "Sideband invitation", "Invitation keeps View invite", size, 7)

    # Viewer.
    one = viewer(view, "Viewer · One image", size, 0, ARTICLE, "Harbour")
    trio = [
        viewer(
            view,
            f"Viewer · Several images · {i + 1} of 3",
            size,
            i + 1,
            ALBUM,
            name,
            f"{i + 1} of 3",
            "26 photos in the album",
        )
        for i, name in enumerate(("Harbour", "Fjord", "Northern lights"))
    ]
    first = viewer(view, "Viewer · Several links · 1 of 2", size, 4, ARTICLE, "Harbour", "1 of 2")
    second = viewer(view, "Viewer · Several links · 2 of 2", size, 5, FERRY, "Fjord", "2 of 2")
    zoomed = viewer(view, "Viewer · Zoomed to 150%", size, 6, ARTICLE, "Harbour", zoom=150)
    keys = viewer(view, "Viewer · Keyboard focus", size, 7, ARTICLE, "Harbour")
    edge(part(keys, "Open link"), "Focus", 2)
    little = viewer(
        view, "Viewer · Small image", size, 8, ARTICLE, "Harbour", width=400 if small else 640
    )

    # Missing, failed, restricted and removed.
    wait = viewer(gone, "Viewer · Loading image", size, 0, FERRY, None, "2 of 2")
    loading = notice(wait, size, "Loading image…")
    failed = viewer(gone, "Viewer · Image unavailable", size, 1, FERRY, None, "2 of 2")
    lost = notice(failed, size, "Image unavailable", "The link still works.")
    broken = scene(gone, "Image unavailable", "Image unavailable in chat", size, 2)
    private = scene(gone, "Restricted post", "No image to open", size, 3)
    deleted = scene(gone, "Featured article", "Message deleted while open", size, 4)
    message = node(card_of(deleted, "Article · visitbergen.com")["parent"])
    before = message["height"]
    for piece in kids(message)[3:]:
        remove(piece)
    words = txt(message, "Message deleted", pos(kids(message)[1])[0], 24, 300, 7, "Muted")
    words["style"]["font_style"] = "Italic"
    message["height"] = 46
    # The history is anchored to the newest message.
    rows = kids(node(message["parent"]))
    for row in rows[: rows.index(message) + 1]:
        row["transform"][5] += before - 46
    edge(part(part(deleted, "Conversation"), "Composer"), "Focus", 2)
    off = scene(gone, "Previews off", "Previews off", size, 5)

    # Walk through it. Closing returns to the image that was opened.
    def close(frame, target):
        link(part(frame, "Close"), target)
        link(frame, target, "Escape")

    link(card_of(rest, "Harbour"), one)
    link(pic, one)
    link(focused, one)
    link(focus, one, "Enter")
    link(rest, focus, "Tab")
    for frame in (one, zoomed, keys, little):
        close(frame, focus)
    link(part(one, "+"), zoomed)
    link(one, keys, "Tab")
    link(keys, one, "Tab")
    for name in ("−", "150%"):
        link(part(zoomed, name), one)
    for tile, frame in zip(("Harbour", "Fjord", "Northern lights"), trio):
        link(part(cover, tile), frame)
    for group, back in ((trio, album), ([first, second], links)):
        for i, frame in enumerate(group):
            close(frame, back)
            for name, key, step in (("Previous", "ArrowLeft", -1), ("Next", "ArrowRight", 1)):
                target = group[(i + step) % len(group)]
                link(part(frame, name), target)
                link(frame, target, key)
    link(thumb, first)
    link(part(card_of(links, "Compact · skyss.no"), "Fjord"), second)
    for frame in (wait, failed):
        close(frame, links)
        for name, key in (("Previous", "ArrowLeft"), ("Next", "ArrowRight")):
            link(part(frame, name), first)
            link(frame, first, key)
    link(loading, second)
    link(part(lost, "Try again"), wait)

# ---------------------------------------------------------------- Boards


def board(title, kicker, heading, intro=""):
    s = section(title, 1520, 980)
    b = box(s, heading, 40, 40, 1440, 900, "Canvas")
    txt(b, kicker, 52, 40, 1000, 7, "Mint")
    txt(b, heading, 52, 76, 1300, 1, "Ink")
    if intro:
        txt(b, intro, 52, 126, 1300, 4)
    return b


def see(b, x, y, target):
    if target:
        link(txt(b, "See frame ↗", x + 479, y + 19, 149, 5, "Mint", align="right"), frames[target, "desktop"])


plan = board(
    "→ Interaction plan · Link images in the viewer · #218",
    "INTERACTION PLAN     /     LINK IMAGES",
    "Open a link’s image in the viewer",
)
rules = [
    (
        "Three actions, three marks",
        "The image opens the viewer and shows an expand mark on hover and focus. Play starts a video. The rest of the card opens the shared link, marked ↗. View invite is unchanged.",
        "Pointer over the image",
    ),
    (
        "Open at the chosen image",
        "Show the card’s copy at once, then replace it with a sharper one in the same place. If the sharper one fails, keep the card’s copy. Fit never enlarges a small image.",
        "Viewer · Small image",
    ),
    (
        "Browse the message",
        "Previous, Next and the arrow keys run through the message’s link images in card order, and wrap. The title, address and Open link follow the image. Skip videos, maps and hidden cards.",
        "Viewer · Several links · 1 of 2",
    ),
    (
        "Zoom",
        "As for attached pictures: Fit to 400% in steps of 50 with the buttons or + and −. The middle button returns to Fit. Scroll to move around. Another image starts at Fit.",
        "Viewer · Zoomed to 150%",
    ),
    (
        "Keyboard",
        "Tab visits the link, each image, Play, then Hide. Enter or Space opens. In the viewer, focus starts on Close and stays inside. Screen readers hear “Enlarge image 2 of 3, A weekend in Bergen”.",
        "Keyboard focus on the image",
    ),
    (
        "Return to the same place",
        "Close or Escape leaves chat scrolled where it was. Focus returns to the image that was opened, even after browsing to another. New messages do not move the reader.",
        "Keyboard focus on the image",
    ),
    (
        "Missing and removed",
        "A failed image keeps its place in the count and offers Try again. In chat, only a loaded image can be opened. If the message, link or access goes away, close the viewer and focus the composer.",
        "Viewer · Image unavailable",
    ),
    (
        "Images come from Sideband",
        "The reader’s device asks only the Sideband server, never the publisher, until they choose Open link or Play. With previews off there are no cards, no viewer and no requests.",
        "Previews off",
    ),
]
for i, (title, body, target) in enumerate(rules):
    x, y = 52 + 680 * (i % 2), 162 + 178 * (i // 2)
    box(plan, "Divider", x, y, 630, 1, "Edge")
    txt(plan, title, x, y + 16, 480, 3, "Ink")
    see(plan, x, y, target)
    txt(plan, body, x, y + 54, 620, 4, lines=4)

sizes = board(
    "→ Interaction plan · Link image sizes · #218",
    "INTERACTION PLAN     /     LINK IMAGE SIZES",
    "What size the viewer needs",
    "Only the Sideband server fetches images. Today it returns at most 640 × 480 as JPEG, made for cards.",
)
columns = ((52, 300), (372, 240), (632, 300), (952, 430))
rows = (
    ("Window", "Image area", "Pixels on a 2× display", "With today’s 640 × 480"),
    ("Compact · 760 × 600", "602 × 420", "1204 × 840", "Fills the area at 1×. Soft at 2×."),
    ("Desktop · 1440 × 900", "1282 × 720", "2564 × 1440", "Half the width, at its own size."),
    ("Full HD · 1920 × 1080", "1762 × 900", "3524 × 1800", "About a third of the width."),
)
for r, row in enumerate(rows):
    y = 196 + 56 * r
    for (x, w), words in zip(columns, row):
        txt(sizes, words, x, y, w, 5 if not r else 4, "Muted" if not r else "Ink" if x == 52 else "Secondary")
    box(sizes, "Divider", 52, y + 39, 1330, 1, "Edge")
notes = (
    (
        "Proposed: a second, larger copy for the viewer",
        "At most 1600 × 1200, never enlarged, asked for only when an image is opened. That fills the desktop image area at 1×, and compact at 2×. Cards keep their own smaller copy.",
    ),
    (
        "What the server has to allow",
        "A larger byte limit for this copy, about 1 MB as an estimate. Today’s limit is 256 KB. Keep the same permission checks. #216 decides how large a publisher’s original may be.",
    ),
    (
        "If only one size is possible",
        "The design still works. The image shows at its own size in the middle, as in Viewer · Small image, and zoom enlarges it. It is then a closer look, not a sharper one.",
    ),
    (
        "Transparent images",
        "Use the backing that #216 chooses for cards in the viewer too, so an image looks the same in both places. These frames use opaque images only.",
    ),
)
for i, (title, body) in enumerate(notes):
    x, y = 52 + 680 * (i % 2), 470 + 190 * (i // 2)
    txt(sizes, title, x, y, 620, 3, "Ink")
    txt(sizes, body, x, y + 38, 620, 4, lines=4)

ask = board(
    "Questions for review · #218",
    "DESIGN REVIEW     /     #218",
    "Seven choices to confirm",
)
txt(ask, "The frames show the first answer. The grey line is the alternative.", 732, 88, 630, 4)
questions = [
    (
        "1. What does clicking the image do?",
        "Opens the viewer. The title and the rest of the card still open the link. Today the image opens the link too, so that habit changes.",
        "Instead: keep the image as a link and add a separate expand button.",
        "Pointer over the image",
    ),
    (
        "2. How far do Previous and Next go?",
        "Through all link images in the message, because most links have one image. Attached pictures keep their own viewer, with Save.",
        "Instead: stay within one link.",
        "Viewer · Several links · 1 of 2",
    ),
    (
        "3. Which images open?",
        "All except videos and maps, where the image already means Play or Open in Maps. Small rows, covers and posters open too.",
        "Instead: only the large image on a featured card.",
        "Several links",
    ),
    (
        "4. Should the viewer offer Save?",
        "No. Sideband only has a reduced copy, and Save would suggest the original. Open link takes its place.",
        "Instead: save the reduced copy, with its size on the button.",
        "Viewer · One image",
    ),
    (
        "5. What size should the viewer get?",
        "A second copy of up to 1600 × 1200, asked for only when an image is opened. This needs server work alongside #216.",
        "Instead: reuse the card’s copy and show it at its own size.",
        "Viewer · Small image",
    ),
    (
        "6. What if the message goes away while open?",
        "Close the viewer and show chat as it is now. A member’s larger profile picture already works this way.",
        "Instead: stay open and say the image is no longer available.",
        "Message deleted while open",
    ),
    (
        "7. What does the image marked +23 open?",
        "The third image, like the others. The viewer says 26 photos in the album, next to Open link.",
        "Instead: open the album in the browser.",
        "Several images",
    ),
    (
        "Not changed",
        "Play and its fallback, Open in Maps, View invite, Hide and Show link preview, Try again, and the Privacy switch.",
        "",
        "Video keeps Play",
    ),
]
for i, (title, body, other, target) in enumerate(questions):
    x, y = 52 + 680 * (i % 2), 162 + 178 * (i // 2)
    box(ask, "Divider", x, y, 630, 1, "Edge")
    txt(ask, title, x, y + 16, 480, 3, "Ink")
    see(ask, x, y, target)
    txt(ask, body, x, y + 50, 620, 4, "Ink", lines=3)
    if other:
        txt(ask, other, x, y + 128, 620, 6, "Muted")

# The questions come first, so the review starts there.
order = [sections[-1], *sections[:-1]]
page["children"] = [s["id"] for s in order]
y = 0
for s in order:
    at(s, 0, y)
    y += s["height"] + 150

page["flows"] = [
    {"name": name, "start": frames[title, size]["id"], "description": f"{title} · {size}"}
    for name, title, size in (
        ("Open one image", "One image", "desktop"),
        ("Browse an album", "Several images", "desktop"),
        ("Browse three links", "Several links", "desktop"),
        ("Image unavailable", "Viewer · Image unavailable", "desktop"),
        ("Open one image · compact", "One image", "compact"),
        ("Browse an album · compact", "Several images", "compact"),
        ("Browse three links · compact", "Several links", "compact"),
    )
]
save()
print("Built", page["name"], page["id"])
for s in order:
    print(s["name"], s["id"])
    for f in kids(s):
        print("  ", f["id"], f["name"])
