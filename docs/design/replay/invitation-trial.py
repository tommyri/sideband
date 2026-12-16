"""Replay T-144, T-192 and T-193 on the one FigCraft workspace.

Run once from the repository root on the pre-T-192 workspace.
Promote the approved flows while preserving the original comparison.
"""
from copy import deepcopy
from io import BytesIO
import json
from pathlib import Path
import sys
import zipfile

WORKSPACE = Path("docs/design/Sideband workspace.figcraft")
OLD_TITLE = "Drafts · Invitation-first trial (#144)"
TITLE = "Drafts · Invitation and startup (#144, #192, #193)"

with zipfile.ZipFile(WORKSPACE) as archive:
    entries = [(entry, archive.read(entry)) for entry in archive.infolist()]
doc = json.loads(next(raw for entry, raw in entries if entry.filename == "document.json"))
nodes = doc["nodes"]


def node(key):
    return nodes[str(key)]


def remove(key):
    for child in nodes.pop(str(key)).get("children", []):
        remove(child)


# The approved workspace can also be replayed after later changes.
APPROVED = "B · Invitation first · #144"
for group in node(1964)["children"]:
    if node(group)["name"] == APPROVED:
        print("Already promoted. Replay from the pre-T-192 workspace to regenerate.")
        sys.exit(0)

for page_id in doc["pages"][:]:
    if node(page_id)["name"] in (OLD_TITLE, TITLE):
        doc["pages"].remove(page_id)
        remove(page_id)
        # Reuse our range only if nothing has been added since the previous replay.
        if max(map(int, nodes)) < page_id:
            doc["next_id"] = page_id

assert node(17871)["name"] == "Paste a server invitation"
assert node(28383)["name"] == "First profile · 2 · name your profile"
assert node(47766)["name"] == "Welcome · compact"
assert node(49965)["name"] == "#general · before voice · compact"
assert node(50833)["name"] == "Join voice · Green Room"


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


def section(name, x, y, width, height, task="144"):
    group = at(clone(18068, page, empty=True), x, y)
    group.update(name=f"→ {name} · #{task}", width=width, height=height)
    return group


def board(group, x, title, rows):
    parts = {}
    frame = at(clone(28353, group, parts=parts), x, 40)
    frame["name"] = title
    text(parts[28354], title, 784)
    for index, (heading, detail) in enumerate(rows):
        text(parts[28356 + index * 3], heading, 784)
        text(parts[28357 + index * 3], detail)


def caption(parent, source, label, x, y, width):
    return text(at(clone(source, parent), x, y), label, width)


def progress(parts):
    # The last step is arrival on Welcome. Leave space for the close control.
    for first in (17876, 17901, 17959, 18026):
        if first in parts:
            for i in range(first, first + 6):
                parts[i]["transform"][4] -= 42
            text(parts[first + 3], "Profile", 54)
            text(parts[first + 5], "Welcome", 72)
    if 17934 in parts:
        at(parts[17928], 442, 12)["width"] = 288
        text(parts[17934], "Welcome", 72)


plan = section("Interaction plan · Invitation trial", 0, 0, 1800, 610)
board(plan, 40, "A and B · First conversation", [
    ("Give each guest one route", "Use a fresh session and the same sample invitation. Start timing at handoff. Ask the guest to greet Mina in #general, then talk in Green Room. Avoid hints."),
    ("A · Profile first", "The comparison starts with a profile. A new guest sees the backup reminder before pasting the invitation. Later keeps the path to chat open."),
    ("B · Invitation first", "The chosen direction starts with the invitation. Retain the verified destination through creation or restore. One eligible profile goes straight to confirmation. Offer a choice when there are several."),
    ("Measure both routes again", "Record help, trust mistakes and unaided completion. At 15 minutes check the file and separate words. A guest who leaves B early may never see the reminder. Record early exits too."),
])
board(plan, 920, "B · Trust and recovery", [
    ("Paste the complete invitation", "Paste fills the address locally and confirms that the code is included. Find server sends only the host and ports. Editing the destination clears the code and trust decision. Closing discards the pending invitation."),
    ("Verify before sign-in", "Use the server’s certificate checks. For a self-signed server, compare all 32 bytes with the host over a trusted channel. Stop on a mismatch. Only Join with profile sends the code and proof."),
    ("Keep the destination", "Show the verified server while creating or restoring a profile. Keep the invitation on retry or cancelled restore. Never replace an inaccessible identity. Remembering a profile does not enable auto-connect."),
    ("Keep the first conversation open", "After the first delivered message from a new profile, offer Save a backup and Later without taking focus. If they leave early, offer it on their next successful send. Restoring an existing backup skips the reminder."),
])
arrival = section("Interaction plan · Welcome and startup", 1900, 0, 1800, 610, "192, #193")
board(arrival, 40, "Arrive on Welcome", [
    ("Give the host one message to share", "Copy the entire invitation. On a fresh install paste it on the first screen. Anyone already using Sideband can choose Add server. Verify a fingerprint separately if asked."),
    ("Focus the server’s Welcome page", "Show published content or the default greeting. Offer Open #general only when the text channel is visible. Reuse a matching shortcut. With no visible channels, stay on Welcome."),
    ("Read or join by choice", "Open Channels to see who is here. Select the chat bubble to read Green Room silently. Select its name or Join voice to enter audio and show its chat. Leaving voice keeps the chat open."),
    ("Keep personal choices separate", "The startup control is outside server content. It starts unchecked. The member can change it without leaving Welcome. Admins cannot set this preference for anyone."),
])
board(arrival, 920, "Start with a preferred server", [
    ("Opt in on this device", "From Welcome or Personal settings → Startup, choose one saved server and profile. Changing the selection replaces the previous choice for the next launch. Select “Choose manually” to turn it off."),
    ("Try once on launch", "Show the server, profile and Cancel. Open Welcome on success. Never restore a channel, call or share. Switching servers, disconnecting or opening another invitation takes precedence over late replies."),
    ("Stop when a person needs to act", "Offer retry for an outage or locked profile. If the certificate changes, stop for fresh verification. Never switch identities. Removing the saved target clears the preference."),
    ("Review the simulation", "Start the launch flow to simulate a restart. Cancel before it finishes to return to the server list. Offline, changed certificate and locked profile are separate starts. No connection, audio or saved preference is real."),
])


