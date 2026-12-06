"""Add the "Drag members between voice rooms · #113" draft to the Sideband FigCraft workspace.

Usage: python3 -I drag-members.py IN.figcraft OUT.figcraft

Copies the desktop frame "Voice room · joined" (Chat and voice, Voice rooms)
three times. Each copy lists the people in Green Room under the room, as the
app does, adds a third room (Producers), and draws one state of #113:

1. Dragging Mina: her room is dimmed, Backstage (under the pointer) is
   highlighted, Producers takes the drop.
2. Dragging yourself: Backstage takes the drop, Producers is one you can't
   join, so it is dimmed with the reason under it.
3. A refused move: the voice feedback bar says why.

The drop styles follow apps/desktop/src/styles.css (.drop-room, .drop-over,
.drop-blocked, .drop-reason, .live-member.dragging). Every source node is
checked by name first.
"""
import json
import os
import subprocess
import sys
import tempfile
import zipfile

CLI = os.path.expanduser("~/.local/bin/figcraft-cli")
SRC, OUT = sys.argv[1], sys.argv[2]

SECTION = "Drag members between voice rooms · #113 · pending review"
# Below "Name a server" and the "DM unread counts · #108" section (y 28019, 1200 tall).
SECTION_Y = 29419
SOURCE = (1327, "Voice room · joined")
SIDEBAR = (1339, "Channels and personal settings")
GREEN = (1358, "Room / Green Room selected")
COUNT = [(1362, "Count backing"), (1363, "3")]
BACKSTAGE = (1364, "Room / Backstage")
BACKSTAGE_NAME = (1366, "Backstage")
DOCK = (1414, "Voice dock · independent bottom row")

INK, SECONDARY, MUTED, HOVER, RAISED = "VariableID:7", "VariableID:8", "VariableID:9", "VariableID:5", "VariableID:4"
FOCUS, MINT, ROSE, ALERT, ON_CORAL = "VariableID:16", "VariableID:12", "VariableID:14", "VariableID:15", "VariableID:11"
PEOPLE = [
    # name, handle, initials, avatar colour
    ("Mina", "@mina", "MI", "VariableID:18"),
    ("Owen", "@owen", "OW", "VariableID:19"),
    ("Alex Morgan", "@alex · you", "AL", "VariableID:20"),
]
SIDEBAR_X = 64  # the sidebar's x inside the frame
ROOM_Y, ROOM_H = 347, 40
ROW_H = 44
ROWS_Y = ROOM_Y + ROOM_H + 4
BACKSTAGE_Y = ROWS_Y + len(PEOPLE) * ROW_H + 4
PRODUCERS_Y = BACKSTAGE_Y + ROOM_H + 4
REASON_H = 22

FRAMES = [
    ("Drag a member · Backstage under the pointer", 40, "member"),
    ("Drag yourself · a room you can't join", 1560, "self"),
    ("Move refused · the reason", 3080, "refused"),
]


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


def expect(path, pairs):
    got = run(path, [{"command": "node.get", "params": {"id": i, "fields": ["name"]}} for i, _ in pairs])
    for (i, name), node in zip(pairs, got):
        assert node["name"] == name, f"node {i}: expected {name!r}, found {node['name']!r}"


def create(type_, parent, **params):
    return {"command": "node.create", "params": {"type": type_, "parent": parent, "select": False, **params}}


def text(parent, characters, x, y, size, style, color, name=None, **props):
    return create(
        "text",
        parent,
        x=x,
        y=y,
        characters=characters,
        name=name or characters,
        props={"fontFamily": "Inter", "fontSize": size, "fontStyle": style, "fill": color, **props},
    )


def outline(parent, y, height, name, solid):
    """A drop-room outline: dashed for a room that takes the drop, solid with
    the hover fill for the room under the pointer."""
    props = {"cornerRadius": 5, "stroke": {"$var": FOCUS}, "strokeAlign": "inside"}
    if solid:
        props.update(fill={"$var": HOVER}, strokeWeight=2)
    else:
        props.update(fill=None, strokeWeight=1, dashes=[4, 3])
    return create("rectangle", parent, x=14, y=y, width=208, height=height, name=name, index=1, props=props)


def set_(ids, **props):
    return {"command": "node.set", "params": {"ids": ids, **props}}


expect(SRC, [SOURCE, SIDEBAR, GREEN, *COUNT, BACKSTAGE, BACKSTAGE_NAME, DOCK])
with zipfile.ZipFile(SRC) as archive:
    OPENS_ON = json.loads(archive.read("document.json"))["current_page"]
