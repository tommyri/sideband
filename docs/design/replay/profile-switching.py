"""Replay the review-only profile journey on the current Sideband workspace."""

from voice_figcraft import (
    box, clone, ink, kids, label, link, new_page, node, nodes, part, save, walk,
)

page = new_page("Drafts · Profile switching (#60, #206)")
frames = {}
wires = []


def place(item, x, y):
    item["transform"][4:] = [x, y]
    return item


def section(title, y):
    group = place(clone(page, node(202501), True), 0, y)
    group.update(name="→ " + title, width=3240, height=1320)
    return group


def screen(group, name, source=204381, empty=False):
    original = frames[source] if isinstance(source, str) else node(source)
    row, col = divmod(len(kids(group)), 4)
    item = place(clone(group, original, empty), 40 + 800 * col, 40 + 640 * row)
    assert name not in frames and row < 2
    item["name"] = name
    frames[name] = item
    return item


def omit(parent, *items):
    for item in items:
        parent["children"].remove(item["id"])
        for child in walk(item):
            del nodes[str(child["id"])]


def wire(item, target, key=None):
    wires.append((item, target, key))


def change(text, title, width=None):
    text.update(name=title, characters=title)
    if width:
        text["width"] = width
    return text


def surface(parent, title, x, y, width, height, color="Raised", radius=8):
    item = box(parent, title, x, y, width, height, color, radius)
    ink(item, "Edge", "stroke")
    item["stroke"] = {"weight": 1, "align": "inside"}
    return item


def action(parent, title, x, y, width, target=None, primary=False, large=False):
    if large:
        source = 204418 if primary else 204420
    else:
        source = 402479 if primary else 402481
    button = place(clone(parent, node(source)), x, y)
    button.update(name=title, width=width)
    if "props" in button:
        button["props"]["Label"] = title
    change(kids(button)[0], title, width if large else width - 2)
    if target:
        wire(button, target)
    return button


def avatar(parent, name, x, y, size=40):
    background = "Avatar sage" if name == "Tommy" else "Avatar lilac"
    disk = box(parent, name + " initial", x, y, size, size, background, size / 2)
    label(disk, name[0], 0, (size - 20) / 2, size, 5, "Canvas", align="center")


def field(parent, title, value, y, target, compact=False):
    entry = place(clone(parent, node(204317 if target else 204403)), 0, y)
    entry.update(name=title, width=460 if compact else 478, height=36 if compact else 42)
    entry["props"]["Value"] = value
    place(change(kids(entry)[0], value, entry["width"] - 26), 13, 8 if compact else 10)
    if target:
        wire(entry, target)


first = section("Join a server · First visit · #60", 0)
create = section("Settings · Another profile · #206", 1440)
join = section("Join a server · Second membership · #60", 2880)
switch = section("Chat and voice · Switch accounts · #60", 4320)
again = section("Join a server · Reconnect · #60", 5760)
defaults = section("Chat and voice · One visit · #60", 7200)
manage = section("Settings · Next connection · #60", 8640)
options = section("Join a server · Sign-in options · #60", 10080)
options["height"] = 680
plan = section("Interaction plan · Profiles · #60, #206", 10880)
plan.update(width=1800, height=610)

# Use the verified-invitation path. Never infer the username from the profile name.
invite = screen(first, "Invitation", 202551)
body = part(invite, "Form content")
change(kids(body)[1], "Only continue if someone you trust sent you this invitation.\nSideband will check the server before you join.")
change(kids(part(body, "Invitation destination"))[1], "fridaygames.example")
wire(part(body, "Join server"), "First profile")
wire(invite, "First profile", "Enter")
for control in (part(body, "Cancel"), part(kids(invite)[0], "Close")):
    wire(control, "Paste invitation")
wire(invite, "Paste invitation", "Escape")

for source, name, advance in (
    (204295, "First profile", "Tommy"),
    (204338, "Tommy", "First username"),
    (204381, "First username", "Welcome as Tommy"),
):
    frame = screen(first, name, source)
    header, body = kids(frame)
    fields = kids(body)
    change(kids(fields[0])[0], "FG")
    change(fields[1], "Friday Games", 300)
    change(fields[2], "fridaygames.example:443", 300)
    change(fields[4], "Join Friday Games")
    change(fields[8], "Username on Friday Games", 207)
    place(fields[9], 212, 220)["width"] = 266
    if name == "First username":
        fields[10]["props"]["Value"] = "riska"
        change(kids(fields[10])[0], "riska")
    # No preference checkbox when there's only one possible account.
    omit(body, fields[15])
    for control in fields[16:]:
        x, y = control["transform"][4:]
        place(control, x, y - 32)
    wire(fields[{"First profile": 7, "Tommy": 10, "First username": 16}[name]], advance)
    wire(frame, advance, "Enter")
    wire(fields[-1], "Invitation")
    wire(part(header, "Close"), "Paste invitation")
    wire(frame, "Invitation", "Escape")


