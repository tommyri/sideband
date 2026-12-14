"""Replay T-144's two invitation walkthroughs on the one FigCraft workspace.

Run from the repository root. Only the temporary trial page is replaced.
The candidate is for comparison, never promoted by this script.
"""
from copy import deepcopy
from io import BytesIO
import json
from pathlib import Path
import zipfile

WORKSPACE = Path("docs/design/Sideband workspace.figcraft")
TITLE = "Drafts · Invitation-first trial (#144)"

with zipfile.ZipFile(WORKSPACE) as archive:
    entries = [(entry, archive.read(entry)) for entry in archive.infolist()]
doc = json.loads(next(raw for entry, raw in entries if entry.filename == "document.json"))
nodes = doc["nodes"]


def node(key):
    return nodes[str(key)]


def remove(key):
    for child in nodes.pop(str(key)).get("children", []):
        remove(child)


for page_id in doc["pages"][:]:
    if node(page_id)["name"] == TITLE:
        doc["pages"].remove(page_id)
        remove(page_id)
        # Reuse our range only if nothing has been added since the previous replay.
        if max(map(int, nodes)) < page_id:
            doc["next_id"] = page_id

assert node(17871)["name"] == "Paste a server invitation"
assert node(28383)["name"] == "First profile · 2 · name your profile"
assert node(2665)["name"] == "First message sent"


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
    # No links out of the trial, no mutations of production prototype variables.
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


def button(source, parent, label, x, y, width=200):
    control = at(clone(source, parent), x, y)
    control.update(name=label, width=width)
    text(node(control["children"][0]), label, width)
    return control


page = clone(1964, empty=True)
page.update(name=TITLE, flows=[])
doc["pages"].append(page["id"])
doc["current_page"] = page["id"]


def section(name, x, y, width, height):
    group = at(clone(18068, page, empty=True), x, y)
    group.update(name=f"→ {name} · #144", width=width, height=height)
    return group


def board(group, x, title, rows):
    parts = {}
    frame = at(clone(28353, group, parts=parts), x, 40)
    frame["name"] = title
    text(parts[28354], title, 784)
    for index, (heading, detail) in enumerate(rows):
        text(parts[28356 + index * 3], heading, 784)
        text(parts[28357 + index * 3], detail)


plan = section("Interaction plan · Invitation trial", 0, 0, 1800, 610)
board(plan, 40, "A and B · First conversation", [
    ("Give each guest one route", "Use a fresh session and the same sample invitation. Start the clock at handoff. Ask the guest to greet Mina in #general, then talk in Green Room. Avoid hints."),
    ("A · Profile first", "Create a profile or use a backup. A new guest sees the backup reminder before pasting the invitation. Choosing Later keeps the path to chat open."),
    ("B · Invitation first", "Paste the invitation and verify Night Shift. Keep the destination visible through creation or restore. Offer backup after the first message without blocking chat or voice."),
    ("Observe the trade-off", "Record help, trust mistakes and unaided completion. At 15 minutes check the file and separate words. A guest who leaves B early may never see the reminder."),
])
board(plan, 920, "B · Trust and recovery", [
    ("Keep the invitation local", "Paste fills the address. Find server sends only the host and ports. Changing the destination clears the code, profile selection and comparison. Closing discards the pending invitation."),
    ("Verify before sign-in", "Compare all 32 bytes with the host. Without a match, stay on review. A changed certificate needs fresh approval. Only Join with profile sends the code and proof."),
    ("Resume the verified destination", "Create or restore a profile before joining. A cancelled restore returns to the same destination. Keep the invite after a failed attempt and never create a replacement identity on a read error."),
    ("Keep control of the conversation", "After delivery, show Save a backup and Later without taking focus. Preview never starts audio. Only Join voice enters the room. This prototype simulates the message, backup and call."),
])


