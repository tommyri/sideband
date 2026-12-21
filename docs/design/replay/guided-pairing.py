"""Replay the guided pairing review in the single Sideband workspace."""

from voice_figcraft import (
    box, caption, clone, doc, ink, kids, label, link, new_page, node, save, walk,
)

page = new_page("Drafts · Guided pairing (#47, #52, #206)")
frames, wires, sections = {}, [], []
W, H = 1616, 710
host = "radio.nightshift.fm:443"
code = "K7M4D-P6W9T-N3J8F"
replacement = "R7TMP-4W3HJ-F5B8P"
phrase = "maple  ·  lantern  ·  river"


def route(prefix, step):
    return prefix + step.capitalize() if prefix else step


def at(item, x, y, scale=1):
    item["transform"] = [scale, 0, 0, scale, x, y]
    return item


def edge(item, color="Edge", weight=1):
    ink(item, color, "stroke")
    item["stroke"] = dict(weight=weight, align="inside")
    return item


def group(name, cols=3):
    s = clone(page, node(8816), True)
    s.update(name="→ " + name, width=40 + cols * (W + 40), height=40)
    sections.append(s)
    return s


def frame(s, key, title, w=W, h=H):
    col = len(kids(s)) % round((s["width"] - 40) / (W + 40))
    row = len(kids(s)) // round((s["width"] - 40) / (W + 40))
    x, y = 40 + col * (W + 40), 40 + row * (H + 40)
    f = box(s, title, x, y, w, h, "Rail")
    s["height"] = max(s["height"], y + h + 40)
    assert key not in frames
    frames[key] = f
    return f


def go(item, dest, key=None):
    if dest:
        wires.append((item, dest, key))
    return item


def text(p, t, x, y, w, style=6, color="Secondary", lines=1, align="left"):
    return label(p, t, x, y, w, style, color, lines, align)


def icon(p, source, x, y, w, c="Secondary"):
    orig = node(source)
    icon = at(clone(p, orig), x, y, w / orig["width"])
    for child in walk(icon):
        for attr in ("fill", "stroke"):
            if child.get(attr + "s"):
                ink(child, c, attr)
    return icon


def panel(p, title, x, y, w, h, fill="Panel"):
    return edge(box(p, title, x, y, w, h, fill, 10))


def button(p, title, x, y, w, dest, kind="primary", h=42):
    color, fg = {"primary": ("Coral", "On coral"), "secondary": ("Raised", "Ink"),
                 "off": ("Raised", "Muted"), "link": (None, "Mint"),
                 "quiet": (None, "Secondary")}[kind]
    b = box(p, title, x, y, w, h, color, 8)
    if kind == "secondary":
        edge(b)
    text(b, title, 4, (h-20)/2, w-8, 5, fg, align="center")
    return go(b, dest)


def field(p, title, value, x, y, w, dest=None, empty=False, focus=False):
    text(p, title, x, y, w, 5, "Secondary")
    f = edge(box(p, title + " field", x, y+26, w, 42, "Panel", 8),
             "Focus" if focus else "Edge", 2 if focus else 1)
    text(f, value, 14, 9, w-28, 4, "Muted" if empty else "Ink")
    return go(f, dest)


def logo(p, x, y, second=False):
    item = box(p, "Friday Games" if second else "Night Shift", x, y, 40, 40,
               "Avatar lilac" if second else "Coral", 11)
    text(item, "F" if second else "N", 0, 7, 40, 3, "On coral", align="center")


def paired(section, key, title, active="both", back=None):
    f = frame(section, key, title)
    windows = []
    for idx, (name, src, window, x) in enumerate([
        ("Gaming PC   ·   Windows", 4151, 4155, 32),
        ("MacBook   ·   macOS", 4153, 4156, 824),
    ]):
        tone = "Mint" if active in ("both", idx) else "Muted"
        icon(f, src, x+2, 27, 18, tone)
        text(f, name, x+32, 23, 320, 5, tone)
        surface = at(clone(f, node(window), True), x, 66)
        surface.update(name=name)
        windows.append(surface)
    button(f, "All paths", 1484, 13, 100, "index", "secondary", 36)
    go(f, back, "Escape")
    return windows


def header(p, mac=False, name=None):
    bar = clone(p, node(4173 if mac else 4157))
    txt = kids(bar)[2]
    txt["width"] = 348
    caption(txt, name or ("Settings  /  Profile and devices" if mac else "Use an existing profile"), "Muted")


def heading(p, title, detail, mac=False, name=None):
    header(p, mac, name)
    text(p, title, 68, 98, 630, 2, "Ink")
    text(p, detail, 68, 143, 626, 4, "Secondary", 3)


