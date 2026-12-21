"""Replay the in-call update flow in the shared Sideband FigCraft workspace."""

import json
import zipfile
from copy import deepcopy
from hashlib import sha256
from io import BytesIO
from pathlib import Path

FILE = Path(__file__).resolve().parents[1] / "Sideband workspace.figcraft"
TITLE = "Drafts · Updates during voice (#169)"
digest = sha256(FILE.read_bytes()).digest()
with zipfile.ZipFile(FILE) as z:
    entries = [(e, z.read(e)) for e in z.infolist()]
doc = json.loads(next(data for e, data in entries if e.filename == "document.json"))
nodes = doc["nodes"]
colors = {
    v["name"]: (v["id"], next(iter(v["values"].values()))["value"])
    for v in doc["variables"]["variables"]
    if v["collection"] == "VariableCollectionId:1" and v["resolvedType"] == "color"
}


def node(key):
    return nodes[str(key)]


def kids(it):
    return [node(k) for k in it.get("children", [])]


def walk(it):
    yield it
    for child in kids(it):
        yield from walk(child)


def add(parent, item, x, y):
    k = doc["next_id"]
    doc["next_id"] += 1
    item.update(id=k, transform=[1, 0, 0, 1, x, y])
    if parent:
        item.update(parent=parent["id"])
        parent["children"].append(k)
    nodes[str(k)] = item
    return item


def clone(parent, src, empty=False):
    item = deepcopy(src)
    for key in ("interactions", "reactions", "flows"):
        item.pop(key, None)
    add(parent, item, 0, 0)
    if "transform" in src:
        item["transform"] = src["transform"][:]
    if "children" in item:
        item["children"] = []
        if not empty:
            for child in kids(src):
                clone(item, child)
    return item


def ink(it, color):
    ref, value = colors[color]
    it.setdefault("bound", {})["fill"] = ref
    it["fills"] = [
        {
            "type": "solid",
            "color": value,
            "opacity": 1,
            "visible": True,
            "blend": "normal",
        }
    ]
    return it


def box(parent, name, x, y, w, h, color, r=0):
    it = add(
        parent,
        {
            "name": name,
            "type": "frame",
            "children": [],
            "width": w,
            "height": h,
            "clip": True,
            "corners": {"radii": [r] * 4, "smoothing": 0},
        },
        x,
        y,
    )
    return ink(it, color)


def label(
    parent, title, x, y, width, style=6, color="Secondary", lines=1, align="left"
):
    font = deepcopy(doc["styles"][style - 1]["style"])
    font["style_id"] = f"S:{style}"
    return ink(
        add(
            parent,
            {
                "type": "text",
                "name": title,
                "characters": title,
                "width": width,
                "height": font["line_height"]["value"] * lines,
                "style": font,
                "styles": {"text": font["style_id"]},
                "auto_resize": "height",
                "align_h": align,
            },
            x,
            y,
        ),
        color,
    )


def button(parent, title, x, y, width, primary=False):
    b = box(parent, title, x, y, width, 36, "Coral" if primary else "Raised", 8)
    label(b, title, 0, 8, width, 5, "On coral" if primary else "Ink", align="center")
    return b


def link(source, dest, key=None):
    trigger = {"type": "keyPress", "key": key} if key else {"type": "onClick"}
    source.setdefault("interactions", []).append(
        {
            "trigger": trigger,
            "actions": [{"type": "navigate", "dest": dest["id"]}],
            "transition": {"type": "instant"},
            "duration_ms": 300,
            "easing": "easeOut",
        }
    )


def section(theme, y, w, h):
    s = clone(page, node(227366), True)
    s.update(name=f"→ {theme} · Updates during voice · #169", width=w, height=h)
    s["transform"][4:] = [0, y]
    return s


def start(frame):
    page["flows"].append(
        {
            "name": frame["name"],
            "start": frame["id"],
            "description": node(frame["parent"])["name"],
        }
    )