def welcome(group, name, who, menu, settings=None):
    frame = screen(group, name, 205742)
    header = kids(frame)[0]
    handle = "@riska" if who == "Tommy" else "@studio"
    change(kids(header)[0], "Friday Games", 116)
    kids(header)[1]["width"] = 116
    for tool in ("Find", "Members", "Account"):
        item = part(header, tool)
        place(item, item["transform"][4] - 124, 15)
    trigger = surface(header, handle, 614, 13, 132, 40)
    avatar(trigger, who, 7, 6, 28)
    label(trigger, handle, 42, 10, 68, 5, "Ink")
    place(clone(trigger, node(402285)), 108, 12)
    wire(trigger, menu)
    part(header, "Account")["name"] = "Settings"
    wire(part(header, "Settings"), settings or "Profiles · " + name)
    icon = kids(frame)[1]
    icon["name"] = "Friday Games"
    change(kids(icon)[0], "FG")
    change(kids(frame)[2], "Welcome to Friday Games")
    change(kids(frame)[3], f"Connected as {handle}. Open #general to say hello, or choose a channel.")
    kids(frame)[8]["name"] = "Auto-connect to Friday Games"
    change(kids(kids(frame)[8])[-1], "Connect to Friday Games when Sideband starts")
    change(kids(frame)[9], f"On this device only. You’ll start on Welcome as {handle}, with voice off.")
    if name != "Welcome as Tommy":
        omit(frame, *kids(frame)[10:])
    return frame


def menu(group, name, origin, who, disconnect, other=None, settings=None):
    frame = screen(group, name, origin)
    dismiss = box(frame, "Close profile menu", 0, 0, 760, 600, None)
    wire(dismiss, origin)
    wire(frame, origin, "Escape")
    panel = surface(frame, "Profile menu", 398, 62, 348, 282 if other else 198, "Panel", 12)
    label(panel, "Friday Games", 16, 14, 312, 3, "Ink")
    offset = 46
    for index, profile in enumerate([who, "Studio" if who == "Tommy" else "Tommy"]):
        if index and not other:
            break
        row = surface(panel, profile, 12, offset, 324, 70, "Raised")
        avatar(row, profile, 12, 15)
        label(row, profile, 64, 13, 152, 5, "Ink")
        member = "@riska" if profile == "Tommy" else "@studio"
        new = index and other == "Join as Studio"
        label(row, "New to Friday Games" if new else member, 64, 36, 152)
        if index:
            action(row, "Join…" if new else "Switch…", 222, 17, 90, other)
        else:
            label(row, "Connected", 212, 25, 98, 5, "Mint", align="right")
        offset += 82
    box(panel, "Divider", 12, offset + 3, 324, 1, "Edge")
    action(panel, "Manage profiles", 12, offset + 17, 170, settings or "Profiles · " + origin)
    action(panel, "Disconnect", 190, offset + 17, 146, disconnect)


welcome(first, "Welcome as Tommy", "Tommy", "Tommy only", "Profiles")
menu(first, "Tommy only", "Welcome as Tommy", "Tommy", "One membership", settings="Profiles")
paste = screen(first, "Paste invitation", 204230)
wire(part(paste, "Entry / filled"), "Invitation")


def settings_frame(name, title, close, group=create):
    frame = screen(group, name, close)
    clone(frame, node(402428))
    shell = clone(frame, node(402429))
    area = kids(shell)[-1]
    omit(area, *kids(area))
    area["name"] = title
    label(area, title, 0, 0, 460, 2, "Ink")
    wire(part(shell, "Close"), close)
    wire(frame, "Profiles" if title == "Create profile" else close, "Escape")
    return frame, area


