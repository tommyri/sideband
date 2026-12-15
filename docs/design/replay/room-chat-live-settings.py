"""Replay approved #101 and draft #156. Use --approve-settings after design review."""
from copy import deepcopy
from io import BytesIO
import json
import sys
from pathlib import Path
import zipfile

WORKSPACE = Path("docs/design/Sideband workspace.figcraft")
TITLE = "Drafts · Live settings (#156)"
SETTINGS_APPROVED = "--approve-settings" in sys.argv

with zipfile.ZipFile(WORKSPACE) as archive:
    entries = [(entry, archive.read(entry)) for entry in archive.infolist()]
doc = json.loads(next(raw for entry, raw in entries if entry.filename == "document.json"))
nodes = doc["nodes"]


def node(key):
    return nodes[str(key)]


def remove(key):
    for child in nodes.pop(str(key)).get("children", []):
        remove(child)


for key in doc["pages"][:]:
    if node(key)["name"] in (TITLE, "Drafts · Room chat and live settings (#101, #156)"):
        doc["pages"].remove(key)
        remove(key)
        if max(map(int, nodes)) < key:
            doc["next_id"] = key

assert node(1250)["name"] == "Voice room · before joining"
assert node(38843)["name"] == "Server settings · Reactions · edited · compact"
assert node(28353)["name"] == "Profile-first join"


def clone(source, parent=None, *, skip=(), empty=False, parts=None):
    item = deepcopy(node(source))
    key = doc["next_id"]
    doc["next_id"] += 1
    nodes[str(key)] = item
    item["id"] = key
    if parts is not None:
        parts[source] = item
    if parent is not None:
        item["parent"] = parent["id"]
        parent["children"].append(key)
    # Each prototype has its own links. Preserve normal layout and color bindings.
    for field in ("interactions", "reactions"):
        item.pop(field, None)
    item.get("bound", {}).pop("visible", None)
    children = item.get("children", [])
    if children:
        item["children"] = []
        if not empty:
            for child in children:
                if child not in skip:
                    clone(child, item, skip=skip, parts=parts)
    if item["type"] == "instance" and len(item.get("children", [])) == 1:
        label = node(item["children"][0]).get("characters")
        if label:
            for prop in ("Label", "Value"):
                if prop in item.get("props", {}):
                    item["props"][prop] = label
    return item


def at(item, x, y):
    item["transform"] = [1, 0, 0, 1, x, y]
    return item


def text(item, label, width=None):
    item.update(name=label, characters=label)
    if width is not None:
        item["width"] = width
    parent = node(item["parent"])
    for prop in ("Label", "Value"):
        if prop in parent.get("props", {}):
            parent["props"][prop] = label
    return item


if not SETTINGS_APPROVED:
    draft = clone(1964, empty=True)
    draft.update(name=TITLE, flows=[])
    doc["pages"].append(draft["id"])
    doc["current_page"] = draft["id"]


def section(target, label, x, y, width, height):
    approved = label.endswith("#101") or SETTINGS_APPROVED
    page = node(target) if approved else draft
    if approved:
        assert all(node(i)["name"] != label for i in page["children"]), "Already promoted"
        y = max(node(i)["transform"][5] + node(i)["height"] for i in page["children"]) + 120
        x = -40
    else:
        label = f"→ {node(target)['name']} · {label}"
    group = at(clone(18068, page, empty=True), x, y)
    group.update(name=label, width=width, height=height)
    return group


def screen(group, source, label, x, y, skip=()):
    parts = {}
    frame = at(clone(source, group, parts=parts, skip=skip), x, y)
    frame["name"] = label
    return parts


def flow(start, description):
    page = node(node(start["parent"])["parent"])
    page["flows"].append(dict(name=start["name"], start=start["id"], description=description))


def link(control, target):
    control["interactions"] = [{
        "trigger": {"type": "onClick"}, "actions": [{"type": "navigate", "dest": target["id"]}],
        "transition": {"type": "instant"}, "duration_ms": 300, "easing": "easeOut",
    }]


def action(parent, label, x, y, width, target):
    control = at(clone(7457, parent), x, y)
    control.update(name=label, type="instance", component=7457, source=7457,
                   props={"Label": label}, width=width)
    control.pop("prop_order", None)
    control.pop("description", None)
    text(node(control["children"][0]), label, width)
    node(control["children"][0])["source"] = 7458
    link(control, target)


def board(group, x, title, rows):
    parts = {}
    frame = at(clone(28353, group, parts=parts), x, 40)
    frame["name"] = title
    text(parts[28354], title, 784)
    for index, (heading, detail) in enumerate(rows):
        text(parts[28356 + index * 3], heading, 784)
        text(parts[28357 + index * 3], detail)


def sidebar(parent, joined=False):
    parts = {}
    tree = clone(1339 if joined else 1262, parent, parts=parts)
    add_members(parts, tree, joined)