def first(p):
    rail = clone(p, node(625225))
    rail["height"] = p["height"]
    kids(rail)[-1]["transform"][5] = p["height"] - 44
    go(kids(rail)[2], "join")
    card = at(clone(p, node(625236), True), (p["width"]-64-584)/2+64, (p["height"]-524)/2)
    card["height"] = 524
    clone(card, node(625237))
    text(card, "Welcome to Sideband", 32, 169, 520, 1, "Ink")
    for y, symbol, title, explain, dest in [
        (240, 4305, "Join a server", "Start with an invitation or a server address.", "join"),
        (324, 3977, "I already use Sideband", "Bring your profile and servers from another computer.", "start"),
    ]:
        b = panel(card, title, 32, y, 520, 74, "Raised")
        icon(b, symbol, 20, 28, 19, "Mint" if dest == "start" else "Coral")
        text(b, title, 58, 12, 420, 3, "Ink")
        text(b, explain, 58, 41, 420)
        icon(b, 407141, 492, 31, 6)
        go(b, dest)
    box(card, "Divider", 32, 427, 520, 1, "Edge")
    text(card, "Lost access to your other computer?", 32, 457, 300)
    button(card, "Restore from backup", 383, 447, 177, "restore", "link")


def settings(p, view="profiles"):
    mac = view != "existing"
    win = clone(p, node(407098), True)
    for src in kids(node(407098))[:-1]:
        item = clone(win, src)
        if item["name"] == "Sync servers":
            item["name"] = "Profile sync"
            caption(kids(item)[0], "Profile sync", "Secondary")
        if item["name"] == "Close":
            go(item, "index")
    content = box(win, "Profile and devices", 236, 96, 460, 440, None)
    if view == "manage":
        avatar = box(content, "Tommy", 0, 3, 44, 44, "Avatar sage", 22)
        text(avatar, "T", 0, 9, 44, 3, "On coral", align="center")
        text(content, "Tommy", 60, 0, 370, 2, "Ink")
        text(content, "MacBook  ·  This computer", 60, 32, 380)
        memberships = clone(content, node(407130))
        for line, handle in zip(kids(memberships)[1::2], ["@tommy", "@riska"]):
            line["width"] = 162
            line["transform"][4] = 280
            line["align_h"] = "right"
            caption(line, handle, "Secondary")
        for i, title in enumerate(["Edit profile", "Add another computer", "Devices", "Manage backup"]):
            b = box(content, title, 0, 166+i*48, 460, 46, None)
            text(b, title, 0, 12, 414, 5, "Ink")
            icon(b, 407141, 442, 17, 6)
            box(b, "Divider", 0, 45, 460, 1, "Edge")
            go(b, [None, "one", None, "backup"][i])
        button(content, "Back", 0, 394, 84, "start", "secondary", 36)
        return
    text(content, "Profiles on this computer", 0, 0, 460, 2, "Ink")
    text(content, "Choose a profile to use on another computer." if mac else
         "Adding another profile keeps the accounts you already use here.", 0, 43, 454, 6, lines=2)
    card = panel(content, "Tommy" if mac else "Gaming", 0, 94, 460, 78)
    circle = box(card, "Profile", 14, 18, 42, 42, "Avatar sage", 21)
    text(circle, "T" if mac else "G", 0, 8, 42, 3, "On coral", align="center")
    text(card, "Tommy  ·  Current" if mac else "Gaming  ·  Current", 68, 14, 266, 5, "Ink")
    text(card, "Night Shift and Friday Games" if mac else "Night Shift  ·  @alex.pc", 68, 41, 266)
    button(card, "Manage", 348, 21, 98, "manage" if mac else None, "secondary", 36)
    if mac:
        other = panel(content, "Studio", 0, 182, 460, 78)
        avatar = box(other, "Profile", 14, 18, 42, 42, "Avatar sand", 21)
        text(avatar, "S", 0, 8, 42, 3, "On coral", align="center")
        text(other, "Studio", 68, 14, 266, 5, "Ink")
        text(other, "Work  ·  @studio", 68, 41, 266)
        button(other, "Manage", 348, 21, 98, "studio", "secondary", 36)
    box(content, "Divider", 0, 290, 460, 1, "Edge")
    button(content, "Use an existing profile", 0, 314, 222, "existingEntry" if not mac else None, "secondary", 36)
    button(content, "Restore from backup", 230, 314, 230, "restore", "secondary", 36)
    button(content, "Create profile", 0, 364, 146, None, "quiet", 36)


