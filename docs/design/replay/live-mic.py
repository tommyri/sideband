"""Publish the approved live input meter on the voice activation slider."""

from copy import deepcopy

from voice_figcraft import (
    box, caption, clone, doc, ink, kids, label, link, new_page, node, nodes,
    part, save, walk,
)

source = part(node(8644), "Voice activation · #205")
page = new_page("Drafts · Live mic level (#205)")
sizes = {"desktop": 48, "compact": 1552, "125%": 2360}
# Sample readings in dBFS, with None for an inactive microphone.
states = {
    "Listening": -58,
    "Transmitting": -25,
    "After speech": -63,
    "Pending": -48,
    "Applied": -48,
    "Muted": None,
    "Before a call": None,
    "Test below": -57,
    "Test above": -30,
}


def section(theme, y, width, height):
    sec = clone(page, source, True)
    sec.update(name=f"→ {theme} · Live mic level · #205", width=width, height=height)
    sec["transform"][4:] = [0, y]
    return sec


def start(frame):
    page["flows"].append({
        "name": frame["name"], "start": frame["id"],
        "description": node(frame["parent"])["name"],
    })


def remove(parent, child):
    parent["children"].remove(child["id"])
    for item in list(walk(child)):
        del nodes[str(item["id"])]


def button(parent, text, x, y, w, dest):
    control = clone(parent, node(387027))
    control.update(name=text, width=w)
    control["transform"][4:] = [x, y]
    title = kids(control)[0]
    title["width"] = w - 2
    caption(title, text, "Ink")
    link(control, dest)


def paint_slider(body, value, threshold, pending):
    control = part(body, "Activation sensitivity")
    w = control["width"]
    y = control["transform"][5] - 24
    if value is None:
        return control
    for item in kids(control):
        remove(control, item)
    if pending:
        ink(control, "Focus", "stroke")
        control["stroke"] = {"weight": 2, "align": "inside"}
    color = "Mint" if value > threshold else "Secondary"
    label(body, f"Mic  −{-value} dBFS", w - 280, y, 130, 6, color, align="right")
    box(body, "Separator", w - 136, y + 3, 1, 14, "Edge")
    box(control, "Track", 9, 14, w - 18, 8, "Edge", 4)
    level = (w - 18) * -value / 96
    box(control, "Mic level", 9 + level, 14, w - 18 - level, 8, color, 4)
    thumb = box(control, "Threshold", (w - 18) * -threshold / 96 - 2, 7, 22, 22, "Canvas", 11)
    box(thumb, "Grip", 2, 2, 18, 18, "Ink", 9)
    return control


def draw(group, state, value, mode):
    frame = group[state]
    shell = part(part(frame, "Window"), "Settings")
    body = part(shell, "Scroll area")
    w = body["width"]
    small = mode == "125%"
    pending = state == "Pending"
    local = state.startswith("Test")
    idle = state == "Before a call"
    muted = state == "Muted"
    talking = state in ("Transmitting", "After speech", "Applied")
    threshold = -55 if state in ("Pending", "Applied") else -40
    title = part(body, "Voice activation is on")
    title["width"] = w - 145
    if local or idle:
        # Use the pre-join dock behind the local test.
        window = part(frame, "Window")
        remove(window, kids(window)[0])
        scene = "Workspace · General · desktop" if mode == "desktop" else "Workspace · Channels · compact"
        background = clone(window, part(node(227366), scene))
        scale = window["width"] / background["width"]
        background["transform"] = [scale, 0, 0, scale, 0, 0]
        window["children"].insert(0, window["children"].pop())
        button(body, "Stop mic test" if local else "Test mic", w - 126, 84, 126,
               group["Before a call" if local else "Test below"])
        if local:
            caption(title, "Mic test · " + ("Above threshold" if value > threshold else "Below threshold"),
                    "Mint" if value > threshold else "Secondary")
    else:
        if not small:
            remove(shell, part(shell, "Check your headset"))
        message = "Muted" if muted else "Transmitting" if talking else "Listening"
        label(body, message, w - 137, 90, 137, 5, "Mint" if talking else "Secondary", align="right")
        if pending:
            caption(title, "Voice activation is on · Using −40 dBFS", "Mint")
    if not small:
        description = part(body, "Your microphone transmits when it detects speech.")
        if local or idle:
            caption(description, "Test for 10 seconds on this device. No audio is sent or saved.", "Secondary")
            description["transform"][5] = 126
        elif muted:
            caption(description, "You are muted. Others cannot hear you.", "Secondary")
        if value is not None:
            hint = part(body, "Move left to ignore more noise or right to pick up quieter speech.")
            caption(hint, "The meter moves left as you get louder. The dot marks the threshold.", "Secondary")
    control = paint_slider(body, value, threshold, pending)
    if local:
        link(control, group["Test above" if state == "Test below" else "Test below"])
    if state in ("Listening", "Transmitting", "After speech", "Applied"):
        link(control, group["Pending" if state == "Listening" else "Listening"])
    if pending:
        link(part(shell, "Cancel"), group["Listening"])
        link(part(shell, "Apply"), group["Applied"])
    # Simulate a change of input or a pause without starting capture.
    next_state = {
        "Listening": "Transmitting", "Transmitting": "After speech",
        "After speech": "Listening", "Muted": "Listening", "Applied": "Listening",
        "Test below": "Test above", "Test above": "Test below",
    }.get(state)
    if next_state:
        link(frame, group[next_state], "Enter")


