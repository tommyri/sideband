"""Replay upload retention and storage in the shared FigCraft workspace."""
from copy import deepcopy
from io import BytesIO
import json
from pathlib import Path
import zipfile

from display_settings import LIGHT, rgb

TITLE = "Drafts · Upload storage (#97, #98)"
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


assert not any(node(key)["name"] == "Upload storage · #98"
               for key in node(8798)["children"]), "Already promoted"
for page in doc["pages"][:]:
    if node(page)["name"] == TITLE:
        assert all(node(s)["name"].endswith((" · #97", " · #98")) for s in node(page)["children"])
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


def screen(group, slot, key, title, source=44727, skip=(44729,)):
    parts = {}
    frame = at(clone(source, group, parts=parts, skip=skip),
               40+800*(slot % 4), 40+640*(slot // 4))
    frame["name"] = title
    assert key not in frames
    frames[key] = frame
    return parts


def panel_at(frame, name, width, height):
    panel = at(clone(44729, frame, empty=True), (760-width)//2, (600-height)//2)
    panel.update(name=name, width=width, height=height)
    return panel


inventory = section("Server administration · Upload storage · #98", 0, 3240, 1960)
cleanup = section("Server administration · Clean up files · #98", 2080, 3240, 1960)
retention = section("Server administration · File retention · #97", 4160, 3240, 1960)
chat = section("Chat and voice · File expiry · #97", 6240, 3240, 680)
removed = section("Chat and voice · Removed file · #98", 7040, 1640, 680)
rules = section("Interaction plan · Upload storage · #98", 7840, 1840, 640)
expiry = section("Interaction plan · File retention · #97", 8600, 1840, 640)


def body(p, title, x, y, w, color="Secondary", bold=False):
    obj = label(p, title, x, y, w, 38856 if bold else 38868, color)
    obj.update(auto_resize="height")
    return obj


def heading(p, title, x, y, w=658):
    return label(p, title, x, y, w, 52882)


def choice(p, title, x, y, w, target, checked=False):
    row = link(box(p, title, x, y, w, 38, "Voice tint" if checked else "Raised"), target)
    t = label(row, title, 0, 9, w, 38867, "Mint" if checked else "Secondary")
    t["align_h"] = "center"
    return row


def field(p, title, x, y, w, target=None, menu=False, invalid=False):
    elem = at(clone(44730, p, empty=True), x, y)
    elem.update(name=title, width=w)
    if invalid:
        paint(elem, "Alert", "stroke")
    body(elem, title, 12, 11, w - 40, "Ink", True)
    if menu:
        at(clone(44732, elem), w-26, 19)
    return link(elem, target)


def page(group, slot, key, name, tab=0, note=""):
    frame = screen(group, slot, key, name)[44727]
    panel = panel_at(frame, "Storage", 720, 560)
    label(panel, "Storage", 25, 19, 400, 36443)
    body(panel, "Night Shift", 25, 54, 100)
    if note:
        body(panel, note, 126, 54, 525, "Mint", True)
    link(at(clone(36396, panel), 665, 17), "entry")
    line(panel, 25, 128, 670)
    for i, (title, dest) in enumerate([("Overview", "overview"), ("Files", "files"),
                                        ("Retention", "fresh" if key == "empty" else "policy")]):
        x = 25 + i * 136
        row = box(panel, title, x, 86, 126, 40, "Raised" if i == tab else "Panel")
        label(row, title, 0, 10, 126, 38867, "Mint" if i == tab else "Secondary")
        if i == tab:
            line(panel, x, 127, 126, 2, "Mint")
        else:
            link(row, dest)
    line(panel, 25, 477, 670)
    return panel


parts = screen(inventory, 0, "entry", "Server administration · Storage", 52850, ())
parts[52900]["name"] = "Storage"
text(parts[52901], "Storage", 370)
text(parts[52902], "Review uploads, clean up files and set retention.", 390)
link(parts[52900], "overview")
flow("entry", "Open Storage. Compare channels and members, review selected uploads or choose a cleanup rule.")


def overview(slot, key, name, members=False, done=False, empty=False):
    p = page(inventory, slot, key, "Storage · "+name, note="1 file removed. Estimated space freed · 22 MiB" if done else "")
    heading(p, "0 MiB on disk" if empty else ("570 MiB on disk" if done else "592 MiB on disk"), 25, 150)
    totals = "No uploads yet" if empty else ("95 uploads  ·  618 MiB" if done else "96 uploads  ·  640 MiB")
    body(p, totals, 25, 182, 280)
    body(p, "Identical files share space on disk.", 25, 205, 350)
    choice(p, "Channels", 451, 151, 119, "overview" if members else None, not members)
    choice(p, "Members", 576, 151, 119, "members" if not members else None, members)
    line(p, 25, 244, 670)
    if empty:
        heading(p, "No files to clean up", 25, 283)
        body(p, "Files shared in conversations will appear here.", 25, 321, 650)
    else:
        rows = ([("Mina", 32, 242), ("Owen", 26, 180), ("Alex", 22, 122)] if members else
                [("#general", 37-int(done), 318-22*int(done)), ("#studio", 28, 164), ("Green Room", 15, 62)])
        for i, (title, count, amount) in enumerate(rows):
            y = 264+i*40
            body(p, title, 25, y, 150, "Ink", True)
            box(p, "Track", 197, y+6, 258, 8, "Edge")
            box(p, title+" usage", 197, y+6, 258*amount/544, 8, "Mint")
            body(p, str(count)+" files", 487, y, 88)
            body(p, str(amount)+" MiB", 590, y, 105, "Ink", True).update(align_h="right")
        line(p, 25, 381, 670)
        body(p, "Private uploads", 25, 398, 220, "Ink", True)
        body(p, "16 files", 487, 398, 88)
        body(p, "96 MiB", 590, 398, 105, "Ink", True).update(align_h="right")
        body(p, "DMs and channels you can’t view are counted together. Details stay private.", 25, 426, 665)
    body(p, "Retention   ·   7 days" if empty else "Retention   ·   Forever", 25, 508, 240)
    button(p, "View files", 410, 500, 116, "files", disabled=empty)
    button(p, "Clean up by rule", 536, 500, 159, "size", disabled=empty)
    return p


overview(1, "overview", "Overview")
overview(2, "members", "Members", members=True)
overview(3, "cleaned", "File removed", done=True)
overview(4, "empty", "Empty", empty=True)
flow("empty", "A new server before the first file is shared.")
light(overview(5, "light", "Overview · light"))
flow("light", "Check contrast and the two storage totals in light appearance.")


def check(p, x, y, checked):
    item = box(p, "Selected" if checked else "Select", x, y, 20, 20,
               "Voice tint" if checked else "Canvas", edge="Mint" if checked else "Secondary", radius=4)
    if checked:
        body(item, "✓", 0, 0, 20, "Mint", True).update(align_h="center")
    return item


def files(slot, key, title, selected=False, oldest=False, focus=False):
    p = page(inventory, slot, key, "Files · "+title, 1)
    choice(p, "Largest", 25, 148, 106, "files", not oldest)
    choice(p, "Oldest", 137, 148, 104, "old", oldest)
    body(p, "Only channels you can view", 390, 157, 305).update(align_h="right")
    entries = [("Live set.mp4", "#general", "Mina", "12 Dec", 22),
               ("Rehearsal.webm", "#studio", "Owen", "9 Dec", 19),
               ("Cover.png", "Green Room", "Alex", "6 Dec", 17),
               ("December mix.wav", "#studio", "Mina", "1 Dec", 16)]
    if oldest:
        entries = [("October.pdf", "#studio", "Owen", "1 Oct", 2),
                   ("Intro.mp3", "#general", "Mina", "2 Oct", 4),
                   ("Sunrise.jpg", "#studio", "Alex", "5 Oct", 3),
                   ("Evening mix.wav", "#general", "Mina", "8 Oct", 8)]
    for idx, (filename, channel, user, date, size) in enumerate(entries):
        on = selected and idx == 0
        row = box(p, filename, 25, 198+idx*59, 670, 54, "Voice tint" if on else "Raised",
                  edge="Focus" if idx == 0 and focus else None)
        check(row, 12, 17, on)
        body(row, filename, 48, 6, 380, "Ink", True)
        body(row, channel+"  ·  "+user, 48, 28, 380)
        body(row, date, 446, 17, 84)
        body(row, str(size)+" MiB", 540, 17, 114, "Ink", True).update(align_h="right")
        if idx == 0:
            link(row, ("old" if oldest else "files") if on else ("old-selected" if oldest else "selected"))
    body(p, "1–4 of 80 files", 25, 443, 210)
    body(p, "Scroll for more", 540, 443, 155).update(align_h="right")
    button(p, "Clean up by rule", 25, 500, 161, "size")
    if selected:
        body(p, "1 selected", 380, 508, 120)
    button(p, "Review removal", 530, 500, 165, "review-oldest" if oldest else "review-one",
           primary=True, disabled=not selected)


files(6, "files", "Largest")
files(7, "old", "Oldest", oldest=True)
files(8, "selected", "Selected", selected=True)
files(9, "old-selected", "Oldest selected", selected=True, oldest=True)
files(10, "focus", "Keyboard focus", focus=True)
flow("focus", "Press Space on a file in the app. In this walkthrough choose the first row.")

# The example always uses the same four largest visible files. Private details
# never appear in the tables, filter fields, confirmation or completion message.
variants = [
    ("size", "Larger than", "18", "MiB", "Files larger than 18 MiB", 2, 41, 41, 0),
    ("date", "Older than", "1 Dec 2026", "", "Files uploaded before 1 December 2026", 21, 128, 118, 0),
    ("channel", "Channel", "#studio", "", "All files in #studio", 28, 164, 148, 0),
    ("member", "Member", "Owen", "", "Files uploaded by Owen in channels you can view", 26, 180, 165, 0),
    ("wide", "Larger than", "18", "MiB", "Files larger than 18 MiB across the server", 4, 83, 62, 2),
    ("wide-date", "Older than", "1 Dec 2026", "", "Files uploaded before 1 December 2026 across the server", 26, 156, 146, 5),
]


def rule_picker(slot, key, title, value, unit, private):
    p = page(cleanup, slot, key, "Clean up · "+title+(" · entire server" if private else ""), 1)
    heading(p, "Clean up by rule", 25, 149)
    for j, (dest, name, *_) in enumerate(variants[:4]):
        choice(p, name, 25+j*169, 191, 162, dest, name==title)
    field(p, value, 25, 247, 282 if unit else 420, menu=not unit)
    if unit:
        body(p, unit, 321, 258, 150, "Ink", True)
    if key in ("size", "date", "wide", "wide-date"):
        tip = box(p, "Include private uploads", 25, 312, 670, 111, "Raised")
        check(tip, 16, 16, private)
        body(tip, "Include private uploads across the server", 50, 16, 596, "Ink", True)
        body(tip, "This also removes matching files in DMs and channels you can’t view. Only the combined count and size will appear in the review.", 50, 47, 575)
        link(tip, {"size":"wide", "wide":"size", "date":"wide-date", "wide-date":"date"}[key])
    else:
        body(p, "Only files in channels you can view are eligible. Private uploads are excluded.", 25, 317, 658)
    body(p, "Review the impact before removing any files.", 25, 508, 380)
    button(p, "Cancel", 418, 500, 104, "files")
    button(p, "Review removal", 530, 500, 165, "review-"+key, primary=True)


def scope(key):
    return {"seven":"7 days", "wide":"server size", "wide-date":"server date",
            "one":"selection"}.get(key, key)


def review(group, slot, key, description, files, total, freed, hidden, policy=False):
    title = "Review retention" if policy else "Review removal"
    frame = screen(group, slot, "review-"+key, title+" · "+scope(key))[44727]
    p = panel_at(frame, title, 560, 426)
    label(p, "Keep files for 7 days?" if policy else "Remove "+str(files)+(" file?" if files==1 else " files?"),
          25, 21, 500, 36443)
    body(p, description, 25, 65, 510, "Ink", True)
    metrics = box(p, "Impact", 25, 103, 510, 110, "Raised")
    body(metrics, "Files affected", 15, 13, 230)
    body(metrics, str(files)+"  ·  "+str(total)+" MiB", 247, 13, 247, "Ink", True).update(align_h="right")
    body(metrics, "Private uploads included", 15, 43, 230)
    private_size = {"wide": 42, "wide-date": 28, "seven": 32}.get(key)
    body(metrics, f"{hidden}  ·  {private_size} MiB" if hidden else "0", 247, 43, 247, "Ink", True).update(align_h="right")
    body(metrics, "Estimated space freed", 15, 73, 230)
    body(metrics, str(freed)+" MiB", 247, 73, 247, "Mint", True).update(align_h="right")
    body(p, "Shared copies stay on disk while another upload uses them.", 25, 222, 510)
    body(p, ("Older files will expire now. This also applies to future uploads." if policy else
             "Messages and filenames will stay. Existing download links will stop working."), 25, 260, 508)
    body(p, "File removal cannot be undone.", 25, 309, 508, "Alert", True)
    line(p, 25, 345, 510)
    button(p, "Cancel", 221, 366, 110, "seven" if policy else
           {"one":"selected", "oldest":"old-selected"}.get(key, key))
    button(p, "Save and expire" if policy else ("Remove file" if files==1 else "Remove files"),
           343, 366, 192, "saved" if policy else "done-"+key, primary=True)


results = section("Server administration · Cleanup results · #98", 9360, 3240, 1960)
for idx, (key, title, value, unit, detail, count, total, freed, hidden) in enumerate(variants):
    rule_picker(idx, key, title, value, unit, hidden>0)
    review(cleanup, idx+6, key, detail, count, total, freed, hidden)
    p = page(results, idx, "done-"+key, "Removed · "+scope(key), 1)
    heading(p, f"{count} files removed", 25, 169)
    body(p, detail, 25, 209, 654, "Ink", True)
    body(p, f"Estimated space freed · {freed} MiB. The messages and filenames are still available.", 25, 246, 658)
    body(p, "You can find this cleanup in the audit log.", 25, 279, 658)
    button(p, "Done", 582, 500, 113, "entry", primary=True)
review(results, 6, "one", "Live set.mp4  ·  #general", 1, 22, 22, 0)
review(results, 7, "oldest", "October.pdf  ·  #studio", 1, 2, 2, 0)
frames["done-one"] = frames["cleaned"]
p = page(results, 8, "done-oldest", "Removed · oldest", 1)
heading(p, "1 file removed", 25, 169)
body(p, "Estimated space freed · 2 MiB. The message and filename are still available.", 25, 210, 664)
button(p, "Done", 582, 500, 113, "entry", primary=True)
p = page(results, 9, "stale", "Clean up · files changed", 1)
heading(p, "The matching files have changed", 25, 167)
body(p, "No files were removed. Review the latest count and space before continuing.", 25, 212, 670)
button(p, "Cancel", 423, 500, 100, "files")
button(p, "Review again", 535, 500, 160, "review-size", primary=True)
flow("stale", "A file changed before confirmation. Check the new totals.")
p = page(results, 10, "none", "Clean up · no matches", 1)
heading(p, "No files match this rule", 25, 167)
body(p, "Try another size or date. No files were removed.", 25, 212, 670)
button(p, "Edit rule", 569, 500, 126, "size", primary=True)
flow("none", "Return to the rule after a search with no results.")
flow("size", "Choose a rule. Try including private uploads for size or date. Review the count and the space freed.")

def policy(slot, key, name, *, forever=False, prompt=False, dirty=False, stale=False, bad=False):
    p = page(retention, slot, key, "Retention · "+name, 2,
             "Changes saved" if key == "saved" else "")
    heading(p, "How long to keep uploads", 25, 148)
    body(p, "One period applies to files in channels, voice rooms and direct messages.", 25, 179, 666)
    choice(p, "Set a period", 25, 215, 154, "seven", not forever)
    choice(p, "Forever", 188, 215, 112, "forever" if key in ("fresh", "saved") else "policy", forever)
    if forever:
        body(p, "Files stay available until someone removes them or deletes the message.", 25, 274, 658)
    else:
        field(p, "0" if bad else "7", 25, 266, 105, "seven" if bad else None, invalid=bad)
        field(p, "Days", 140, 266, 196, "units", menu=True)
        if not bad:
            body(p, "Measured from the upload date.", 354, 277, 337)
    if prompt or stale or bad:
        notice = box(p, "Review needed", 25, 330, 670, 107, "Rose tint" if stale or bad else "Voice tint")
        body(notice, "Retention changed" if stale else "Enter a positive number" if bad else
             "Choose a period for this server", 15, 13, 628, "Alert" if stale or bad else "Mint", True)
        body(notice, "Mina changed retention to Forever. Your draft is still here. Load changes before saving." if stale else
             "Use a whole number greater than zero or choose Forever." if bad else
             "This server was upgraded. All uploads are kept until you choose a period. Select Keep forever to confirm the current setting.", 15, 41, 628, "Ink")
    else:
        body(p, "When a file expires, the message and filename stay visible.", 25, 350, 665, "Ink", True)
        body(p, "This leaves profile pictures, server artwork, custom emoji and link previews unchanged.", 25, 381, 642)
    if key == "units":
        menu = box(p, "Time units", 140, 311, 196, 158, "Raised", edge="Edge")
        for i, title in enumerate(["Days","Weeks","Months","Years"]):
            link(body(menu, title, 14, 12+37*i, 158, "Mint" if i==0 else "Ink", True), "seven" if not i else None)
    label_text = ("Load changes" if stale else "Keep forever" if prompt else
                  "Save retention" if forever or not dirty else "Review changes")
    target = "policy" if stale or prompt or forever else "review-seven"
    if dirty:
        button(p, "Cancel", 406, 500, 100, "fresh" if forever else "policy")
    button(p, label_text, 517, 500, 178, target, primary=True, disabled=bad or not (dirty or prompt or stale))


policy(0, "policy", "Forever", forever=True)
policy(1, "prompt", "Upgraded server", forever=True, prompt=True)
policy(2, "seven", "Shorten to 7 days", dirty=True)
policy(3, "units", "Time units", dirty=True)
review(retention, 4, "seven", "Forever  →  7 days   ·   All conversations", 34, 226, 208, 6, policy=True)
policy(5, "saved", "Saved")
policy(6, "fresh", "New server")
policy(7, "forever", "Keep forever", forever=True, dirty=True)
policy(8, "conflict", "Changed by Mina", stale=True, dirty=True)
policy(9, "bad", "Invalid period", bad=True, dirty=True)
flow("prompt", "Review the upgrade. Keep forever or choose Set a period to review the shorter policy.")
flow("fresh", "New servers keep uploads for seven days. Choose Forever to extend retention.")
flow("conflict", "Another administrator saved a change before you.")
flow("bad", "Select the number to correct the period.")

# Reuse the approved conversation chrome, media and file components.
def message(group, slot, key, title, wide, notice):
    source = 77591 if wide else 79432
    card = 77764 if wide else 79572
    parts = screen(group, slot, key, title, source, (card+8,) if notice else ())
    root = parts[source]
    at(root, 40+slot*800, 40)
    if notice:
        text(parts[card+6], "Session notes.pdf", 410)
        text(parts[card+7], notice, 415)
    else:
        if not wide:
            remove(parts[card]["id"])
            root["children"].remove(parts[card]["id"])
        strip = box(root, "Upload ready", 364 if wide else 18, 738 if wide else 369,
                    1016 if wide else 724, 60, "Raised", edge="Edge")
        body(strip, "Breakdown.pdf   ·   2.4 MiB", 14, 8, 496, "Ink", True)
        body(strip, "Files expire 7 days after upload.", 14, 31, 496)
        button(strip, "Remove", (1016 if wide else 724)-113, 12, 100, "cleared" if wide else "cleared-small")
        send = parts[77620 if wide else 79457]
        paint(send, "Coral")
        send["opacity"] = 1
        send["name"] = "Send"
        for key_id in send["children"]:
            paint(node(key_id), "On coral", "stroke" if node(key_id).get("strokes") else "fill")
    flow(key, "Read the status beside the original filename." if notice else "Check the expiry notice while attaching a file.")


removed["height"] = 1010
removed["width"] = 2390
message(chat, 0, "compose-small", "Upload ready · compact", False, None)
message(chat, 1, "expired-small", "Expired · compact", False, "Expired")
message(chat, 2, "compose", "Upload ready · desktop", True, None)
chat["width"] = 4670
message(chat, 4, "expired", "Expired · desktop", True, "Expired")
message(removed, 0, "removed-small", "Removed by an admin · compact", False, "Removed by an admin")
message(removed, 1, "removed", "Removed by an admin · desktop", True, "Removed by an admin")

# Keep removing a staged file inside the current conversation.
for slot, source, key, suffix in [(0, 79432, "cleared-small", "compact"), (1, 77591, "cleared", "desktop")]:
    frame = screen(chat, slot, key, "Upload cleared · "+suffix, source, (79572,) if slot==0 else ())[source]
    at(frame, 40+800*slot, 1010)
chat["height"] = 1960
at(removed, 0, 8320)
at(rules, 0, 9450)
at(expiry, 0, 10210)
at(results, 0, 10970)

board(rules, 40, 40, "Review upload storage", [
    ("Who can see files", "Manage server opens Storage. Enforce it again for each request. Show filenames, uploaders and individual sizes only in visible channels. Group DMs, direct messages and all hidden channels into one private total."),
    ("Understand the totals", "The headline counts each stored file once. Channel and member totals count each upload. Two uploads can share the same bytes. The difference between upload size and disk use is expected."),
    ("Browse the lists", "Choose Channels or Members for the breakdown. Scroll for more. Files starts with the largest upload. Choose Oldest to change order. Keep selected files across pages. Only show files available for cleanup."),
    ("Keyboard and compact windows", "Use Tab to reach controls, arrows within tabs and Space to select a file. Keep the heading and actions visible while lists scroll. Return focus to the opener on close. At larger display sizes wrap controls and stack totals."),
])
board(rules, 940, 40, "Remove uploaded files", [
    ("Selection or rule", "Check individual files or use one condition. Pick a visible channel or member, a date or a minimum size. Start with visible channels only. Reset scope when the rule changes."),
    ("Include private uploads", "Only date and size rules can apply across the server. Require an explicit opt-in. Count private uploads anonymously in the impact review. Never return private rows or names to the administrator."),
    ("Review every removal", "Show the count, combined size, estimated disk space and irreversible warning. Focus Cancel. Escape leaves files untouched. Recheck permissions and the exact match before deletion. Reject a stale review and offer Review again."),
    ("After removal", "Record the actor, rule and count. Keep message text and filename. Replace the preview and actions with Removed by an admin. Revoke old links and keep other copies. Files already downloaded remain on the member’s device."),
])
board(expiry, 40, 40, "Set file retention", [
    ("First use", "New servers start with seven days. An upgrade keeps all files. Prompt admins once to choose a policy. Keep forever confirms the existing behavior. Closing the prompt never authorizes expiry."),
    ("One period", "Allow a positive whole number of days, weeks, months or years, or Forever. Count from upload in UTC, using calendar months and years. Apply the policy to all conversations, including private messages."),
    ("Shorten the period", "Show affected files and space first, including private totals. Cancel returns to the unsaved draft. Recheck the policy and match before saving. If another admin edits retention, keep the draft and offer Load changes."),
    ("What remains", "Log the policy change. Retire expired bytes in the background. Leave avatars, server icons, Welcome covers, custom emoji and link previews alone. Never remove another reference to shared data."),
])
board(expiry, 940, 40, "Share a file that expires", [
    ("Before sending", "Show the server’s current period alongside pending files in channel chat, voice-room chat and DMs. With Forever there is no expiry warning. Removing the last pending file removes the notice."),
    ("Expire or remove", "Replace the preview and file actions with the filename and Expired or Removed by an admin. Announce the change. Keep the message readable, including if it only contained an upload."),
    ("Stay current", "Close an affected viewer, stop playback and release local previews. Leave other files in the message intact. A reload or reconnect must show the same state. Do not fetch a retired file."),
    ("Other errors", "An unavailable file without a known reason keeps the generic #112 explanation. Keep permission and temporary transfer errors distinct. An admin changing the period cannot bring previously expired files back."),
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

# Approved 15 December 2026. Retain all walkthroughs on their themed pages.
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
doc["current_page"] = 8798

directory = node(8646)
directory["height"] = 1066
for x, title, subtitle, target in [
    (36, "Storage", "Review uploads and clean up files", "entry"),
    (469, "File retention", "Choose how long uploads stay available", "prompt"),
]:
    parts = {}
    row = at(clone(66186, directory, parts=parts), x, 978)
    row["name"] = title
    text(parts[66187], title, 285)
    text(parts[66188], subtitle, 365)
    row["interactions"] = deepcopy(node(66186)["interactions"])
    row["interactions"][0]["actions"][0]["dest"] = frames[target]["id"]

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
print(f"Approved #97 and #98 · {len(screens)} screens, {len(links)} links, {len(draft['flows'])} flows")