def receive(p, mode="empty", cancel="welcome", prefix="", copied=False):
    address = "play.friday.games:443" if prefix == "friday" else host
    digits = replacement if prefix == "renew" else code
    manual = mode in ("manual", "typed")
    filled = mode in ("typed", "pasted")
    if mode == "instructions":
        heading(p, "Use your profile on this computer", "You’ll keep your usernames, roles and servers. Have both computers\nnearby so you can check that they’re connecting to each other.")
        for i, line in enumerate([
            "On your other computer, open Settings → Profile and devices.",
            "Choose Manage next to the profile you want to bring over.",
            "Select Add another computer. Keep that window open.",
        ]):
            y = 226 + i * 52
            dot = box(p, "Step " + str(i+1), 68, y, 30, 30, "Voice tint", 15)
            text(dot, str(i+1), 0, 5, 30, 5, "Mint", align="center")
            text(p, line, 112, y+3, 582, 4, "Ink")
        button(p, "I have a link or code", 68, 411, 202, route(prefix, "copied" if copied else "invite"))
        button(p, "Back", 280, 411, 90, cancel, "secondary")
        text(p, "Can’t use the other computer?", 68, 512, 233)
        button(p, "Restore from backup", 265, 501, 182, "restore", "link")
        return
    heading(p, "Enter the address and code" if manual else "Use your private link",
            "Copy both details from your other computer. The code works once." if manual else
            "Paste the link from Add another computer on your other device.")
    if manual:
        field(p, "Server address", address if filled else "Server address from the other screen",
              68, 208, 316, route(prefix, "typed"), not filled, not filled)
        field(p, "One-time code", digits if filled else "XXXXX-XXXXX-XXXXX",
              400, 208, 292, route(prefix, "typed"), not filled)
        button(p, "Use a private link instead", 62, 282, 203, route(prefix, "invite"), "link", 36)
    elif filled:
        item = panel(p, "Recognized link", 68, 208, 624, 70)
        icon(item, 52834, 18, 26, 18, "Mint")
        text(item, "Link received", 52, 11, 276, 5, "Ink")
        text(item, address, 52, 36, 400)
        button(item, "Change", 518, 16, 94, route(prefix, "invite"), "secondary", 36)
    else:
        field(p, "Private link", "Paste the link here", 68, 208, 624, route(prefix, "pasted"), True, True)
        button(p, "Enter an address and code instead", 57, 282, 269, route(prefix, "manual"), "link", 36)
    field(p, "Name this computer", "Gaming PC", 68, 338, 624)
    text(p, "You’ll see this name when you approve access.", 68, 416, 624)
    button(p, "Continue", 68, 478, 148, "compare" if filled else None, "primary" if filled else "off")
    button(p, "Cancel", 226, 478, 102, cancel, "secondary")


def offer(p, mode):
    admin = mode == "admin"
    choice = mode == "many"
    empty = mode in ("none", "admin")
    second = mode == "friday"
    if empty:
        heading(p, "No server offers profile sync",
                "You can still bring your profile over with a backup file and its 12 recovery\nwords. Future changes won’t sync automatically.", True)
        if admin:
            item = panel(p, "Managed server", 68, 230, 624, 126)
            logo(item, 18, 18)
            text(item, "Night Shift", 72, 16, 300, 5, "Ink")
            text(item, "You manage this server.", 72, 40, 360)
            text(item, "Allow all members to store encrypted profiles on this server.", 18, 84, 590)
            button(item, "Review settings", 444, 18, 162, "adminConfirm", "secondary", 36)
        else:
            text(p, "If a server is offline, reconnect and check again. You can also ask a server\nowner to turn on profile sync.", 68, 236, 610, 4, lines=2)
        button(p, "Use a backup file", 68, 404, 172, "backup")
        button(p, "Check again", 250, 404, 138, "check", "secondary")
        button(p, "Cancel", 400, 404, 92, "manage", "quiet")
        return
    if mode == "adminConfirm":
        heading(p, "Offer profile sync on Night Shift?",
                "This changes the server for everyone. Members will be able to store\nan encrypted copy of their profile on Night Shift.", True)
        item = panel(p, "Server permission", 68, 232, 624, 84)
        logo(item, 20, 22)
        text(item, "Night Shift", 76, 18, 520, 5, "Ink")
        text(item, host, 76, 43, 520)
        text(p, "You’ll choose separately whether to save Tommy’s profile here.", 68, 348, 628)
        button(p, "Enable for all members", 68, 424, 215, "one")
        button(p, "Cancel", 293, 424, 112, "admin", "secondary")
        return
    title = "Choose where to sync" if choice else "Use " + ("Friday Games" if second else "Night Shift") + " for profile sync?"
    heading(p, title, "To link your computers, Sideband stores an encrypted copy of Tommy’s\nprofile on a server you use. Only your profile can open the copy.", True)
    for i in range(2 if choice else 1):
        other = i == 1 or second
        card = panel(p, "Sync server", 68, 226+i*88, 624, 76)
        logo(card, 18, 18, other)
        text(card, "Friday Games" if other else "Night Shift", 74, 14, 348, 5, "Ink")
        text(card, "play.friday.games:443" if other else host, 74, 39, 400)
        if choice:
            button(card, "Choose", 496, 20, 110, "friday" if other else "night", "secondary", 36)
        elif mode == "one":
            text(card, "Only server offering sync", 380, 28, 222, 6, "Mint", align="right")
    if not choice:
        text(p, "You can change this later in Settings → Profile sync.", 68, 326, 620)
        button(p, "Use this server", 68, 405, 172, "fridayHandoff" if second else "handoff")
        button(p, "Back" if mode != "one" else "Cancel", 250, 405, 104,
               "many" if mode != "one" else "manage", "secondary")
    else:
        button(p, "Cancel", 68, 422, 103, "manage", "secondary")
    button(p, "Use a backup instead", 55, 476, 181, "backup", "link")


