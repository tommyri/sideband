"""Replay inline emoji and text moderation in the shared FigCraft workspace."""
from copy import deepcopy
from io import BytesIO
import json
from pathlib import Path
import zipfile

from display_settings import LIGHT, rgb

TITLE = "Drafts · Inline emoji and text moderation (#157, #83)"
WORKSPACE = Path(__file__).resolve().parents[1] / "Sideband workspace.figcraft"
with zipfile.ZipFile(WORKSPACE) as archive:
    entries = [(entry, archive.read(entry)) for entry in archive.infolist()]
doc = json.loads(next(raw for entry, raw in entries if entry.filename == "document.json"))
nodes = doc["nodes"]


def node(key):
    return nodes[str(key)]


def remove(key):
    for child in nodes.pop(str(key)).get("children", []):
        remove(child)


assert not any(node(key)["name"] == "Inline emoji · #157"
               for key in node(1)["children"]), "Already promoted"
for page in doc["pages"][:]:
    if node(page)["name"] == TITLE:
        assert all(node(s)["name"].endswith((" · #157", " · #83")) for s in node(page)["children"])
        doc["pages"].remove(page)
        remove(page)
        if max(map(int, nodes)) < page:
            doc["next_id"] = page

colors = {v["name"]: (v["id"], next(iter(v["values"].values()))["value"])
          for v in doc["variables"]["variables"]
          if v["collection"] == "VariableCollectionId:1" and v["resolvedType"] == "color"}


def paint(item, token, field="fill"):
    ref, color = colors[token]
    item.setdefault("bound", {})[field] = ref
    item[field+"s"] = [dict(type="solid", color=color, opacity=1, visible=True, blend="normal")]
    return item


def clone(source, parent=None, *, empty=False, parts=None, skip=()):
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
    for prop in ("interactions", "reactions"):
        item.pop(prop, None)
    item.get("bound", {}).pop("visible", None)
    if "children" in item:
        children, item["children"] = item["children"], []
        if not empty:
            for child in children:
                if child not in skip:
                    clone(child, item, parts=parts, skip=skip)
    return item


def at(item, x, y):
    item["transform"] = [1, 0, 0, 1, x, y]
    return item


def text(item, label, width):
    item.get("bound", {}).pop("characters", None)
    item.update(name=label, characters=label, width=width)
    parent = node(item["parent"])
    if "Label" in parent.get("props", {}):
        parent["props"]["Label"] = label
    return item


def label(parent, title, x, y, width, source=38868, token=None):
    obj = text(at(clone(source, parent), x, y), title, width)
    return paint(obj, token) if token else obj


draft = clone(1964, empty=True)
draft.update(name=TITLE, flows=[])
doc["pages"].append(draft["id"])
doc["current_page"] = draft["id"]
frames, links = {}, []


def flow(key, description):
    frame = frames[key]
    draft["flows"].append(dict(name=frame["name"], start=frame["id"], description=description))


def link(item, target):
    if target:
        links.append((item, target))
    return item


def button(parent, title, x, y, width, target=None, *, primary=False, disabled=False):
    obj = at(clone(38866 if primary else 43895, parent), x, y)
    obj.update(name=title, width=width)
    text(node(obj["children"][0]), title, width)
    if disabled:
        obj["opacity"] = .55
        return obj
    return link(obj, target)


def box(parent, name, x, y, w, h, token="Raised", *, edge=None, radius=8):
    item = at(clone(43874, parent, empty=True), x, y)
    item.update(name=name, width=w, height=h)
    item["corners"]["radii"] = [radius]*4
    paint(item, token)
    if edge:
        paint(item, edge, "stroke")
    return item


def line(parent, x, y, w, h=1, color="Edge"):
    obj = at(clone(44736, parent), x, y)
    obj.update(width=w, height=h)
    return paint(obj, color)


def board(group, x, y, title, rows):
    parts = {}
    frame = at(clone(28353, group, parts=parts), x, y)
    frame["name"] = title
    text(parts[28354], title, 784)
    for i, (name, body) in enumerate(rows):
        text(parts[28356+i*3], name, 784)
        text(parts[28357+i*3], body, 784)
    return frame