# Rebuild only our own uncommented draft. Never disturb other concurrent work.
for root in doc["pages"][:]:
    if node(root)["name"] == TITLE:
        comments = json.dumps(doc.get("comments", []))
        ids = [it["id"] for it in walk(node(root))]
        assert not any(str(i) in comments for i in ids), "Preserve review threads"
        doc["pages"].remove(root)
        for i in ids:
            del nodes[str(i)]
        if max(map(int, nodes)) < root:
            doc["next_id"] = root

page = clone(None, node(1964), True)
page.update(name=TITLE, flows=[])
doc["pages"].append(page["id"])
doc["current_page"] = page["id"]
# The updater belongs to the Settings route introduced in #169.
states = {
    "offer": (
        "Update available",
        "Sideband 0.1.4-alpha.5 is available.",
        "Stay in voice while the update downloads. You choose when to restart.",
        "Download update",
        "download",
    ),
    "download": (
        "Downloading",
        "Downloading and verifying the update…",
        "You can close Settings and keep talking.",
        None,
        "ready",
    ),
    "ready": (
        "Ready in voice",
        "Sideband 0.1.4-alpha.5 is ready.",
        "Restarting leaves Green Room and ends any screen share. You can rejoin muted after the update.",
        "Leave voice and restart",
        "restart",
    ),
    "failed": (
        "Download failed",
        "Couldn’t download or verify the update.",
        "You’re still in voice. Download the update again to retry.",
        "Try again",
        "download",
    ),
    "restart": (
        "Restarting",
        "Installing and restarting…",
        "Sideband is leaving voice and stopping any screen share.",
        None,
        None,
    ),
    "idle": (
        "Already left",
        "Sideband 0.1.4-alpha.5 is ready.",
        "Save your work before restarting Sideband.",
        "Install and restart",
        "restartIdle",
    ),
    "restartIdle": (
        "Installing",
        "Installing and restarting…",
        "Sideband will reopen after the update.",
        None,
        None,
    ),
    "installFailed": (
        "Install failed",
        "Couldn’t install the update.",
        "Try again or close Settings to return to the server.",
        "Retry installation",
        "restartIdle",
    ),
}
settings = section("Settings", 0, 2380, 1000 * len(states) + 80)
rooms = section("Chat and voice", settings["height"] + 120, 2380, 3070)
plans = section("Interaction plan", settings["height"] + 3340, 1540, 1030)
frames = {}
for mode, x in [("desktop", 50), ("compact", 1550)]:
    small = mode == "compact"
    idle_base = node(235568 if small else 231958)
    idle_return = node(idle_base["interactions"][-1]["actions"][0]["dest"])
    for j, (state, name, title) in enumerate(
        [
            ("return", "Rejoin offer", "Rejoin Green Room?"),
            ("joining", "Joining muted", "Joining Green Room…"),
            ("unavailable", "Room unavailable", "Green Room is unavailable."),
        ]
    ):
        f = clone(rooms, idle_base, True)
        f.update(name=f"Update · {name} · {mode}")
        f["transform"][4:] = [x, 65 + j * 1000]
        frames[mode, state] = f
        for child in kids(idle_base)[:-2]:
            layer = clone(f, child)
            layer["transform"][5] += 68
        w = f["width"]
        bar = box(f, "Return to voice", 0, 0, w, 68, "Panel")
        label(bar, title, 24, 12, w - 310, 5, "Ink")
        label(bar, "Night Shift · Alex", 24, 36, w - 310)
        box(bar, "Divider", 0, 67, w, 1, "Edge")
        if state == "return":
            rejoin = button(bar, "Rejoin muted", w - 264, 16, 132, True)
        if state != "joining":
            link(button(bar, "Dismiss", w - 124, 16, 100), idle_return)
        if state == "joining":
            link(bar, node(246231 if small else 240889))
        else:
            start(f)
    link(rejoin, frames[mode, "joining"])
    for i, (key, (name, *_)) in enumerate(states.items()):
        idle = key in {"idle", "restartIdle", "installFailed"}
        base = node(
            (235568 if small else 231958) if idle else (236650 if small else 234120)
        )
        f = clone(settings, base, True)
        f.update(name=f"Update · {name} · {mode}")
        f["transform"][4:] = [x, 65 + i * 1000]
        for child in kids(base)[:-1]:
            clone(f, child)
        frames[mode, key] = f
        if key in ("offer", "ready", "failed", "idle", "installFailed"):
            start(f)

    for key, (_, title, detail, action, dest) in states.items():
        f = frames[mode, key]
        original = node(374106 if small else 373677)
        shell = clone(f, original, True)
        locked = key.startswith("restart")
        back = node(
            (246231 if small else 240889)
            if key not in ("idle", "restartIdle", "installFailed")
            else (
                node(235568 if small else 231958)["interactions"][-1]["actions"][0][
                    "dest"
                ]
            )
        )
        for child in kids(original)[:4]:
            part = clone(shell, child)
            if part["name"] == "Close":
                if locked:
                    part["opacity"] = 0.5
                else:
                    link(part, back)
                    link(f, back, "Escape")
        navigation = kids(original)[4:13]
        navigation.insert(6, navigation[5])
        for i, entry in enumerate(navigation):
            row = clone(shell, entry)
            row["transform"][4:] = [10, 89 + i * 45]
            if i == 6:
                row["name"] = "Privacy"
                kids(row)[0].update(name="Privacy", characters="Privacy")
            selected = row["name"] == "Updates and build"
            ink(row, "Voice tint" if selected else "Panel")
            ink(kids(row)[0], "Mint" if selected else "Secondary")
            if selected:
                box(row, "Update available", 172, 16, 8, 8, "Coral", 4)
            if locked:
                row["opacity"] = 0.5

        w = shell["width"] - (218 if small else 230) - 48
        p = box(shell, "Update settings", shell["width"] - w - 24, 96, w, 440, "Canvas")
        label(p, "Updates and build", 0, 0, w, 2, "Ink")
        color = "Alert" if key in ("failed", "installFailed") else "Ink"
        status = label(p, title, 0, 48, w, 3, color)
        label(p, detail, 0, 80, w, lines=2)
        y = 132
        if action:
            width = 208 if key == "ready" else 176
            link(button(p, action, 0, y, width, True), frames[mode, dest])
            if key == "ready":
                link(button(p, "Later", width + 8, y, 90), back)
            y += 44
        elif dest:
            link(status, frames[mode, dest])
        elif locked:
            link(status, frames[mode, "installFailed"])
            if key == "restart":
                link(f, frames[mode, "return"], "Enter")
        label(p, "Release notes", 0, y + 6, w, 5, "Mint")
        y += 46
        box(p, "Divider", 0, y, w, 1, "Edge")
        label(p, "Update channel", 0, y + 17, w, 3, "Ink")
        label(p, "Choose which releases this device checks for.", 0, y + 46, w)
        for j, (channel, desc) in enumerate(
            [
                ("Stable", "Standard releases"),
                ("Alpha", "Early builds with the newest changes"),
            ]
        ):
            row = box(
                p, channel, 0, y + 74 + 56 * j, w, 48, "Hover" if j else "Panel", 8
            )
            box(row, "Radio", 16, 15, 18, 18, "Mint" if j else "Muted", 9)
            box(row, "Inset", 18, 17, 14, 14, "Hover" if j else "Panel", 7)
            if j:
                box(row, "Selected", 21, 20, 8, 8, "Mint", 4)
            label(row, channel, 46, 14, 72, 5, "Ink")
            label(row, desc, 130, 14, w - 146)
            if locked or key == "download":
                row["opacity"] = 0.5
        box(p, "Divider", 0, y + 194, w, 1, "Edge")
        if y + 233 <= p["height"]:
            label(p, "Build information", 0, y + 207, w, 3, "Ink")