def server_welcome(parts, preferred, *, wide=False):
    frame = parts[47644 if wide else 47766]
    if wide:
        text(parts[47758], "Tommy")
        text(parts[47765], "T")
        text(parts[47655], "T")
    x, y, width = (412, 670, 920) if wide else (40, 462, 680)
    general = button(28379, frame, "Open #general", x, y, 164)
    room = button(28381, frame, "Green Room chat", x + 176, y, 185)
    toggle = startup_choice(frame, preferred, x, y + (74 if wide else 56), width)
    return general, room, toggle


def startup_choice(frame, preferred, x, y, width):
    divider = at(clone(17918, frame), x, y)
    divider["width"] = width
    box = {}
    toggle = at(clone(18055, frame, parts=box), x, y + 8)
    toggle.update(name="Auto-connect to Night Shift", width=width)
    box[18057]["visible"] = preferred == "Night Shift"
    text(box[18058], "Connect to Night Shift when Sideband starts", width - 40)
    caption(frame, 17973, {
        "Off": "On this device only. You’ll start on Welcome as Tommy, with voice off.",
        "Night Shift": "On this device, you’ll start here as Tommy. Change this in Settings → Startup.",
        "Friday Games": "This would replace Friday Games as your startup server on this device.",
    }[preferred], x + 32, y + 44, width - 40)
    return toggle


def settings(parts, preferred, link, close, choices):
    """Choose among saved memberships. A change affects the next cold launch."""
    text(parts[62181], "Personal settings", 350)
    parts[62210]["name"] = "Startup"
    text(parts[62213], "Startup")
    at(parts[62210], 8, 272)
    for k in (62202, 62205, 62208):
        parts[k]["transform"][5] += 43
    display = at(clone(62199, parts[62185], skip=(62200, 62201)), 8, 229)
    display["name"] = "Display"
    clone(62212, display)
    caption(display, 62189, "Display", 44, 8, 100)
    at(clone(17957, parts[62210]), 14, 8)
    body = parts[62214]
    caption(body, 17972, "Startup", 4, 19, 232)
    clone(62216, body)
    caption(body, 18058, "When Sideband starts", 4, 76, 450)
    caption(body, 17973, "Choose a saved server and profile to open its Welcome page. Channels and voice stay closed until you choose them.", 4, 106, 450)
    for i, (name, label, description) in enumerate([
        ("Off", "Choose manually", "Show my saved servers without connecting."),
        ("Night Shift", "Night Shift", "Tommy  ·  nightshift.example"),
        ("Friday Games", "Friday Games", "Tommy  ·  friday.example"),
    ]):
        selected = preferred == name
        row = at(clone(62293 if selected else 62300, body, empty=True), 4, 174 + 78 * i)
        row.update(name=label, width=452, height=66)
        caption(row, 18058, label, 16, 11, 376)
        caption(row, 17973, description, 16, 34, 400)
        if selected:
            at(clone(62299, row), 416, 29)
        else:
            link(row, choices[name])
    caption(body, 17973, "Changes apply on the next launch, on this device only.", 4, 428, 454)
    link(parts[62182], close)
    link(parts[62179], close, key="Escape")


