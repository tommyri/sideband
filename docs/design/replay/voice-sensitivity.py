"""Publish voice activation sensitivity from the base workspace or its draft."""

from copy import deepcopy

from voice_figcraft import (
    box, caption, clone, doc, ink, kids, label, link, new_page, node, nodes,
    part, save, walk,
)

page = new_page("Drafts · Voice activation (#205)")


def section(theme, y, w, h):
    s = clone(page, node(381048), True)
    s.update(name=f"→ {theme} · Voice activation · #205", width=w, height=h)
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


# Reuse both talking modes, the Settings dialog and the pinned action row from
# One shortcut. Only the draft copies of the frames get new interactions.
sizes = {
    "desktop": (48, 389698, 386250),
    "compact": (1552, 390080, 386643),
    "125%": (2360, 390463, 387037),
}
# Sensitivity increases to the right. The stored threshold is its negative.
states = {
    "Default": 40,
    "More sensitive": 55,
    "Less sensitive": 30,
    "Keyboard": 41,
    "Saved −55": 55,
    "Saved −30": 30,
    "Saved −41": 41,
    "Apply failed": 55,
    "Selected": 40,
}
settings = section("Settings", 0, 3168, 972 * len(states) + 48)
plans = section("Interaction plan", settings["height"] + 120, 1540, 960)
frames = {}


def slider(body, y, state, value, group):
    w = body["width"]
    label(body, "Sensitivity", 0, y, w - 172, 5, "Ink")
    label(body, f"Threshold  −{value} dBFS", w - 172, y, 172, align="right")
    control = box(body, "Activation sensitivity", 0, y + 24, w, 36, "Canvas", 8)
    x = 9 + (w - 18) * value / 96
    box(control, "Track", 9, 15, w - 18, 6, "Edge", 3)
    box(control, "Sensitivity", 9, 15, x - 9, 6, "Mint", 3)
    box(control, "Thumb", x - 9, 9, 18, 18, "Mint", 9)
    if state == "Keyboard":
        ink(control, "Focus", "stroke")
        control["stroke"] = {"weight": 2, "align": "inside"}
        link(group[state], group["Default"], "ArrowLeft")
    label(body, "Less sensitive", 0, y + 64, w / 2)
    label(body, "More sensitive", w / 2, y + 64, w / 2, align="right")
    if state == "Default":
        for i, target in enumerate(("Less sensitive", "More sensitive")):
            hit = box(control, target, i * w / 2, 0, w / 2, 36, None)
            link(hit, group[target])
        link(group[state], group["Keyboard"], "ArrowRight")


def draw(state, value, small, group):
    frame = group[state]
    shell = part(part(frame, "Window"), "Settings")
    body = part(shell, "Scroll area")
    w = body["width"]
    status, detail = kids(body)[-2:]
    pending = state != "Default" and not state.startswith("Saved")
    selected = state == "Selected"
    if selected:
        caption(status, "Active now · Push-to-talk", "Secondary")
        hint = "Apply to transmit when you speak. You can still mute your microphone."
        link(part(body, "Push-to-talk"), group["Push-to-talk"])
    else:
        caption(status, "Voice activation is on", "Mint")
        hint = "Your microphone transmits when it detects speech."
    status["transform"][5] = 90
    body["children"].remove(detail["id"])
    del nodes[str(detail["id"])]
    if small:
        # At 125% the rest of the page continues below the scroll viewport.
        if selected:
            caption(status, "Push-to-talk is on. Apply to transmit when you speak.", "Secondary")
    else:
        label(body, hint, 0, 118, w, lines=2)
    slider(body, 125 if small else 170 if selected else 158, state, value, group)
    if not small:
        label(body, "Move left to ignore more noise or right to pick up quieter speech.",
              0, 264 if selected else 252, w, lines=2)
        for k in (387027, 387029):
            clone(body, node(k))
    note = part(shell, "Not applied")
    apply = part(shell, "Apply")
    if pending:
        link(part(shell, "Cancel"), group["Push-to-talk" if selected else "Default"])
        if state == "Apply failed":
            caption(note, "Save failed. Still at −40 dBFS.", "Alert")
            caption(kids(apply)[0], "Retry", "On coral")
        elif state == "More sensitive":
            link(note, group["Apply failed"])
        link(apply, group["Default" if selected else f"Saved −{value}"])
    else:
        caption(note, "Applied and saved." if state.startswith("Saved") else "", "Secondary")
        apply["opacity"] = 0.5


for mode, (x, vad, ptt) in sizes.items():
    group = {"Push-to-talk": node(ptt)}
    for row, state in enumerate(states):
        frame = clone(settings, node(vad))
        frame["name"] = f"Sensitivity · {state} · {mode}"
        frame["transform"][4:] = [x, 72 + row * 972]
        group[state] = frame
        if state == "Default":
            start(frame)
    for state, value in states.items():
        draw(state, value, mode == "125%", group)
    frames[mode] = group