def invite(p, copied=False, prefix="", waiting=False):
    second = prefix == "friday"
    renewed = prefix == "renew"
    heading(p, "Add another computer", "On the new computer, select I have a link or code. Send yourself a\nprivate link or enter the two details below on that computer.", True)
    button(p, "Link copied" if copied else "Copy private link", 68, 224, 180,
           route(prefix, "waiting" if waiting else "copied"))
    icon(p, 30918, 277, 237, 16, "Muted")
    text(p, "Expires in 4:58", 303, 235, 240)
    m = panel(p, "Manual pairing details", 68, 292, 624, 138)
    text(m, "Server address", 22, 19, 169, 5)
    text(m, "play.friday.games:443" if second else host, 190, 16, 410, 3, "Ink")
    box(m, "Divider", 22, 62, 580, 1, "Edge")
    text(m, "One-time code", 22, 88, 165, 5)
    text(m, replacement if renewed else code, 190, 81, 412, 2, "Ink")
    icon(p, 4165, 68, 456, 15, "Mint")
    text(p, "Keep this window open. You’ll approve the request here.", 94, 454, 580)
    button(p, "Cancel pairing", 68, 509, 152, "manage", "secondary", 36)


def verify(p, mac, checked=False, mismatch=False):
    heading(p, "Allow Gaming PC?" if mac else "Check the three words",
            "Gaming PC will get access to Tommy’s accounts on Night Shift and\nFriday Games. Only allow the computer you’re setting up." if mac else
            "Compare these words with the ones on your other computer.\nIf they differ, cancel the request.", mac)
    box1 = panel(p, "Verification", 68, 241, 624, 100)
    icon(box1, 4165, 22, 22, 17, "Mint")
    text(box1, "Check on both computers", 53, 17, 490, 5)
    text(box1, "maple  ·  lantern  ·  stone" if mismatch and mac else phrase, 53, 47, 529, 2, "Ink")
    if mac:
        b = box(p, "Confirm words", 68, 360, 620, 44, None)
        mark = edge(box(b, "Checkbox", 0, 12, 20, 20, "Mint" if checked else "Panel", 5),
                    "Mint" if checked else "Muted")
        if checked:
            icon(mark, 2078, 4, 5, 12, "On coral")
        text(b, "The three words match on both computers", 32, 10, 552, 4, "Ink")
        go(b, "compare" if checked else "matched" if not mismatch else None)
        button(p, "Allow Gaming PC", 68, 427, 181, "approved" if checked else None, "primary" if checked else "off")
        button(p, "Deny request", 259, 427, 152, "denied", "secondary")
        text(p, "Deny the request if the words differ or you don’t recognize this computer.", 68, 494, 632)
    else:
        box(p, "Waiting", 68, 387, 8, 8, "Mint", 4)
        text(p, "Waiting for approval on your other computer…", 88, 381, 552, 5)
        button(p, "Cancel pairing", 68, 451, 155, "denied", "secondary")