plan = box(plans, "Update without leaving early", 50, 60, 1440, 910, "Canvas")
start(plan)
label(plan, plan["name"], 42, 32, 1340, 1, "Ink")
for i, (head, text, key) in enumerate(
    [
        (
            "Start in a room",
            "Show the new version and action before the channel and build details. Keep release notes available. Download update never leaves voice or starts installation.",
            "offer",
        ),
        (
            "Stay in the room",
            "Download and verify the signed release while voice stays usable. Close or Escape returns to the same call and draft. Reopening Settings shows current progress. Select the status here to simulate success.",
            "download",
        ),
        (
            "Choose when to leave",
            "Once verified, announce readiness without taking focus. Later closes Settings. Leave voice and restart ends sharing and releases the microphone before installation. Never resume voice or screen sharing on launch.",
            "ready",
        ),
        (
            "Protect the call",
            "A failed download or signature check leaves the call intact. Try again fetches a fresh package. Changing the update channel discards the previous offer and download.",
            "failed",
        ),
        (
            "Already left",
            "Use Install and restart if voice ended. Recheck the current call before leaving. Keep the audio test guard. A new call needs fresh confirmation. Save any pending profile changes first.",
            "idle",
        ),
        (
            "Retry safely",
            "If installation fails after leaving, explain what happened. Let the user retry or return to the workspace without automatically rejoining. Select the installation status here to simulate a failure.",
            "installFailed",
        ),
        (
            "Return by choice",
            "Press Enter on Restarting to simulate success. Show one invitation for the previous server, membership and room. Rejoin muted connects with that profile and checks access. Dismiss leaves voice off. A share never restarts.",
            "return",
        ),
    ]
):
    y = 100 + i * 112
    box(plan, "Divider", 42, y, 1356, 1, "Edge")
    label(plan, head, 42, y + 20, 260, 3, "Ink", 2)
    label(plan, text, 304, y + 20, 766, 4, lines=3)
    for j, mode in enumerate(("desktop", "compact")):
        link(
            button(plan, mode.capitalize(), 1112 + 144 * j, y + 20, 132),
            frames[mode, key],
        )

