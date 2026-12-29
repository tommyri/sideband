"""Draft the Apps page in server administration, on its own page. Run with python3 -B.

The window comes from the approved Webhooks frames (#89) and the roles from #208.
People, servers and apps are samples.
"""

from voice_figcraft import box, clone, ink, kids, label, link, new_page, node, nodes, part, save, walk

page = new_page("Drafts · Apps page (#87)")
sections, frames, actions = [], {}, []
DESKTOP, COMPACT, ROLES, CHAT = 708138, 708721, 534197, 688729
# Krillion's approved picture, for a wide and a small room (#246).
DEEP, SHALLOW = 687264, 689312
KRILLION, CHECK, CROSS, CHEVRON = 688796, 260692, 708152, 708188


def at(item, x, y, scale=1):
    item["transform"] = [scale, 0, 0, scale, x, y]
    return item


def edge(item, token="Edge"):
    ink(item, token, "stroke")
    item["stroke"] = {"weight": 1, "align": "inside"}
    return item


def txt(p, t, x, y, w, style=6, color="Secondary", align="left", lines=1):
    return label(p, t, x, y, w, style, color, lines, align)


def go(src, target, key=None):
    actions.append((src, target, key))
    return src


def drop(parent, child):
    parent["children"].remove(child["id"])
    for item in list(walk(child)):
        del nodes[str(item["id"])]


def rename(item, title):
    item["name"] = title
    for text in kids(item):
        if text["type"] == "text":
            text["name"] = text["characters"] = title


def button(p, title, x, y, w, primary=False, target=None):
    b = box(p, title, x, y, w, 36, "Coral" if primary else "Raised", 8)
    if not primary:
        edge(b)
    txt(b, title, 0, 8, w, 5, "On coral" if primary else "Ink", "center")
    return go(b, target) if target else b


def icon(p, src, x, y, size):
    return at(clone(p, node(src)), x, y, size / node(src)["width"])


def section(title, w, h):
    s = clone(page, node(8816), True)
    s.update(name="→ " + title + " · #87", width=w, height=h)
    sections.append(s)
    return s


def window(s, key, title, x, y, k=""):
    """The administration window with Apps chosen and an empty editor."""
    f = frames[key] = clone(s, node(COMPACT if k else DESKTOP))
    f["name"] = title
    at(f, x, y)
    w = part(f, "Night Shift administration")
    if k:
        rename(part(w, "Webhooks"), "Apps")
    else:
        rename(part(w, "Webhooks"), "Apps")
        below = clone(w, part(w, "Storage"))
        rename(below, "Webhooks")
        at(below, 16, 620)
        at(part(w, "Audit log"), 16, 662)
    e = part(w, "Editor")
    for child in kids(e):
        drop(e, child)
    return e


# Parts ------------------------------------------------------------------------------


def choice(p, title, options, chosen, x, y, w, targets=()):
    b = edge(box(p, title, x, y, w, 40, "Rail", 8))
    step = (w - 6) / len(options)
    for i, name in enumerate(options):
        c = box(b, name, 3 + i * step, 3, step, 34, "Raised" if name == chosen else None, 6)
        txt(c, name, 0, 7, step, 5, "Ink" if name == chosen else "Secondary", "center")
        if i < len(targets) and targets[i]:
            go(c, targets[i])


def picker(p, title, value, x, y, w):
    b = edge(box(p, title, x, y, w, 40, "Panel", 8))
    txt(b, value, 12, 10, w - 48, 5, "Ink")
    at(clone(b, node(CHEVRON)), w - 32, 10)


def tick(p, name, on, x, y, w):
    b = box(p, name, x, y, w, 36, "Voice tint" if on else "Raised", 8)
    c = box(b, "Ticked" if on else "Not ticked", 10, 9, 18, 18, "Mint" if on else "Canvas", 4)
    if on:
        mark = icon(c, CHECK, 2, 2, 14)
        for line in walk(mark):
            if line.get("strokes"):
                ink(line, "On coral", "stroke")
                line["stroke"]["weight"] = 3
    else:
        edge(c, "Secondary")
    txt(b, name, 38, 8, w - 44, 5, "Ink")