def section(title, y, w, h):
    group = at(clone(18068, draft, empty=True), 0, y)
    group.update(name=f"→ {title}", width=w, height=h)
    return group


def light(item):
    for field, variable in list(item.get("bound", {}).items()):
        token = next((t for t in LIGHT if colors[t][0] == variable), None)
        if token:
            del item["bound"][field]
            item[field+"s"][0]["color"] = rgb(LIGHT[token])
    for child in item.get("children", []):
        light(node(child))


def body(p, title, x, y, w, color="Secondary", bold=False):
    obj = label(p, title, x, y, w, 38856 if bold else 38868, color)
    obj.update(auto_resize="height")
    return obj


def heading(p, title, x, y, w=658):
    return label(p, title, x, y, w, 52882)


def field(p, title, x, y, w, target=None, menu=False, invalid=False):
    elem = at(clone(44730, p, empty=True), x, y)
    elem.update(name=title, width=w)
    if invalid:
        paint(elem, "Alert", "stroke")
    body(elem, title, 12, 11, w - 40, "Ink", True)
    if menu:
        at(clone(44732, elem), w-26, 19)
    return link(elem, target)


def screen(group, key, name, x, y, source=32001, skip=()):
    parts = {}
    root = at(clone(source, group, parts=parts, skip=skip), x, y)
    root["name"] = name
    assert key not in frames
    frames[key] = root
    return root, parts


emoji = section("Chat and voice · Inline emoji · #157", 0, 4480, 1920)
compact = section("Chat and voice · Writing on compact screens · #157", 2040, 4040, 1320)
typing = section("Interaction plan · Inline emoji · #157", 3480, 1840, 620)
timeouts = section("Chat and voice · Text timeouts · #83", 4220, 4040, 1320)
roles = section("Server administration · Time out members · #83", 5660, 1640, 680)
settings = section("Chat and voice · Slow mode · #83", 6460, 3240, 1320)
waiting = section("Chat and voice · While waiting · #83", 7900, 3120, 2560)
policies = section("Interaction plan · Text moderation · #83", 10580, 1840, 620)


def selection(p, x, w):
    highlight = box(p, "Selected text and emoji", x, 19, w, 28, "Focus", radius=3)
    highlight["opacity"] = .36


def caret(p, x):
    line(p, x, 21, 2, 24, "Ink")["name"] = "Insertion point"


def writing(p, state):
    def run(value, x, w):
        return label(p, value, x, 21, w, 32048, "Ink")

    def image(source, x):
        return at(clone(source, p), x, 22)

    if state == "suggest":
        run("Final mix :ta", 150, 134)
        caret(p, 244)
    elif state in ("caret", "edit", "selection", "paste"):
        if state == "selection":
            selection(p, 192, 90)
        run("Final mix", 150, 76)
        image(29772, 224)
        if state in ("selection", "paste"):
            image(29788, 254)
            run("is ready", 282, 85)
            if state == "paste":
                caret(p, 343)
        else:
            caret(p, 249)
    elif state == "removed":
        run("Final mix", 150, 76)
        image(29772, 224)
        run(":nightshift: is ready", 254, 220)
        caret(p, 402)
    elif state == "code":
        run("Use `:tapeloop:` to get", 150, 202)
        image(29772, 327)
        caret(p, 352)
    elif state in ("picker", "inserted"):
        run("Soundcheck at 8", 150, 150)
        if state == "inserted":
            image(29788, 284)
            caret(p, 309)
    elif state == "empty":
        label(p, "Write a message…", 150, 21, 230, 32048, "Muted")
    else:
        run("I’ll bring the recorder", 150, 180)
        image(29772, 314)
        caret(p, 339)


