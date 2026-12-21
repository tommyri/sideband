"""Publish the approved release history on the Updates and build route (#169)."""

from pathlib import Path

from voice_figcraft import (
    box, clone, doc, kids, label, link, new_page, node, nodes, part, save, walk,
)

TITLE = "Drafts · Release history (#169)"
NAME = "Release history · #169"


def publish(page):
    screens, plan = kids(page)
    for size in ("desktop", "compact"):
        offer = part(screens, f"History · Update available · {size}")
        during = part(screens, f"History · History during update · {size}")
        original = part(source, f"Update · Update available · {size}")
        download = part(source, f"Update · Downloading · {size}")
        for frame in (offer, during):
            panel = part(part(frame, "Settings"), "Update settings")
            link(part(panel, "Download update"), download)
        # Keep the existing update walkthrough and its call transitions usable.
        old_panel = part(part(original, "Settings"), "Update settings")
        new_panel = part(part(offer, "Settings"), "Update settings")
        history = part(new_panel, "Release history")
        for item in kids(old_panel):
            if item["transform"][5] >= history["transform"][5]:
                item["transform"][5] += 52
        link(clone(old_panel, history), during)
    for section, dest in ((screens, node(8644)), (plan, node(1849))):
        assert not any(c["name"] == NAME for c in kids(dest)), "Replay before publication"
        y = max(c["transform"][5] + c["height"] for c in kids(dest)) + 180
        section.update(name=NAME, parent=dest["id"])
        section["transform"][4:] = [0, y]
        dest["children"].append(section["id"])
        starts = [flow for flow in page["flows"] if flow["start"] in section["children"]]
        for flow in starts:
            flow["description"] = NAME
        dest["flows"] = starts + dest.get("flows", [])
        print(dest["name"], NAME, len(starts), "starting points", flush=True)
    doc["pages"].remove(page["id"])
    del nodes[str(page["id"])]
    doc["current_page"] = 8644
    save()


# Move the reviewed layers intact, including any comments. Draw them only
# when replaying on a base workspace without the draft.
source = part(node(8644), "Updates during voice · #169")
for root in doc["pages"]:
    if node(root)["name"] == TITLE:
        publish(node(root))
        raise SystemExit

page = new_page(TITLE)
releases = []
# Use the same releases on replay, even after the next version ships.
directory = Path(__file__).resolve().parents[2] / "releases"
for version in ("0.1.4-alpha.5", "0.1.4-alpha.4", "0.1.4-alpha.3", "0.1.4-alpha.2", "0.1.4-alpha.1"):
    path = directory / f"{version}.md"
    title, date, *sections = path.read_text().strip().split("\n\n")
    releases.append((path.stem, title.removeprefix("# "), date, sections))


def section(theme, y, w, h):
    group = clone(page, source, True)
    group.update(name=f"→ {theme} · Release history · #169", width=w, height=h)
    group["transform"][4:] = [0, y]
    return group


def start(frame):
    page["flows"].append({
        "name": frame["name"], "start": frame["id"],
        "description": node(frame["parent"])["name"],
    })


def remove(parent, child):
    parent["children"].remove(child["id"])
    for it in list(walk(child)):
        del nodes[str(it["id"])]


states = ["Updates", "All releases", "Installed", "Earlier release", "Update available", "History during update"]
screens = section("Settings", 0, 2380, 1000 * len(states) + 50)
plan = section("Interaction plan", screens["height"] + 120, 1540, 940)
board = box(plan, "Browse past releases", 50, 64, 1440, 800, "Canvas")
label(board, board["name"], 42, 32, 1300, 1, "Ink")
start(board)
for i, (name, note) in enumerate([
    ("Updates", "Release history opens inline above Update channel, even offline. The rest of the page moves down. The existing Settings pane scrolls as one."),
    ("All releases", "List bundled desktop releases newest first, across channels. Mark only an exact version match as Installed. Browsing never checks for updates or changes your channel."),
    ("Installed", "Select a version to expand its changes. Enter and Space work on each disclosure. Keep focus on the control. Select it again to collapse."),
    ("Earlier release", "Read an older version the same way. More than one can stay open. The prototype shows the page scrolled to an earlier entry. Escape closes Settings as usual."),
    ("Update available", "Keep the current update and its Release notes above the history. Opening history leaves downloads and calls alone. This example shows alpha.4 with alpha.5 offered."),
    ("History during update", "Alpha.4 stays marked Installed while alpha.5 is available. Collapse history to return to the same update offer. The remaining update controls are shown for context."),
]):
    y = 102 + i * 110
    box(board, "Divider", 42, y, 1356, 1, "Edge")
    label(board, name, 42, y + 20, 240, 3, "Ink")
    label(board, note, 290, y + 20, 770, 4, lines=3)