def back(e, title, target):
    b = box(e, "Back to " + title, 28, 14, 130, 24, None)
    txt(b, "‹  " + title, 0, 2, 130, 5, "Mint")
    go(b, target)


def heading(e, title, sub, w, target, to="Apps"):
    back(e, to, target)
    icon(e, KRILLION, 28, 46, 44)
    txt(e, title, 84, 43, 400, 2, "Ink")
    txt(e, sub, 84, 73, 400, 6)


FRIENDS = {"Mina": ("Robin", "Avatar sage"), "Owen": ("Kim", "Avatar lilac"), "Jules": ("Sam", "Avatar clay")}


def pretend(p, src, x, y, scale, bare=False):
    """The app's own picture, with friends that nobody can mistake for members."""
    view = at(clone(p, node(src)), x, y, scale)
    view["name"] = "Krillion with pretend friends"
    initial = part(view, "Noah")
    for name, (other, token) in FRIENDS.items():
        old = part(view, name)
        face = ink(clone(view, initial), token)
        face.update(name=other, opacity=1)
        t = old["transform"]
        at(face, t[4], t[5], old["width"] * t[0] / face["width"])
        letter = kids(face)[0]
        letter["name"] = letter["characters"] = other[0]
        ink(letter, "Canvas")
        view["children"].remove(face["id"])
        view["children"].insert(view["children"].index(old["id"]), face["id"])
        drop(view, old)
        plate = part(view, name + " · label")
        plate["name"] = other + " · label"
        text = part(plate, name)
        text["name"] = text["characters"] = other
    letter = kids(initial)[0]
    letter["name"] = letter["characters"] = initial["name"] = "M"
    plate = part(view, "Noah · label")
    plate["name"] = "Max · label"
    text = part(plate, "Noah")
    text["name"] = text["characters"] = "Max"
    if bare:
        for name in ("Dive heading", "Depth and Catch", "Open Krillion", "Key"):
            drop(view, part(view, name))
    return view


CAN = (
    ("Post in one channel", "When everyone’s in or the round closes."),
    ("Keep answers sealed", "Nobody reads them early, not even admins."),
)
CANNOT = (
    ("Read chat, voice or files", "It only gets what members add in it, and their names."),
    ("Use the internet", "It can’t send anything out of Sideband."),
)


def abilities(e, y, w):
    half = (w - 56 - 24) / 2
    for col, (title, rows, mark, token) in enumerate(
        (("It can", CAN, CHECK, "Mint"), ("It can’t", CANNOT, CROSS, "Secondary"))
    ):
        x = 28 + col * (half + 24)
        txt(e, title, x, y, half, 5, "Ink")
        top = y + 28
        for name, more in rows:
            m = icon(e, mark, x, top + 1, 18)
            for line in walk(m):
                if line.get("strokes"):
                    ink(line, token, "stroke")
            txt(e, name, x + 30, top, half - 30, 5, "Ink")
            txt(e, more, x + 30, top + 20, half - 30, 6, lines=1 if w > 720 else 2)
            top += 54 if w > 720 else 64
    return y + 28 + (108 if w > 720 else 128)


def tall(e, x, y, w):
    """The same two lists below each other, next to the picture."""
    for title, rows, mark, token in (("It can", CAN, CHECK, "Mint"), ("It can’t", CANNOT, CROSS, "Secondary")):
        txt(e, title, x, y, w, 5, "Ink")
        y += 28
        for name, more in rows:
            m = icon(e, mark, x, y + 1, 18)
            for line in walk(m):
                if line.get("strokes"):
                    ink(line, token, "stroke")
            txt(e, name, x + 30, y, w - 30, 5, "Ink")
            txt(e, more, x + 30, y + 20, w - 30, 6)
            y += 52
        y += 10