def success(p, mac=False, finished=False, recovered=False):
    if mac:
        heading(p, "Access approved", "On Gaming PC, choose Finish setup before the link expires.\nYou can keep using Sideband on this Mac.", True)
        icon(p, 2078, 68, 246, 18, "Mint")
        text(p, "Approved for Gaming PC", 100, 242, 555, 5, "Mint")
        button(p, "Done", 68, 345, 115, "finishOnly")
    elif not finished:
        heading(p, "Your other computer approved", "Finish setup to add your profile and its server accounts to Gaming PC.\nAny profiles already here will stay on this computer.")
        icon(p, 3977, 68, 248, 20, "Mint")
        text(p, "Gaming PC", 104, 242, 555, 3, "Ink")
        text(p, "Microphone, push-to-talk and notification settings stay local.", 104, 281, 575)
        button(p, "Finish setup", 68, 372, 160, "done")
        button(p, "Cancel", 238, 372, 106, "denied", "secondary")
    else:
        heading(p, "Tommy is ready on Gaming PC", "Your backup restored these accounts. New changes won’t sync automatically."
                if recovered else "Your usernames and roles are the same as on your other computer.\nChoose a server to connect now.", name="Profile restored" if recovered else "Setup complete")
        for i, (server, username, target) in enumerate([
            ("Night Shift", "@tommy", "connected"),
            ("Friday Games", "@riska", "games"),
        ]):
            r = panel(p, server, 68, 225+92*i, 624, 80)
            logo(r, 20, 20, i)
            text(r, server, 76, 16, 328, 5, "Ink")
            text(r, username, 76, 42, 328)
            button(r, "Connect as " + username, 408, 20, 198, target, "secondary", 40)
        button(p, "Go to Home", 68, 447, 144, "home", "secondary")
        text(p, "Connecting opens the server. You choose when to join voice.", 68, 516, 624)


def stop(p, key, mac):
    expired = key == "expired"
    heading(p, "This code expired" if expired else "Pairing stopped",
            "No access was granted. " + ("Make a new link and code to try again." if mac else
            "Get a new link or code from your other computer."), mac)
    if not expired:
        text(p, "If the request was unexpected, you can leave it here.", 68, 236, 608)
    if mac:
        button(p, "Create new link and code", 68, 324, 236, "renewInvite")
        button(p, "Done", 314, 324, 112, "welcome", "secondary")
    else:
        button(p, "Try again", 68, 324, 132, "renewInvite")
        button(p, "Back to Home", 210, 324, 150, "welcome", "secondary")


def restore(p, filled=False):
    heading(p, "Restore from backup", "Choose the backup file you saved in Sideband and enter its 12 recovery\nwords. Other profiles on this computer stay in place.", name="Profile recovery")
    field(p, "Backup file", "Tommy.sideband-backup" if filled else "Choose a backup file…",
          68, 225, 624, "unlock", not filled)
    field(p, "Recovery words", "••••   ••••   ••••   ••••   ••••   ••••   ••••   ••••   ••••   ••••   ••••   ••••" if filled else "Enter the 12 words in order",
          68, 320, 624, "unlock", not filled)
    button(p, "Restore profile", 68, 437, 174, "restored" if filled else None, "primary" if filled else "off")
    button(p, "Cancel", 252, 437, 108, "welcome", "secondary")


def backup(p, saved=False):
    heading(p, "Back up Tommy’s profile" if not saved else "Take the backup to Gaming PC",
            "Save the file on a private drive. Keep the 12 recovery words separate.\nYou’ll need both to restore your profile." if not saved else
            "On Gaming PC, choose Restore from backup. Select the file and enter\nthe 12 words you saved.", True, "Settings  /  Manage backup")
    icon(p, 4649, 68, 248, 17, "Mint")
    text(p, "Tommy.sideband-backup", 100, 244, 500, 5, "Ink")
    text(p, "This copy includes your accounts on Night Shift and Friday Games.", 100, 272, 570)
    if not saved:
        button(p, "Save backup file", 68, 358, 178, "words")
        button(p, "Cancel", 256, 358, 104, "none", "secondary")
    else:
        button(p, "Done", 68, 358, 110, "restore", "secondary")


def single(s, key, title, back="index"):
    f = frame(s, key, title, 760, 600)
    ink(f, "Canvas")
    go(f, back, "Escape")
    return f


overview = group("Walkthrough index · Set up another computer · #47", 1)
main = group("Device pairing · Add a computer · #47, #52")
hosts = group("Settings · Set up profile sync · #47")
retry = group("Device pairing · Check and retry · #47, #206")
recovery = group("Profiles, sync and recovery · Backup transfer · #47", 2)
extras = group("Join a server · First launch and connection · #52", 2)
plans = group("Interaction plan · Guided pairing · #47, #52, #206", 1)

