"""Add the "DM unread counts · #108" draft to the Sideband FigCraft workspace.

Usage: python3 -I dm-unread-counts.py IN.figcraft OUT.figcraft

Copies the desktop frame "Invited member · room appears" (Chat and voice,
Invite-only rooms · #64), fills its empty DM list with four conversations
and adds the count badge the desktop draws (`.unread-count`), plus the dot
that servers without `dm-unread-counts` still get. Every source node is
checked by name first; text widths come from the headless FigCraft CLI, so
the badges sit 8 px after each name as in the app.
"""
import json
import os
import subprocess
import sys
import tempfile
import zipfile

CLI = os.path.expanduser("~/.local/bin/figcraft-cli")
SRC, OUT = sys.argv[1], sys.argv[2]

SECTION = "DM unread counts · #108 · pending review"
SOURCE = (12417, "Invited member · room appears")
SIDEBAR = (12429, "Channels and personal settings")
PLACEHOLDER = (12443, "Private conversations on this server.")
BELOW = [
    (12444, "Divider"),
    (12445, "Create channel"),
    (12448, "Category · Social"),
    (12452, "general"),
    (12455, "Green Room"),
]
# Variables of the Sideband collection.
SECONDARY, MUTED, CORAL, ONLINE = "VariableID:8", "VariableID:9", "VariableID:10", "VariableID:12"
ROWS = [
    # name, online, count
    ("Mina", True, 3),
    ("Weekend crew", False, 150),
    ("Owen", True, 1),
    ("Jules", False, 0),
]
ROW_TOP, ROW_HEIGHT, ROW_GAP = 124, 36, 4
GAP = 8  # .live-channel gap


def run(path, steps, out=None):
    with tempfile.NamedTemporaryFile("w", suffix=".json", delete=False) as f:
        json.dump([{"command": "page.select", "params": {"index": 0}}] + steps, f)
    cmd = [CLI, "run", "--in", path, f.name] + (["--out", out] if out else [])
    done = subprocess.run(cmd, capture_output=True, text=True, check=False)
    os.unlink(f.name)
    lines = [json.loads(line) for line in done.stdout.splitlines() if line.startswith("{")]
    if done.returncode != 0:
        sys.exit(done.stdout[-2000:] + done.stderr[-2000:])
    return [line.get("result") for line in lines][1:]


def get(path, ids, fields):
    return run(path, [{"command": "node.get", "params": {"id": i, "fields": fields}} for i in ids])


def expect(path, pairs):
    for (i, name), got in zip(pairs, get(path, [i for i, _ in pairs], ["name"])):
        assert got["name"] == name, f"node {i}: expected {name!r}, found {got['name']!r}"


def create(type_, parent, **params):
    return {"command": "node.create", "params": {"type": type_, "parent": parent, "select": False, **params}}


def text(parent, characters, x, y, size, style, color, name=None):
    return create(
        "text",
        parent,
        x=x,
        y=y,
        characters=characters,
        name=name or characters,
        props={"fontFamily": "Inter", "fontSize": size, "fontStyle": style, "fill": color},
    )


def badge_label(count):
    return "99+" if count > 99 else str(count)


def accessible(count):
    return f"{count} unread {'message' if count == 1 else 'messages'}"


expect(SRC, [SOURCE, SIDEBAR, PLACEHOLDER, *BELOW])
# The page the file opens on, kept as it was.
with zipfile.ZipFile(SRC) as archive:
    OPENS_ON = json.loads(archive.read("document.json"))["current_page"]
existing = run(SRC, [{"command": "node.find", "params": {"name": SECTION, "type": "SECTION"}}])[0]
assert existing["total"] == 0, f"{SECTION!r} is already in {SRC}"

# 1. Section, and two copies of the source frame inside it.
made = run(
    SRC,
    [
        {
            "command": "node.create",
            "params": {"type": "section", "x": -40, "y": 28019, "width": 3080, "height": 1200, "name": SECTION, "select": False},
        },
        {"command": "edit.duplicate", "params": {"ids": [SOURCE[0]], "dx": 0, "dy": 0, "map": True}},
        {"command": "edit.duplicate", "params": {"ids": [SOURCE[0]], "dx": 0, "dy": 0, "map": True}},
    ],
    out=OUT,
)
section = made[0]["id"]
frames = []
for copy, (name, x, dot) in zip(
    made[1:],
    [
        ("DM unread counts · desktop", 40, False),
        ("DM unread counts · older server", 1600, True),
    ],
):
    mapping = {int(k): v for k, v in copy["map"].items()}
    frames.append((mapping, name, x, dot))