def profile_list(name, origin, added=False, active=None, remembered=None):
    group = manage if active else create
    frame, area = settings_frame(name, "Profiles on this computer", origin, group)
    label(area, "A profile can join several servers. You can use a different username on each one.",
          0, 40, 460, lines=2)
    for index, who in enumerate(("Tommy", "Studio") if added else ("Tommy",)):
        row = surface(area, who, 0, 96 + 82 * index, 460, 72, radius=10)
        avatar(row, who, 14, 15, 42)
        label(row, who, 68, 13, 166, 5, "Ink")
        detail = "Friday Games   ·   @studio" if active else "No servers yet"
        label(row, detail if index else "Friday Games   ·   @riska", 68, 38, 260)
        if who == (active or "Tommy"):
            label(row, "Connected", 140, 13, 130, 6, "Mint")
        action(row, "Manage", 350, 18, 96)
    if active:
        row = surface(area, "Next connection", 0, 268, 460, 72, radius=10)
        label(row, "Friday Games", 14, 13, 272, 5, "Ink")
        next_time = "Connect as " + remembered if remembered else "Ask each time"
        label(row, "Next connection   ·   " + next_time, 14, 38, 275)
        if remembered:
            clean = "Back as Tommy" if active == "Tommy" else "Welcome as Studio"
            action(row, "Ask each time", 308, 18, 138, "Profiles · " + clean)
    elif added:
        label(area, "Studio is ready. You’re still connected as @riska.", 0, 266, 460, 6, "Mint")
        action(area, "Join Friday Games as Studio…", 0, 302, 242, "Join as Studio")
    clone(area, node(402478))
    action(area, "Create profile", 0, 396, 126, None if added else "Create profile", True)
    action(area, "Link this computer", 134, 396, 150)
    action(area, "Restore from backup", 292, 396, 168)

profile_list("Profiles", "Welcome as Tommy")
for name, filled in (("Create profile", False), ("Name Studio", True)):
    frame, area = settings_frame(name, "Create profile", "Welcome as Tommy")
    label(area, "Profile name", 0, 52, 460, 5, "Ink")
    field(area, "Profile name", "Studio" if filled else "", 76, None if filled else "Name Studio", True)
    label(area, "For your devices and backups. Choose a username when you join a server.",
          0, 120, 460, lines=2)
    box(area, "Divider", 0, 184, 460, 1, "Edge")
    label(area, "A separate profile", 0, 206, 460, 5, "Ink")
    label(area, "This profile starts with no servers and needs its own backup. Tommy stays connected to Friday Games.",
          0, 234, 460, lines=2)
    action(area, "Cancel", 216, 396, 92, "Profiles")
    submit = action(area, "Create profile", 316, 396, 144, "Studio created" if filled else None, filled)
    if not filled:
        submit["opacity"] = 0.45
    wire(frame, "Studio created" if filled else "Name Studio", "Enter")

welcome(create, "Tommy still connected", "Tommy", "Studio has no account", "Studio created")
profile_list("Studio created", "Tommy still connected", added=True)
# Put the result beside the form, before closing Settings.
created, connected = frames["Studio created"], frames["Tommy still connected"]
place(created, 2440, 40)
place(connected, 40, 680)
create["children"][-2:] = [created["id"], connected["id"]]
menu(create, "Studio has no account", "Tommy still connected", "Tommy",
     "One account after setup", "Join as Studio", "Studio created")

# A second account is an explicit enrollment, separate from local creation.
for index, name in enumerate(("Join as Studio", "Studio username", "Second invitation")):
    frame = screen(join, name, "First username")
    header, body = kids(frame)
    fields = kids(body)
    omit(body, *fields[4:])
    change(fields[3], "Saved server")
    label(body, "Join Friday Games as Studio", 0, 88, 478, 2, "Ink")
    label(body, "Studio needs a separate account here.\nTommy’s messages and roles stay with @riska.",
          0, 132, 478, lines=2)
    label(body, "Username on Friday Games", 0, 188, 478, 5, "Ink")
    field(body, "Username", "studio" if index else "", 212, None if index else "Studio username")
    label(body, "3–32 lowercase letters, digits, underscores or dots.", 0, 258, 478)
    label(body, "Invitation code", 0, 292, 478, 5, "Ink")
    field(body, "Invitation code", "•••• •••• ••••" if index == 2 else "", 316,
          "Second invitation" if index == 1 else None)
    label(body, "Ask the host for a new invitation for Studio.", 0, 362, 478)
    label(body, "Joining will disconnect @riska from Friday Games.", 0, 404, 478, 5, "Ink")
    target = ("Studio username", "Second invitation", "Welcome as Studio")[index]
    submit = action(body, "Join and switch", 0, 444, 200, target if index == 2 else None, index == 2, True)
    if index != 2:
        submit["opacity"] = 0.45
    action(body, "Cancel", 212, 444, 112, "Tommy still connected", large=True)
    wire(part(header, "Close"), "Tommy still connected")
    wire(frame, "Tommy still connected", "Escape")
    wire(frame, target, "Enter")

