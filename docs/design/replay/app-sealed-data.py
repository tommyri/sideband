"""Draft how apps ask for shared data and keep it sealed. Run with python3 -B.

Krillion (#246) is the example, on top of its approved frames. The form, the line
about who can see it and every message here belong to Sideband, so each app gets
the same ones. A dive
closes when the game changes dive, at midnight in New York: 06:00 in Norway. Alex's dive follows real screenshots. The others are samples.
"""

from voice_figcraft import box, clone, ink, kids, label, link, new_page, node, nodes, part, save, walk

page = new_page("Drafts · Sealed data in apps (#243)")
sections, frames, actions = [], {}, []
people = {"Mina": 290284, "Owen": 290339, "Jules": 290275}
CLOSE = 247720
# Approved Krillion frames: a sealed dive, the catch and yesterday's dive.
ADD, ADD_COMPACT, CATCH, YESTERDAY = 686780, 689949, 687783, 688266
ROUNDS = (
    ("", 0),
    ("Jason and Lucia", 30),
    ("Zaptec", 85),
    ("Sparrow", 30),
    ("Hannah Montana", 10),
    ("Lasagna", 10),
    ("Tokyo", 10),
)


def at(item, x, y, scale=1):
    item["transform"] = [scale, 0, 0, scale, x, y]
    return item


def copy(p, key, x, y, w):
    return at(clone(p, node(key)), x, y, w / node(key)["width"])


def edge(item, token="Edge", weight=1):
    ink(item, token, "stroke")
    item["stroke"] = {"weight": weight, "align": "inside"}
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


def button(p, title, x, y, w, primary=False):
    b = box(p, title, x, y, w, 36, "Coral" if primary else "Raised", 8)
    if not primary:
        edge(b)
    txt(b, title, 0, 8, w, 5, "On coral" if primary else "Ink", "center")
    return b


def lock(p, x, y, size, color="Secondary"):
    s = size / 24
    wrap = box(p, "Locked", x, y, size, size, None)
    edge(box(wrap, "Shackle", 7 * s, 3 * s, 10 * s, 13 * s, None, 5 * s), color, 1.8 * s)
    box(wrap, "Body", 4 * s, 11 * s, 16 * s, 11 * s, color, 3 * s)
    return wrap


def field(p, name, value, x, y, w, wrong=False):
    txt(p, name, x, y, w, 5, "Ink")
    f = edge(box(p, name, x, y + 24, w, 40, "Canvas", 8), "Alert" if wrong else "Edge")
    txt(f, value, 12, 10, w - 24, 5, "Ink")
    return f


def rounds(p, x, y, w, tall, values):
    """One line for each round. Every cell can be typed in."""
    table = edge(box(p, "Rounds", x, y, w, tall * 7 + 2, "Canvas", 8))
    for i, (answer, points) in enumerate(values):
        ry = 1 + i * tall
        if i:
            box(table, "Divider", 1, ry, w - 2, 1, "Edge")
        middle = ry + (tall - 20) / 2
        txt(table, str(i + 1), 14, middle, 16, 6, "Muted")
        txt(table, answer or "No answer", 38, middle, w - 130, 5, "Ink" if answer else "Muted")
        box(table, "Divider", w - 72, ry, 1, tall, "Edge")
        txt(table, str(points), w - 60, middle, 46, 5, "Ink" if points else "Muted", "right")
    return table


def seal(p, x, y, w, first, second, target=None):
    """Sideband writes this from the app's rules, so no app can promise something else."""
    row = edge(box(p, "Who can see this", x, y, w, 56, "Raised", 8))
    left = 48 if target else 16
    txt(row, first, left, 7, w - 84, 5, "Ink")
    txt(row, second, left, 29, w - 84, 6)
    if target:
        lock(row, 14, 16, 22, "Mint")
        txt(row, "›", w - 30, 15, 16, 3, "Secondary", "center")
        go(row, target)
    return row