for size, x in [("desktop", 50), ("compact", 1550)]:
    template = part(source, f"Update · Update available · {size}")
    frames = {}
    for i, state in enumerate(states):
        frame = clone(screens, template)
        frame["name"] = f"History · {state} · {size}"
        frame["transform"][4:] = [x, 64 + i * 1000]
        frames[state] = frame
        start(frame)
        button = box(board, size, 1090 if size == "desktop" else 1250, 120 + i * 110, 148, 36, "Raised", 8)
        label(button, size.capitalize(), 0, 8, 148, 5, "Ink", align="center")
        link(button, frame)

    for state, frame in frames.items():
        shell = part(frame, "Settings")
        panel = part(shell, "Update settings")
        w = panel["width"]
        offer = state in ("Update available", "History during update")
        expanded = state not in ("Updates", "Update available")
        if not offer:
            nav = part(shell, "Updates and build")
            remove(nav, part(nav, "Update available"))
        close = part(part(template, "Settings"), "Close")["interactions"][0]
        dest = node(close["actions"][0]["dest"])
        link(part(shell, "Close"), dest)
        link(frame, dest, "Escape")
        # Preserve the approved channel choices and the pending offer.
        items = kids(panel)
        channel = next(i for i, item in enumerate(items) if item["name"] == "Update channel")
        offset = items[channel - 1]["transform"][5]
        y = offset + 8 if offer else 42
        for i, item in enumerate(items):
            if i == 0 or (offer and i < channel):
                continue
            if expanded or i < channel - 1:
                remove(panel, item)
            else:
                item["transform"][5] += y + 44 - offset
        toggle = box(panel, "Release history", 0, y, w, 36, "Canvas")
        label(toggle, "▾" if expanded else "▸", 0, 8, 16, 5, "Mint")
        label(toggle, "Release history", 18, 8, w - 18, 5, "Mint")
        if offer:
            link(toggle, frames["Update available" if expanded else "History during update"])
        else:
            link(toggle, frames["Updates" if expanded else "All releases"])
        if state == "Updates":
            label(panel, "Build information", 0, 293, w, 3, "Ink")
            for i, (key, value) in enumerate([
                ("Version", "0.1.4-alpha.5"), ("Platform", "macOS · aarch64"),
                ("Build channel", "Alpha"), ("Revision", "50afd91"), ("Origin", "GitHub Actions"),
            ]):
                label(panel, key, 0, 330 + 25 * i, 152)
                label(panel, value, 160, 330 + 25 * i, w - 160, 5, "Ink")
        if not expanded:
            continue
        y += 42
        first = 3 if state == "Earlier release" else int(offer)
        for j, (version, title, date, sections) in enumerate(releases[first:], first):
            if y >= panel["height"]:
                break
            opened = (j == 0 and state == "Installed") or (j == 3 and state == "Earlier release")
            row = box(panel, version, 0, y, w, 66, "Panel", 8)
            label(row, "▾" if opened else "▸", 12, 22, 16, 5, "Mint")
            label(row, version, 34, 10, 120, 5, "Ink")
            if j == (1 if offer else 0):
                label(row, "Installed", 158, 10, 90, 6, "Mint")
            label(row, date, w - 163, 10, 148, align="right")
            label(row, title, 34, 35, w - 46)
            if opened:
                link(row, frames["All releases"])
            elif not offer and j in (0, 3):
                link(row, frames["Installed" if j == 0 else "Earlier release"])
            y += 72
            if opened:
                for heading, bullets in zip(sections[::2], sections[1::2]):
                    if y >= panel["height"]:
                        break
                    label(panel, heading[3:], 14, y + 8, w - 28, 5, "Ink")
                    y += 36
                    for bullet in bullets.splitlines():
                        if y >= panel["height"]:
                            break
                        label(panel, "•", 14, y, 14)
                        label(panel, bullet[2:], 30, y, w - 44, lines=2)
                        y += 26 if len(bullet[2:]) <= (64 if size == "compact" else 85) else 46
                y += 10

for item in walk(page):
    for event in item.get("interactions", []):
        for action in event["actions"]:
            assert node(action["dest"])["type"] == "frame"
publish(page)