def add_members(parts, tree, joined=False):
    parts[1364 if joined else 1285]["transform"][5] = 531 if joined else 487
    for source in (29134, 29135, 29136) if joined else (29134, 29135):
        clone(source, tree)


if not any(node(i)["name"] == "Room chat · #101" for i in node(1)["children"]):
    rooms = section(1, "Room chat · #101", 0, 0, 3200, 2620)
    desktop = screen(rooms, 1250, "Room preview · desktop", 40, 40)
    chat = screen(rooms, 224, "Room chat · desktop", 1520, 40, skip=(236, 270))
    add_members(desktop, desktop[1262])
    sidebar(chat[224])
    clone(1296, chat[269])
    clone(273, desktop[1295])
    text(chat[271], "Green Room", 240)
    text(chat[325], "Message Green Room")
    action(desktop[1295], "Room chat", 750, 22, 122, chat[224])
    action(chat[269], "Voice room", 750, 22, 122, desktop[1250])
    flow(desktop[1250], "Open Room chat, then Voice room. Neither action changes audio.")

    call = screen(rooms, 1327, "Room preview · desktop in call", 40, 980)
    talk = screen(rooms, 224, "Room chat · desktop in call", 1520, 980, skip=(236, 270))
    add_members(call, call[1339], True)
    sidebar(talk[224], True)
    clone(1296, talk[269])
    clone(273, call[1374])
    text(talk[271], "Green Room", 240)
    text(talk[325], "Message Green Room")
    talk[319]["transform"][5] -= 77
    dock = {}
    clone(1414, talk[224], parts=dock)
    action(call[1374], "Room chat", 750, 22, 122, talk[224])
    action(talk[269], "Voice room", 750, 22, 122, call[1327])
    link(desktop[1324], call[1327])
    link(call[1435], desktop[1250])
    link(dock[1435], chat[224])
    flow(talk[224], "Mina, Owen and Alex are in Green Room. Voice room returns to the live call preview.")


    def compact(preview, conversation, label, x):
        p = screen(rooms, preview, f"Room preview · {label}", x, 1920)
        c = screen(rooms, conversation, f"Room chat · {label}", x + 790, 1920)
        text(p[preview + 4], "Night Shift", 105)
        text(p[preview + 14], "Voice room in Night Shift", 300)
        text(c[conversation + 5], "Green Room", 182)
        clone(1067, p[preview + 1])
        action(p[preview + 1], "Room chat", 264, 15, 122, c[conversation])
        action(c[conversation + 1], "Voice room", 264, 15, 122, p[preview])
        flow(p[preview], "Switch between chat and the same room at 760 × 600.")
        return p


    idle = compact(1467, 1061, "compact", 40)
    joined = compact(1500, 986, "in call", 1620)
    link(idle[1497], joined[1500])
    link(joined[1561], idle[1467])

    plan = section(1849, "Room chat · #101", 0, 4160, 920, 610)
    board(plan, 40, "Room chat and voice", [
        ("Opening a room", "Room chat opens the conversation. Voice room returns to the preview. Focus the heading and keep drafts. People in voice appear under the room in Channels, including yourself when joined."),
        ("Joining audio", "Only Join voice starts a call. Chat works before and during a call. A call in another room stays connected. Keep the call dock available at compact widths."),
        ("Finding messages", "Search, links and notifications open the conversation at the message. Show unread and mention counts in the channel list. Viewing a preview alone leaves messages unread."),
        ("Access and history", "Require room chat support and View channel. Send messages and Attach files govern posting. Keep history when a room empties. Losing access closes its chat."),
    ])


admin = section(8798, "Live settings · #156", 0, 0, 3240, 1320)
profile = screen(admin, 38808, "Server settings · changed by Mina", 40, 40)
limits = screen(admin, 38843, "Reaction limits · changed by Mina", 840, 40)
merged = screen(admin, 38808, "Server settings · combined draft", 2440, 40)
combined = screen(admin, 38843, "Reaction limits · combined draft", 2440, 680)
at(limits[38843], 40, 680)
for parts in (profile, limits, merged, combined):
    offset = 35 if parts is limits or parts is combined else 0
    text(parts[38841 + offset], "Connected members see name and icon changes immediately. Your local server label stays the same.")
    text(parts[38828 + offset], "5", 32)
    if parts is not profile:
        text(parts[38812 + offset], "Closed")
        text(parts[38814 + offset], "New accounts cannot register, even with an invite. Existing members can still sign in.")
    if not offset:
        text(parts[38823], "20", 32)
merged[38815].pop("opacity")
text(combined[38863], "4", 32)


def move_down(parent, start):
    for key in parent["children"]:
        item = node(key)
        if item["transform"][5] >= start:
            item["transform"][5] += 76


def notice(parent, x, y, subject, target):
    panel = at(clone(38811, parent, empty=True), x, y)
    panel.update(name="Changed by another admin", height=62)
    text(at(clone(38856, panel), 14, 10), f"Mina changed {subject} at 14:32.", 488)
    text(at(clone(38868, panel), 14, 32), "Your edits are still here. Compare them before saving.", 472)
    action(panel, "Review changes", 502, 13, 154, target)