def dialog(pane, compact, title, h, w=None):
    """The app's own page stays behind, dimmed."""
    wide, tall = (760, 540) if compact else (732, 840)
    box(pane, "Shade", 0, 60, wide, tall, "Rail")["opacity"] = 0.62
    w = w or (696 if compact else 480)
    d = edge(box(pane, title, (wide - w) / 2, 60 + (tall - h) / 2, w, h, "Panel", 12))
    txt(d, title, 24, 20, w - 90, 3, "Ink")
    return d, w


def form(pane, compact, state, k):
    fixing = state == "fix"
    title = "Fix your dive" if fixing else "Add your dive"
    d, w = dialog(pane, compact, title, 494 if compact else 634)
    back = "catch" if fixing else "sealed" + k
    go(copy(d, CLOSE, w - 50, 14, 36), back)
    values = [(a, 10 if state == "wrong" and a == "Sparrow" else p) for a, p in ROUNDS]
    total = sum(p for _, p in values)
    wrong = total != 175
    hint = "Correct what was read or typed wrong." if fixing else "Type what Krillion showed you."
    if compact:
        txt(d, hint, 24, 48, w - 48)
        field(d, "Dive", "160", 24, 84, 136)
        field(d, "Score", "175", 24, 160, 136, wrong)
        table_x, table_y, table_w, tall = 184, 84, w - 208, 36
        rounds(d, table_x, table_y, table_w, tall, values)
        status = (24, 236, 144, 3)
        seal_y, foot = 352, 420
    else:
        txt(d, hint, 24, 50, w - 48)
        field(d, "Dive", "160", 24, 84, 208)
        field(d, "Score", "175", 248, 84, 208, wrong)
        txt(d, "Rounds", 24, 164, 200, 5, "Ink")
        rounds(d, 24, 188, w - 48, 36, values)
        status = (24, 450, w - 48, 1)
        seal_y, foot = 482, 560
    say, color = "Rounds match the score", "Mint"
    if wrong:
        say, color = f"Rounds add up to {total}. The score is 175.", "Alert"
    if state == "retry":
        say, color = "Not shared. The server didn’t answer.", "Alert"
    x, y, sw, lines = status
    txt(d, say, x, y, sw, 6, color, lines=lines)
    if fixing:
        seal(d, 24, seal_y, w - 48, "Others have already seen your dive", "They’ll see that you changed it, and when")
    else:
        seal(
            d, 24, seal_y, w - 48,
            "Only people who have added theirs can see it",
            "Opens for everyone tomorrow at 06:00",
            ("who" if state != "who" else "hand") + k,
        )
    box(d, "Divider", 0, foot, w, 1, "Edge")
    by = foot + 19
    if not fixing:
        txt(d, "Paste pictures instead", 24, by + 8, 180, 5, "Mint")
    go(button(d, "Cancel", w - 246, by, 84), back)
    main = "Save changes" if fixing else "Try again" if state == "retry" else "Share dive"
    after = {"hand": "retry" + k, "wrong": "hand" + k, "fix": "changed"}.get(state)
    b = button(d, main, w - 150, by, 126, True)
    if after:
        go(b, after)
    if state == "who":
        who(d, w, seal_y, k)
    return d


def who(d, w, seal_y, k):
    """Opened from the line about who can see it."""
    h = 268 if w > 600 else 288
    p = edge(box(d, "Who can see your dive", 24, seal_y - h - 8, w - 48, h, "Raised", 12))
    pw = w - 48
    txt(p, "Who can see your dive", 18, 14, pw - 80, 4, "Ink")
    go(copy(p, CLOSE, pw - 44, 8, 34), "hand" + k)
    y = 52
    for when, who_, detail in (
        ("Now", "Mina, Owen and Jules", "They’ve added theirs"),
        ("Today", "Anyone who adds theirs", "As soon as they do"),
        ("06:00", "Everyone in Night Shift", "When the dive closes"),
    ):
        box(p, "Divider", 18, y, pw - 36, 1, "Edge")
        txt(p, when, 18, y + 9, 60, 5, "Mint")
        txt(p, who_, 84, y + 9, 220, 5, "Ink")
        txt(p, detail, 84, y + 30, 220, 6)
        if when == "Now":
            for i, name in enumerate(people):
                copy(p, people[name], pw - 98 + i * 27, y + 14, 26)
        y += 58
    box(p, "Divider", 18, y, pw - 36, 1, "Edge")
    note = "Until then, moderators and the server’s owner can’t open it in Sideband either."
    txt(p, note, 18, y + 6, pw - 36, 6, lines=2)


