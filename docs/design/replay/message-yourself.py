"""Build the "Drafts · Message yourself" page in the Sideband workspace.

Run: python3 docs/design/replay/message-yourself.py

Copies approved frames from Inbox · #209 and Live voice volume · #193 and
changes only what a conversation with yourself needs. Running it again
rebuilds the page.
"""

from voice_figcraft import (
    caption,
    clone,
    doc,
    kids,
    label,
    link,
    new_page,
    node,
    nodes,
    part,
    save,
)

ME = "Alex (you)"
PRIVATE = "Only you can open this conversation on Night Shift."
NOTES = ["Bring the spare shoes on Saturday.", "Ask Owen about the van."]

# Approved frames: (desktop, compact).
PICKER = (490226, 490611)
CHAT = (491094, 491493)
MENU = (538494, 543674)
for ids, name in (
    (PICKER, "Inbox · New message"),
    (CHAT, "Inbox · Mina"),
    (MENU, "Volume · Mina at 100%"),
):
    for key, size in zip(ids, ("desktop", "compact")):
        assert node(key)["name"] == f"{name} · {size}", key

page = new_page("Drafts · Message yourself")


def section(title, x, y, w, h):
    it = clone(page, node(486797), True)
    it.update(name=title, transform=[1, 0, 0, 1, x, y], width=w, height=h)
    return it


def frame(parent, source, title, x, y):
    it = clone(parent, node(source))
    it.update(name=title, transform=[1, 0, 0, 1, x, y])
    return it


def move(item, x=None, y=None):
    t = item["transform"]
    t[4], t[5] = t[4] if x is None else x, t[5] if y is None else y


def say(item, title):
    item.update(name=title, characters=title)


def remove(parent, item):
    parent["children"].remove(item["id"])
    for child in kids(item):
        remove(item, child)
    del nodes[str(item["id"])]


def swap_avatar(parent, old, me):
    """Put Alex's avatar where `old` is, at the same size."""
    current = part(parent, old)
    spot = current["transform"][:]
    at = parent["children"].index(current["id"])
    remove(parent, current)
    fresh = clone(parent, me)
    fresh["transform"] = spot
    parent["children"].remove(fresh["id"])
    parent["children"].insert(at, fresh["id"])


def alex(root):
    """Alex's avatar as drawn in the approved Mina conversation."""
    chat = part(part(root, "Direct messages"), "Selected conversation")
    return next(k for k in kids(chat) if k["name"] == "Alex" and k["type"] == "frame")


def picker(parent, source, title, x, y):
    root = frame(parent, source, title, x, y)
    dms = part(root, "Direct messages")
    dialog = [k for k in kids(dms) if k["name"] == "New message"][-1]
    row = clone(dialog, part(dialog, "Jules"))
    row["name"] = ME
    move(row, y=312)
    swap_avatar(row, "Jules", alex(node(CHAT[0])))
    say(part(row, "Jules"), ME)
    say(part(row, "@jules"), "@alex")
    dialog["height"] += 60
    move(dialog, y=dialog["transform"][5] - 30)
    return root, row


def conversation(parent, source, title, x, y, notes):
    root = frame(parent, source, title, x, y)
    dms = part(root, "Direct messages")
    me = alex(node(source))
    if any(k["name"] == "Inbox" for k in kids(dms)):
        inbox = part(dms, "Inbox")
        rows = [k for k in kids(inbox) if k["name"].startswith("Open ")]
        own = clone(inbox, part(inbox, "Open Mina"))
        own["name"] = f"Open {ME}"
        swap_avatar(own, "Mina", me)
        for old, new in (("Mina", ME), ("@mina", "@alex"), ("19:48", "19:52")):
            say(part(own, old), new)
        # Only the open conversation keeps the selected background.
        rows[0]["fills"] = []
        rows[0].pop("bound", None)
        for row in rows:
            move(row, y=row["transform"][5] + 66)
    chat = part(dms, "Selected conversation")
    head = [k for k in kids(chat) if k["name"] in ("Mina", "@mina") and k["type"] == "text"]
    say(head[0], ME)
    say(head[1], "@alex")
    move(head[1], x=head[0]["transform"][4] + 118)
    composer = part(chat, "Composer")
    say(part(composer, "Message Mina"), "Message yourself")
    top = composer["transform"][5]
    body = [k for k in kids(chat) if 60 < k["transform"][5] < top]
    face = next(k for k in body if k["name"] == "Alex" and k["type"] == "frame")
    name = next(k for k in body if k["name"] == "Alex" and k["type"] == "text")
    time = next(k for k in body if k["name"] == "19:35")
    line = next(k for k in body if k["name"].startswith("I’m in."))
    if notes:
        for item, y in ((face, 97), (name, 98), (time, 97), (line, 75)):
            move(item, y=top - y)
        say(time, "19:52")
        say(line, NOTES[0])
        more = clone(chat, line)
        say(more, NOTES[1])
        for item, y in ((line, 75), (more, 49)):
            item["height"] = 24
            move(item, y=top - y)
        keep = {face["id"], name["id"], time["id"], line["id"], more["id"]}
    else:
        middle = (60 + top) / 2
        width = min(560, chat["width"] - 48)
        left = (chat["width"] - width) / 2
        label(chat, ME, left, middle - 30, width, 3, "Ink", align="center")
        label(chat, PRIVATE, left, middle + 6, width, 4, "Secondary", align="center")
        keep = set()
    for item in body:
        if item["id"] not in keep:
            remove(chat, item)
    return root, part(composer, "Send")