steps = []
for mapping, name, x, _ in frames:
    frame, sidebar = mapping[SOURCE[0]], mapping[SIDEBAR[0]]
    steps += [
        {"command": "node.reparent", "params": {"ids": [frame], "parent": section}},
        {"command": "node.set", "params": {"ids": [frame], "x": x, "y": 40, "name": name}},
        {"command": "node.set", "params": {"ids": [sidebar], "name": "DM list · " + name.split(" · ")[-1]}},
        {"command": "edit.delete", "params": {"ids": [mapping[PLACEHOLDER[0]]]}},
    ]
    shift = ROW_TOP + len(ROWS) * (ROW_HEIGHT + ROW_GAP) + 4 - 176
    for source, _ in BELOW:
        y = get(OUT, [source], ["y"])[0]["y"]
        steps.append({"command": "node.set", "params": {"ids": [mapping[source]], "y": y + shift}})
run(OUT, steps, out=OUT)

# 2. Rows: presence, name, and the badge or dot.
steps = []
for mapping, _, _, _ in frames:
    sidebar = mapping[SIDEBAR[0]]
    for index, (name, online, count) in enumerate(ROWS):
        kind = "group" if name == "Weekend crew" else "direct"
        label = f"Open {kind} message {name}"
        if count:
            label += f", {accessible(count)}"
        steps.append(
            create(
                "frame",
                sidebar,
                x=8,
                y=ROW_TOP + index * (ROW_HEIGHT + ROW_GAP),
                width=224,
                height=ROW_HEIGHT,
                name=label,
                props={"fill": None, "cornerRadius": 4, "clip": False},
            )
        )
made = run(OUT, steps, out=OUT)
rows = [made[i * len(ROWS) : (i + 1) * len(ROWS)] for i in range(len(frames))]

steps = []
for (_, _, _, dot), created in zip(frames, rows):
    for row, (name, online, count) in zip(created, ROWS):
        parent = row["id"]
        steps.append(
            text(
                parent,
                "●",
                12,
                11,
                10,
                "Regular",
                {"$var": ONLINE if online else MUTED},
                "Participant online" if online else "Participants offline",
            )
        )
        steps.append(text(parent, name, 30, 8, 14, "Semi Bold", {"$var": SECONDARY}))
made = run(OUT, steps, out=OUT)
names = [r["id"] for r in made[1::2]]
widths = [r["width"] for r in get(OUT, names, ["width"])]

steps = []
cursor = 0
for (_, _, _, dot), created in zip(frames, rows):
    for row, (name, online, count) in zip(created, ROWS):
        x = 30 + widths[cursor] + GAP
        cursor += 1
        if not count:
            continue
        if dot:
            steps.append(text(row["id"], "●", x, 9, 14, "Regular", {"$var": SECONDARY}, "Unread messages"))
            continue
        steps.append(
            create(
                "frame",
                row["id"],
                x=x,
                y=10,
                width=17,
                height=15,
                name=accessible(count),
                props={
                    "fill": {"$var": CORAL},
                    "cornerRadius": 8,
                    "layout": "horizontal",
                    "padding": [2, 5, 2, 5],
                    "mainAlign": "center",
                    "crossAlign": "center",
                    "sizingH": "hug",
                    "sizingV": "hug",
                    "minWidth": 17,
                },
            )
        )
made = run(OUT, steps, out=OUT)

steps = []
badges = iter(r["id"] for r in made)
for _, _, _, dot in frames:
    for _, _, count in ROWS:
        if count and not dot:
            steps.append(text(next(badges), badge_label(count), 0, 0, 9, "Extra Bold", "#FFFFFF"))

# 3. Notes beside the frames.
NOTES = """DM unread counts · #108 · pending review

Left: a server with dm-unread-counts. Each DM and group DM shows how many messages others wrote after your read position. Your own messages never count. Above 99 the badge reads 99+.
Screen readers hear the exact number with the conversation, for example “Open direct message Mina, 3 unread messages”.
A read conversation, or one whose only new messages are your own, shows nothing. Reading it on any device clears the count everywhere.
Right: servers without dm-unread-counts keep today’s dot. The mention count (not drawn) still appears beside either.

Open for review: the badge uses the existing .unread-count style, white on Coral; DESIGN.md pairs Coral with On coral. Should mentions in a DM stay a second number?"""
# Dark text: the section itself is light.
steps.append(text(section, NOTES, 40, 980, 16, "Regular", {"$var": "VariableID:11"}, "Notes · DM unread counts"))
steps.append({"command": "page.select", "params": {"id": OPENS_ON}})
run(OUT, steps, out=OUT)
print(f"Added {SECTION!r} to {OUT}")
