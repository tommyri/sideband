"""Replay the share-details idle state on the current Sideband workspace.

Run python3 -B docs/design/replay/idle-sharing.py from the repository root.
"""

from voice_figcraft import clone, ink, kids, label, link, new_page, node, save

page = new_page("Drafts · Idle sharing (#197, #198)")


def section(name, x, width, height):
    group = clone(page, node(260312), empty=True)
    group.update(name=name, width=width, height=height)
    group["transform"][-2:] = [x, 0]
    return group


def move(item, x, y):
    item["transform"][-2:] = [x, y]
    return item


def panel(parent, name, x, y, w, h, radius, color):
    frame = clone(parent, node(261648), empty=True)
    frame.update(name=name, width=w, height=h)
    frame["corners"]["radii"] = [radius] * 4
    return ink(move(frame, x, y), color)


# Chat and voice → Broadcast · #184 → Broadcast · Live · desktop.
# The built details popover is 456 px wide in both desktop and compact
# layouts. Only its measurement changes. Keep Voice and LIVE underneath.
scenes = section("→ Chat and voice · Share details · #197, #198", 0, 4512, 996)
states = [
    ("Idle", 0, "Idle"),
    ("Measuring", 1, "Measuring…"),
    ("Live metrics", 1, "30 FPS  ·  7.8 Mb/s"),
]
frames = []
counts = []
for index, (state, audience, metrics) in enumerate(states):
    frame = move(clone(scenes, node(261493)), 48 + index * 1488, 48)
    frame["name"] = f"Share details · {state} · desktop"
    frames.append(frame)
    menu = panel(frame, "Share details", 18, 620, 456, 153, 12, "Panel")
    label(menu, "Screen 1", 16, 15, 260, 3, "Ink")
    counts.append(label(menu, f"LIVE · {audience} watching", 286, 18, 154, 5, "Mint", align="right"))
    label(menu, f"1080p  ·  {metrics}  ·  Sound off", 16, 48, 424)
    divider = move(clone(menu, node(135883)), 16, 84)
    divider["width"] = 424
    for col, name in enumerate(("Quality", "Change source", "Stop sharing")):
        action = panel(menu, name, 16 + col * 144, 101, 136, 36, 8, "Raised")
        label(action, name, 0, 8, 114 if col == 0 else 136, 5, "Ink", align="center")
        if col == 0:
            arrow = clone(action, node(261527))
            arrow["transform"] = [2 / 3, 0, 0, 2 / 3, 91, 10]
            ink(kids(arrow)[0], "Ink", "stroke")

# Prototype-only shortcuts. No new control or focus change in the app.
for index, frame in enumerate(frames):
    following = frames[(index + 1) % len(frames)]
    link(counts[index], following)
    link(frame, following, "ArrowRight")
    link(frame, frames[index - 1], "ArrowLeft")
page["flows"].append({
    "name": "Idle sharing",
    "start": frames[0]["id"],
    "description": "Use Left and Right or select the viewer count to see a viewer join, receive video and leave.",
})

# Keep proposed rules on the draft until the maintainer approves the states.
rules = section("→ Interaction plan · Live sharing bar · #198", 4624, 928, 642)
card = move(clone(rules, node(135881)), 44, 56)
card["name"] = "When nobody is watching"
copy = [
    "When nobody is watching",
    "No viewers",
    "Keep the share LIVE and show 0 watching. Replace the measurement with Idle, even if the last viewer just left and an earlier FPS value is still available. Keep the source, quality and sound controls available.",
    "A viewer joins",
    "Show Measuring… until there is a fresh measurement for this audience. Then show the actual FPS and bitrate. Keep the panel open and leave focus where it is.",
    "A viewer leaves",
    "If anyone is still watching, keep the measurements. When the last viewer leaves, return to Idle. Pausing the share or losing the source still shows the existing recovery controls.",
    "Try the draft",
    "Use Left and Right or select the viewer count to cycle through the three examples. In the app these updates are automatic. The same wording applies at compact width.",
]
texts = [item for item in kids(card) if item["type"] == "text"]
for item, text in zip(texts, copy, strict=True):
    item.update(name=text, characters=text)
save()