def menu(parent, source, title, x, y):
    root = frame(parent, source, title, x, y)
    dialog = part(root, "Mina · member actions")
    dialog["name"] = f"{ME} · member actions"
    swap_avatar(dialog, "Mina", alex(node(CHAT[0])))
    say(part(dialog, "Mina"), "Alex")
    say(part(dialog, "@mina"), "@alex")
    actions = part(dialog, "Member actions")
    say(part(actions, "Admin  ·  In voice"), "Member  ·  In voice")
    message = part(actions, "Message")
    message["name"] = "Message yourself"
    say(part(message, "Message"), "Message yourself")
    mute, deafen = part(actions, "Copy user ID"), message
    mute, deafen = clone(actions, mute), clone(actions, deafen)
    for button, old, new in (
        (mute, "Copy user ID", "Mute yourself"),
        (deafen, "Message yourself", "Deafen yourself"),
    ):
        button["name"] = new
        say(part(button, old), new)
        move(button, y=80)
    keep = {"Member  ·  In voice", "Copy user ID", "Message yourself"}
    keep |= {"Mute yourself", "Deafen yourself"}
    for item in kids(actions):
        if item["name"] not in keep:
            remove(actions, item)
    actions["height"] = 116
    old = dialog["height"]
    dialog["height"] = 240
    move(dialog, y=dialog["transform"][5] + (old - 240) / 2)
    return root, message


starts = []
for index, (size, w, h, x) in enumerate((("desktop", 1440, 900, 0), ("compact", 760, 600, 3140))):
    board = section(f"→ Chat and voice · Message yourself · {size}", x, 0, 2 * w + 144, 2 * h + 144)
    a, own_row = picker(board, PICKER[index], f"Message yourself · New message · {size}", 48, 48)
    b, open_own = menu(board, MENU[index], f"Message yourself · Your profile · {size}", 96 + w, 48)
    c, send = conversation(
        board, CHAT[index], f"Message yourself · Empty · {size}", 48, 96 + h, False
    )
    d, _ = conversation(
        board, CHAT[index], f"Message yourself · Notes · {size}", 96 + w, 96 + h, True
    )
    link(own_row, c)
    link(open_own, c)
    link(send, d)
    starts += [
        {"start": a["id"], "name": f"Start from New message · {size}"},
        {"start": b["id"], "name": f"Start from your profile · {size}"},
    ]

plan = section("→ Interaction plan · Message yourself", 0, 2104, 1100, 560)
text = label(plan, "Message yourself", 40, 36, 1000, 3)
caption(text, "Message yourself", "Canvas")
for i, line in enumerate(
    (
        "Pending review. Nothing here is implemented in the app yet.",
        "Two ways in: New message lists you last as “Alex (you)”, and your own profile has Message yourself.",
        "There is one conversation with yourself per server. Opening it again returns to the same one.",
        "It sits in the list by latest activity like any other. Your own notes never count as unread.",
        "Search finds it by your name, your username or “you”.",
        "In a group conversation you are always included, so the member list leaves you out.",
        "It cannot be left, renamed or given more members, as with any one-to-one conversation.",
        "Screen readers hear “Open direct message Alex (you)”.",
        "While timed out you can open an existing conversation with yourself but not start one.",
    )
):
    caption(label(plan, line, 40, 92 + i * 48, 1020, 4), line, "Canvas")

page["flows"] = starts
save()
print("Built", page["name"], page["id"])