def chat(group, key, name, x, y, state, *, wide=False, target=None, wait=None, send=None):
    source, composer, tools = (29633, 29731, 29741) if wide else (32001, 32042, 32052)
    root, parts = screen(group, key, name, x, y, source, (29838, 32080, 29737, 32048, 29738, 32049))
    p = parts[composer]
    if not wide and state != "picker":
        parts[tools].pop("fills", None)
        parts[tools].get("bound", {}).pop("fill", None)
    w = p["width"]
    left, bottom = (364, 806) if wide else (18, 516)
    if target:
        if wide:
            at(p, left, bottom-42)
        else:
            at(parts[32040], 0, bottom-42)
            for i in (32040, 32041):
                parts[i]["height"] += 42
        p["height"] += 42
        for j in p["children"]:
            node(j)["transform"][5] += 42
        if target == "reply":
            clone(10973, p)
            label(p, "Replying to Mina", 42, 10, 120, 10974)
            label(p, "Soundcheck moved to 20:00 :soundcheck:", 168, 10, w-226, 10975)
        else:
            label(p, "Editing message", 18, 10, 160, 10974)
            parts[29732 if wide else 32043]["opacity"] = .45
        cancel = "posted" if wide else "posted-small"
        if target == "reply":
            cancel = "empty-wide" if wide else "empty"
        link(at(clone(10976, p), w-45, 1), cancel)
        line(p, 12, 42, w-24)
        bottom -= 42
    if state != "empty":
        paint(p, "Focus", "stroke")
    send_button = at(clone(29738 if wait or state == "empty" else 32049, p),
                     w-97, 54 if target else 12)
    if target == "edit":
        send_button["width"] = 116
        send_button["transform"][4] -= 32
        text(node(send_button["children"][1]), "Save edit", 74)
        send_button["name"] = "Save edit"
    link(send_button, send)
    count = len(p["children"])
    writing(p, state)
    if target:
        for child in p["children"][count:]:
            node(child)["transform"][5] += 42
    if wait:
        reason = wait == "timeout"
        h = 68 if reason else 42
        notice = box(root, "Posting restriction", left, bottom-h-8, w, h,
                     "Rose tint" if reason else "Raised")
        if reason:
            body(notice, "You’re timed out until 18:20 today", 16, 10, w-32, "Alert", True)
            body(notice, "Repeated posts during soundcheck", 16, 36, w-32, "Ink")
        else:
            body(notice, "Slow mode   ·   You can send again in 12 seconds", 16, 11, w-32, "Ink", True)
        link(notice, "ready" + ("-wide" if wide else ""))
    if state == "suggest":
        menu = {}
        clone(41358, root, parts=menu)
        link(menu[41360], "caret")
    if state == "picker":
        picker = {}
        clone(32080, root, parts=picker)
        link(picker[32121], "inserted")
        link(parts[tools], "inserted")
    if state == "inserted":
        link(parts[tools], "picker")
    if key in ("posted", "edit", "posted-small", "edit-small"):
        msg = {}
        row = at(clone(29810, root, parts=msg, skip=(29816,)), 364 if wide else 24, 557 if wide else 280)
        row["width"] = 1016 if wide else 712
        text(msg[29815], "18:10", 42)
        label(row, "Final mix", 50, 25, 76, 32048)
        at(clone(29772, row), 124, 26)
        if state == "empty":
            link(row, "edit" if wide else "edit-small")
    return root, parts