def choice(parent, label, x, y, selected):
    panel = at(clone(38811, parent, empty=True), x, y)
    panel.update(name=label, width=328, height=44)
    ring = at(clone(1697, panel), 14, 14)
    ring.update(name="Selected" if selected else "Unselected", width=16, height=16, inner=0.74)
    if selected:
        panel.update(strokes=ring["fills"])
        panel["bound"]["stroke"] = "VariableID:12"
        at(clone(1697, panel), 18, 18).update(width=8, height=8)
    else:
        ring.update(fills=node(38820)["fills"], bound={"fill": "VariableID:8"})
    text(at(clone(38812, panel), 42, 12), label, 276)
    return panel


def review(x, reactions, ready, source, result):
    name = "Reaction limits" if reactions else "Server settings"
    state = "choices ready" if ready else "review changes"
    parts = screen(admin, 38808, f"{name} · {state}", x, 680 if reactions else 40,
                   skip=tuple(node(38810)["children"]))
    panel = parts[38810]
    height = 430 if reactions else 550
    panel.update(name=f"Review {name.lower()}", height=height)
    at(panel, 20, (600 - height) // 2)
    text(at(clone(38819, panel), 25, 24), f"Review {name.lower()}", 670)
    text(at(clone(38820, panel), 25, 60), "Choose what to keep. You can save after reviewing your draft.", 670)
    rows = [
        ("Different emoji per message", "20", "40", "24", "Both changed"),
        ("Reactions per member", "5", "5", "4", "Server changed"),
    ] if reactions else [
        ("Server name", "Night Shift", "Friday Crew", "Friday Games", "Both changed"),
        ("Description", "A place for friends", "Weekly rehearsals", "A place for friends", "You changed"),
        ("Registration", "Invite only", "Invite only", "Closed", "Server changed"),
    ]
    for i, (field, original, mine, theirs, hint) in enumerate(rows):
        top = 102 + i * 120
        text(at(clone(38856, panel), 25, top), field, 328)
        text(at(clone(38868, panel), 25, top + 22), f"{hint} · Was {original}", 328)
        if hint != "You changed":
            editor = "Owen (@owen) at 14:26" if i == 0 else "Mina (@mina) at 14:32"
            text(at(clone(38868, panel), 367, top + 22), editor, 328)
        local = choice(panel, f"Mine · {mine}", 25, top + 50, i == 0 and ready or hint == "You changed")
        choice(panel, f"Server · {theirs}", 367, top + 50, hint == "Server changed")
        if i == 0:
            pick = local
    action(panel, "Cancel", 405, height - 61, 116, source)
    save = at(clone(38866, panel), 537, height - 61)
    save["name"] = "Apply choices"
    text(node(save["children"][0]), "Apply choices", 158)
    if ready:
        link(save, result)
    else:
        save["opacity"] = 0.55
    return parts[38808], pick


def compare(reactions, source, result):
    waiting, pick = review(840, reactions, False, source, result)
    ready, _ = review(1640, reactions, True, source, result)
    link(pick, ready)
    flow(source, "Review changes, choose Mine for the first field and apply. The combined draft still needs a save.")
    return waiting


move_down(profile[38810], 113)
notice(profile[38810], 25, 113, "these settings", compare(False, profile[38808], merged[38808]))
move_down(limits[38845], 446)
move_down(limits[38853], 228)
limits[38853]["height"] += 76
limits[38866]["opacity"] = 0.55
notice(limits[38853], 0, 228, "reaction limits", compare(True, limits[38843], combined[38843]))

plan = section(1849, "Live settings · #156", 0, 1440, 920, 610)
board(plan, 40, "Concurrent settings changes", [
    ("Refresh untouched fields", "Apply new values in place without moving focus or scrolling. Update the server name and icon on connected devices. Keep local names. Treat reactions as a separate form."),
    ("Show who changed each field", "Keep the draft. Show the last save above its button. For each changed server value, show its own editor, selectable @username and local time. Include the date for older edits. Use “Editor unknown” if unavailable."),
    ("Review changes", "Disable the affected save. Compare Mine and Server with the original, including icon previews. Preselect independent edits. Require a choice for each differing edit to the same field. Keep matching edits once."),
    ("Apply choices", "Update only this draft. Save separately. Cancel or Escape keeps edits intact. New changes reset the comparison. A stale save keeps edits and offers review."),
])
if SETTINGS_APPROVED:
    doc["current_page"] = 1

output = BytesIO()
with zipfile.ZipFile(output, "w") as archive:
    for entry, raw in entries:
        if entry.filename == "document.json":
            raw = json.dumps(doc, ensure_ascii=False, separators=(",", ":")).encode()
        archive.writestr(entry, raw)
WORKSPACE.write_bytes(output.getvalue())