settings = section("Settings", 0, 3168, 972 * len(states) + 48)
plans = section("Interaction plan", settings["height"] + 120, 1540, 960)
frames = {}
for mode, x in sizes.items():
    group = {}
    for row, state in enumerate(states):
        base = {"Pending": "More sensitive", "Applied": "Saved −55"}.get(state, "Default")
        frame = clone(settings, part(source, f"Sensitivity · {base} · {mode}"))
        frame["name"] = f"Mic level · {state} · {mode}"
        frame["transform"][4:] = [x, 72 + row * 972]
        group[state] = frame
        if state in ("Listening", "Before a call"):
            start(frame)
    for state, value in states.items():
        draw(group, state, value, mode)
    frames[mode] = group

board = box(plans, "See when voice activates", 48, 72, 1440, 820, "Canvas")
start(board)
label(board, board["name"], 42, 38, 1300, 1, "Ink")
rows = [
    ("During a call", "Listening",
     "Use the level after microphone processing. Silence is at the right edge and louder sounds extend left. The white thumb sets sensitivity. Show the current level beside the threshold in dBFS."),
    ("When you speak", "Transmitting",
     "Turn the meter mint above the selected threshold. Use the actual call state for Transmitting, including the short delay after speech. Press Enter here to simulate a pause."),
    ("While adjusting", "Pending",
     "Keep the slider and arrow keys active. Compare the meter with the draft, but keep the saved threshold and call status visible until Apply succeeds. Cancel restores the saved value."),
    ("Before a call", "Before a call",
     "Test mic starts the same local 10-second check as Devices. Show Above threshold or Below threshold. Never record or transmit test audio. Stop from either location, on Apply, on exit or when the test ends."),
    ("Muted or offline", "Muted",
     "Clear live readings when the source stops. Preserve mute, permission and reconnect guidance. Never open a microphone just to display settings. Keep meter updates out of screen reader live regions."),
]
for index, (heading, state, text) in enumerate(rows):
    y = 115 + index * 136
    box(board, "Divider", 42, y, 1356, 1, "Edge")
    label(board, heading, 42, y + 24, 212, 3, "Ink")
    label(board, text, 264, y + 24, 732, 4, lines=4)
    for col, mode in enumerate(sizes):
        button(board, mode.capitalize(), 1020 + col * 128, y + 24, 118, frames[mode][state])

routes = {
    frame["id"]: {
        action["dest"]
        for item in walk(frame)
        for interaction in item.get("interactions", [])
        for action in interaction["actions"]
    }
    for sec in kids(page) for frame in kids(sec)
}
seen = {board["id"]}
while new := set().union(*(routes[k] for k in seen)) - seen:
    seen.update(new)
assert seen == set(routes), "Unreachable draft frames"
for item in walk(page):
    assert all(child["parent"] == item["id"] for child in kids(item))
# Keep one pre-call entry point. The original slider walkthrough still works
# from Default, and the local test returns to that same frame.
for mode, group in frames.items():
    before = group["Before a call"]
    old = part(source, f"Sensitivity · Default · {mode}")
    old_shell = part(part(old, "Window"), "Settings")
    new_shell = part(part(before, "Window"), "Settings")
    old_body = part(old_shell, "Scroll area")
    new_body = part(new_shell, "Scroll area")
    for item in kids(old_shell) + kids(old_body):
        if "interactions" in item:
            parent = new_shell if item["parent"] == old_shell["id"] else new_body
            part(parent, item["name"])["interactions"] = deepcopy(item["interactions"])
    old_control = part(old_body, "Activation sensitivity")
    new_control = part(new_body, "Activation sensitivity")
    for item in kids(old_control):
        if "interactions" in item:
            part(new_control, item["name"])["interactions"] = deepcopy(item["interactions"])
    for item in walk(page):
        for interaction in item.get("interactions", []):
            for action in interaction["actions"]:
                if action.get("dest") == before["id"]:
                    action["dest"] = old["id"]
    # Preserve the entry's ID, position and existing incoming links.
    for item in kids(old):
        remove(old, item)
    old["children"] = before.pop("children")
    for item in kids(old):
        item["parent"] = old["id"]
    remove(settings, before)

settings["height"] -= 972
for frame in kids(settings):
    if frame["transform"][5] > 72 + 6 * 972:
        frame["transform"][5] -= 972
for sec, dest in ((settings, node(8644)), (plans, node(1849))):
    name = "Live mic level · #205"
    assert not any(c["name"] == name for c in kids(dest)), "Replay before publication"
    y = max(c["transform"][5] + c["height"] for c in kids(dest)) + 200
    sec.update(name=name, parent=dest["id"])
    sec["transform"][4:] = [0, y]
    dest["children"].append(sec["id"])
    for flow in page["flows"]:
        if flow["start"] in sec["children"]:
            flow["description"] = dest["name"] + " · " + name
            dest["flows"].append(flow)
    print(dest["name"], name, len(kids(sec)), "frames", flush=True)
doc["pages"].remove(page["id"])
del nodes[str(page["id"])]
doc["current_page"] = 8644
save()