existing = run(SRC, [{"command": "node.find", "params": {"name": SECTION, "type": "SECTION"}}])[0]
assert existing["total"] == 0, f"{SECTION!r} is already in {SRC}"

# 1. The section and three copies of the source frame.
made = run(
    SRC,
    [
        {
            "command": "node.create",
            "params": {"type": "section", "x": -40, "y": SECTION_Y, "width": 4600, "height": 1360, "name": SECTION, "select": False},
        },
    ]
    + [{"command": "edit.duplicate", "params": {"ids": [SOURCE[0]], "dx": 0, "dy": 0, "map": True}} for _ in FRAMES],
    out=OUT,
)
section = made[0]["id"]
frames = [({int(k): v for k, v in copy["map"].items()}, name, x, kind) for copy, (name, x, kind) in zip(made[1:], FRAMES)]

# 2. Each copy: move it into the section, make room for the people in Green
#    Room, and add Producers by copying Backstage.
steps = []
for mapping, name, x, _ in frames:
    steps += [
        {"command": "node.reparent", "params": {"ids": [mapping[SOURCE[0]]], "parent": section}},
        set_([mapping[SOURCE[0]]], x=x, y=40, name=name),
        set_([mapping[BACKSTAGE[0]]], y=BACKSTAGE_Y),
        {"command": "edit.duplicate", "params": {"ids": [mapping[BACKSTAGE[0]]], "dx": 0, "dy": PRODUCERS_Y - BACKSTAGE_Y, "map": True}},
    ]
made = run(OUT, steps, out=OUT)
producers = [r for r in made if isinstance(r, dict) and "map" in r]
steps = []
for (mapping, _, _, _), copy in zip(frames, producers):
    copied = {int(k): v for k, v in copy["map"].items()}
    mapping["producers"] = copied[mapping[BACKSTAGE[0]]]
    steps += [
        set_([mapping["producers"]], name="Room / Producers"),
        set_([copied[mapping[BACKSTAGE_NAME[0]]]], characters="Producers", name="Producers"),
    ]
run(OUT, steps, out=OUT)

# 3. People in Green Room: avatar, name, handle and presence, as MemberRow draws them.
steps = []
for mapping, _, _, _ in frames:
    for index, (name, _, _, _) in enumerate(PEOPLE):
        steps.append(
            create(
                "frame",
                mapping[SIDEBAR[0]],
                x=14,
                y=ROWS_Y + index * ROW_H,
                width=208,
                height=ROW_H,
                name=f"Member · {name}",
                props={"fill": None, "clip": False},
            )
        )
made = run(OUT, steps, out=OUT)
rows = [[r["id"] for r in made[i * len(PEOPLE) : (i + 1) * len(PEOPLE)]] for i in range(len(frames))]


def member(parent, person, avatar_x=12):
    name, handle, initials, colour = person
    return [
        create(
            "frame",
            parent,
            x=avatar_x,
            y=8,
            width=28,
            height=28,
            name=f"Avatar · {initials}",
            props={"fill": {"$var": colour}, "cornerRadius": 14, "layout": "horizontal", "mainAlign": "center", "crossAlign": "center"},
        ),
        text(parent, name, avatar_x + 36, 5, 13, "Semi Bold", {"$var": INK}),
        text(parent, handle, avatar_x + 36, 24, 11, "Regular", {"$var": MUTED}),
        create("ellipse", parent, x=190, y=19, width=7, height=7, name="Online", props={"fill": {"$var": MINT}}),
    ]


steps = []
for row_ids in rows:
    for row, person in zip(row_ids, PEOPLE):
        steps += member(row, person)
made = run(OUT, steps, out=OUT)
avatars = [r["id"] for r in made[0::4]]
steps = []
for avatar, person in zip(avatars, PEOPLE * len(frames)):
    steps.append(text(avatar, person[2], 0, 0, 10, "Bold", {"$var": ON_CORAL}))
run(OUT, steps, out=OUT)


# 4. The states.
def ghost(frame, person, y):
    """The dragged row following the pointer."""
    return create(
        "frame",
        frame,
        x=SIDEBAR_X + 205,
        y=y,
        width=208,
        height=ROW_H,
        name=f"Drag image · {person[0]}",
        props={
            "fill": {"$var": RAISED},
            "cornerRadius": 6,
            "opacity": 0.9,
            "effects": [{"type": "dropShadow", "color": "#00000080", "offset": [0, 6], "radius": 16}],
        },
    )