def startup(screen, link, flow, room_pair):
    """Returning members, failure paths and wide Welcome live beside the trial."""
    host = section("Join a server · Host invitation", 4160, 730, 1640, 680, "192")
    for slot, name, source, instruction, expiry, copy, back_to_invites in [
        (0, "Host · Invitation", 3165, 3181, 3188, 3189, 3191),
        (1, "Host · Copied", 3193, 3209, 3216, 3217, 3219),
    ]:
        parts = screen(slot, name, source, area=host)
        text(parts[instruction], "Open Sideband and paste this whole message. Already set up? Choose Add server first.")
        text(parts[expiry], "23 Dec 2026 at 18:00 UTC", 320)
        link(parts[copy], "Host · Copied")
        # Back to invites returns to the existing host list.
        parts[back_to_invites]["interactions"] = deepcopy(node(back_to_invites)["interactions"])
    flow("Host · Share an invitation", "Host · Invitation")

    personal = section("Settings · Startup", 4160, 1520, 2440, 1960, "193")
    launch = section("Join a server · Preferred server", 4160, 3600, 3240, 1960, "193")
    wide = section("Chat and voice · Welcome on launch", 0, 7320, 4480, 1920, "193")
    defaults = section("Chat and voice · Default Welcome", 4600, 7320, 2440, 1960, "192")
    for voice_only, label in enumerate(("Default", "Voice only")):
        for enabled, value in enumerate(("Off", "Night Shift")):
            parts = screen(voice_only * 3 + enabled, label + " · " + value, 47896,
                           (47925,), area=defaults, cols=3)
            frame = parts[47896]
            at(parts[47920], 90, 122)
            at(parts[47922], 90, 200)
            at(parts[47923], 90, 249)
            at(parts[47924], 90, 273)
            if not voice_only:
                text(parts[47923], "You’re connected. Open #general to say hello, or choose a channel.")
                text(parts[47924], "Voice stays off until you choose a room name or Join voice.")
                link(button(28379, frame, "Open #general", 90, 328, 172), "First conversation")
            channels = button(28381, frame, "Open Channels", 90 if voice_only else 274, 328, 172)
            for control in (parts[47912], channels):
                link(control, "Voice only · Channels" if voice_only else "Welcome channels", "openOverlay")
            toggle = startup_choice(frame, value, 90, 418, 580)
            link(toggle, label + (" · Off" if enabled else " · Night Shift"))
        flow(label + " · Welcome", label + " · Off")
    channels = screen(5, "Voice only · Channels", 52076, area=defaults, cols=3)
    link(channels[52084], None, "closeOverlay")
    link(channels[52089], "Voice only · In voice")
    link(channels[52090], "Voice only · Room chat")
    room_pair("Voice only · Channels", "Voice only · Room chat", "Voice only · In voice",
              6, 7, area=defaults, cols=3)


    destinations = {"Off": "Server Welcome", "Night Shift": "Auto-connect on",
                    "Friday Games": "Another preference"}
    for index, (value, close) in enumerate(destinations.items()):
        offline = ("Manual", "Preferred", "Other")[index]
        for row, prefix, origin in [
            (0, "Startup · ", close),
            (1, "Desktop settings · ", "Desktop · " + value),
            (2, "Disconnected settings · ", "Launch · " + offline),
        ]:
            choices = {key: prefix + key for key in destinations}
            sheet = screen(index + 3 * row, choices[value], 62179,
                           (62212, 62215), area=personal, cols=3)
            settings(sheet, value, link, origin, choices)

        parts = screen(index, "Desktop · " + value, 47644, (47966, 47967, 47970),
                       area=wide, cols=3, size=(1480, 940))
        general, room, toggle = server_welcome(parts, value, wide=True)
        for control in (general, parts[47725]):
            link(control, "Desktop · General")
        for control in (room, parts[47731]):
            link(control, "Desktop · Room chat")
        link(parts[47730], "Desktop · In voice")
        link(parts[47760], "Desktop settings · " + value)
        link(toggle, "Desktop · Off" if value == "Night Shift" else "Desktop · Night Shift")

    for slot, name, source, account, initials, icon in [
        (3, "General", 48126, 48290, 48297, 48137),
        (4, "Room chat", 47363, 48061, 48068, 47374),
        (5, "In voice", 47487, 48118, 48125, 47498),
    ]:
        parts = screen(slot, "Desktop · " + name, source,
                       (48182, 48186, 48187, 47419, 47423, 47424, 47543, 47547, 47548),
                       area=wide, cols=3, size=(1480, 940))
        text(parts[account], "Tommy")
        text(parts[initials], "T")
        text(parts[icon], "T")
        if slot == 3:
            link(parts[48262], "Desktop · In voice")
            link(parts[48263], "Desktop · Room chat")
            link(parts[48253], None, "back")
        elif slot == 4:
            link(parts[47484], "Desktop · In voice")
            link(parts[48026], None, "back")
        else:
            text(parts[48105], "T")
            text(parts[48106], "Tommy")
            text(parts[48107], "@tommy · you", 130)
            link(parts[47636], "Desktop · Room chat")
    flow("Desktop · Welcome", "Desktop · Off")

    # Each outcome is an independent entry point. A timer represents the
    # successful connection while the visible Cancel action remains live.
    def saved(slot, name, status, title, detail, primary, secondary=None):
        parts = screen(slot, "Launch · " + name, 8272, (8295, 8297), area=launch, cols=4)
        frame = parts[8272]
        text(parts[8301], "T")
        text(parts[8289], "nightshift.example:443  ·  Tommy", 520)
        text(parts[8291], status, 540)
        text(parts[8293], title, 612)
        text(parts[8294], detail, 608)
        if name in ("Manual", "Preferred", "Other", "Cancelled"):
            preference = {"Manual": "Off", "Other": "Friday Games"}.get(name, "Night Shift")
            link(parts[8285], "Disconnected settings · " + preference)
        else:
            status_style = node(47717 if name == "Connecting" else 17948)
            for prop in ("bound", "fills"):
                parts[8290][prop] = deepcopy(status_style[prop])
            parts[8290]["bound"].pop("visible", None)
        link(parts[8279], "Paste invitation")
        link(button(8295, frame, primary[0], 96, 425, 192), primary[1])
        if secondary:
            link(button(8297, frame, secondary[0], 300, 425, 202), secondary[1])
        return frame

    saved(0, "Manual", "Disconnected", "Connect when you’re ready.",
          "You’ll open Welcome. Choose a channel or join voice whenever you like.",
          ("Connect as Tommy", "Server Welcome"))
    for slot, name, preferred, target in [(8, "Preferred", "Night Shift", "Auto-connect on"),
                                          (9, "Other", "Friday Games", "Another preference")]:
        saved(slot, name, "Disconnected", "Connect when you’re ready.",
              f"Sideband will open {preferred} as Tommy next time you start it.",
              ("Connect as Tommy", target), ("Turn off auto-connect", "Launch · Manual"))
    pending = saved(1, "Connecting", "Connecting…", "Opening Night Shift as Tommy…",
                    "Sideband will open Welcome. Your microphone stays off.",
                    ("Cancel", "Launch · Cancelled"))
    link(pending, "Auto-connect on", delay_ms=4500)
    link(pending, "Launch · Cancelled", key="Escape")
    saved(2, "Cancelled", "Disconnected", "Automatic connection cancelled.",
          "You can connect manually now. Sideband will try again next time you start it.",
          ("Connect as Tommy", "Auto-connect on"), ("Turn off auto-connect", "Launch · Manual"))
    saved(3, "Offline", "Server unavailable", "Can’t reach Night Shift.",
          "Check your connection or ask the host whether the server is online.",
          ("Try again", "Launch · Connecting"), ("Turn off auto-connect", "Launch · Manual"))
    saved(4, "Trust changed", "Verification required", "Night Shift’s certificate changed.",
          "Automatic connection stopped. Check the new fingerprint with your host before signing in.",
          ("Review fingerprint", "Launch · Compare"), ("Cancel", "Launch · Stopped"))
    saved(10, "Stopped", "Disconnected", "Verify Night Shift before connecting.",
          "You’re signed out. Ask the host for the new fingerprint before you reconnect.",
          ("Review fingerprint", "Launch · Compare"))
    saved(5, "Profile locked", "Profile locked", "Unlock Tommy to continue.",
          "Unlock your system keyring and try again. Sideband won’t switch to another profile.",
          ("Try again", "Launch · Connecting"), ("Turn off auto-connect", "Launch · Manual"))
    for checked in (False, True):
        title = "Launch · Verified" if checked else "Launch · Compare"
        review = screen(6 + checked, title, 17921, (17923, 17924, 17925, 17926, 17928),
                        area=launch, cols=4)
        clone(17957, review[17922])
        at(review[17927], 58, 20)
        text(review[17937], "Check the new fingerprint", 478)
        text(review[17938], "Night Shift’s certificate changed. Ask your host for the new fingerprint in a conversation you already trust.")
        text(review[17941], "C019 652E 8B12 A1D4  036E 3C89 EB6D 4742", 440)
        text(review[17942], "012F D7A2 2535 A15D  8BD4 C25E A99C 34CA", 440)
        review[17946]["visible"] = checked
        review[17948]["visible"] = not checked
        text(review[17950], "Trust and connect")
        link(review[17943], "Launch · Compare" if checked else "Launch · Verified")
        if checked:
            link(review[17949], "Launch · Connecting")
        else:
            review[17949]["opacity"] = 0.48
        link(review[17951], "Launch · Trust changed")
        link(review[17921], "Launch · Trust changed", key="Escape")

    for start in ("Connecting", "Manual", "Offline", "Trust changed", "Profile locked"):
        flow("Launch · " + start, "Launch · " + start)


