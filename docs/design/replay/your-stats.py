"""Draw the switch, the first notice and deletion for Your stats. Run with python3 -B.

The app records the member's own time in voice and screen sharing and counts
their messages from the start, so it says so once and can be turned off. The
plan and the reasons are in docs/plan/notes/usage-stats.md.

Run it again with approve-your-stats.py to change the approved sections: it
takes them off their pages first.
"""

import json

from voice_figcraft import box, clone, doc, kids, label, link, new_page, node, nodes, part, save, walk

page = new_page("Drafts · Your stats")
APPROVED = {
    "Settings": ("Privacy · Your stats · desktop", "Privacy · Your stats · compact"),
    "Interaction plan": ("Your stats",),
}
for themed in map(node, doc["pages"]):
    for old in [s for s in kids(themed) if s["name"] in APPROVED.get(themed["name"], ())]:
        ids = {i["id"] for i in walk(old)}
        comments = json.dumps(doc.get("comments", []))
        assert not any(str(i) in comments for i in ids), "Preserve review threads"
        themed["children"].remove(old["id"])
        themed["flows"] = [f for f in themed.get("flows", []) if f["start"] not in ids]
        for i in ids:
            del nodes[str(i)]
SIZES = {
    # Settings with previews on, home with a notice, content width.
    "desktop": (515614, 719331, 592),
    "compact": (516050, 720319, 460),
}
RECORDS = (
    "Counts your time in voice rooms, who you spent it with, how much you talked, "
    "the screens you shared or watched, and your messages and reactions. "
    "Never keeps what anyone says, writes or shows."
)
PRIVATE = "Your stats stay on this computer. Servers and other members can’t see them."
KEPT = "Recording is off. Earlier stats stay on this computer until you delete them."
SYNCED = "Kept on your computers and, encrypted, on your sync servers. Only you can read them."
DELETE = (
    "You can’t undo this. Recording stays on and starts again from zero. "
    "Backups you’ve saved keep their copy."
)
ELSEWHERE = "Your other computers and sync servers delete theirs when they’re next online. "
# How far Privacy is scrolled to show all of Your stats.
SCROLLED = 316
SWITCH_ON, SWITCH_OFF = 516043, 516637
frames = {}


def section(title, x, y, w, h):
    group = clone(page, node(223405), True)
    group.update(name=title, width=w, height=h, transform=[1, 0, 0, 1, x, y])
    return group


def words(item, text):
    item.update(name=text, characters=text)
    return item


def screen(group, source, name, x, y):
    f = clone(group, node(source))
    f.update(name=name, transform=[1, 0, 0, 1, x, y])
    frames[name] = f
    return f


def switch(parent, name, on, x, y):
    item = clone(parent, node(SWITCH_ON if on else SWITCH_OFF))
    item.update(name=f"{name} · {'on' if on else 'off'}")
    item["transform"][4:] = [x, y]
    return item


def button(parent, name, x, y, w, color="Raised", ink="Ink"):
    item = box(parent, name, x, y, w, 36, color, 8)
    label(item, name, 0, 8, w, 5, ink, align="center")
    return item


def privacy(group, name, size, x, y, on=True, empty=False, profiles=(), synced=False):
    """Settings → Privacy, scrolled down to Your stats."""
    source, _, w = SIZES[size]
    f = screen(group, source, f"{name} · {size}", x, y)
    pane = part(part(f, "Settings"), "Privacy settings")
    pane.update(clip=True)
    for item in kids(pane):
        item["transform"][5] -= SCROLLED
    lines = 3
    top = 412 - SCROLLED
    box(pane, "Divider", 0, top - 26, w, 1, "Edge")
    label(pane, "Your stats", 0, top, w, 3, "Ink")
    row = top + 38
    for profile, recording in profiles or (("", on),):
        title = f"Record stats for {profile}" if profile else "Record my stats"
        label(pane, title, 0, row + 8, w - 170, 5, "Ink")
        switch(pane, title, recording, w - 46, row + 6)
        if profile:
            button(pane, "Delete…", w - 158, row, 96)
        row += 44
    label(pane, RECORDS, 0, row, w, lines=lines)
    row += 20 * lines + 12
    stopped = not on and not profiles
    kept = SYNCED if synced else KEPT if stopped and not empty else PRIVATE
    label(pane, kept, 0, row, w, lines=2)
    row += 20 if size == "desktop" else 40
    if not profiles:
        row += 28
        label(pane, "Delete my stats", 0, row, w - 140, 5, "Ink")
        note = "Nothing has been recorded yet." if empty else "Deletes everything recorded so far."
        label(pane, note, 0, row + 22, w - 140)
        item = button(pane, "Delete…", w - 96, row + 2, 96, ink="Muted" if empty else "Ink")
        if empty:
            item["name"] = "Delete… · unavailable"
    return f