a, b = paired(main, "welcome", "01 · First launch", 0, "index")
first(a)
settings(b)
a, b = paired(main, "start", "02 · Find your profile", 1, "welcome")
receive(a, "instructions")
settings(b)
a, b = paired(main, "manage", "03 · Add another computer", 1, "start")
receive(a, "instructions")
settings(b, "manage")
a, b = paired(main, "one", "04 · One eligible server", 1, "manage")
receive(a, "instructions")
offer(b, "one")

def invitation_path(section, prefix, title):
    def step(key, name, mode, active, back, copied=False):
        win, mac = paired(section, route(prefix, key), title + name, active, back)
        receive(win, mode, prefix=prefix, copied=copied)
        invite(mac, copied, prefix, mode == "instructions")

    if prefix != "renew":
        step("handoff", "Link ready on Mac", "instructions", "both", "manage")
        step("waiting", "Mac copied the link", "instructions", 0, "manage", True)
    step("invite", "Share a private link", "empty", "both", "manage")
    step("copied", "Link copied", "empty", 0, "manage", True)
    step("pasted", "Check the server and device", "pasted", 0, route(prefix, "invite"), True)
    step("manual", "Type both details", "manual", 0, route(prefix, "invite"))
    step("typed", "Details entered", "typed", 0, route(prefix, "manual"))


invitation_path(main, "", "05 · ")
for key, title in [("compare", "06 · Compare the three words"), ("matched", "07 · Confirm the match")]:
    a, b = paired(main, key, title, "both" if key == "compare" else 1, "denied")
    verify(a, False)
    verify(b, True, key == "matched")
a, b = paired(main, "approved", "08 · Finish on Windows", 0, "denied")
success(a)
success(b, True)
a, b = paired(main, "finishOnly", "09 · Mac closed the approval", 0, "denied")
success(a)
settings(b, "manage")
a, b = paired(main, "done", "10 · Choose a server", 0, "home")
success(a, finished=True)
settings(b, "manage")

for key, title, back in [
    ("many", "Choose between two servers", "manage"), ("night", "Confirm Night Shift", "many"),
    ("friday", "Confirm Friday Games", "many"), ("none", "No eligible server", "manage"),
    ("admin", "No sync · Manage server permission", "manage"),
    ("adminConfirm", "Confirm server-wide change", "admin"),
]:
    a, b = paired(hosts, key, title, 1, back)
    receive(a, "instructions")
    offer(b, key)
invitation_path(hosts, "friday", "Friday Games · ")
a, b = paired(hosts, "failed", "Couldn’t save the profile", 1, "one")
receive(a, "instructions")
heading(b, "Night Shift didn’t confirm the copy", "Check your connection and try again. Your profile is still on this Mac.\nYou can also transfer it using a backup file.", True)
button(b, "Try again", 68, 270, 136, "handoff")
button(b, "Use a backup file", 214, 270, 174, "backup", "secondary")
button(b, "Cancel", 400, 270, 96, "manage", "quiet")
a, b = paired(hosts, "check", "Check again · Still unavailable", 1, "none")
receive(a, "instructions")
heading(b, "Still no server available", "No connected server offers profile sync yet. You can transfer a copy\nwithout waiting for a server owner.", True)
button(b, "Use a backup file", 68, 274, 172, "backup")
button(b, "Back", 250, 274, 104, "none", "secondary")

a, b = paired(retry, "mismatch", "Different words", "both", "denied")
verify(a, False)
verify(b, True, mismatch=True)
for key, title in [("denied", "Request denied or canceled"), ("expired", "Five minutes elapsed")]:
    a, b = paired(retry, key, title, 1, "welcome")
    stop(a, key, False)
    stop(b, key, True)
invitation_path(retry, "renew", "New code · ")
a, b = paired(retry, "existing", "Windows already has a profile", 0, "index")
settings(a, "existing")
settings(b, "manage")
a, b = paired(retry, "existingEntry", "Keep existing accounts", 1, "existing")
receive(a, "instructions", "existing")
settings(b, "manage")
a, b = paired(retry, "studio", "Check the selected profile", 1, "start")
receive(a, "instructions")
heading(b, "Studio", "This profile includes @studio on Work. To bring over accounts from\na different profile, go back and select it by name.", True)
button(b, "Choose another profile", 68, 256, 222, "start", "secondary")
a, b = paired(retry, "duplicate", "Tommy already on this computer", 0, "index")
heading(a, "Tommy is already here", "This computer already has that profile. Choose Tommy when you connect.\nYour other profiles haven’t changed.")
button(a, "Show my servers", 68, 260, 180, "home")
settings(b, "manage")