def closed(pane, compact, k):
    d, w = dialog(pane, compact, "Dive 159 has closed", 216, 480)
    go(copy(d, CLOSE, w - 50, 14, 36), "sealed" + k)
    txt(d, "It closed at 06:00, before you shared yours. Your dive wasn’t added, and nobody has seen it.", 24, 54, w - 48, 4, "Ink", lines=2)
    box(d, "Divider", 0, 142, w, 1, "Edge")
    txt(d, "Copy what I typed", 24, 169, 150, 5, "Mint")
    go(button(d, "See dive 159", w - 150, 161, 126, True), "sealed" + k)


def scene(s, key, title, x, y, source, compact=False):
    f = frames[key] = clone(s, node(source))
    f["name"] = title
    at(f, x, y)
    pane = part(f, "Krillion")
    for parent in (pane, f):
        for child in kids(parent):
            if child["name"] in ("Shade", "Add your dive"):
                drop(parent, child)
    return f, pane


def section(title, w, h):
    s = clone(page, node(8816), True)
    s.update(name="→ " + title + " · #243", width=w, height=h)
    sections.append(s)
    return s


def fix_button(pane):
    stage = next(c for c in kids(pane) if c["name"] == "Catch")
    b = box(stage, "Fix my dive", 446, 16, 116, 36, "Rail", 8)
    txt(b, "Fix my dive", 0, 8, 116, 5, "Ink", "center")
    go(b, "fix")
    return stage


desk = section("Chat and voice · Sealed data in apps", 48 + 1488 * 3, 48 + 948 * 3)
spots = [(48 + 1488 * i, 48 + 948 * j) for j in range(3) for i in range(3)]
_, pane = scene(desk, "sealed", "Answers sealed · desktop", *spots[0], ADD)
go(part(next(c for c in kids(pane) if c["name"] == "Depth view"), "Add my dive"), "hand")
for spot, (state, title) in zip(
    spots[1:5],
    (
        ("hand", "Type it in · desktop"),
        ("who", "Who can see it · desktop"),
        ("wrong", "Doesn’t add up · desktop"),
        ("retry", "Not shared · desktop"),
    ),
):
    _, pane = scene(desk, state, title, *spot, ADD)
    form(pane, False, state, "")
_, pane = scene(desk, "closed", "Closed while typing · desktop", *spots[5], YESTERDAY)
closed(pane, False, "")
_, pane = scene(desk, "catch", "Your own dive · desktop", *spots[6], CATCH)
fix_button(pane)
_, pane = scene(desk, "fix", "Fix a mistake · desktop", *spots[7], CATCH)
fix_button(pane)
form(pane, False, "fix", "")
f, pane = scene(desk, "changed", "Others see that it changed · desktop", *spots[8], CATCH)
fix_button(pane)
name = next(n for n in walk(pane) if n.get("characters") == "Owen · 130")
x, y = name["transform"][4:]
txt(node(name["parent"]), "Changed 12:40", x, y + 19, name["width"], 7, align="center")

small = section("Chat and voice · Sealed data in apps on compact screens", 48 + 808 * 3, 48 + 648 * 2)
spots = [(48 + 808 * i, 48 + 648 * j) for j in range(2) for i in range(3)]
_, pane = scene(small, "sealed-c", "Answers sealed · compact", *spots[0], ADD_COMPACT)
go(part(next(c for c in kids(pane) if c["name"] == "Depth view"), "Add my dive"), "hand-c")
for spot, (state, title) in zip(
    spots[1:5],
    (
        ("hand", "Type it in · compact"),
        ("who", "Who can see it · compact"),
        ("wrong", "Doesn’t add up · compact"),
        ("retry", "Not shared · compact"),
    ),
):
    _, pane = scene(small, state + "-c", title, *spot, ADD_COMPACT)
    form(pane, True, state, "-c")