def access(e, y, w, roles, targets=()):
    half = (w - 56 - 24) / 2
    right = 28 + half + 24
    txt(e, "Who can use it", 28, y, half, 5, "Ink")
    choice(e, "Who can use it", ("Everyone", "Certain roles"), "Certain roles" if roles else "Everyone", 28, y + 26, half, targets)
    txt(e, "Where it posts", right, y, half, 5, "Ink")
    picker(e, "Where it posts", "#general", right, y + 26, half)
    if roles:
        for i, (name, on) in enumerate((("Admin", False), ("Mod", True), ("Game night", True))):
            step = (half - 16) / 3 if w > 720 else (half - 8) / 2
            if w > 720:
                # Three roles share a line, and a longer list wraps.
                tick(e, name, on, 28 + (0, 104, 196)[i], y + 78, (96, 84, 132)[i])
            else:
                tick(e, name, on, 28 + (i % 2) * (step + 8), y + 78 + (i // 2) * 44, step)
        return y + 114 if w > 720 else y + 158
    return y + 66


def rule(e, y, w):
    box(e, "Divider", 28, y, w - 56, 1, "Edge")


def footer(e, note, w, h, buttons):
    rule(e, h - 64, w)
    x = w - 28
    for name, width, primary, target in reversed(buttons):
        x -= width
        button(e, name, x, h - 50, width, primary, target)
        x -= 8
    txt(e, note, 28, h - 42, x - 36, 6)


def notice(e, y, w, title, body, bad=False, does=()):
    b = box(e, title, 28, y, w - 56, 64, "Rose tint" if bad else "Voice tint", 8)
    room = w - 56 - 32 - sum(d[1] + 8 for d in does)
    txt(b, title, 16, 11, room, 5, "Ink")
    txt(b, body, 16, 32, room, 6)
    x = w - 56 - 16
    for name, width, target in reversed(does):
        x -= width
        button(b, name, x, 14, width, False, target)
        x -= 8


# Screens ----------------------------------------------------------------------------


def title(e, w, k, install=True):
    txt(e, "Apps", 28, 22, 400, 2, "Ink")
    txt(e, "Each app gets a room of its own, below the channels.", 28, 62, 460, 6)
    if install:
        button(e, "Install from a file", w - 28 - 164, 26, 164, True, "review" + k)


def empty(e, w, h, k, wrong=False):
    title(e, w, k, False)
    y = 104
    if wrong:
        notice(e, y, w, "Krillion wasn’t installed", "This file was changed after its author signed it. Ask for a new copy.", True)
        y += 80
    drop_here(e, w, h, k, y, "No apps yet")


def drop_here(e, w, h, k, y, words):
    b = edge(box(e, "Drop an app file here", 28, y, w - 56, min(300, h - y - 28), "Panel", 12))
    mid = b["height"] / 2
    txt(b, words, 0, mid - 74, w - 56, 3, "Ink", "center")
    txt(b, "Drop an app file here, or choose one from your computer.", 0, mid - 38, w - 56, 6, align="center")
    txt(b, "You’ll see what it asks for before anything is installed.", 0, mid - 16, w - 56, 6, align="center")
    button(b, "Choose a file", (w - 56 - 144) / 2, mid + 26, 144, True, "review" + k)


def review(e, w, h, k, roles=False):
    heading(e, "Install Krillion", "Version 1.0   ·   By Mina", w, "empty" + k)
    if k:
        rule(e, 110, w)
        y = abilities(e, 126, w) + 8
        button(e, "Try it first", w - 28 - 120, 50, 120, False, "try" + k)
    else:
        frame = edge(box(e, "Krillion’s own picture", 28, 110, 336, 340, "Rail", 12))
        pretend(frame, DEEP, 0, -38, 336 / 732, True)
        button(frame, "Try it first", 14, 340 - 50, 124, False, "try")
        tall(e, 392, 114, 380)
        y = 470
    rule(e, y, w)
    access(e, y + 14, w, roles, ("review" + k, "roles" if not k else None))
    footer(
        e,
        "Only install apps from people you trust.",
        w,
        h,
        (("Cancel", 88, False, "empty" + k), ("Install Krillion", 144, True, "list" + k)),
    )


def trying(e, w, h, k):
    back(e, "Install Krillion", "review" + k)
    txt(e, "Trying Krillion", 28, 38, 400, 2, "Ink")
    txt(e, "These friends are pretend. Nothing is saved, and only you see it.", 28, 72, w - 210, 6)
    button(e, "Install Krillion", w - 28 - 144, 44, 144, True, "list" + k)
    stage = box(e, "Krillion", 0, 108, w, h - 108, "Rail")
    view = pretend(stage, SHALLOW, 0, 0, w / 760)
    drop(view, part(view, "Open Krillion"))
    box(e, "Divider", 0, 107, w, 1, "Edge")


def card(e, y, w, k, day=False):
    c = edge(box(e, "Krillion", 28, y, w - 56, 148, "Panel", 12))
    art = box(c, "Krillion’s picture", 1, 1, 188 if w > 720 else 148, 146, "Rail", 11)
    pretend(art, DEEP, -92 if w > 720 else -112, -25, 0.52, True)
    x = art["width"] + 21
    icon(c, KRILLION, x, 20, 32)
    txt(c, "Krillion", x + 44, 17, 220, 3, "Ink")
    txt(c, "4 of 5 dived today" if day else "Nobody has dived yet", x + 44, 43, 240, 6, "Mint")
    txt(c, "Everyone can use it   ·   Posts in #general", x, 82, 330, 6)
    txt(c, "Version 1.0 by Mina   ·   Added by you", x, 106, 330, 7, "Muted")
    right = w - 56 - 20
    button(c, "Open", right - 88, 20, 88)
    button(c, "Manage", right - 88, 92, 88, False, "app" + k)


def listing(e, w, k, new=False):
    title(e, w, k)
    y = 104
    if new:
        notice(
            e,
            y,
            w,
            "Krillion is installed",
            "Everyone can find it below the channels.",
            does=(("Tell #general", 128, "tell" if not k else None),),
        )
        y += 80
    card(e, y, w, k, not new)


def removed(e, w, h, k):
    title(e, w, k, False)
    row = edge(box(e, "Krillion is removed", 28, 104, w - 56, 72, "Panel", 12))
    icon(row, KRILLION, 16, 18, 36)["opacity"] = 0.5
    txt(row, "Krillion is removed", 66, 15, 300, 5, "Ink")
    txt(row, "Deleted for good on 5 January." if k else "Everything in it is deleted for good on 5 January.", 66, 36, 330, 6)
    right = w - 56 - 16
    button(row, "Bring it back", right - 124, 18, 124, False, "week" if not k else "list-c")
    button(row, "Delete now", right - 124 - 8 - 112, 18, 112)
    drop_here(e, w, h, k, 192, "No other apps")


def app(e, w, h, k, edited=False):
    heading(e, "Krillion", "Version 1.0 by Mina   ·   Added by you on 29 December", w, "list" + k)
    button(e, "Open Krillion", w - 28 - 132, 50, 132)
    rule(e, 110, w)
    y = access(e, 126, w, edited, ("app" + k, "edited" if not k else None))
    if edited:
        txt(e, "Krillion disappears for everyone else. What they’ve added stays.", 28, y + 10, w - 56, 6, "Mint")
        y += 34
    y += 18
    rule(e, y, w)
    y = abilities(e, y + 16, w)
    if edited:
        footer(e, "Not saved yet", w, h, (("Cancel", 88, False, "app"), ("Save changes", 132, True, "app")))
    else:
        note = "An update keeps everything members have added." if w > 720 else ""
        footer(
            e,
            note,
            w,
            h,
            (("Update from a file", 160, False, "update" if not k else None), ("Remove", 96, False, "remove" + k)),
        )


def update(e, w, h):
    heading(e, "Update Krillion", "From version 1.0 to 1.1   ·   By Mina, as before", w, "app", "Krillion")
    rule(e, 110, w)
    notice(e, 126, w, "It asks for nothing new", "Everything members have added stays, and so do your choices here.")
    y = abilities(e, 210, w)
    footer(e, "Open rooms change to the new version.", w, h, (("Cancel", 88, False, "app"), ("Update Krillion", 144, True, "app")))


def remove(f, k):
    w, h = f["width"], f["height"]
    shade = box(f, "Shade", 0, 0, w, h, "Rail")
    shade["opacity"] = 0.72
    d = edge(box(f, "Remove Krillion?", (w - 460) / 2, (h - 232) / 2, 460, 232, "Panel", 14))
    txt(d, "Remove Krillion?", 24, 22, 412, 3, "Ink")
    txt(d, "Its room disappears for everyone now. You can bring it back with everything in it for 7 days.", 24, 58, 412, 4, lines=2)
    txt(d, "After that it’s deleted for good. Its posts in #general stay.", 24, 118, 412, 6)
    box(d, "Divider", 0, 163, 460, 1, "Edge")
    button(d, "Keep Krillion", 460 - 24 - 152 - 8 - 128, 180, 128, False, "app" + k)
    button(d, "Remove Krillion", 460 - 24 - 152, 180, 152, True, "removed" + k)


# Pages ------------------------------------------------------------------------------

desk = section("Server administration · Apps page", 48 + 1488 * 5, 48 + 948 * 3)
spots = [(48 + 1488 * i, 48 + 948 * j) for j in range(3) for i in range(5)]
W, H = 800, 684
empty(window(desk, "empty", "No apps yet · desktop", *spots[0]), W, H, "")
review(window(desk, "review", "Before installing · desktop", *spots[1]), W, H, "")
review(window(desk, "roles", "Before installing, for certain roles · desktop", *spots[2]), W, H, "", True)
trying(window(desk, "try", "Trying it first · desktop", *spots[3]), W, H, "")
listing(window(desk, "list", "Krillion is installed · desktop", *spots[4]), W, "", True)
f = frames["tell"] = clone(desk, node(CHAT))
f["name"] = "Telling #general · desktop"
at(f, *spots[5])
# It was installed a moment ago, so it has no recap and no dives yet.
line = next(n for n in walk(f) if n["name"] == "Krillion · today")
for child in kids(line):
    drop(line, child)
txt(line, "Nobody has dived yet", 24, 5, 190, 6)
talk = part(part(f, "Conversation"), "#general · Messages")
for child in kids(talk):
    if child["transform"][5] > 305:
        drop(talk, child)
    else:
        child["transform"][5] += 440
for n in walk(talk):
    if n.get("characters") == "Just got my dive in. Round six!":
        n["characters"] = n["name"] = "Count me in!"
field = next(n for n in walk(f) if n["name"] == "Composer")
for text in kids(field):
    if text["type"] == "text":
        drop(field, text)
txt(field, "Krillion is here! You’ll find it below the channels.", 48, 14, field["width"] - 180, 4, "Ink")
listing(window(desk, "week", "The list on an ordinary day · desktop", *spots[6]), W, "")
app(window(desk, "app", "Krillion’s settings · desktop", *spots[7]), W, H, "")
app(window(desk, "edited", "A change not saved yet · desktop", *spots[8]), W, H, "", True)
update(window(desk, "update", "Before updating · desktop", *spots[9]), W, H)
app(window(desk, "remove", "Before removing · desktop", *spots[10]), W, H, "")
remove(frames["remove"], "")
removed(window(desk, "removed", "Removed, and still possible to bring back · desktop", *spots[11]), W, H, "")
empty(window(desk, "wrong", "A file that can’t be installed · desktop", *spots[12]), W, H, "", True)
f = frames["permission"] = clone(desk, node(ROLES))
f["name"] = "Manage apps as a permission · desktop"
at(f, *spots[13])
menu = next(n for n in walk(f) if {"Storage", "Audit log"} <= {c["name"] for c in kids(n)})
storage, hooks, audit = (part(menu, name) for name in ("Storage", "Webhooks", "Audit log"))
step = hooks["transform"][5] - storage["transform"][5]
apps = clone(menu, storage)
rename(apps, "Apps")
if apps["type"] == "text":
    apps["characters"] = "Apps"
at(apps, *hooks["transform"][4:])
for item in (hooks, audit):
    item["transform"][5] += step
for item in walk(f):
    if item.get("characters") == "Manage messages":
        item["name"] = item["characters"] = "Manage apps"
    elif item.get("characters") == "Delete and pin messages. Skip slow mode.":
        item["name"] = item["characters"] = "Install, set up, update and remove apps."
    elif item["name"] == "Manage messages":
        item["name"] = "Manage apps"

small = section("Server administration · Apps page on compact screens", 48 + 808 * 7, 696)
spots = [(48 + 808 * i, 48) for i in range(7)]
W, H = 712, 480
empty(window(small, "empty-c", "No apps yet · compact", *spots[0], "-c"), W, H, "-c")
review(window(small, "review-c", "Before installing · compact", *spots[1], "-c"), W, H, "-c")
trying(window(small, "try-c", "Trying it first · compact", *spots[2], "-c"), W, H, "-c")
listing(window(small, "list-c", "Krillion is installed · compact", *spots[3], "-c"), W, "-c", True)
app(window(small, "app-c", "Krillion’s settings · compact", *spots[4], "-c"), W, H, "-c")
app(window(small, "remove-c", "Before removing · compact", *spots[5], "-c"), W, H, "-c")
remove(frames["remove-c"], "-c")
removed(window(small, "removed-c", "Removed, and still possible to bring back · compact", *spots[6], "-c"), W, H, "-c")

plans = section("Interaction plan · Apps page", 1536, 936)
plan = frames["plan"] = box(plans, "Installing and managing apps", 48, 48, 1440, 840, "Canvas")
txt(plan, "INTERACTION PLAN     /     APPS PAGE     /     DRAFT", 52, 40, 840, 7, "Mint")
txt(plan, "Installing and managing apps", 52, 80, 940, 1, "Ink")
for i, (name, body, key) in enumerate(
    (
        (
            "See it before you trust it",
            "The picture comes from the app’s file. Nothing in the file runs until you press Try it first. Then it runs with pretend friends, in the same closed space as every app.",
            "try",
        ),
        (
            "Sideband writes the list",
            "What it can and can’t do comes from the app’s own rules, so an author can’t word it kindly. Everyone and the first text channel are chosen, so installing can be one press.",
            "review",
        ),
        (
            "The list is alive",
            "Each app shows its picture and the same line as below the channels. It never shows who did what, or anything sealed. Tell #general writes a message, and you send it.",
            "week",
        ),
        (
            "Removing can be undone",
            "The app is gone for everyone at once, and kept for 7 days. Bring it back returns it with everything in it. Delete now asks first. Rounds that would have closed meanwhile close then.",
            "removed",
        ),
        (
            "Updates and files that can’t be used",
            "An update keeps the data. If it asks for more, that comes first, marked New. A file that is changed, too new or signed by someone else says what to do, and nothing changes.",
            "update",
        ),
        (
            "Who sees the page",
            "Only members with Manage apps, and each step is in the audit log. With certain roles, you can manage an app without opening it. Two people at once, and offline, work as in other settings.",
            "permission",
        ),
    )
):
    x, y = 52 + 680 * (i % 2), 162 + 150 * (i // 2)
    box(plan, "Divider", x, y, 630, 1, "Edge")
    txt(plan, name, x, y + 16, 480, 3, "Ink")
    go(txt(plan, "See scene ↗", x + 479, y + 19, 149, 5, "Mint", "right"), key)
    txt(plan, body, x, y + 50, 620, 4, "Secondary", lines=3)
box(plan, "Divider", 52, 624, 1310, 1, "Edge")
txt(plan, "To decide", 52, 642, 480, 3, "Ink")
for i, question in enumerate(
    (
        "How long can a removal be undone? Drawn: 7 days. Posts in channels stay.",
        "Can anyone with Manage apps change every app? Drawn: yes.",
        "Updating from a file now, not later? Drawn: yes, or a fix costs you the data.",
    )
):
    x, y = 52 + 680 * (i % 2), 684 + 34 * (i // 2)
    txt(plan, "?", x, y, 20, 4, "Coral")
    txt(plan, question, x + 24, y, 630, 4, "Ink")
txt(plan, "Later: pause, go back a version, settings an author adds, internet access, and a Browse tab for the store.", 52, 772, 1310, 6)

y = 0
for s in sections:
    at(s, 0, y)
    y += s["height"] + 150
for src, target, key in actions:
    link(src, frames[target], key)
for chain in (
    ("empty", "review", "roles", "try", "list", "tell", "week", "app", "edited", "update", "remove", "removed", "wrong", "permission"),
    ("empty-c", "review-c", "try-c", "list-c", "app-c", "remove-c", "removed-c"),
):
    for a, b in zip(chain, chain[1:]):
        link(frames[a], frames[b], "ArrowRight")
        link(frames[b], frames[a], "ArrowLeft")
for name, key in (("Apps page", "empty"), ("Apps page · compact", "empty-c")):
    page["flows"].append({"name": name, "start": frames[key]["id"], "description": frames[key]["name"]})
for key, f in frames.items():
    print(f["id"], key)
save()