board = box(plans, "Adjust voice sensitivity", 48, 72, 1440, 820, "Canvas")
start(board)
label(board, board["name"], 42, 38, 1300, 1, "Ink")
rows = [
    ("Talking", "Push-to-talk",
     "Show Sensitivity when Voice activation is selected. Switching modes keeps the draft threshold. Keep current microphone and permission guidance visible."),
    ("One threshold", "Default",
     "Move the threshold slider here from Microphone processing. Keep quiet hangover and auto-calibration there. Calibration updates this draft. Keep existing values and default to −40 dBFS."),
    ("Adjust", "More sensitive",
     "Drag right for quieter speech. Drag left to keep more background sounds below the threshold. Show the threshold as it changes. Leave input gain, mute and the active call unchanged until Apply."),
    ("Keyboard", "Keyboard",
     "Use a native range with visible focus. Right and Up lower the threshold by 1 dB. Left and Down raise it. Home sets 0 dBFS and End sets −96 dBFS. Announce the threshold with units."),
    ("Save or discard", "Apply failed",
     "Apply saves the change. Cancel restores the saved value. Keep the existing exit confirmation. If saving fails, keep the draft for Retry and continue using the last saved threshold."),
]
for index, (heading, target, text) in enumerate(rows):
    y = 115 + index * 136
    box(board, "Divider", 42, y, 1356, 1, "Edge")
    label(board, heading, 42, y + 24, 212, 3, "Ink")
    label(board, text, 264, y + 24, 732, 4, lines=4)
    for col, mode in enumerate(sizes):
        button = clone(board, node(387027))
        button["transform"][4:] = [1020 + 128 * col, y + 24]
        button["width"] = 118
        title = kids(button)[0]
        title["width"] = 116
        caption(title, mode.capitalize(), "Ink")
        button["name"] = title["name"]
        link(button, frames[mode][target])

# Keep the original push-to-talk entry and move superseded frames with
# their comments to the Settings archive. Preserve their internal links.
pages = {node(k)["name"]: node(k) for k in doc["pages"]}
audio = pages["Settings"]
archive = section("Settings", 0, 3168, 2064)
archive["name"] = "→ Settings · Archive · Voice activation · #201"
redirects = {}
for mode, (x, selected, ptt) in sizes.items():
    group = frames[mode]
    active = next(f for f in kids(node(381048)) if f["name"] == f"Voice activation active · {mode}")
    for row, (old, state) in enumerate(((node(selected), "Selected"), (active, "Default"))):
        redirects[old["id"]] = group[state]["id"]
        node(381048)["children"].remove(old["id"])
        archive["children"].append(old["id"])
        old["parent"] = archive["id"]
        old["transform"][4:] = [x, 72 + row * 972]
    # Restore the existing exits and settings links around the new control.
    shell = part(part(node(ptt), "Window"), "Settings")
    body = part(shell, "Scroll area")
    for state, frame in group.items():
        if state == "Push-to-talk":
            continue
        current = part(part(frame, "Window"), "Settings")
        for source, target in ((shell, current), (body, part(current, "Scroll area"))):
            for item in kids(target):
                if item["name"] in ("Close", "Audio", "Global shortcuts", "Scroll thumb",
                                    "Check your headset", "Advanced audio", "Keyboard shortcuts",
                                    "Cancel", "Push-to-talk") and "interactions" not in item:
                    ref = part(source, item["name"])
                    if "interactions" in ref:
                        item["interactions"] = deepcopy(ref["interactions"])

for sec in kids(page):
    theme, name = sec["name"].removeprefix("→ ").split(" · ", 1)
    dest = pages[theme]
    assert not any(c["name"] == name for c in kids(dest)), "Replay on the base workspace"
    bottom = max(c["transform"][5] + c["height"] for c in kids(dest))
    sec.update(name=name, parent=dest["id"])
    sec["transform"][4:] = [0, bottom + 200]
    dest["children"].append(sec["id"])
    for flow in page["flows"]:
        if flow["start"] in sec["children"]:
            flow["description"] = f"{theme} · {name}"
            dest["flows"].append(flow)
doc["pages"].remove(page["id"])
del nodes[str(page["id"])]
doc["current_page"] = audio["id"]

for root in doc["pages"]:
    for sec in kids(node(root)):
        if sec["name"].startswith("Archive · "):
            continue
        for item in walk(sec):
            for interaction in item.get("interactions", []):
                for action in interaction["actions"]:
                    if action.get("dest") in redirects:
                        action["dest"] = redirects[action["dest"]]

for sec in (settings, plans, archive):
    for item in walk(sec):
        assert all(c["parent"] == item["id"] for c in kids(item))
    print(sec["name"], len(kids(sec)), "frames", flush=True)
# Follow the board through the original Mouse 4 entry, selection and Apply.
routes = {
    f["id"]: {
        action["dest"]
        for item in walk(f)
        for interaction in item.get("interactions", [])
        for action in interaction["actions"]
    }
    for f in [board, *kids(settings), *(node(ptt) for _, _, ptt in sizes.values())]
}
seen = {board["id"]}
while new := (set().union(*(routes[k] for k in seen)) & routes.keys()) - seen:
    seen.update(new)
assert seen == set(routes), "Unreachable sensitivity frame"
for group in frames.values():
    assert group["Selected"]["id"] in routes[group["Push-to-talk"]["id"]]
    assert group["Default"]["id"] in routes[group["Selected"]["id"]]
    assert group["Default"]["id"] in routes[group["Apply failed"]["id"]]
    assert group["Saved −55"]["id"] in routes[group["Apply failed"]["id"]]

save()