def trial(arm, label, left):
    group = section(f"Join a server · {arm} · {label}", left, 730, 4040, 5160 if arm == "A" else 7080)
    frames = {}
    links = []
    slots = set()

    def screen(slot, name, source, skip=(), *, area=None, cols=5, size=(800, 640)):
        parent = area or group
        parts = {}
        frame = clone(source, parent, skip=skip, parts=parts)
        progress(parts)
        if arm == "B":
            for status in (17971, 18038):
                if status in parts:
                    text(parts[status], "Server verified")
        frame["name"] = name if area else f"{arm} · {name}"
        at(frame, 40 + size[0] * (slot % cols), 40 + size[1] * (slot // cols))
        x, y = frame["transform"][4:]
        assert x + frame["width"] <= parent["width"], name
        assert y + frame["height"] <= parent["height"], name
        slot = parent["id"], slot
        assert name not in frames and slot not in slots
        slots.add(slot)
        frames[name] = frame
        return parts

    def link(control, target, action="navigate", key=None, *, delay_ms=None):
        if delay_ms is not None:
            trigger = {"type": "afterDelay", "ms": delay_ms}
        elif key:
            trigger = {"type": "keyPress", "key": key}
        else:
            trigger = {"type": "onClick"}
        links.append((control, target, action, trigger))

    def back(parts, source, control, target):
        link(parts[control], target)
        link(parts[source], target, key="Escape")

    def flow(name, start):
        page["flows"].append({"name": name, "start": frames[start]["id"],
                              "description": "Sample data. No live connection, messages or audio."})

    def invitation_ready(parts):
        caption(parts[17896], 18038, "Invitation code included", 141, 276, 460)
        at(parts[17914], 141, 310)
        at(parts[17916], 141, 368)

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
    invitation_ready(ready)
    paste[17891]["opacity"] = 0.48
    if not first:
        text(paste[17884], "Join a server", 480)
        text(ready[17909], "Join a server", 480)
        for copy in (paste[17885], ready[17910]):
            text(copy, "Paste the whole invitation or enter a server address.", 502)
    link(paste[17887], "Address ready")
    link(paste[17882], "Paste invitation")
    link(ready[17912], "Paste invitation")
    back(ready, 17896, 17907, "Paste invitation")
    link(ready[17916], "Check fingerprint")
    for parts, advanced, help_link in [(paste, 17889, 17894), (ready, 17914, 17919)]:
        link(parts[advanced], "Ports", "openOverlay")
        link(parts[help_link], "Invitation help", "openOverlay")
    if not first:
        # Back retains the verified destination and the profile just created.
        revisit = screen(12, "Verified address", 17896)
        invitation_ready(revisit)
        text(revisit[17909], "Join a server", 480)
        text(revisit[17917], "Continue")
        text(revisit[17910], "Night Shift is verified. Continue as Tommy.", 478)
        link(revisit[17912], "Paste invitation")
        link(revisit[17916], "Join Night Shift")
        link(revisit[17907], "Paste invitation")
        link(revisit[17914], "Ports", "openOverlay")
        link(revisit[17919], "Invitation help", "openOverlay")
        # A domain validated by the platform uses a separate scenario.
        # The self-signed route never offers a control to skip verification.
        domain = screen(48, "Domain · Paste", 17871)
        found = screen(49, "Domain · Ready", 17896)
        invitation_ready(found)
        domain[17891]["opacity"] = 0.48
        for parts, title, body, close, ports, help_link in [
            (domain, 17884, 17885, 17882, 17889, 17894),
            (found, 17909, 17910, 17907, 17914, 17919),
        ]:
            text(parts[title], "Join a server", 480)
            text(parts[body], "Paste the whole invitation or enter a server address.", 502)
            link(parts[close], "Domain · Paste")
            link(parts[ports], "Ports", "openOverlay")
            link(parts[help_link], "Invitation help", "openOverlay")
        link(domain[17887], "Domain · Ready")
        link(found[17912], "Domain · Paste")
        link(found[17916], "Name")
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

    for name in ["Name", "Name entered"] + ([] if first else ["Existing profile"]):
        filled = name == "Name entered"
        if first:
            parts = screen(1 + filled, name, 28383)
            field = parts[28392]
            submit = parts[28394]
            link(parts[28396], "Welcome")
        else:
            parts = screen(50 if name == "Existing profile" else 4 + filled, name, 17954, (17981, 17984, 17974))
            frame = parts[17954]
            text(parts[17972], "Name your profile")
            text(parts[17973], "Your invitation is ready. Name your Sideband profile. You’ll confirm your username on Night Shift next.")
            at(clone(28391, frame), 141, 257)
            field = at(clone(28392, frame), 141, 282)
            submit = button(28394, frame, "Continue", 141, 358)
            if name == "Existing profile":
                link(button(28381, frame, "Link this computer", 349, 358, 162), "Link this computer")
                link(button(28381, frame, "Restore from backup", 349, 401, 184), "Choose backup")
            else:
                link(button(28381, frame, "I already have a profile", 349, 358, 230), "Existing profile")
            link(parts[17965], "Paste invitation")
            back(parts, 17954, 18662, "Address ready")
        if not filled:
            placeholder = text(node(field["children"][0]), "Enter your name", 180)
            for prop in ("bound", "fills", "overrides"):
                placeholder[prop] = deepcopy(node(17888)[prop])
            link(field, "Name entered")
            submit["opacity"] = 0.48
        else:
            link(submit, "Backup reminder" if first else "Join Night Shift")

    if first:
        for remember in (False, True):
            picker = "Remember profile" if remember else "Choose profile"
            join = "Join and remember" if remember else "Join Night Shift"
            choice = screen(16 if remember else 8, picker, 17954)
            if remember:
                at(clone(18057, choice[17981]), 3, 13)["visible"] = True
            link(choice[17981], "Choose profile" if remember else "Remember profile")
            link(choice[17974], join)
            link(choice[17965], "Paste invitation")
            back(choice, 17954, 18662, "Address ready")
            confirm = screen(17 if remember else 9, join, 18021)
            text(confirm[18047], "tommy")
            confirm[18057]["visible"] = remember
            link(confirm[18055], "Join Night Shift" if remember else "Join and remember")
            back(confirm, 18021, 18053, picker)
            link(confirm[18032], "Paste invitation")
            link(confirm[18049], "Server Welcome")
    else:
        # Existing profiles enter via a separate start, never via creation.
        choice = screen(16, "Choose profile", 17954, (17981, 17984))
        at(choice[17974], 141, 238)
        second = {}
        at(clone(17974, choice[17954], parts=second), 141, 312)["name"] = "Tommy · Studio"
        text(second[17978], "Tommy · Studio", 260)
        link(choice[17974], "Join with saved profile")
        link(second[17974], "Join with Studio")
        back(choice, 17954, 18662, "Saved profiles · address")
        link(choice[17965], "Paste invitation")
        saved = screen(17, "Saved profiles · address", 17896)
        invitation_ready(saved)
        link(saved[17916], "Choose profile")
        link(saved[17907], "Paste invitation")
        for slot, title, previous, target in [
            (6, "Join Night Shift", "Verified address", "Server Welcome"),
            (35, "Join after restore", "Profile restored", "Welcome after restore"),
            (36, "Join with saved profile", "Choose profile", "Welcome after restore"),
            (37, "Join with Studio", "Choose profile", "Welcome after restore"),
        ]:
            remembered = "Join and remember" if slot == 6 else title + " · remember"
            for checked in (False, True):
                position = (7 if slot == 6 else slot + 10) if checked else slot
                confirm = screen(position, remembered if checked else title, 18021)
                text(confirm[18047], "tommy")
                if slot == 37:
                    text(confirm[18043], "Tommy · Studio", 340)
                confirm[18057]["visible"] = checked
                text(confirm[18058], "Remember this profile for Night Shift", 440)
                link(confirm[18055], title if checked else remembered)
                back(confirm, 18021, 18053, previous)
                link(confirm[18032], "Paste invitation")
                link(confirm[18049], target)

    def conversation(slot, title, state, *, restored=False):
        parts = screen(slot, title, 49965, (49984, 49998, 50002, 50003))
        frame = parts[49965]
        at(parts[49991], 24, 142)
        text(parts[49997], "Hey Tommy, welcome to Night Shift! We’re picking songs for Friday.")
        writing = state == "writing"
        if state == "empty":
            link(parts[50006], "Write after restore" if restored else "Write a message")
        elif writing:
            send_to = "Message sent" if first or restored else "Backup reminder"
            message = text(parts[50012], node(2693)["characters"])
            for prop in ("bound", "fills"):
                message[prop] = deepcopy(node(49997)[prop])
            parts[50016]["visible"] = False
            send = at(clone(2662, parts[50006]), 627, 12)
            link(send, send_to)
            link(frame, send_to, key="Enter")
        else:
            for child in (2688, 2691, 2692, 2693):
                clone(child, frame, parts=parts)
            text(parts[2690], "T")
            text(parts[2691], "Tommy", 60)
            at(parts[2688], 24, 230)
            at(parts[2691], 74, 227)
            text(at(parts[2692], 135, 227), "18:08", 60)
            at(parts[2693], 74, 252)["width"] = 600
        if state == "reminder":
            panel = at(clone(2610, frame, empty=True), 74, 344)
            panel.update(name="Profile backup", width=650, height=142)
            caption(panel, 28356, "Keep your profile safe", 18, 14, 600)
            caption(panel, 17973, "Save a backup so you can recover your profile if you lose this computer.", 18, 46, 610)
            link(button(28379, panel, "Save a backup", 18, 82, 168), "Save backup")
            link(button(28381, panel, "Later", 194, 82, 108), "Message sent")
        link(parts[49967], "Channels before sending" if state == "empty" or writing
             else "Channels", "openOverlay")

    conversation(10 if first else 9, "First conversation", "empty")
    conversation(11 if first else 10, "Write a message", "writing")
    conversation(12 if first else 11, "Message sent", "sent")
    if not first:
        conversation(13, "Backup reminder", "reminder")
        conversation(38, "Chat after restore", "empty", restored=True)
        conversation(39, "Write after restore", "writing", restored=True)

    # Both routes land on the same server before any conversation or call.
    def landing(slot, name, preference, *, restored=False):
        parts = screen(slot, name, 47766, (48012, 48013, 48016))
        general, room, toggle = server_welcome(parts, preference)
        link(general, "Chat after restore" if restored else "First conversation")
        link(room, "Room chat before sending")
        link(parts[47782], "Welcome channels", "openOverlay")
        link(toggle, "Server Welcome" if preference == "Night Shift" else "Auto-connect on")
        if not first:
            link(parts[47778], "Startup · " + preference)

    landing(35 if first else 8, "Server Welcome", "Off")
    landing(36 if first else 14, "Auto-connect on", "Night Shift")
    if not first:
        landing(40, "Welcome after restore", "Off", restored=True)
        landing(41, "Another preference", "Friday Games")

    drawer = screen(37 if first else 44, "Welcome channels", 50816)
    link(drawer[50824], None, "closeOverlay")
    link(drawer[50828], "First conversation")
    link(drawer[50833], "Voice before sending")
    link(drawer[50834], "Room chat before sending")

    # Opening a voice room’s messages must not start a call, and an early
    # visit to voice must never synthesize a reply in #general.
    def room_pair(drawer, room, in_voice, room_slot, call_slot, **layout):
        preview = screen(room_slot, room, 50019, (50052, 50056, 50057), **layout)
        link(preview[50021], drawer, "openOverlay")
        link(preview[50071], in_voice)
        call = screen(call_slot, in_voice, 50074, (50107, 50111, 50112), **layout)
        for parts, placeholder, send, composer in ((preview, 50066, 50067, 50060),
                                                   (call, 50121, 50122, 50115)):
            text(parts[placeholder], "Message Green Room")
            for prop in ("bound", "fills"):
                parts[placeholder][prop] = deepcopy(node(50012)[prop])
            parts[send]["visible"] = False
            clone(50016, parts[composer])
        link(call[50143], "Audio", "openOverlay")
        link(call[50146], room)

    for early in (False, True):
        drawer = "Channels before sending" if early else "Channels"
        room = "Room chat before sending" if early else "Room chat"
        in_voice = "Voice before sending" if early else "In voice"
        channels = screen(32 if early else (13 if first else 42), drawer, 50860)
        link(channels[50868], "Server Welcome")
        link(channels[50872], "First conversation" if early else "Message sent")
        link(channels[50877], in_voice)
        link(channels[50878], room)
        room_pair(drawer, room, in_voice, 33 if early else (14 if first else 43),
                  34 if early else 18)

    # The sample restore has no existing membership. The pending invite belongs
    # to this session, not to the backup file or to the profile being restored.
    origin = "Welcome" if first else "Existing profile"
    if not first:
        # As in guided setup, the existing-profile action offers both routes.
        # Reuse the shipped pairing fields, including the combined link/address.
        destination = "Night Shift  ·  nightshift.example:443  ·  Invitation ready"
        for slot, title, source, header in [
            (51, "Link this computer", 4079, 5438),
            (52, "Pairing details", 4117, 5480),
        ]:
            pair = screen(slot, title, source, (header + 4, header + 5, header + 6))
            text(pair[header + 3], destination, 528)
            text(pair[header + 9], "On your trusted computer, open Profile and devices and choose Link a device.")
            text(at(pair[header + 10], 48, 172), "Pairing link or sync server address", 380)
            at(pair[header + 11], 48, 197)
            at(pair[header + 13], 48, 260)
            at(pair[header + 14], 48, 285)
            caption(pair[source], 5448, "Name of this computer", 48, 348, 380)
            device = at(clone(5491, pair[source]), 48, 373)
            text(node(device["children"][0]), "Gaming PC", 280)
            at(pair[header + 16], 48, 460)
            text(pair[header + 17], "Request access")
            at(pair[header + 18], 256, 460)
            back(pair, source, header + 18, origin)
            if slot == 51:
                for field_id in (5449, 5452):
                    link(pair[field_id], "Pairing details")
            else:
                link(pair[5496], "Compare phrase")
        compare = screen(53, "Compare phrase", 4155)
        text(compare[4160], destination, 528)
        back(compare, 4155, 4170, origin)
        link(compare[4155], "Profile linked", delay_ms=4500)
        linked = screen(54, "Profile linked", 4236)
        text(linked[4241], destination, 528)
        text(linked[4254], "Continue")
        link(linked[4253], "Join after restore")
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
    link(restored[4747], "Paste invitation" if first else "Join after restore")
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

    flow(f"{arm} · {label}", start)
    if not first:
        flow("B · Verified domain", "Domain · Paste")
        flow("B · Multiple profiles", "Choose profile")
        startup(screen, link, flow, room_pair)

    for control, target, action, trigger in links:
        step = {"type": action}
        if target:
            step["dest"] = frames[target]["id"]
        if action == "openOverlay":
            step.update(position="center", close_on_outside=True,
                        background={"r": 0.02, "g": 0.04, "b": 0.06, "a": 0.65})
            if frames[target]["width"] == 240:
                x, y = control["transform"][4:]
                step.update(position="manual", offset=[12 - x, 68 - y],
                            background={"r": 0, "g": 0, "b": 0, "a": 0.15})
        control.setdefault("interactions", []).append({
            "trigger": trigger, "actions": [step], "transition": {"type": "instant"},
            "duration_ms": 300, "easing": "easeOut",
        })


trial("B", "Invitation first", 0)
trial("A", "Profile first", 7540)

# Keep the Layers list in the same order as each walkthrough on the canvas.
for area in page["children"]:
    node(area)["children"].sort(key=lambda i: node(i)["transform"][4:][::-1])

def promote():
    # Retain the baseline and the trial arm for T-144. Preserve comment anchors.
    for group in (28413, 18068, 28183, 28367):
        node(group)["name"] = "Archive · " + node(group)["name"]
    for key in (2993, 28353):
        node(key)["name"] = "Archive · " + node(key)["name"]
    join = node(1964)
    for flow in join["flows"]:
        if flow["start"] in (1965, 28368, 17871, 13860):
            flow["name"] = "Archive · " + flow["name"]
    for key in (3181, 3209, 3239, 3265, 3293):
        text(node(key), "Open Sideband and paste this whole message. Already set up? Choose Add server first.")

    pages = {node(i)["name"]: node(i) for i in doc["pages"]}
    entries = {}
    frames = {}
    for gid in page["children"]:
        group = node(gid)
        theme, _, label = group["name"].removeprefix("→ ").partition(" · ")
        dest = pages[theme]
        bottom = max(node(i).get("transform", [0] * 6)[5] + node(i)["height"]
                     for i in dest["children"])
        at(group, 0, bottom + 180)
        group["name"] = "Archive · " + label if label.startswith("A ·") else label
        group["parent"] = dest["id"]
        dest["children"].append(gid)
        for fid in group["children"]:
            frames[node(fid)["name"]] = fid
            entries[fid] = dest
    for flow in reversed(page["flows"]):
        target = entries[flow["start"]]
        if flow["name"] == "A · Profile first":
            flow["name"] = "Archive · " + flow["name"]
            target["flows"].append(flow)
        else:
            target.setdefault("flows", []).insert(0, flow)
    node(8681)["interactions"][0]["actions"][0]["dest"] = frames["B · Paste invitation"]
    text(node(8683), "Join a server → B · Paste invitation")
    directory = node(8646)
    y = directory["height"] - 20
    for x, label, description, target in [
        (36, "Startup", "Choose a server and profile for this device", "Startup · Off"),
        (469, "Automatic connection", "Cancel or continue to Welcome", "Launch · Connecting"),
    ]:
        entry = at(clone(8724, directory), x, y)
        entry["name"] = label
        text(node(entry["children"][0]), label)
        text(node(entry["children"][1]), description)
        entry["interactions"] = deepcopy(node(8724)["interactions"])
        entry["interactions"][0]["actions"][0]["dest"] = frames[target]
    directory["height"] = y + 90
    page["children"] = []
    doc["pages"].remove(page["id"])
    remove(page["id"])
    doc["current_page"] = join["id"]


promote()
output = BytesIO()
with zipfile.ZipFile(output, "w") as archive:
    for entry, raw in entries:
        if entry.filename == "document.json":
            raw = json.dumps(doc, ensure_ascii=False, separators=(",", ":")).encode()
        archive.writestr(entry, raw)
WORKSPACE.write_bytes(output.getvalue())