for i, (key, title, state, send) in enumerate([
    ("suggest", "Suggestions", "suggest", None),
    ("caret", "Caret", "caret", "posted"),
    ("selection", "Selection", "selection", None),
    ("edit", "Edit", "edit", "posted"),
    ("posted", "Sent", "empty", None),
    ("empty-wide", "New message", "empty", None),
]):
    root, parts = chat(emoji, key, "Inline emoji · " + title + " · desktop",
                       40+1480*(i % 3), 40+940*(i // 3), state, wide=True,
                       target="edit" if key == "edit" else None, send=send)
    if key == "empty-wide":
        link(parts[29731], "suggest")
    if key == "caret":
        link(parts[29731], "selection")
    if key == "selection":
        link(parts[29731], "caret")
flow("suggest", "Choose the tape, send the message and select the sent row to simulate editing.")
flow("selection", "Inspect a selection across two custom emoji. Copy keeps their names.")

for i, (key, title, state) in enumerate([
    ("picker", "Picker", "picker"), ("inserted", "Caret", "inserted"),
    ("paste", "Pasted", "paste"), ("removed", "Removed", "removed"),
    ("code", "Code", "code"), ("reply", "Reply", "reply"),
    ("small-select", "Selection", "selection"), ("empty", "New message", "empty"),
    ("edit-small", "Edit", "edit"), ("posted-small", "Sent", "empty"),
]):
    target = {"reply": "reply", "edit-small": "edit"}.get(key)
    root, parts = chat(compact, key, "Inline emoji · " + title + " · compact",
                       40+800*(i % 5), 40+640*(i // 5), state, target=target,
                       send="posted-small" if target == "edit" else None)
    if key in ("paste", "removed", "empty"):
        link(parts[32042], {"paste": "removed", "removed": "paste", "empty": "paste"}[key])
    if key == "empty":
        link(parts[32052], "picker")
    if key in ("picker", "paste", "code", "reply", "small-select", "edit-small"):
        flow(key, {"picker": "Choose the moon. Emoji returns to the picker.",
                   "paste": "Select the field to simulate removal of the moon from the server."}.get(
                       key, "Inspect the composer at 760 × 600."))

board(typing, 40, 40, "Write with server emoji", [
    ("Insert at the caret", "Choose a server emoji in the picker or the suggestions, type its complete name between colons or paste plain text. Replace the selection and return focus to the editor. Keep the usual spacing for each insertion method."),
    ("Move, select and undo", "Arrows move across the whole image. Shift extends a selection. Backspace and Delete remove an adjacent image in one step. Undo and redo restore the exact text and selection. Wait for input composition to finish."),
    ("Copy and paste", "Copy and Cut put plain text on the clipboard, preserving :name: and line breaks. Never load an image from pasted markup. File paste and dropping a file keep the attachment flow."),
    ("Send or edit", "Keep the original text, length and server emoji references. Enter sends, Shift+Enter adds a line. The same rules apply to edits and replies. The quoted message stays plain text."),
])
board(typing, 940, 40, "Keep the draft intact", [
    ("Only this server", "Use the active server’s emoji set. Unknown names, standard shortcodes, mentions, Markdown and code stay as typed. Preserve code spans and fenced blocks. Keep the plain field when custom emoji are unavailable."),
    ("Removal and failure", "Keep the image’s place while it loads. If the image fails or the emoji is removed, show the original name. Preserve the selection and undo history. Never substitute an image from another server."),
    ("Return to a draft", "Keep the reply, pending files and draft scoped to the same server, membership and conversation. Reopen with the current catalog. A posting restriction can delay Send while the draft stays editable."),
    ("Keyboard and screen readers", "Announce each image by name. Keep it out of the Tab order. Respect reduced motion and emoji animation settings. Preserve the existing picker, suggestion keys, spell check and formatting shortcuts."),
])
def modal(group, slot, key, title, source, height, skip=()):
    root, _ = screen(group, key, title, 40+800*(slot % 4), 40+640*(slot // 4),
                     44727, (44729,))
    parts = {}
    if slot >= 8:
        at(root, 3240, 40+640*(slot-8))
    panel = at(clone(source, root, parts=parts, skip=skip), (760-node(source)["width"])/2, (600-height)/2)
    panel["height"] = height
    return panel, parts


def dropdown(p, choices, x, y, w, active):
    popup = box(p, "Options", x, y, w, 12+36*len(choices), "Raised", edge="Edge")
    for i, (value, action) in enumerate(choices):
        row = link(box(popup, value, 6, 6+36*i, w-12, 36,
                       "Hover" if i == active else "Raised", radius=5), action)
        body(row, value, 10, 8, w-40, "Ink", True)


# Member actions scroll at compact height. Keep identity and close visible.
root, parts = chat(timeouts, "members", "Time out · Members", 40, 40, "empty")
roster = {}
at(clone(11287, root, parts=roster), 430, 72)
link(roster[11314], "actions")
link(roster[11289], "closed")
root, parts = chat(timeouts, "closed", "Time out · Back in chat", 2440, 680, "empty")
link(parts[32010], "members")
for slot, key, title in [(1, "actions", "Member actions"), (5, "active", "Active"),
                         (8, "no-reason", "Active without reason")]:
    active = key != "actions"
    panel, parts = modal(timeouts, slot, key, "Time out · " + title,
                         11225, 560, (11234, 11235, 11237))
    link(parts[11230], "members")
    content = parts[11233]
    content["name"] = "Member actions · scrolled to moderation"
    content["height"] = 468
    for child in content["children"]:
        node(child)["transform"][5] -= 198 if active else 142
    if active:
        status = box(content, "Active timeout", 20, 277, 398, 64, "Rose tint")
        body(status, "Timed out until 18:20 today", 12, 9, 370, "Alert", True)
        body(status, "No reason given" if key == "no-reason" else "Repeated posts during soundcheck",
             12, 33, 370, "Ink")
    button(content, "Lift timeout…" if active else "Time out…",
           20, 351, 398, {"actions": "duration", "active": "lift", "no-reason": "lift-blank"}[key])
    for j, x in ((11253, 20), (11255, 224)):
        at(parts[j], x, 399)


for slot, key, title in [(2, "duration", "Duration"), (3, "choices", "Choose duration"),
                         (4, "reason", "With reason"), (6, "lift", "Lift early"),
                         (9, "lift-blank", "Lift without reason")]:
    lifting = key.startswith("lift")
    height = 278 if lifting else 406
    panel, parts = modal(timeouts, slot, key, "Time out · " + title, 12002, height,
                         (12008, 12009, 12010, 12011, 12013))
    back = {"lift": "active", "lift-blank": "no-reason"}.get(key, "actions")
    text(parts[12003], "Lift timeout for Alex Morgan?" if lifting else "Time out Alex Morgan?", 418)
    text(parts[12004], "@alex   ·   Night Shift", 420)
    link(parts[12005], back)
    if lifting:
        body(panel, "Alex can post again immediately. Channel slow mode still applies.", 20, 98, 470, "Ink", True)
        body(panel, "Timed out until 18:20 today", 20, 145, 460)
        body(panel, "No reason given" if key == "lift-blank" else "Repeated posts during soundcheck",
             20, 169, 460)
    else:
        body(panel, "Alex can still read, use voice and continue existing DMs. They can’t post or edit in channels, react or start new DMs.", 20, 96, 476, "Ink")
        body(panel, "Duration", 20, 150, 380, "Ink", True)
        field(panel, "10 minutes", 20, 175, 480, "choices" if key != "choices" else "back", True)
        body(panel, "Reason (optional)", 20, 234, 414, "Ink", True)
        reason = "Repeated posts during soundcheck" if key == "reason" else ""
        reason_field = field(panel, reason, 20, 259, 480, "reason" if not reason else None)
        reason_field["name"] = "Reason"
        if reason:
            paint(reason_field, "Focus", "stroke")
        body(panel, "Alex and moderators can see this reason.", 20, 308, 460)
    line(panel, 0, height-64, 520)
    button(panel, "Cancel", 261, height-50, 98, back)
    button(panel, "Lift timeout" if lifting else "Time out", 369, height-50, 131,
           "actions" if lifting else ("active" if key == "reason" else "no-reason"), primary=True)
    if key == "choices":
        dropdown(panel, [("1 minute", "back"), ("10 minutes", "duration"),
                         ("1 hour", "back"), ("1 day", "back")], 20, 220, 480, 1)
flow("members", "Open Alex Morgan, choose Time out, select the reason field and confirm. Try Lift timeout or close.")


for index, enabled in enumerate((False, True)):
    key = "grant" if enabled else "permission"
    dest = "permission" if enabled else "grant"
    panel, _ = modal(roles, index, key, "Time out members · " + ("Checked" if enabled else "Off"),
                     13423, 556, node(13423)["children"])
    for j in (13424, 13425, 13427, 13429, 13431, 13433):
        clone(j, panel)
    heading(panel, "Moderator", 24, 140, 580)
    line(panel, 24, 182, 672)
    at(clone(13476, panel), 24, 198)
    for j in node(13423)["children"]:
        if 13477 <= j <= 13492:
            item = clone(j, panel)
            item["transform"][5] -= 600
    link(at(clone(13480 if enabled else 13477, panel), 368, 366), dest)
    if enabled:
        link(at(clone(13481, panel), 369, 368), dest)
    link(label(panel, "Time out members", 394, 364, 284, 13478), dest)
    body(panel, "Temporarily limit posting for lower-ranked members.", 394, 385, 288)
    line(panel, 0, 490, 720)
    link(at(clone(13515, panel), 24, 504), "members" if enabled else "permission")
    link(at(clone(13517, panel), 144, 504), "permission")
flow("permission", "In the moderation part of the role editor, toggle Time out members independently of Mute members.")


# Channel settings share the room editor, including its fixed footer.
root, parts = screen(settings, "manage", "Slow mode · Room controls", 40, 40, 11880)
link(parts[12029], "off")
link(parts[12031], "voice")
for slot, key, title in [(2, "off", "Off"), (3, "intervals", "Choose interval"),
                         (4, "on", "Text channel"), (5, "voice", "Voice room"),
                         (6, "saved", "Saved"), (7, "light", "Light")]:
    voice = key == "voice"
    # The long voice form is shown scrolled to its final fields.
    source = 12033 if voice else 12116
    panel, parts = modal(settings, slot, key, "Slow mode · " + title, source, 554,
                         (12045, 12046, 12048, 12049) if voice else ())
    if voice:
        for j in (12051, 12052, 12054, 12055, 12057, 12058, 12060):
            parts[j]["transform"][5] -= 179
        footer, delete, save, close = 12061, 12062, 12064, 12036
    else:
        footer, delete, save, close = 12134, 12135, 12137, 12119
    at(parts[footer], 0, 496)
    at(parts[delete], 20, 507)
    at(parts[save], 369, 507)
    link(parts[close], "manage")
    link(parts[save], "manage" if voice or key in ("off", "saved") else "saved")
    body(panel, "Slow mode", 20, 342, 440, "Ink", True)
    value = "Off" if key in ("off", "intervals") else "30 seconds"
    field(panel, value, 20, 367, 480, "intervals" if not voice else None, True)
    body(panel, "Set the wait between messages for each member. People with Manage messages are exempt.", 20, 418, 471)
    if key == "saved":
        body(panel, "Changes saved.", 20, 464, 465, "Mint", True)
    if key == "intervals":
        dropdown(panel, [("Off", "off"), ("5 seconds", "back"), ("10 seconds", "back"),
                         ("30 seconds", "on"), ("1 minute", "back"), ("5 minutes", "back")],
                 20, 136, 480, 0)
    if key == "light":
        light(frames[key])
flow("manage", "Choose the sliders by general. Open Slow mode, choose 30 seconds and save. Close and compare Green Room.")
flow("light", "Inspect slow mode in the light theme.")


for wide in (True, False):
    suffix = "-wide" if wide else ""
    for i, (key, title, wait) in enumerate([
        ("timed", "Timed out", "timeout"), ("slow", "Slow mode", "slow"), ("ready", "Ready", None)
    ]):
        x, y = (40+1480*(i%2), 40+940*(i//2)) if wide else (40+800*i, 1920)
        root, parts = chat(waiting, key+suffix, "Draft · " + title + (" · desktop" if wide else " · compact"),
                           x, y, "reply", wide=wide, target="reply", wait=wait,
                           send=None if wait else "empty"+suffix)
        if wait:
            flow(key+suffix, "Select the notice to simulate expiry. The draft stays until you send it.")


board(policies, 40, 40, "Time out a member", [
    ("Who can act", "Time out members is a separate server permission, off by default. Require a higher role. Protect the owner, peers and yourself. Apply the same rules to bots. Mute members alone grants no text authority."),
    ("Apply or lift", "Open Members and choose a person. Select Time out, a duration and an optional reason. Show the reason to the member and authorized moderators. Confirm lifting early. Cancel or Escape returns focus without changing the deadline."),
    ("While active", "Stop channel posts, edits, reactions and starting DMs. Leave reading, voice and existing DM conversations available. Show the local end time and reason. Keep the composer editable and the draft intact."),
    ("Resolve on every device", "Refresh on changes and reconnect. Remember deadlines across restart. Restore access automatically at expiry. If permission changes, refuse the action and explain why. Record the action, actor, member, duration and reason."),
])
board(policies, 940, 40, "Slow down a conversation", [
    ("Set the interval", "Open Room settings for a text channel or voice room. Choose a wait or Off. Save changes applies the rule. Only people who manage that room can change it. Voice audio and DMs are unaffected."),
    ("One wait per member and room", "Count from an accepted message. Reject early sends on every connection. Exempt members with Manage messages. Keep the server’s normal rate limits. Record changes in the audit log."),
    ("Continue drafting", "Show the remaining wait above the composer. Keep the reply, text, emoji, files and caret. Block Send and Enter while waiting. Never post automatically. If a timeout ends first, show any remaining slow-mode wait."),
    ("Keyboard and feedback", "Announce the restriction and when sending is available again. Avoid announcing every tick. Keep focus in the editor. On a stale send, show the server’s decision and preserve the draft."),
])

for item, key in links:
    action = {"type": "back"} if key == "back" else {"type": "navigate", "dest": frames[key]["id"]}
    assert "interactions" not in item, f"Duplicate action on {item['name']}"
    item["interactions"] = [{
        "trigger": {"type": "onClick"}, "actions": [action],
        "transition": {"type": "instant"}, "duration_ms": 300, "easing": "easeOut",
    }]

# Every walkthrough stays on this page. Exclude reference boards and masters.
screens = {frame["id"] for frame in frames.values()}
seen = set()
pending = [flow["start"] for flow in draft["flows"]]
while pending:
    key = pending.pop()
    if key in seen:
        continue
    seen.add(key)
    item = node(key)
    pending.extend(item.get("children", []))
    for interaction in item.get("interactions", []):
        for action in interaction["actions"]:
            if action["type"] != "back":
                assert action["type"] == "navigate" and action["dest"] in screens
                pending.append(action["dest"])
assert screens <= seen, [node(key)["name"] for key in screens - seen]

# Approved 16 December 2026. Retain all walkthroughs on their themed pages.
for key in draft["children"]:
    group = node(key)
    destination, title = group["name"].removeprefix("→ ").split(" · ", 1)
    page = next(node(page) for page in doc["pages"] if node(page)["name"] == destination)
    bottom = max(node(k)["transform"][5] + node(k)["height"] for k in page["children"])
    at(group, 0, bottom+120)
    group.update(parent=page["id"], name=title)
    page["children"].append(key)
    page.setdefault("flows", []).extend(f for f in draft["flows"] if f["start"] in group["children"])
doc["pages"].remove(draft["id"])
del nodes[str(draft["id"])]
doc["current_page"] = 1

output = BytesIO()
with zipfile.ZipFile(output, "w") as archive:
    for entry, raw in entries:
        if entry.filename == "document.json":
            raw = json.dumps(doc, ensure_ascii=False, separators=(",", ":")).encode()
        archive.writestr(entry, raw)
with zipfile.ZipFile(output) as result:
    assert result.testzip() is None
if output.getvalue() != WORKSPACE.read_bytes():
    WORKSPACE.write_bytes(output.getvalue())
print(f"Approved #157 and #83 · {len(screens)} screens, {len(links)} links, {len(draft['flows'])} flows")