_, pane = scene(small, "closed-c", "Closed while typing · compact", *spots[5], ADD_COMPACT)
closed(pane, True, "-c")
# Yesterday has just closed, so nobody has dived today.
today = next(n for n in walk(frames["closed"]) if n["name"] == "Krillion · today")
for child in kids(today):
    drop(today, child)
txt(today, "Nobody has dived yet", 8, 5, 200, 6)

plans = section("Interaction plan · Sealed data in apps", 1536, 936)
plan = box(plans, "Sideband keeps the seal", 48, 48, 1440, 840, "Canvas")
frames["plan"] = plan
txt(plan, "INTERACTION PLAN     /     SEALED DATA IN APPS     /     DRAFT", 52, 40, 840, 7, "Mint")
txt(plan, "Sideband keeps the seal", 52, 80, 940, 1, "Ink")
for i, (title, body, key) in enumerate(
    (
        (
            "The app asks, Sideband draws",
            "An author lists the fields and what the button says. Sideband draws the form, checks what is typed and sends it. The app sees nothing until the member shares it.",
            "hand",
        ),
        (
            "Sideband says who can see it",
            "The line above the buttons comes from the rules that the server keeps. The author can’t write or hide it. Pressing it shows who can see it now, and when that changes.",
            "who",
        ),
        (
            "Mistakes are caught first",
            "An app can check what is typed and say what is wrong. It can’t stop someone who changes Sideband, so the server checks the types, sizes and limits again.",
            "wrong",
        ),
        (
            "Nothing typed is lost",
            "If the server doesn’t answer, the form stays open and Try again sends the same thing once. If the round closed first, nothing is added and the text can be copied.",
            "retry",
        ),
        (
            "A fix is never secret",
            "Once others can see something, changing it leaves a mark with the time. The server adds the mark, so no app can leave it out. When the round closes, nothing can be changed.",
            "changed",
        ),
        (
            "A new day by itself",
            "The server closes the round, opens the seal and starts the next one, also when nobody is online. The author sets the time and time zone. Krillion uses the game’s own.",
            "closed",
        ),
    )
):
    x, y = 52 + 680 * (i % 2), 162 + 150 * (i // 2)
    box(plan, "Divider", x, y, 630, 1, "Edge")
    txt(plan, title, x, y + 16, 480, 3, "Ink")
    go(txt(plan, "See scene ↗", x + 479, y + 19, 149, 5, "Mint", "right"), key)
    txt(plan, body, x, y + 50, 620, 4, "Secondary", lines=3)
box(plan, "Divider", 52, 624, 1310, 1, "Edge")
txt(plan, "To decide", 52, 642, 480, 3, "Ink")
for i, question in enumerate(
    (
        "Can someone fix a mistake after sharing? Drawn: yes, with a mark.",
        "Who writes the line about who can see it? Drawn: always Sideband.",
        "Who is “everyone”? Proposed: those in any of the last seven rounds.",
        "How long do earlier days stay? Proposed: until the app is removed.",
    )
):
    x, y = 52 + 680 * (i % 2), 684 + 40 * (i // 2)
    txt(plan, "?", x, y, 20, 4, "Coral")
    txt(plan, question, x + 24, y, 630, 4, "Ink")

y = 0
for s in sections:
    at(s, 0, y)
    y += s["height"] + 150
for src, target, key in actions:
    link(src, frames[target], key)
order = ("sealed", "hand", "who", "wrong", "retry", "closed", "catch", "fix", "changed")
for chain in (order, [k + "-c" for k in order[:6]]):
    for a, b in zip(chain, chain[1:]):
        link(frames[a], frames[b], "ArrowRight")
        link(frames[b], frames[a], "ArrowLeft")
for name, key in (("Sealed data in apps", "sealed"), ("Sealed data in apps · compact", "sealed-c")):
    page["flows"].append({"name": name, "start": frames[key]["id"], "description": frames[key]["name"]})
assert all(
    str(a["dest"]) in nodes
    for f in frames.values()
    for n in walk(f)
    for e in n.get("interactions", [])
    for a in e["actions"]
)
for key, f in frames.items():
    print(f["id"], key)
save()