steps = []
ghosts = []
for (mapping, _, _, kind), row_ids in zip(frames, rows):
    frame, sidebar = mapping[SOURCE[0]], mapping[SIDEBAR[0]]
    green = [mapping[GREEN[0]], *(mapping[i] for i, _ in COUNT), *row_ids]
    if kind == "member":
        # Mina's room is blocked (children at 50%); her row is dragging (50% again).
        steps += [
            set_(green, opacity=0.5),
            set_([row_ids[0]], opacity=0.25),
            outline(sidebar, BACKSTAGE_Y - 2, ROOM_H + 4, "Drop target · under the pointer", True),
            outline(sidebar, PRODUCERS_Y - 2, ROOM_H + 4, "Drop target", False),
            ghost(frame, PEOPLE[0], BACKSTAGE_Y + 4),
        ]
        ghosts.append(PEOPLE[0])
    elif kind == "self":
        steps += [
            set_(green, opacity=0.5),
            set_([row_ids[2]], opacity=0.25),
            outline(sidebar, BACKSTAGE_Y - 2, ROOM_H + 4, "Drop target", False),
            set_([mapping["producers"]], opacity=0.5),
            text(sidebar, "You can’t join this room", 51, PRODUCERS_Y + ROOM_H, 12, "Regular", {"$var": MUTED}, "Drop reason"),
            ghost(frame, PEOPLE[2], PRODUCERS_Y + 4),
        ]
        ghosts.append(PEOPLE[2])
    else:
        dock_y = 817
        steps += [
            create(
                "frame",
                frame,
                x=304,
                y=dock_y - 48,
                width=1136,
                height=48,
                name="Voice feedback · move refused",
                props={"fill": {"$var": ROSE}},
            ),
        ]
run(OUT, steps, out=OUT)
found = run(
    OUT,
    [
        {"command": "node.find", "params": {"root": section, "name": "Drag image ·", "type": "FRAME"}},
        {"command": "node.find", "params": {"root": section, "name": "Voice feedback · move refused", "type": "FRAME"}},
    ],
)
ghost_ids, feedback = found[0]["ids"], found[1]["ids"]
assert len(ghost_ids) == len(ghosts) and len(feedback) == 1, found
# node.find lists in document order; the ghosts were created in frame order.
steps = []
for ghost_id, person in zip(sorted(ghost_ids), ghosts):
    steps += member(ghost_id, person)
REFUSED = (
    "Could not move Mina to Backstage. Mina has a higher role than yours. "
    "You can move members whose highest role is at your level or below."
)
steps += [
    text(feedback[0], REFUSED, 24, 15, 13, "Medium", {"$var": ALERT}, "Move refused"),
    text(feedback[0], "×", 1104, 12, 18, "Regular", {"$var": SECONDARY}, "Dismiss voice notice"),
]
made = run(OUT, steps, out=OUT)
avatars = [r["id"] for r in made[: 4 * len(ghost_ids)][0::4]]
steps = [text(a, p[2], 0, 0, 10, "Bold", {"$var": ON_CORAL}) for a, p in zip(avatars, ghosts)]

# 5. Notes under the frames.
NOTES = """Drag members between voice rooms · #113 · pending review

Who can be dragged: members whose highest role is at your level or below, when you have Move members, and your own row. Higher-role rows, and administrators unless you are one, don't drag at all.
Left: while a row is dragged, its room is dimmed and the row fades. Rooms that take the drop get a dashed outline; the one under the pointer gets a solid outline and the hover fill. Text channels and categories never react.
Middle: dragging your own row onto a room joins it, as Join voice does. A room you can't join is dimmed, and the reason shows under it while the pointer is over it.
Right: if the server refuses the move (here Mina's role was raised mid-drag), the voice feedback bar says why, with a way to dismiss it.
Escape cancels a drag. The member menu's Move to does the same without a mouse.

Open for review: the drag image (a raised copy of the row) and whether the current room should say "Mina is here" when hovered."""
steps.append(text(section, NOTES, 40, 1000, 16, "Regular", {"$var": ON_CORAL}, "Notes · drag members", width=1800, textAutoResize="height"))
steps.append({"command": "page.select", "params": {"id": OPENS_ON}})
run(OUT, steps, out=OUT)
print(f"Added {SECTION!r} to {OUT}")
