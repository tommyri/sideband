"""Build the "Drafts · Closing the window" page in the Sideband workspace.

Run: python3 -B docs/design/replay/closing-the-window.py

Copies the approved Startup settings from Save and apply · #169 and adds the
choice between keeping Sideband in the tray and quitting it. Running it again
rebuilds the page.
"""

from voice_figcraft import (
    box,
    clone,
    kids,
    label,
    link,
    new_page,
    node,
    nodes,
    part,
    save,
)

SOURCES = {False: 684077, True: 684126}
SECTION = 667747
for compact, key in SOURCES.items():
    assert node(key)["name"] == "Startup · Home · " + ("compact" if compact else "desktop")
assert node(SECTION)["name"] == "Save and apply · #169"

PAGE = "Startup and closing"
TRAY = ("Keep running in the tray", "You stay connected and in voice. Quit from the tray icon.")
MENU_BAR = (
    "Keep running in the menu bar",
    "You stay connected and in voice. Quit from the menu bar icon.",
)
QUIT = ("Quit Sideband", "You disconnect and leave voice.")
# The compact page is taller than its window. This is its scrolled position.
SCROLL = 126

page = new_page("Drafts · Closing the window")


def section(title, x, y, w, h):
    it = clone(page, node(SECTION), True)
    it.update(name=title, transform=[1, 0, 0, 1, x, y], width=w, height=h)
    return it


def say(item, words):
    item.update(name=words, characters=words)


def remove(item):
    node(item["parent"])["children"].remove(item["id"])
    for child in kids(item):
        remove(child)
    del nodes[str(item["id"])]


def card(content, y, words, selected):
    """An approved choice card, selected or not, with other words."""
    source = part(content, "Show Home" if selected else "Connect to Night Shift")
    it = clone(content, source)
    it["name"] = words[0]
    it["transform"][5] = y
    for text, line in zip([k for k in kids(it) if k["type"] == "text"], words, strict=True):
        say(text, line)
    return it


def screen(parent, title, x, y, *, compact=False, quits=False, keep=TRAY, scrolled=0, error=False):
    root = clone(parent, node(SOURCES[compact]))
    root.update(name=title, transform=[1, 0, 0, 1, x, y])
    window = part(root, "Personal settings")
    say(kids(part(window, "Startup"))[0], PAGE)
    content = part(window, "Preferences")
    say(part(content, "Startup"), PAGE)
    width = content["width"] - 48
    label(content, "Changes apply on the next launch, on this device only.", 24, 328, width)
    label(content, "When you close the window", 24, 380, width, 3, "Ink")
    choices = card(content, 430, keep, not quits), card(content, 524, QUIT, quits)
    if error:
        label(
            content,
            "Couldn’t save this choice on this device.",
            24,
            616,
            width,
            color="Alert",
        )
    for item in kids(content):
        item["transform"][5] -= scrolled
    return root, choices


W, H = 1440, 900
desk = section("→ Settings · Closing the window · desktop", 0, 0, 2 * W + 144, 2 * H + 144)
small = section("→ Settings · Closing the window · compact", 0, 2124, 3 * 760 + 192, 696)

tray, tray_cards = screen(desk, "Closing · Tray · desktop", 48, 48)
gone, gone_cards = screen(desk, "Closing · Quit · desktop", 96 + W, 48, quits=True)
mac, mac_cards = screen(desk, "Closing · Menu bar · macOS · desktop", 48, 96 + H, keep=MENU_BAR)
failed, failed_cards = screen(desk, "Closing · Not saved · desktop", 96 + W, 96 + H, error=True)

top, top_cards = screen(small, "Closing · Top of page · compact", 48, 48, compact=True)
low, low_cards = screen(
    small, "Closing · Tray · compact", 856, 48, compact=True, scrolled=SCROLL
)
end, end_cards = screen(
    small, "Closing · Quit · compact", 1664, 48, compact=True, scrolled=SCROLL, quits=True
)

for (keep, leave), stay, go in (
    (tray_cards, tray, gone),
    (gone_cards, tray, gone),
    (mac_cards, mac, gone),
    (failed_cards, tray, gone),
    (top_cards, low, end),
    (low_cards, low, end),
    (end_cards, low, end),
):
    link(keep, stay)
    link(leave, go)
link(top, low, "ArrowDown")
link(low, top, "ArrowUp")
link(end, top, "ArrowUp")

RULES = (
    ("Two choices", "Closing the main window keeps Sideband running, as it does today, or quits it. Keep running stays the default."),
    ("Applies at once", "The choice is saved on this computer, for every profile and server. It counts from the next time you close the window."),
    ("Quitting leaves properly", "Any share ends, you leave voice and every server disconnects. Pop-out windows close too. There is no extra question, even in voice."),
    ("Quit always quits", "Quit in the tray, Cmd+Q and Exit in the menu end Sideband whatever is chosen here. Closing any other window never does."),
    ("Words for each system", "Windows and Linux say tray. macOS says menu bar, and a click on the Dock icon still brings the window back."),
    ("If it can’t be saved", "The old choice stays selected and in use, and the message is read out. The page is renamed from Startup to Startup and closing."),
)
plans = section("→ Interaction plan · Closing the window", 0, 2970, 1520, 740)
plan = box(plans, "Closing the window", 40, 40, 1440, 660, "Canvas")
label(plan, "INTERACTION PLAN     /     CLOSING THE WINDOW     /     DRAFT", 52, 40, 840, 7, "Mint")
label(plan, "Closing the window", 52, 76, 1200, 1, "Ink")
label(plan, "Choose in Settings what the close button on the main window does.", 52, 132, 1300, 4)
for i, (title, body) in enumerate(RULES):
    x, y = 52 + 680 * (i % 2), 186 + 150 * (i // 2)
    box(plan, "Divider", x, y, 630, 1, "Edge")
    label(plan, title, x, y + 16, 620, 3, "Ink")
    label(plan, body, x, y + 52, 620, 4, lines=2)

page["flows"] = [
    {"name": "Closing the window", "start": tray["id"], "description": tray["name"]},
    {"name": "Closing the window · compact", "start": top["id"], "description": top["name"]},
]
save()
for frame in (tray, gone, mac, failed, top, low, end, plan):
    print(frame["id"], frame["name"])