for item in walk(page):
    assert all(k["parent"] == item["id"] for k in kids(item))
    for event in item.get("interactions", []):
        for action in event["actions"]:
            assert node(action["dest"])["type"] == "frame"
print(TITLE, len(frames), "screens and one interaction board")

# Promote these sections only. Keep other drafts, prototype links and comments.
for sec in kids(page)[:]:
    theme, name = sec["name"].removeprefix("→ ").split(" · ", 1)
    target = next(node(k) for k in doc["pages"] if node(k)["name"] == theme)
    assert all(c["name"] != name for c in kids(target)), "Replay on the base workspace"
    sec["transform"][5] = (
        max(c["transform"][5] + c["height"] for c in kids(target)) + 180
    )
    sec.update(parent=target["id"], name=name)
    target["children"].append(sec["id"])
    starts = [f for f in page["flows"] if f["start"] in sec["children"]]
    for flow in starts:
        flow["description"] = name
    target["flows"] = starts + target.get("flows", [])
doc["pages"].remove(page["id"])
del nodes[str(page["id"])]
doc["current_page"] = settings["parent"]

# Keep the original route and its review history. Update the in-call entry points.
for mode, old in [("desktop", 234120), ("compact", 236650)]:
    for layer in walk(node(settings["parent"])):
        for event in layer.get("interactions", []):
            for action in event["actions"]:
                if action.get("dest") == old:
                    action["dest"] = frames[mode, "offer"]["id"]

result = BytesIO()
with zipfile.ZipFile(result, "w") as target:
    for entry, data in entries:
        if entry.filename == "document.json":
            data = json.dumps(doc, separators=(",", ":"), ensure_ascii=False).encode()
        target.writestr(entry, data)
assert zipfile.ZipFile(result).testzip() is None
assert sha256(FILE.read_bytes()).digest() == digest, "Workspace changed during replay"
FILE.write_bytes(result.getvalue())