welcome(join, "Welcome as Studio", "Studio", "Studio connected")
menu(join, "Studio connected", "Welcome as Studio", "Studio", "Two accounts", "Switch to Tommy")
welcome(switch, "Back as Tommy", "Tommy", "Tommy connected")
menu(switch, "Tommy connected", "Back as Tommy", "Tommy", "Two accounts", "Switch to Studio")

def confirm(group, title, who, origin, destination):
    handle, old = ("@riska", "@studio") if who == "Tommy" else ("@studio", "@riska")
    frame = screen(group, title, origin)
    backdrop = clone(frame, node(402428))
    wire(backdrop, origin)
    panel = surface(frame, "Switch account", 140, 161, 480, 278, "Canvas", 12)
    label(panel, "Switch to " + who + "?", 24, 22, 430, 2, "Ink")
    avatar(panel, who, 24, 76, 44)
    label(panel, who, 80, 75, 350, 5, "Ink")
    label(panel, handle + " on Friday Games", 80, 98, 350)
    label(panel, f"Sideband will disconnect {old} from Friday Games. Other servers stay connected. Your drafts stay with {old}.",
          24, 143, 432, lines=3)
    action(panel, "Cancel", 154, 218, 100, origin)
    action(panel, "Switch to " + handle, 262, 218, 194, destination, True)
    wire(frame, origin, "Escape")


confirm(switch, "Switch to Tommy", "Tommy", "Welcome as Studio", "Back as Tommy")
confirm(switch, "Switch to Studio", "Studio", "Back as Tommy", "Welcome as Studio")


def saved(group, name, target, handle=None, choices=None):
    frame = screen(group, name, 8272)
    rail = kids(frame)[0]
    server = part(rail, "Night Shift")
    server["name"] = "Friday Games"
    change(kids(server)[0], "FG")
    change(kids(part(rail, "Open profile card"))[-1], "S" if handle == "@studio" else "T")
    if handle == "@studio":
        ink(kids(part(rail, "Open profile card"))[0], "Avatar lilac")
    change(kids(frame)[2], "Friday Games", 510)
    change(kids(frame)[3], "fridaygames.example:443", 510)
    change(kids(frame)[7], "Connect when you’re ready.")
    change(kids(frame)[8], "You’ll open Welcome. Join voice whenever you like.")
    omit(frame, *kids(frame)[-2:])
    action(frame, "Connect as " + handle if handle else "Connect", 96, 419, 176, target, True)
    action(frame, "Sign-in options", 280, 419, 156, choices)
    wire(frame, target, "Enter")


saved(first, "One membership", "Welcome as Tommy", "@riska")
saved(create, "One account after setup", "Tommy still connected", "@riska")
saved(again, "Two accounts", "Choose once", choices="Choose once")
for remembered, name in enumerate(("Choose once", "Remember choice")):
    frame = screen(again, name, 13732)
    header = kids(frame)[0]
    change(part(header, "Chat"), "Welcome", 72)
    for item in kids(header)[3:-1]:
        x, y = item["transform"][4:]
        place(item, x - 42, y)
    change(kids(frame)[4], "Saved server")
    change(kids(frame)[6], "Which account do you want to use on Friday Games?")
    omit(frame, *kids(frame)[7:])
    check = clone(frame, node(14728 if remembered else 14710))
    clone(frame, node(14713))
    wire(check, "Choose once" if remembered else "Remember choice")
    for index, (who, handle, target) in enumerate((
        ("Tommy", "@riska", "Back as Tommy"), ("Studio", "@studio", "Welcome as Studio")
    )):
        row = surface(frame, who, 141, 299 + index * 72, 478, 62)
        avatar(row, who, 12, 9, 44)
        label(row, who, 70, 9, 332, 5, "Ink")
        label(row, handle + " on Friday Games", 70, 31, 332)
        place(clone(row, node(14703)), 450, 25)
        wire(row, who + " remembered" if remembered else target)
    wire(part(header, "Close"), "Two accounts")
    wire(frame, "Two accounts", "Escape")