def trial(arm, label, left):
    group = section(f"Join a server · {arm} · {label}", left, 730, 4040, 4520)
    frames = {}
    links = []
    slots = set()

    def screen(slot, name, source, skip=()):
        parts = {}
        frame = clone(source, group, skip=skip, parts=parts)
        frame["name"] = f"{arm} · {name}"
        at(frame, 40 + 800 * (slot % 5), 40 + 640 * (slot // 5))
        assert name not in frames and 0 <= slot < 35 and slot not in slots
        slots.add(slot)
        frames[name] = frame
        return parts

    def link(control, target, action="navigate", key=None):
        links.append((control, target, action, key))

    def back(parts, source, control, target):
        link(parts[control], target)
        link(parts[source], target, key="Escape")

    first = arm == "A"
    start = "Welcome" if first else "Paste invitation"
    if first:
        welcome = screen(0, start, 28368)
        link(welcome[28379], "Name")
        link(welcome[28381], "Choose backup")
        safe = screen(3, "Backup reminder", 28398)
        link(safe[28409], "Save backup")
        link(safe[28411], "Paste invitation")

    # Both groups see the same invitation, fingerprint and failed comparison.
    paste = screen(4 if first else 0, "Paste invitation", 17871)
    ready = screen(5 if first else 1, "Address ready", 17896)
    for parts, step in [(paste, 17879), (ready, 17904)]:
        text(parts[step], "Profile", 55)
    link(paste[17887], "Address ready")
    link(paste[17882], "Paste invitation")
    link(ready[17912], "Paste invitation")
    back(ready, 17896, 17907, "Paste invitation")
    link(ready[17916], "Check fingerprint")
    for parts, advanced, help_link in [(paste, 17889, 17894), (ready, 17914, 17919)]:
        link(parts[advanced], "Ports", "openOverlay")
        link(parts[help_link], "Invitation help", "openOverlay")
    if not first:
        # Returning from the picker must not ask the guest to create a second profile.
        revisit = screen(12, "Verified address", 17896)
        text(revisit[17904], "Profile", 55)
        link(revisit[17916], "Choose profile")
        link(revisit[17907], "Paste invitation")
        link(revisit[17914], "Ports", "openOverlay")
        link(revisit[17919], "Invitation help", "openOverlay")
    for slot, name in [(6 if first else 2, "Check fingerprint"),
                       (7 if first else 3, "Match confirmed"), (15, "Comparison required")]:
        review = screen(slot, name, 17921, (17923, 17924, 17925, 17926))
        clone(17957, review[17922])
        at(review[17927], 58, 20)
        checked = name == "Match confirmed"
        review[17946]["visible"] = checked
        review[17948]["visible"] = name == "Comparison required"
        link(review[17943], "Check fingerprint" if checked else "Match confirmed")
        link(review[17949], ("Choose profile" if first else "Name") if checked
             else "Comparison required")
        back(review, 17921, 17951, "Address ready")

    for filled in (False, True):
        name = "Name entered" if filled else "Name"
        if first:
            parts = screen(1 + filled, name, 28383)
            field = parts[28392]
            submit = parts[28394]
            link(parts[28396], "Welcome")
        else:
            parts = screen(4 + filled, name, 17954, (17981, 17984, 17974))
            frame = parts[17954]
            text(parts[17972], "Name your profile")
            text(parts[17973], "Your invitation is ready. This name stays on your profile. You choose a username for Night Shift before joining.")
            at(clone(28391, frame), 141, 257)
            field = at(clone(28392, frame), 141, 282)
            submit = button(28394, frame, "Continue", 141, 358)
            restore = button(28381, frame, "I already have a profile", 349, 358, 230)
            link(restore, "Choose backup")
            link(parts[17965], "Paste invitation")
            back(parts, 17954, 18662, "Address ready")
        if not filled:
            placeholder = text(node(field["children"][0]), "Enter your name", 180)
            for prop in ("bound", "fills", "overrides"):
                placeholder[prop] = deepcopy(node(17888)[prop])
            link(field, "Name entered")

        else:
            link(submit, "Backup reminder" if first else "Choose profile")

    for remember in (False, True):
        picker = "Remember profile" if remember else "Choose profile"
        join = "Join and remember" if remember else "Join Night Shift"
        choice = screen(16 if remember else (8 if first else 6), picker, 17954)
        if remember:
            at(clone(18057, choice[17981]), 3, 13)["visible"] = True
        link(choice[17981], "Choose profile" if remember else "Remember profile")
        link(choice[17974], join)
        link(choice[17965], "Paste invitation")
        back(choice, 17954, 18662, "Address ready" if first else "Verified address")

        confirm = screen(17 if remember else (9 if first else 7), join, 18021)
        text(confirm[18047], "tommy")
        confirm[18057]["visible"] = remember
        link(confirm[18055], "Join Night Shift" if remember else "Join and remember")
        back(confirm, 18021, 18053, picker)
        link(confirm[18032], "Paste invitation")
        link(confirm[18049], "First conversation")

    chat = screen(10 if first else 8, "First conversation", 2587)
    compose = screen(11 if first else 9, "Write a message", 2626)
    link(chat[2621], "Write a message")
    link(compose[2662], "Message sent" if first else "Backup reminder")
    link(compose[2626], "Message sent" if first else "Backup reminder", key="Enter")
    for parts, menu, card, message in [(chat, 2589, 2610, 2609), (compose, 2628, 2649, 2648)]:
        text(parts[message], "Hey Tommy, welcome to Night Shift! We’re picking songs for Friday.")
        link(parts[menu], "Channels before sending", "openOverlay")
        link(parts[card], "Preview before sending", "openOverlay")

    def sent_message(parts):
        text(parts[2687], "Hey Tommy, welcome to Night Shift! We’re picking songs for Friday.")
        text(parts[2690], "T")
        text(parts[2691], "Tommy", 60)
        at(parts[2692], 150, 269)
        link(parts[2667], "Channels", "openOverlay")

    sent = screen(12 if first else 11, "Message sent", 2665)
    sent_message(sent)
    if not first:
        offered = screen(10, "Backup reminder", 2665)
        sent_message(offered)
        panel = at(clone(2610, offered[2665], empty=True), 80, 349)
        panel.update(name="Profile backup", width=650, height=142)
        text(at(clone(28356, panel), 18, 14), "Keep your profile safe", 600)
        text(at(clone(17973, panel), 18, 46),
             "Save a backup so you can recover your profile if you lose this computer.", 610)
        link(button(28379, panel, "Save a backup", 18, 82, 168), "Save backup")
        link(button(28381, panel, "Later", 194, 82, 108), "Message sent")

    # An early visit to voice must never make a guest's unsent message appear.
    for early in (False, True):
        room = "Preview before sending" if early else "Voice preview"
        in_voice = "Voice before sending" if early else "In voice"
        channels = screen(32 if early else 13,
                          "Channels before sending" if early else "Channels", 2832)
        for control in (2834, 2838):
            link(channels[control], None, "closeOverlay")
        link(channels[2842], room, "swapOverlay")
        preview = screen(33 if early else 14, room, 2915)
        link(preview[2917], None, "closeOverlay")
        link(preview[2931], in_voice)
        link(preview[2934], "Audio", "openOverlay")
        call = screen(34 if early else 18, in_voice, 2946)
        text(call[2960], "Hey Tommy, welcome to Night Shift! We’re picking songs for Friday.")
        if not early:
            for child in (2688, 2691, 2692, 2693):
                clone(child, call[2946], parts=call)
            text(call[2690], "T")
            text(call[2691], "Tommy", 60)
            at(call[2692], 150, 269)
        link(call[2987], "Audio", "openOverlay")
        link(call[2990], None, "back")

    # The sample restore has no existing membership. The pending invite belongs
    # to this session, not to the backup file or to the profile being restored.
    origin = "Welcome" if first else "Name"
    recovery = screen(19, "Choose backup", 4639)
    key = screen(20, "Enter recovery key", 4658)
    unlock = screen(21, "Restore profile", 4682)
    restored = screen(22, "Profile restored", 4731, (4739, 4741, 4742, 4743, 4745, 4746, 4749))
    for parts, source, header, cancel, help_link in [
        (recovery, 4639, 4643, 4653, 4655),
        (key, 4658, 4662, 4677, 4679),
        (unlock, 4682, 4686, 4701, 4703),
    ]:
        if not first:
            text(parts[header], "Night Shift  ·  nightshift.example:443  ·  Invitation ready", 560)
        back(parts, source, cancel, origin)
        link(parts[help_link], "Recovery help")
    link(recovery[4648], "Enter recovery key")
    link(key[4673], "Restore profile")
    link(key[7366], "Choose backup")
    link(unlock[7368], "Choose backup")
    link(unlock[4699], "Profile restored")
    text(restored[4738], "Your profile is ready on this computer. Paste your invitation to continue."
         if first else "Your profile is ready. Continue to Night Shift with the invitation you pasted.")
    at(restored[4747], 86, 243)
    text(restored[4748], "Continue")
    link(restored[4747], "Paste invitation" if first else "Choose profile")
    help_page = screen(23, "Recovery help", 4879, (7450,))
    back(help_page, 4879, 7448, "Choose backup")

    save = screen(24, "Save backup", 4897)
    words = screen(25, "Recovery words", 4915)
    copied = screen(26, "Words copied", 7391)
    done = screen(27, "Backup ready", 7412)
    link(save[4913], "Recovery words")
    link(words[7386], "Words copied")
    link(words[7389], "Backup ready")
    link(copied[7410], "Backup ready")
    text(done[7429], "Done")
    link(done[7428], "Paste invitation" if first else "Message sent")
    link(button(28381, save[4897], "Back", 300, 435, 128), "Backup reminder")
    link(save[4897], "Backup reminder", key="Escape")

    ports = screen(28, "Ports", 2574)
    for control in (2576, 2585):
        link(ports[control], None, "closeOverlay")
    info = screen(29, "Invitation help", 2565)
    for control in (2567, 2572):
        link(info[control], None, "closeOverlay")
    audio = screen(30, "Audio", 2870)
    mic = screen(31, "Microphone check", 2887)
    for control in (2872, 2884):
        link(audio[control], None, "closeOverlay")
    link(audio[2881], "Microphone check", "swapOverlay")
    link(mic[2889], "Audio", "swapOverlay")
    link(mic[2913], None, "closeOverlay")

    # Keep the Layers list in the same order as the walkthrough on the canvas.
    group["children"].sort(key=lambda i: node(i)["transform"][4:][::-1])
    for control, target, action, key in links:
        trigger = {"type": "keyPress", "key": key} if key else {"type": "onClick"}
        step = {"type": action}
        if target:
            step["dest"] = frames[target]["id"]
        if action == "openOverlay":
            step.update(position="center", close_on_outside=True,
                        background={"r": 0.02, "g": 0.04, "b": 0.06, "a": 0.65})
        control.setdefault("interactions", []).append({
            "trigger": trigger, "actions": [step], "transition": {"type": "instant"},
            "duration_ms": 300, "easing": "easeOut",
        })
    page["flows"].append({"name": f"{arm} · {label}", "start": frames[start]["id"],
                          "description": "Sample invitation and account. No live messages or audio."})


trial("A", "Profile first", 0)
trial("B", "Invitation first", 4160)

output = BytesIO()
with zipfile.ZipFile(output, "w") as archive:
    for entry, raw in entries:
        if entry.filename == "document.json":
            raw = json.dumps(doc, ensure_ascii=False, separators=(",", ":")).encode()
        archive.writestr(entry, raw)
WORKSPACE.write_bytes(output.getvalue())