a, b = paired(recovery, "backup", "Transfer without sync", 1, "none")
restore(a)
backup(b)
a, b = paired(recovery, "words", "Keep the recovery words", 1, "backup")
restore(a)
heading(b, "Save your 12 recovery words", "Keep these words separate from the file. Anyone with both can access\nyour profile.", True, "Settings  /  Manage backup")
m = panel(b, "Illustrative recovery words", 68, 225, 624, 134)
for i, word in enumerate("rain harbor snow cedar cloud apple lamp tide sand mirror field garden".split()):
    x, y = 22 + (i % 4)*150, 18 + (i//4)*36
    text(m, str(i+1), x, y+2, 22, 7, "Muted")
    text(m, word, x+26, y, 104, 4, "Ink")
button(b, "I saved my key", 68, 410, 164, "saved")
a, b = paired(recovery, "saved", "Ready to restore", 0, "restore")
restore(a)
backup(b, True)
for key, title in [("restore", "Choose a file"), ("unlock", "Enter recovery words"), ("restored", "Restored memberships")]:
    a, b = paired(recovery, key, title, 0, "home" if key == "restored" else "welcome")
    if key == "restored":
        success(a, finished=True, recovered=True)
    else:
        restore(a, key == "unlock")
    settings(b, "manage")

desk = frame(extras, "desktop", "Welcome · 1280 × 800", 1280, 800)
ink(desk, "Canvas")
first(desk)
go(desk, "index", "Escape")
p = single(extras, "join", "New user · Join a server", "welcome")
for item in kids(node(289755)):
    clone(p, item)
go(next(c for c in walk(p) if c["name"] == "Close"), "welcome")
# The two first-row examples need the full height of the wide Home.
for i, (key, server, handle) in enumerate([("connected", "Night Shift", "@tommy"), ("games", "Friday Games", "@riska")]):
    p = single(extras, key, "Connected · " + server, "home")
    p["transform"][5] += 115
    bar = clone(p, node(205743))
    kids(bar)[0]["width"] = 152
    caption(kids(bar)[0], server, "Muted")
    logo(p, 92, 133, i)
    text(p, "Welcome to " + server, 92, 198, 594, 2, "Ink")
    text(p, "You’re connected as " + handle + ". You can join voice when you’re ready.",
         92, 249, 620, 4)
    button(p, "Open #general", 92, 333, 174, "chat" if not i else "gamesChat")
    button(p, "Home", 276, 333, 96, "home", "secondary")
    box(p, "Divider", 92, 435, 576, 1, "Edge")
    icon(p, 118, 92, 464, 18, "Mint")
    text(p, "Microphone and audio settings are local to this computer.", 125, 461, 535)
for i, key in enumerate(["chat", "gamesChat"]):
    p = single(extras, key, "Chat · " + ("Friday Games" if i else "Night Shift"), "home")
    p["transform"][5] += 115
    for src in kids(node(928)):
        clone(p, src)
    if i:
        name = next(t for t in walk(p) if t.get("characters") == "Night Shift")
        name["width"] = 165
        caption(name, "Friday Games", "Muted")
    go(next(t for t in walk(p) if t["name"] == "Navigation"), "home")
p = single(extras, "home", "Home · Both servers saved")
p["transform"][5] += 115
header(p, name="Home")
text(p, "Your servers", 68, 105, 624, 2, "Ink")
for i, (server, handle, dest) in enumerate([("Night Shift", "@tommy", "connected"), ("Friday Games", "@riska", "games")]):
    r = panel(p, server, 68, 175 + i*100, 624, 84)
    logo(r, 20, 22, i)
    text(r, server, 80, 16, 300, 5, "Ink")
    text(r, "Tommy  ·  " + handle, 80, 42, 300)
    button(r, "Connect as " + handle, 402, 22, 205, dest, "secondary", 40)
button(p, "Add server", 68, 417, 138, "join", "secondary")
extras["height"] += 115

# Review aids are outside both app windows.
index = frame(overview, "index", "Start here · A second computer", 1280, 800)
ink(index, "Canvas")
brand = at(clone(index, node(625226)), 60, 48)
text(index, "Sideband    /    Device pairing", 120, 60, 430, 5)
text(index, "Review prototype", 955, 60, 265, 5, "Mint", align="right")
text(index, "Use Sideband on a second computer", 60, 122, 1150, 1, "Ink")
text(index, "Play both sides. Windows is on the left and the trusted Mac is on the right. Mint labels show where to act.", 60, 184, 1160, 4)
button(index, "Start on Windows", 60, 245, 206, "welcome")
button(index, "View desktop welcome", 278, 245, 211, "desktop", "secondary")
button(index, "Interaction plan", 502, 245, 164, "plan", "secondary")
for col, (title, entries) in enumerate([
    ("From the Mac", [("Sync already set up", "handoff"), ("One eligible server", "one"), ("Choose a server", "many"),
                      ("No eligible server", "none"), ("Server administrator", "admin"), ("Couldn’t save the copy", "failed")]),
    ("On the new computer", [("Use a private link", "copied"), ("Type the address and code", "manual"),
                            ("Windows has another profile", "existing"), ("Use a backup file", "backup"), ("Connect to a server", "done")]),
    ("Check access", [("Compare words", "compare"), ("Words differ", "mismatch"), ("Code expired", "expired"),
                      ("Request denied", "denied"), ("Profile already here", "duplicate")]),
]):
    x = 60 + col*397
    text(index, title, x, 346, 364, 3, "Ink")
    for i, (title, dest) in enumerate(entries):
        b = box(index, title, x, 389+i*49, 365, 49, None)
        box(b, "Rule", 0, 0, 365, 1, "Edge")
        text(b, title, 0, 13, 326, 4, "Secondary")
        icon(b, 407141, 343, 18, 6, "Mint")
        go(b, dest)
box(index, "Rule", 60, 702, 1160, 1, "Edge")
text(index, "Select a field to simulate typing or pasting. All paths returns here. The prototype uses example details throughout.", 60, 730, 1160)
overview.update(width=1360, height=880)

plan = frame(plans, "plan", "How the computers connect", 1280, 880)
ink(plan, "Canvas")
text(plan, "Interaction plan", 54, 38, 620, 5, "Mint")
text(plan, "Pairing from either computer", 54, 76, 950, 1, "Ink")
button(plan, "All paths", 1080, 45, 138, "index", "secondary")
go(plan, "index", "Escape")
for i, (title, content) in enumerate([
    ("Start on either computer", "Show all three choices before requesting an invitation. Keep Join a server and Restore from backup available. From Settings, choose the profile by name and membership. Existing accounts stay in place."),
    ("Guide the handoff", "Each window advances only on local input or a real pairing event. Windows can wait at the instructions while the Mac creates a link. Select I have a link or code to continue. Never assume a shared clipboard."),
    ("Set up sync in place", "If already configured, create the invitation immediately. Otherwise check connected servers. Confirm the host and verify the encrypted copy before issuing a code. Keep errors here with Retry and a backup option."),
    ("Consent and permissions", "Only show server controls with Manage server permission. Explain the impact on all members before enabling hosting. Ask separately before saving this profile. Never change either setting on Cancel."),
    ("Hand off a private link", "Open or paste a private link, or type the address and code. A code alone cannot locate the server. Show the destination before Continue. Keep the editable computer name. Never log links or codes."),
    ("Review and approve", "Show the requesting name, membership count and three words. Keep Allow disabled until the trusted user confirms all three match. Deny, Cancel and expiry end the request. Clear expired details before retrying."),
    ("Finish and connect", "Finish setup installs one profile. A duplicate opens the existing one. List its servers and usernames. Connect follows normal identity and password checks. Leave voice off. Home is available without connecting."),
    ("Keyboard and recovery", "Focus each new heading, then follow reading order. Announce waiting, failure and success. Focus the first invalid field. Escape cancels a live request or returns to the previous step. Return focus to its opener."),
]):
    x, y = 54+(i%2)*600, 162+(i//2)*170
    box(plan, "Rule", x, y, 566, 1, "Edge")
    text(plan, title, x, y+17, 560, 3, "Ink")
    text(plan, content, x, y+57, 553, 6, "Secondary", 5)
plans.update(width=1360, height=960)

top = 0
for section in sections:
    at(section, 0, top)
    top += section["height"] + 160

# Follow every link from the index. Retain only reviewable states.
owner = {item["id"]: k for k, f in frames.items() for item in walk(f)}
routes = {k: set() for k in frames}
for item, dest, key in wires:
    link(item, frames[dest], key)
    routes[owner[item["id"]]].add(dest)
reachable = {"index"}
for _ in frames:
    reachable.update(set().union(*(routes[k] for k in reachable)))
assert reachable == frames.keys(), frames.keys() - reachable
for key, title in [("index", "Review guided pairing"), ("welcome", "Start on Windows"),
                   ("handoff", "Sync is ready"), ("many", "Choose where to sync"),
                   ("admin", "Enable hosting"), ("backup", "Transfer without sync"),
                   ("mismatch", "Check an unexpected request"), ("expired", "Replace a code")]:
    page["flows"].append(dict(name=title, start=frames[key]["id"], description=frames[key]["name"]))
for s in sections:
    print(s["name"])
    for item in kids(s):
        print("  ", item["name"])
save()