for who, handle in (("Tommy", "@riska"), ("Studio", "@studio")):
    # Keep the preference when the user switches just for this visit.
    other = "Studio" if who == "Tommy" else "Tommy"
    target = who + " remembered"
    menu_name = who + " default"
    next_visit = "Reconnect as " + who
    welcome(again, target, who, menu_name)
    menu(again, menu_name, target, who, next_visit, "Visit as " + other)
    saved(switch, next_visit, target, handle, "Choose once · " + who)
    visit = other + " for this visit"
    confirm(defaults, "Visit as " + other, other, target, visit)
    welcome(defaults, visit, other, other + " menu")
    menu(defaults, other + " menu", visit, other, next_visit, "Return to " + who)
    confirm(defaults, "Return to " + who, who, visit, target)
    ordinary = "Back as Tommy" if who == "Tommy" else "Welcome as Studio"
    for origin, active, preference in ((ordinary, who, None), (target, who, handle), (visit, other, handle)):
        profile_list("Profiles · " + origin, origin, True, active, preference)
    for mode, toggle in (("Choose once", "Remember choice"), ("Remember choice", "Choose once")):
        picker = screen(options, mode + " · " + who, mode)
        change(kids(picker)[6], f"Usually {handle}. Choose once or remember a different profile.")
        wire(part(kids(picker)[0], "Close"), next_visit)
        wire(picker, next_visit, "Escape")
        wire(part(picker, "Remember for this server"), toggle + " · " + who)
        wire(part(picker, who), target)
        wire(part(picker, other), visit if mode == "Choose once" else other + " remembered")


def board(x, title, rows):
    panel = place(clone(plan, node(218601)), x, 40)
    panel["name"] = title
    change(kids(panel)[0], title)
    for index, (topic, detail) in enumerate(rows):
        heading, copy = kids(panel)[2 + index * 3:4 + index * 3]
        change(heading, topic)
        change(copy, detail)["height"] = 60


board(40, "Create a separate profile", [
    ("First visit", "Verify the invitation before asking for names. Focus Profile name, then Username. Leave the username blank. In Present, select empty fields to enter sample values. Join once and open Welcome with voice off."),
    ("One account", "Show the signed-in username in the profile menu trigger. For one unambiguous membership, Connect as @riska goes straight to Welcome. Keep trust checks, passwords and recovery. Never silently try another profile."),
    ("Create in Settings", "Create profile stays available beside Link this computer and Restore from backup. Focus the empty name. Cancel or Escape returns to the list. Successful creation keeps the current session, call and draft. Back up profiles separately."),
    ("Join separately", "An unused profile needs its own membership. For invite-only servers, use a fresh invitation. Respect closed registration and server passwords. A failed join keeps the original account selected. Offer backup after the first delivered message."),
])
board(920, "Switch on this server", [
    ("Open the account menu", "Open the username with Enter or Space. Show the connected account first. Show Join for an unused profile and Switch for an existing member. Include server usernames even when profile names match. Escape returns focus to the trigger."),
    ("Switch now", "Focus Cancel. Confirm the destination and server. If in voice or sharing, spell out what will end before confirming. Save drafts under their original account. Leave other servers alone. A switch does not change the remembered account."),
    ("Next connection", "With two memberships and no default, offer both before connecting. Tab reaches Remember before the rows. Remember only after successful sign-in. Sign-in options can change or clear the default. Keep startup and profile choice separate."),
    ("Failure and recovery", "Keep missing or conflicting preferences explicit. Never sign in as another profile on failure. Do not transfer roles, messages, permissions or drafts. On success, announce the username and move focus to Welcome."),
])

for item, target, key in wires:
    assert item is node(item["id"])
    link(item, frames[target], key)
for start, title, detail in (
    ("Invitation", "From invitation to switching", "Select each blank field to fill it. Join, then choose Settings and Create profile."),
    ("Profiles", "Create Studio", "Create profile, select the name field, then confirm. Tommy stays connected."),
    ("Tommy still connected", "Join with Studio", "Choose @riska, then Join beside Studio. Select both fields and Join and switch."),
    ("Welcome as Studio", "Switch back to Tommy", "Choose @studio and Switch beside Tommy. Try Cancel, then confirm."),
    ("Two accounts", "Remember a profile", "Connect, tick Remember and choose a profile. Open the username and disconnect to see the next connection."),
):
    page["flows"].append(dict(start=frames[start]["id"], name=title, description=detail))

# Check the complete walk from the invitation, including branches and loops.
pending = [frames["Invitation"]["id"]]
reached = set()
while pending:
    current = pending.pop()
    if current in reached:
        continue
    reached.add(current)
    for child in walk(node(current)):
        for interaction in child.get("interactions", []):
            if interaction["trigger"]["type"] == "onClick":
                pending.append(interaction["actions"][0]["dest"])
assert reached == {frame["id"] for frame in frames.values()}

save()