def confirm(group, name, size, x, y, failed=False, profiles=(), synced=False):
    f = privacy(group, name, size, x, y, profiles=profiles, synced=synced)
    title_text = f"Delete {profiles[0][0]}’s stats?" if profiles else "Delete your stats?"
    box(f, "Backdrop", 0, 0, f["width"], f["height"], "Rail")["opacity"] = 0.72
    dialog = clone(f, node(590768))
    height = 362 if failed else 334 if synced else 314
    dialog.update(name=title_text, height=height)
    dialog["transform"][4:] = [(f["width"] - 484) / 2, (f["height"] - height) / 2]
    title, _, lead, detail, cancel, go = kids(dialog)
    words(title, title_text)
    words(
        lead,
        "This deletes everything Sideband has recorded about your time in voice, "
        "screen sharing and messages. The messages themselves stay.",
    )
    lead["height"] += 24
    detail["transform"][5] += 24
    words(detail, ELSEWHERE + DELETE if synced else DELETE)
    detail["height"] = 60 if synced else 40
    if failed:
        label(dialog, "Couldn’t delete your stats. Some may be left. Try again.", 26, 226, 425, color="Alert")
    cancel["transform"][5] = go["transform"][5] = height - 64
    go["name"] = "Delete my stats"
    words(kids(go)[0], "Try again" if failed else "Delete my stats")
    return f


def notice(group, name, size, x, y):
    f = screen(group, SIZES[size][1], f"{name} · {size}", x, y)
    bar = part(f, "Settings were reset")
    bar["name"] = "Your stats notice"
    texts = kids(bar)
    words(texts[0], "Sideband now records your stats.")
    words(texts[1], "Voice time and who with, messages and reactions. Private to you. You can turn it off.")
    if size == "compact":
        # The text needs a second line, so everything below moves down.
        for item in kids(f):
            if item is not bar:
                item["transform"][5] += 20
        bar["height"] += 20
        texts[1]["height"] += 20
        part(bar, "Divider")["transform"][5] += 20
        for name in ("Open Audio", "Dismiss"):
            part(bar, name)["transform"][5] += 10
    go = part(bar, "Open Audio")
    go["name"] = "Open Privacy"
    words(kids(go)[0], "Open Privacy")
    return f


def inside(f, name):
    return next(i for i in walk(f) if i["name"] == name and i["type"] == "frame")


def flow(size, x):
    w, h = (1440, 900) if size == "desktop" else (760, 600)
    gap = 60
    group = section(
        f"→ Settings · Privacy · Your stats · {size}", x, 0, 5 * w + 4 * gap + 80, 2 * h + gap + 80
    )

    def at(column, row):
        return 40 + column * (w + gap), 40 + row * (h + gap)

    first = notice(group, "Stats · First notice", size, *at(0, 0))
    on = privacy(group, "Stats · On", size, *at(1, 0))
    off = privacy(group, "Stats · Off", size, *at(2, 0), on=False)
    both = (("Alex", True), ("Studio", False))
    two = privacy(group, "Stats · Two profiles", size, *at(3, 0), profiles=both)
    ask_alex = confirm(group, "Stats · Delete one profile", size, *at(3, 1), profiles=both)
    ask = confirm(group, "Stats · Delete", size, *at(0, 1))
    failed = confirm(group, "Stats · Delete failed", size, *at(1, 1), failed=True)
    deleted = privacy(group, "Stats · Deleted", size, *at(2, 1), empty=True)
    synced = privacy(group, "Stats · Synced", size, *at(4, 0), synced=True)
    ask_synced = confirm(group, "Stats · Delete synced", size, *at(4, 1), synced=True)
    link(inside(synced, "Delete…"), ask_synced)
    link(inside(ask_synced, "Cancel"), synced)
    link(ask_synced, synced, "Escape")
    link(inside(ask_synced, "Delete my stats"), deleted)
    link(inside(first, "Open Privacy"), on)
    link(inside(on, "Record my stats · on"), off)
    link(inside(off, "Record my stats · off"), on)
    link(inside(on, "Delete…"), ask)
    link(inside(two, "Delete…"), ask_alex)
    link(inside(ask_alex, "Cancel"), two)
    link(inside(ask_alex, "Delete my stats"), two)
    link(ask_alex, two, "Escape")
    link(inside(ask, "Cancel"), on)
    link(ask, on, "Escape")
    link(inside(ask, "Delete my stats"), deleted)
    link(inside(failed, "Cancel"), on)
    link(failed, on, "Escape")
    link(inside(failed, "Delete my stats"), deleted)
    link(inside(deleted, "Record my stats · on"), off)
    page["flows"].append({"name": f"Your stats · {size}", "start": first["id"]})
    return group["width"]


width = flow("desktop", 0)
flow("compact", width + 160)

plan = section("→ Interaction plan · Your stats", 0, 2060, 920, 610)
board = clone(plan, node(227317))
board.update(name="Say it once, then stay out of the way", transform=[1, 0, 0, 1, 40, 40])
rows = [
    ("First notice", "Shown once for each profile on each computer, after joining a server and never during setup. Nothing is recorded before it is on screen. It waits behind Return to voice and Settings were reset. It never shows when recording is off."),
    ("When it goes away", "Dismiss and opening Privacy both end it for good, and recording stays on. After quitting without either it shows again. It returns only if Sideband starts recording something new, as it did for messages, or handles stats differently."),
    ("The switch", "Each profile on each computer has its own. Off keeps earlier stats. With sync servers, say that stats are kept there, encrypted."),
    ("Delete my stats", "Asks first, with focus on Cancel. Escape and Cancel return to the button. It deletes here at once, and on other computers and sync servers when they are online. A failure stays in the dialog with Try again."),
]
labels = [c for c in kids(board) if c["type"] == "text"]
words(labels[0], "Say it once, then stay out of the way")
for i, (head, body) in enumerate(rows):
    words(labels[1 + 2 * i], head)
    words(labels[2 + 2 * i], body)
save()
