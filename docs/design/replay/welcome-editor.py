"""Replay approved T-152 on the workspace preceding its promotion."""
from copy import deepcopy
from io import BytesIO
import json
from pathlib import Path
import zipfile

from welcome_art import cover, path

WORKSPACE = Path(__file__).resolve().parents[1] / "Sideband workspace.figcraft"
TITLE = "Drafts · Server welcome (T-152)"
with zipfile.ZipFile(WORKSPACE) as archive:
    entries = [(entry, archive.read(entry)) for entry in archive.infolist()]
doc = json.loads(next(raw for entry, raw in entries if entry.filename == "document.json"))
nodes = doc["nodes"]


def node(key):
    return nodes[str(key)]


def remove(key):
    for child in nodes.pop(str(key)).get("children", []):
        remove(child)


for page in doc["pages"][:]:
    if node(page)["name"] == TITLE:
        assert all(node(s)["name"].endswith(" · T-152") for s in node(page)["children"])
        doc["pages"].remove(page)
        remove(page)
        if max(map(int, nodes)) < page:
            doc["next_id"] = page

assert node(47766)["name"] == "Welcome · compact"
assert node(44863)["name"] == "Server settings · review changes"
assert not any(node(s)["name"].endswith(" · T-152") for s in node(8798)["children"])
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


def section(page, name, x, y, columns, rows):
    item = at(clone(18068, draft, empty=True), x, y)
    item.update(name=f"→ {node(page)['name']} · {name} · T-152",
                width=columns*800+40, height=rows*640+40)
    return item


edit = section(8798, "Welcome page", 0, 0, 4, 4)
conflicts = section(8798, "Review Welcome changes", 0, 2700, 4, 2)
plan = section(1849, "Publish Welcome", 3360, 0, 1, 2)
plan.update(width=920, height=2320)


def screen(group, slot, key, title, source=44727, skip=(44729,)):
    parts = {}
    frame = at(clone(source, group, parts=parts, skip=skip),
               40+800*(slot % 4), 40+640*(slot // 4))
    frame["name"] = title
    assert key not in frames
    frames[key] = frame
    return parts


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


def dot(parent, x, y, diameter, color):
    obj = at(clone(1697, parent), x, y)
    obj.update(name=color, width=diameter, height=diameter)
    return paint(obj, color)


def icon(parent, name, x, y, color, *strokes):
    obj = path(clone, at, parent, name, strokes, outline=True)
    obj["stroke"]["weight"] = 1.65
    return paint(at(obj, x, y), color, "stroke")


def rich_label(parent, body, x, y, width, runs, source=38868, color="Secondary"):
    """Keep emphasized and linked words in one editable line of text."""
    item = label(parent, body, x, y, width, source, color)
    for word, face, token in runs:
        offset = body.index(word)
        style = deepcopy(item["style"])
        style.update(font_style=face, fills=[dict(type="solid", color=colors[token][1],
                                                  opacity=1, visible=True, blend="normal")])
        item.setdefault("runs", []).append(dict(start=offset, end=offset+len(word), style=style))
    return item


# One editable toolbar master on the draft page. All three text editors share it.
controls = section(2, "Markdown toolbar", 3360, 2440, 1, 1)
controls.update(width=920, height=884)
toolbar = box(controls, "Welcome / Markdown toolbar", 40, 43, 668, 40, radius=0)
toolbar.update(type="component", props={}, description="Formatting and personalization for Welcome text")
tools = {}


def tool(name, x, width=34, title=None):
    item = box(toolbar, name, x, 3, width, 34, radius=6)
    if title:
        label(item, title, 0, 7, width, 38867, "Ink")
    tools[name] = item["id"]
    return item


heading = tool("Headings", 4, 54)
label(heading, "H", 8, 7, 20, 38856)
icon(heading, "Expand", 29, 15, "Secondary", [(0, 0), (4, 4), (8, 0)])
for x in (59, 181, 369, 454):
    line(toolbar, x, 10, 1, 20)
bold = tool("Bold", 67, title="B")
italic = tool("Italic", 103)
icon(italic, "Italic", 11, 10, "Ink", [(5, 0), (13, 0)], [(0, 14), (8, 14)], [(9, 0), (4, 14)])
strike = tool("Strikethrough", 139, title="S")
line(strike, 10, 17, 14, 1, "Ink")
for ordered, x in [(False, 189), (True, 225)]:
    item = tool("Numbered list" if ordered else "Bulleted list", x)
    for i in range(3):
        line(item, 15, 11+5*i, 11, 1.5, "Ink")
        if not ordered:
            dot(item, 8, 10.5+i*5, 2.5, "Ink")
    if ordered:
        icon(item, "One and two", 7, 9, "Ink", [(0, 1), (2, 0), (2, 5)],
             [(0, 9), (1, 8), (3, 8), (4, 9), (4, 10), (0, 14), (4, 14)])
quote = tool("Quote", 261)
icon(quote, "Quote", 9, 12, "Ink", [(0, 0), (5, 0), (5, 6), (1, 10), (4, 5), (0, 5), (0, 0)],
     [(10, 0), (15, 0), (15, 6), (11, 10), (14, 5), (10, 5), (10, 0)])
code = tool("Inline code", 297)
icon(code, "Code", 8, 10, "Ink", [(5, 2), (0, 7), (5, 12)], [(11, 0), (7, 14)],
     [(13, 2), (18, 7), (13, 12)])
chain = tool("Link", 333)
icon(chain, "Link", 9, 9, "Ink", [(6, 3), (9, 0), (13, 0), (16, 3), (16, 7), (13, 10)],
     [(3, 6), (0, 9), (0, 13), (3, 16), (7, 16), (10, 13)], [(5, 11), (11, 5)])
smile = tool("Emoji", 376)
ring = dot(smile, 9, 9, 16, "Ink")
ring["inner"] = .81
for x in (13, 19):
    dot(smile, x, 14, 2, "Ink")
icon(smile, "Smile", 14, 19, "Ink", [(0, 0), (2, 1.5), (4, 1.5), (6, 0)])
more = tool("More formatting", 412)
for x in (10, 16, 22):
    dot(more, x, 16, 2.5, "Ink")
personal = tool("Personalize", 466, 137)
label(personal, "{ }", 7, 7, 26, 38856, "Mint")
label(personal, "Personalize", 34, 7, 90, 38856)
icon(personal, "Expand", 117, 15, "Secondary", [(0, 0), (4, 4), (8, 0)])
label(controls, "Greeting, announcement body and text sections", 40, 105, 805, 38819)
label(controls, "Use arrow keys to move between tools. Bold, italic and code use the same shortcuts as chat.",
      40, 145, 822)


def markdown(parent, title, y, value, *, height=108, target=None, actions=None, hint="", selected=None):
    label(parent, title, 25, y, 430, 38856)
    hint_label = label(parent, "Markdown", 565, y, 130)
    hint_label["align_h"] = "right"
    area = box(parent, title, 25, y+25, 670, height, "Canvas", edge="Focus" if selected else "Edge")
    parts = {}
    bar = at(clone(toolbar["id"], area, parts=parts), 1, 1)
    bar.update(type="instance", component=toolbar["id"], source=toolbar["id"])
    bar.pop("description")
    for key, dest in (actions or {}).items():
        link(parts[tools[key]], dest)
    if selected:
        paint(parts[tools[selected]], "Hover")
        paint(parts[tools[selected]], "Focus", "stroke")
    line(area, 1, 41, 668)
    body = label(area, value or hint, 13, 51, 644, 38868, "Ink" if value else "Muted")
    body["height"] = height-54
    if target:
        link(area, target)
    return area


def field(parent, title, y, value, target=None, *, height=42, invalid=False, hint=""):
    label(parent, title, 25, y, 510, 38856)
    box = at(clone(38811, parent, empty=True), 25, y+27)
    box.update(name=title, height=height)
    if invalid:
        paint(box, "Alert", "stroke")
    if value or hint:
        label(box, value or hint, 13, 11, 644, 38868, "Ink" if value else "Muted")
    return link(box, target)


def panel_at(frame, name, width, height):
    panel = at(clone(44729, frame, empty=True), (760-width)//2, (600-height)//2)
    panel.update(name=name, width=width, height=height)
    return panel


# Use the existing settings list, scoped to a manager with these permissions.
entry = screen(edit, 0, "entry", "Server administration · Welcome page", 36393, ())
for source, title, helper in [
    (36454, "Server settings", "Edit server details and registration."),
    (36458, "Welcome page", "Edit what members see when they connect."),
    (36462, "Webhooks", "Manage incoming webhooks for channels."),
]:
    entry[source]["name"] = title
    text(entry[source+1], title, 370)
    text(entry[source+2], helper, 390)
link(entry[36458], "new")
flow("entry", "Choose Welcome page. Add a greeting, a cover and alt text. Try Announcement, Shortcuts and Preview.")


def editor(slot, key, title, tab=0, *, group=edit, status="", published=True,
           clean=False, stale=False, tabs=None, preview=None, publish="published", close="entry"):
    frame = screen(group, slot, key, "Welcome page · "+title)[44727]
    panel = panel_at(frame, "Welcome page", 720, 560)
    label(panel, "Welcome page", 25, 19, 400, 36443)
    label(panel, "Night Shift", 25, 54, 108)
    if status:
        label(panel, status, 126, 54, 520, 38856, "Mint")
    link(at(clone(36396, panel), 665, 17), close)
    at(clone(44736, panel), 25, 128)
    for i, (name, x, width) in enumerate([
        ("Greeting and cover", 25, 166), ("Announcement", 201, 150), ("Shortcuts", 361, 112),
        ("Layout", 483, 98),
    ]):
        item = at(clone(36458, panel, empty=True), x, 86)
        item.update(name=name, width=width, height=40)
        paint(item, "Raised" if tab == i else "Panel")
        caption = label(item, name, 0, 10, width, 38867, "Mint" if tab == i else "Secondary")
        caption["align_h"] = "center"
        if tab == i:
            bar = at(clone(44736, panel), x, 127)
            bar.update(width=width, height=2)
            paint(bar, "Mint")
        elif i == 3:
            link(item, tabs[3] if tabs and len(tabs) == 4 else "before-event")
        elif tabs:
            link(item, tabs[i])
    at(clone(44736, panel), 25, 477)
    if published:
        button(panel, "Reset to default", 25, 500, 158, "reset", disabled=stale)
    else:
        label(panel, "All sections are optional.", 25, 508, 300)
    button(panel, "Preview", 457, 500, 106, preview)
    button(panel, "Publish", 575, 500, 120, publish, primary=True, disabled=clean or stale)
    return panel


greeting = node(48006)["characters"]
alt = "A lakeside radio studio and its antenna at sunset."
headline = node(48010)["characters"]
message = node(48011)["characters"]


def intro(panel, *, value=greeting, image=True, description=alt, error=None, next_step=None,
          actions=None, selected=None):
    markdown(panel, "Greeting", 144, value, height=96, target=next_step,
             hint="Introduce your community", selected=selected,
             actions=actions or {"Personalize": "tokens", "Bold": "bold",
                                                       "More formatting": "more", "Headings": "headings"})
    label(panel, "Cover image", 25, 278, 180, 38856)
    if image:
        at(cover(clone, at, panel, 232), 25, 303)
        button(panel, "Replace image", 277, 301, 142, "invalid")
        button(panel, "Remove", 429, 301, 100, "greet")
        label(panel, "PNG, JPEG or WebP up to 2 MiB", 277, 343, 416)
        field(panel, "Alt text", 368, description, "ready" if not description else None,
              invalid=error == "alt", hint="Describe what the image shows")
        if error == "alt":
            label(panel, "Add alt text for the cover image before publishing.", 25, 443, 670, 38856, "Alert")
        if error == "file":
            label(panel, "This image is too large. Choose a file up to 2 MiB. Your cover is unchanged.",
                  25, 443, 670, 38856, "Alert")
    else:
        button(panel, "Choose image", 25, 305, 152, "cover")
        label(panel, "PNG, JPEG or WebP up to 2 MiB", 193, 313, 480)


intro(editor(1, "new", "current", status="Published", clean=True, preview="preview-current",
             tabs=(None, "announce", "shortcuts")),
      value="", image=False, next_step="greet")
intro(editor(2, "greet", "greeting", status="Unpublished changes",
             preview="preview-without cover", publish="greet-live", tabs=(None, "announce", "shortcuts")),
      image=False)
intro(editor(3, "cover", "cover", status="Unpublished changes", publish="alt", preview="alt"),
      description="")
intro(editor(4, "alt", "alt text required", status="Unpublished changes", publish="alt", preview="alt"),
      description="", error="alt")
intro(editor(5, "ready", "draft", status="Unpublished changes", preview="preview",
             tabs=(None, "announce", "shortcuts")))
intro(editor(6, "invalid", "upload rejected", status="Unpublished changes", preview="preview",
             tabs=(None, "announce", "shortcuts"), close="ready"), error="file")
flow("alt", "Fill the missing alt text. Try Replace image to see an oversized upload leave this draft intact.")


tabs = ("ready", "announce", "shortcuts")


def announcement(panel, title, body, author, target=None, actions=None):
    label(panel, "Featured announcement", 25, 143, 390, 38819)
    label(panel, "Members see who last edited this announcement. Clear both fields to remove it.",
          25, 174, 670)
    field(panel, "Title", 205, title, target)
    markdown(panel, "Message", 287, body, target=target, height=118, actions=actions)
    label(panel, "Announcement from "+author, 25, 442, 670, 48009)


announcement(editor(7, "announce", "announcement", 1, status="Unpublished changes",
                    tabs=tabs, preview="preview"), headline, message, "Mina", "edited")


def shortcuts(slot, key, title, items, *, picking=False, parent=None):
    panel = parent or editor(slot, key, title, 2, status="Unpublished changes", tabs=tabs,
                   preview={"pick": "preview-one", "shortcuts": "preview"}.get(key, "preview-"+key),
                   publish={"one": "one-live", "reordered": "reordered-live"}.get(key, "published"))
    label(panel, "Channel shortcuts", 25, 150, 380, 38819)
    label(panel, "Members only see chats they can open. Room shortcuts open messages without joining voice.",
          25, 183, 670)
    button(panel, "Add shortcut", 553, 142, 142, "pick" if key == "one" else None)
    for i, name in enumerate(items):
        row = at(clone(36458, panel, empty=True), 25, 221+i*68)
        row.update(name=name, width=670, height=58)
        icon = 48014 if name == "general" else 48017
        at(clone(icon, row), 17, 22)
        label(row, name, 46, 19, 285, 38856)
        other = "reordered" if key == "shortcuts" else "shortcuts"
        if i:
            button(row, "Move up", 333, 11, 98, other)
        if i+1 < len(items):
            button(row, "Move down", 441, 11, 111, other)
        button(row, "Remove", 562, 11, 96, "one" if name == "Green Room chat" else None)
    if picking:
        menu = at(clone(44729, panel, empty=True), 403, 184)
        menu.update(name="Choose a chat", width=292, height=134)
        label(menu, "Choose a chat", 14, 12, 245, 38856)
        for i, name in enumerate(["Green Room chat", "Backstage chat"]):
            row = at(clone(36458, menu, empty=True), 8, 40+i*44)
            row.update(name=name, width=276, height=42)
            paint(row, "Raised" if i == 0 else "Panel")
            at(clone(48017, row), 14, 14)
            label(row, name, 42, 11, 225, 38856)
            if i == 0:
                link(row, "shortcuts")


both = ["general", "Green Room chat"]
shortcuts(8, "shortcuts", "shortcuts", both)
shortcuts(9, "reordered", "reordered", both[::-1])
shortcuts(10, "one", "one shortcut", both[:1])
shortcuts(11, "pick", "choose a chat", both[:1], picking=True)
flow("shortcuts", "Move Green Room chat up or remove it. Add shortcut opens a list of other visible chats.")


def preview(group, slot, key, *, default=False, hidden=(), reverse=False):
    # Keep the sample member content but strip live #103 navigation from every child.
    source = 47896 if default else 47766
    parts = screen(group, slot, "preview" if key == "draft" else "preview-"+key,
                   "Preview · "+key, source, (source+1, *hidden))
    frame = parts[source]
    bar = clone(47767, frame, empty=True)
    label(bar, "Preview", 25, 20, 116, 38819)
    label(bar, "Shortcuts are inactive in preview.", 129, 23, 423)
    button(bar, "Back to editor", 584, 15, 151, "back")
    clone(47781, bar)
    if reverse:
        at(parts[48016], 128, 463)
        at(parts[48013], 322, 463)
    if 47973 in hidden:
        for child in (48005, 48006, 48007, 48012, 48013, 48016):
            if child in parts:
                parts[child]["transform"][5] -= 180
    if 48006 in hidden:
        for child in (48007, 48012, 48013, 48016):
            parts[child]["transform"][5] -= 22
    return parts


preview(edit, 12, "draft")
intro(editor(13, "published", "published", status="Published", clean=True,
             preview="preview"))
reset = screen(edit, 14, "reset", "Welcome page · confirm reset")[44727]
panel = panel_at(reset, "Reset to default?", 496, 238)
label(panel, "Reset to default?", 25, 24, 446, 38819)
label(panel, "This removes the cover, accent and all sections, including events, resources and shortcuts. Everyone on Night Shift will see the default Welcome page immediately.",
      25, 66, 446, 38820)["height"] = 86
button(panel, "Cancel", 187, 176, 102, "back")
button(panel, "Reset to default", 301, 176, 170, "reset-done", primary=True)
intro(editor(15, "reset-done", "default restored", status="Default restored", published=False, clean=True,
             preview="preview-default"), value="", image=False)
flow("published", "Choose Reset to default. Try Cancel first, then confirm and preview the default page.")

variants = section(8798, "Welcome variants", 0, 4120, 4, 4)
preview(variants, 0, "default", default=True)
preview(variants, 1, "one", hidden=(48016,))[47766]["name"] = "Preview · one shortcut"
preview(variants, 2, "reordered", reverse=True)
updated = preview(variants, 3, "edited announcement")
text(updated[48009], "Announcement from Alex Morgan", 365)
text(updated[48010], "Studio open house", 540)
text(updated[48011], "Meet the crew in Green Room on Sunday afternoon.", 640)
for i, key in enumerate(("edited", "announcement-live")):
    panel = editor(9+i, key, "announcement published" if i else "announcement edited", 1,
                   group=variants, status="Published" if i else "Unpublished changes", clean=bool(i),
                   preview="preview-edited announcement", publish="announcement-live")
    announcement(panel, updated[48010]["characters"], updated[48011]["characters"], "Alex Morgan")
preview(variants, 4, "without cover", hidden=(47973,))
intro(editor(11, "greet-live", "published without cover", group=variants, status="Published",
             clean=True, preview="preview-without cover"), image=False)
preview(variants, 5, "current", hidden=(47973, 48006))
for i, key in enumerate(("one", "reordered")):
    intro(editor(12+i, key+"-live", "published · "+("one shortcut" if i == 0 else "reordered"), group=variants,
                 status="Published", clean=True, preview="preview-"+key))

# A separate session with two remote authors and a local shortcut reorder.
local = "Share your latest mix."
remote = "Welcome, night owls."
changed = editor(0, "stale", "changed by Mina", group=conflicts, stale=True,
                 preview="preview-local")
markdown(changed, "Greeting", 144, local, height=88)
label(changed, "Cover image", 25, 271, 210, 38856)
at(cover(clone, at, changed, 232), 25, 297)
label(changed, "Alt text", 277, 302, 410, 38856)
label(changed, alt, 277, 329, 410)
banner = {}
at(clone(44938, changed, parts=banner), 25, 392)
text(banner[44939], "Mina changed the Welcome page at 14:32.", 476)
text(banner[44940], "Your edits are still here. Compare them before publishing.", 477)
link(banner[44941], "review")
flow("stale", "Review changes. Compare Owen’s greeting with yours and check Mina’s announcement. Apply choices, then publish.")


def comparison(slot, key, title, choice=None):
    panel = panel_at(screen(conflicts, slot, key, "Welcome page · "+title)[44727],
                     "Review dialog", 720, 556)
    label(panel, "Review Welcome changes", 25, 21, 670, 38819)
    label(panel, "Choose what to keep. You can publish after reviewing the combined draft.", 25, 55, 670)
    for i, (name, original, mine, server, author, selected) in enumerate([
        ("Greeting", "Both changed · Was Welcome, friends.", local, remote,
         "Owen (@owen) at 14:26", choice),
        ("Announcement", "Server changed · Was Friday listening session",
         "Friday listening session", "Saturday listening session", "Mina (@mina) at 14:32", "Server"),
        ("Shortcuts", "You changed · Was #general, Green Room chat",
         "Green Room chat, #general", "#general, Green Room chat", "", "Mine"),
    ]):
        y = 98+i*121
        label(panel, name, 25, y, 670, 38856)
        label(panel, original, 25, y+22, 336)
        if author:
            label(panel, author, 367, y+22, 328)
        for x, side, value in [(25, "Mine", mine), (367, "Server", server)]:
            row = at(clone(44879 if side == selected else 44871, panel), x, y+50)
            row["name"] = f"{side} · {value}"
            text(node(row["children"][-1]), row["name"], 279)
            if i == 0:
                link(row, side)
    button(panel, "Cancel", 405, 492, 116, "stale")
    button(panel, "Apply choices", 537, 492, 158, "merge-"+str(choice), primary=True, disabled=not choice)


comparison(1, "review", "review changes")
comparison(2, "Mine", "mine selected", "Mine")
comparison(3, "Server", "server selected", "Server")
for i, (side, value) in enumerate([("Mine", local), ("Server", remote)]):
    key = "merge-"+side
    intro(editor(4+i, key, "combined draft · "+side, group=conflicts,
                 status="Unpublished changes", preview="preview-"+key,
                 publish="saved-"+side), value=value)
    intro(editor(6+i, "saved-"+side, "published · "+side, group=conflicts, status="Published",
                 clean=True, preview="preview-"+key), value=value)
    combined = preview(variants, 6+i, key, reverse=True)
    combined[47766]["name"] = "Preview · combined draft · "+side
    text(combined[48006], value, 674)
    text(combined[48010], "Saturday listening session", 540)
    text(combined[48011], "Bring a track you’re working on. We’ll meet in Green Room at 20:00 on Saturday.", 640)


parts = preview(variants, 8, "local", reverse=True)
text(parts[48006], local, 674)


def board(y, title, rows, group=plan):
    parts = {}
    frame = at(clone(28353, group, parts=parts), 40, y)
    frame["name"] = title
    text(parts[28354], title, 784)
    for i, (name, body) in enumerate(rows):
        text(parts[28356+i*3], name, 784)
        text(parts[28357+i*3], body, 784)


board(40, "Publish a Welcome page", [
    ("Open the editor", "Manage server unlocks Server administration → Welcome page. Start on Greeting and cover. Use arrow keys between tabs. Keep all edits when changing tabs. Close or Escape returns to the opener."),
    ("Choose what to show", "Each section is optional. A cover needs alt text. An announcement needs a title and message. Credit its last editor. On error, focus the invalid field and keep the previous cover and the draft."),
    ("Preview, then publish", "Preview is optional. Show the draft with your visible shortcuts. Keep all links inactive. Back to editor or Escape restores focus to Preview. Publish once for everyone. Keep the draft on failure."),
    ("Return to the default", "Confirm before clearing a published page. Cancel or Escape keeps everything. After a reset show the server identity and channel instructions. Never open a conversation or start voice on a member’s behalf."),
])
board(610, "Review a Welcome page update", [
    ("Keep each member’s place", "Refresh published content on connect, reconnect and changes. Keep the current page, drafts, unread counts and audio intact. If the cover cannot load, keep the text usable."),
    ("Limit shortcuts to visible chats", "Use current channel names. Remove deleted destinations and hide inaccessible ones, even in previews and comparisons. Preserve inaccessible entries on ordinary edits. A shortcut opens chat only."),
    ("Compare updated sections", "Refresh clean forms in place. Keep a local draft and offer Review changes. Compare the affected content, order and accent separately. Show the editor, selectable @username and time or Editor unknown."),
    ("Apply choices before publishing", "Preselect independent edits. Require a choice for conflicting changes. Cancel or Escape keeps the draft. Apply choices updates only the draft. Review again if another version arrives before Publish or Reset."),
])

# The member view and preview share exactly the same sample content.
at(edit, 4400, 0)
at(conflicts, 4400, 2700)
at(variants, 4400, 4120)
members = section(1, "Night Shift Welcome", 0, 0, 4, 1)
members.update(width=3120, height=1320)
formatting = section(8798, "Format Welcome", 0, 1430, 4, 3)
arrange = section(8798, "Arrange Welcome", 0, 3490, 4, 4)
examples = section(8798, "Preview Welcome", 0, 6190, 4, 3)
accent_colors = {"Mint": "Mint", "Lilac": "Avatar lilac", "Sky": "Focus", "Sand": "Avatar sand"}
intro_source = "Hey **{{username}}**, bring a rough mix to {{server_name}} or just listen in."
note = "Record **one sound** from your neighborhood. Trade it for a sound from someone else."
guide = "## First night here?\n- Post a short clip in general.\n- Tell us what you’d like feedback on."
resources = [("Studio handbook", "https://nightshift.example/handbook"),
             ("Community radio", "https://nightshift.example/radio")]
event_title = "Friday listening session"
event_description = "Bring a track in progress for a group listen."


def render_welcome(parent, *, compact=False, accent="Lilac", first=False, zone="CET",
                   lower=False, username="alex", strong=True, show_server=True, event=True):
    """One column follows the saved order, including the introduction."""
    width = 680 if compact else 920
    color = accent_colors[accent]
    x = 40 if compact else 412
    body = 38868 if compact else 43788
    group = box(parent, "Welcome content", x, 66 if compact else 80,
                width, 534 if compact else 820, "Canvas", radius=0)
    group.update(overflow="vertical", clip=True)
    start = -172 if lower else 20
    intro_height = 264 if compact else 329
    event_height = 98 if compact else 100
    top = start+event_height if first else start
    at(clone(47973 if compact else 47927, group), 0, top)
    y = top + (185 if compact else 243)
    label(group, "Welcome to Night Shift", 0, y, width, 48005 if compact else 47959)
    destination = "to Night Shift " if show_server else ""
    content = f"Hey {username}, bring a rough mix {destination}or just listen in."
    runs = [(username, "Bold", color)] if strong else []
    rich_label(group, content, 0, y+(36 if compact else 49), width, runs, body)
    if event:
        card = box(group, event_title, 0, start if first else start+intro_height,
                   width, 84, "Panel", edge="Edge", radius=12)
        calendar = box(card, "Event date", 16, 12, 62, 60, "Raised", radius=9)
        label(calendar, "DEC", 0, 5, 62, 38867, color)
        day = label(calendar, "18", 0, 23, 62, 48005)
        day.update(align_h="center", auto_resize="height")
        day["child_layout"]["sizing_h"] = "fixed"
        label(card, event_title, 96, 14, width-310, 38819)
        label(card, event_description, 96, 46, width-125, 38868)
        local = "20:00 CET" if zone == "CET" else "14:00 EST"
        time = label(card, "Fri, 18 Dec 2026 · "+local, width-244, 17, 224, 38867, color)
        time["align_h"] = "right"
    else:
        event_height = 0
    y = start + event_height + intro_height
    card = box(group, "Featured announcement", 0, y, width, 102, "Panel", radius=12)
    line(card, 0, 0, 4, 102, color)
    paint(at(clone(48008, card), 20, 14), color, "stroke")
    label(card, "Announcement from Mina", 44, 11, 385, 38856, color)
    label(card, "Winter sample swap", 20, 35, width-40, 38819)
    rich_label(card, note.replace("**", ""), 20, 65, width-38,
               [("one sound", "Bold", "Ink")], 38868 if compact else 43788)
    y += 120
    label(group, "First night here?", 0, y, width, 38819)
    for i, item in enumerate(guide.splitlines()[1:]):
        dot(group, 5, y+40+i*25, 5, color)
        label(group, item[2:], 22, y+31+i*25, width-28, body)
    y += 100
    line(group, 0, y-5, width)
    label(group, "Shortcuts", 0, y+21, 116, 38856)
    at(clone(48013, group), 127, y+11)
    at(clone(48016, group), 251, y+11)
    label(group, "Resources", 0, y+73, 116, 38856)
    for idx, (name, _) in enumerate(resources):
        btn = box(group, name, 127+198*idx, y+63, 186, 40, "Raised", edge="Edge")
        label(btn, name, 14, 10, 147, 38856)
        icon(btn, "External link", 158, 14, color, [(0, 12), (12, 0), (2, 0)], [(12, 0), (12, 10)])
    # Space after the last button when the body scrolls.
    line(group, 0, y+120, 1, 1, "Canvas")


def member(key, name, x, y, *, compact=False, **options):
    source = 47766 if compact else 47644
    skip = node(source)["children"][1 if compact else 3:]
    obj = screen(members, 0, key, "Night Shift · "+name, source, skip)[source]
    at(obj, x, y)
    render_welcome(obj, compact=compact, **options)
    flow(key, "Inspect the published example. All shortcuts and external links are inert in this design.")


member("wide", "desktop", 40, 40)
member("compact", "compact", 1520, 40, compact=True, zone="EST")
member("lower", "compact below the fold", 1520, 680, compact=True, zone="EST", lower=True)
member("event-first", "event first", 2320, 40, compact=True, zone="EST", first=True, accent="Mint")


def rich_preview(slot, key, name, **options):
    frame = screen(examples, slot, key, "Preview · "+name, 47766, node(47766)["children"])[47766]
    bar = clone(47767, frame, empty=True)
    label(bar, "Preview", 25, 20, 116, 38819)
    label(bar, "Links and shortcuts are inactive in preview.", 130, 23, 420)
    button(bar, "Back to editor", 584, 15, 151, "back")
    clone(47781, bar)
    render_welcome(frame, compact=True, **options)


for i, name in enumerate(accent_colors):
    rich_preview(i, "preview-"+name, name, accent=name)
    rich_preview(i+4, "preview-first-"+name, name+" · event first", accent=name, first=True)
rich_preview(8, "no-strong", "before bold", strong=False)
rich_preview(9, "no-server", "member name", show_server=False)
rich_preview(10, "no-name", "server name", username="friend")
rich_preview(11, "preview-before", "before event", event=False)

rich_tabs = ("rich", "rich-note", "rich-chats", "layout")
tools_demo = {"Bold": "bold", "Personalize": "tokens", "More formatting": "more",
              "Headings": "headings"}


def format_demo(slot, key, title, value=intro_source, selected=None,
                preview_id="preview-Lilac", clean=False):
    panel = editor(slot, key, title, group=formatting, tabs=rich_tabs,
                   status="Published" if clean else "Unpublished changes", clean=clean,
                   preview=preview_id, publish="live")
    actions = dict(tools_demo)
    if selected:
        actions[selected] = "rich"
    intro(panel, value=value, actions=actions, selected=selected)
    return panel


def menu(parent, x, y, width, name, choices):
    m = at(clone(44729, parent, empty=True), x, y)
    m.update(name=name, width=width, height=16+40*len(choices))
    for i, (title, detail, target) in enumerate(choices):
        row = box(m, title, 8, 8+i*40, width-16, 40, "Raised" if i == 0 else "Panel")
        label(row, title, 12, 10, width-40, 38856)
        if detail:
            desc = label(row, detail, width-187, 10, 158)
            desc["align_h"] = "right"
        link(row, target)
    return m


format_demo(0, "rich", "Markdown greeting")
flow("rich", "Format the greeting. Try Bold, Personalize and Layout. Preview to see the resolved names and dates.")
before = intro_source.replace("**", "")
panel = format_demo(1, "bold", "bold selection", before, "Bold", "no-strong")
label(panel, "Bold · Ctrl+B or ⌘B", 549, 276, 146, 38868, "Mint")
panel = format_demo(2, "tokens", "personalize", value="Hey friend, bring a rough mix or just listen in.",
                    selected="Personalize")
menu(panel, 365, 211, 330, "Insert a name", [
    ("Member username", "{{username}}", "username"),
    ("Server name", "{{server_name}}", "server-name"),
])
format_demo(3, "username", "member name", intro_source.replace("to {{server_name}} ", ""),
            preview_id="no-server")
format_demo(4, "server-name", "server name", intro_source.replace("**{{username}}**", "**friend**"),
            preview_id="no-name")
panel = format_demo(5, "more", "more formatting", selected="More formatting")
menu(panel, 287, 211, 240, "More formatting", [
    ("Code block", " ```", "rich"), ("Divider", "---", "rich")
])
panel = format_demo(6, "headings", "heading levels", selected="Headings")
menu(panel, 25, 211, 230, "Choose a heading", [
    ("Heading", "#", "text-section"), ("Subheading", "##", "text-section")
])
panel = editor(7, "rich-note", "Markdown announcement", 1, group=formatting, tabs=rich_tabs,
               status="Unpublished changes", preview="preview-Lilac", publish="live")
announcement(panel, "Winter sample swap", note, "Mina")
panel = editor(8, "rich-chats", "Night Shift shortcuts", 2, group=formatting, tabs=rich_tabs,
               status="Unpublished changes", preview="preview-Lilac", publish="live")
shortcuts(8, "shortcuts", "", both, parent=panel)
format_demo(9, "live", "Night Shift published", clean=True)
for i, invalid in enumerate((False, True)):
    key = "bad-link" if invalid else "insert-link"
    panel = panel_at(screen(formatting, 10+i, key, "Welcome page · "+(
        "invalid link" if invalid else "insert link"))[44727], "Insert link", 720, 367)
    label(panel, "Insert link", 25, 22, 500, 38819)
    field(panel, "Link text", 71, "Studio handbook")
    field(panel, "Address", 157, "nightshift.example/handbook" if invalid else resources[0][1],
          "insert-link" if invalid else "bad-link", invalid=invalid)
    label(panel, "Enter a complete HTTP or HTTPS address." if invalid else
          "Members open this link in their browser.", 25, 236, 660, 38868, "Alert" if invalid else "Secondary")
    button(panel, "Cancel", 435, 304, 108, "back")
    button(panel, "Insert link", 555, 304, 140, "linked", primary=True, disabled=invalid)


# A reorder and color choice are independent operations. Both survive Preview.
palette = list(accent_colors)


def layout_key(name, first):
    if name == "Lilac" and not first:
        return "layout"
    return ("first-" if first else "layout-")+name


def section_row(panel, index, title, detail, target, *, up=None, down=None, last=5):
    row = box(panel, title, 25, 218+index*42, 670, 38)
    body = box(row, title+" details", 0, 0, 505, 38)
    label(body, title, 14, 9, 210, 38856)
    label(body, detail, 217, 9, 285)
    link(body, target)
    for position, direction, dest in [(508, "up", up), (548, "down", down)]:
        if (direction == "up" and index == 0) or (direction == "down" and index == last):
            continue
        control = box(row, "Move "+title+" "+direction, position, 1, 36, 36)
        if direction == "up":
            icon(control, "Move up", 12, 11, "Secondary", [(0, 6), (6, 0), (12, 6)], [(6, 0), (6, 14)])
        else:
            icon(control, "Move down", 12, 11, "Secondary", [(0, 8), (6, 14), (12, 8)], [(6, 14), (6, 0)])
        link(control, dest)
    edit_button = box(row, "Edit "+title, 591, 1, 71, 36)
    label(edit_button, "Edit", 0, 8, 71, 38867, "Ink")
    link(edit_button, target)


def layout_editor(slot, name, first, *, group=arrange, published=False, adding=False):
    order = "event first" if first else "introduction first"
    key = layout_key(name, first)
    title = ("published layout · " if published else "Layout · ")+name+" · "+order
    if adding:
        key, title = "before-event", "Layout · before event"
    panel = editor(slot, ("saved-" if published else "")+key, title,
                   3, group=group, tabs=rich_tabs, status="Published" if published or adding else "Unpublished changes",
                   clean=published or adding, preview="preview-before" if adding else ("preview-first-" if first else "preview-")+name,
                   publish="saved-"+key)
    label(panel, "Accent", 25, 146, 76, 38856)
    for i, (title, token) in enumerate(accent_colors.items()):
        option = box(panel, title, 111+i*120, 139, 112, 34,
                     "Raised" if name == title else "Panel", edge=token if name == title else None)
        dot(option, 11, 9, 16, token)
        label(option, title, 36, 7, 62, 38856)
        if name == title:
            icon(option, "Selected", 88, 13, token, [(0, 4), (4, 8), (12, 0)])
        else:
            link(option, layout_key(title, first))
    label(panel, "Section order", 25, 187, 280, 38856)
    button(panel, "Add section", 559, 176, 136, "add")
    swap = layout_key(name, not first)
    intro_row = ("Introduction", "Cover and greeting", "rich")
    event_row = ("Event", event_title, "event")
    rows = [intro_row, event_row] if not first else [event_row, intro_row]
    if adding:
        rows.remove(event_row)
    rows.extend([("Announcement", "Winter sample swap", "rich-note"),
                 ("Text", "First night here?", "text-section"),
                 ("Shortcuts", "2 chats", "rich-chats"),
                 ("Resources", "2 buttons", "resources")])
    for i, row in enumerate(rows):
        section_row(panel, i, *row, last=len(rows)-1,
                    up=swap if not adding and i == 1 else None,
                    down=swap if not adding and i == 0 else None)


layout_editor(15, "Lilac", False, adding=True)
flow("before-event", "Add section → Event. Apply to draft and move the introduction down, then preview local time.")
saved = section(8798, "Published layouts", 4400, 6820, 4, 2)
for i, name in enumerate(palette):
    for first in (False, True):
        slot = i + 4*int(first)
        layout_editor(slot, name, first)
        layout_editor(slot, name, first, group=saved, published=True)
flow("layout", "Choose an accent and move Introduction down. Open Preview, return and publish. Try Add section to inspect each editor.")
panel = panel_at(screen(arrange, 8, "add", "Welcome page · add section")[44727], "Add section", 612, 403)
label(panel, "Add section", 25, 23, 490, 38819)
label(panel, "Add to your draft, then move the section into place.", 25, 60, 550)
for i, (title, help_text, key) in enumerate([
    ("Text", "Use Markdown for a guide, rules or an introduction.", "text-section"),
    ("Event", "Show the date and time in each member’s time zone.", "event"),
    ("Resources", "Link to a website, documentation or social profile.", "resources"),
]):
    row = box(panel, title, 25, 100+i*76, 562, 66)
    label(row, title, 16, 11, 480, 38856)
    label(row, help_text, 16, 34, 510)
    icon(row, "Choose", 535, 28, "Secondary", [(0, 0), (5, 5), (0, 10)])
    link(row, key)
button(panel, "Cancel", 471, 344, 116, "back")

def section_form(slot, key, name, title, *, invalid=False):
    frame = screen(arrange, slot, key, "Welcome page · "+name)[44727]
    panel = panel_at(frame, title, 720, 520)
    label(panel, title, 25, 22, 600, 36443)
    line(panel, 25, 442, 670)
    button(panel, "Cancel", 405, 461, 116, "back")
    button(panel, "Apply to draft", 537, 461, 158, "layout", primary=True, disabled=invalid)
    return panel


panel = section_form(9, "text-section", "text section", "Text section")
label(panel, "Use a heading to help members find this section.", 25, 65, 665)
markdown(panel, "Text", 119, guide, height=245, actions={"Headings": "headings", "Link": "insert-link"})
label(panel, "This section stays in your draft until you publish.", 25, 398, 665)
for invalid in (False, True):
    panel = section_form(10+int(invalid), "event-error" if invalid else "event",
                         "invalid event" if invalid else "event", "Event", invalid=invalid)
    field(panel, "Title", 77, event_title)
    for title, x, width, value in [
        ("Date", 25, 187, "18 Dec 2026"), ("Time", 227, 120, "25:00" if invalid else "20:00"),
        ("Time zone", 362, 333, "Europe/Oslo"),
    ]:
        label(panel, title, x, 165, width, 38856)
        item = box(panel, title, x, 192, width, 42, "Canvas", edge="Alert" if invalid and title == "Time" else "Edge")
        label(item, value, 13, 11, width-40, 38856)
        if title == "Time":
            link(item, "event" if invalid else "event-error")
        if title == "Time zone":
            icon(item, "Expand", width-25, 18, "Secondary", [(0, 0), (5, 5), (10, 0)])
    label(panel, "Enter a time from 00:00 to 23:59." if invalid else
          "Members see their local time. In New York this is Friday, 18 December at 14:00 EST.",
          25, 246, 668, 38868, "Alert" if invalid else "Secondary")
    field(panel, "Description", 292, event_description, height=76)
for invalid in (False, True):
    panel = section_form(12+int(invalid), "bad-resource" if invalid else "resources",
                         "invalid resource" if invalid else "resource buttons", "Resources", invalid=invalid)
    label(panel, "Buttons open in the member’s browser. Only HTTP and HTTPS links are supported.", 25, 69, 660)
    for i, (name, url) in enumerate(resources):
        for title, value, x, w in [("Button label", name, 25, 200), ("Address", url, 237, 375)]:
            y = 112+i*112
            label(panel, title, x, y, w, 38856)
            bad = invalid and i == 0 and title == "Address"
            item = box(panel, title, x, y+27, w, 42, "Canvas", edge="Alert" if bad else "Edge")
            label(item, value[8:] if bad else value, 12, 11, w-24, 38868, "Ink")
            if i == 0 and title == "Address":
                link(item, "resources" if invalid else "bad-resource")
        label(panel, "Remove", 632, y+38, 68, 38856)
    if invalid:
        label(panel, "Include http:// or https:// in the address.", 237, 188, 442, 38868, "Alert")
    button(panel, "Add button", 25, 326, 139)
    label(panel, "Preview the labels before publishing. The links stay inactive in Preview.", 25, 390, 656)
panel = section_form(14, "linked", "Markdown link", "Text section")
label(panel, "Use a heading to help members find this section.", 25, 65, 665)
markdown(panel, "Text", 119, guide+"\n- Read the [Studio handbook](https://nightshift.example/handbook).",
         height=245, actions={"Link": "insert-link"})
label(panel, "This section stays in your draft until you publish.", 25, 398, 665)

board(1180, "Write and personalize Welcome", [
    ("Format selected text", "Use Markdown in the greeting, announcement body and additional text. Support two heading levels, bold, italic, strike, lists, quotes, inline and fenced code, links, emoji and dividers. Keep titles, labels and image descriptions plain."),
    ("Use the keyboard", "Press Ctrl or Cmd with B, I or E for bold, italic or code. Arrow through named toolbar controls. Enter applies a tool and restores the selection. Escape dismisses a menu and returns focus."),
    ("Personalize", "Insert {{username}} or {{server_name}}. Resolve for the viewer as literal text. Keep tokens in the draft. Never expand inside code or addresses. Mentions do not notify anyone."),
    ("Check the result", "Preview and the published page use the same rendering. Only open HTTP or HTTPS links after a member clicks. No automatic fetching, third-party images, embeds or raw HTML. Keep controls inactive in Preview."),
])
board(1750, "Arrange sections and events", [
    ("Layout", "Pick a Welcome accent. Move any section up or down, including the cover and greeting together. Keep the focus on the moved item. Preserve order on compact screens and skip empty sections."),
    ("Add content", "Choose Text, Event or Resources. Apply to draft keeps edits local. Cancel returns to Layout. Only Publish changes the live page. Compare each changed section, the order and the accent independently."),
    ("Local event time", "Enter the date, time and zone. Show the same instant in each member’s local time, including local date and zone. Keep events informational. Opening Welcome never joins audio."),
    ("Resources and shortcuts", "Resource buttons open external sites on request. Internal shortcuts resolve only visible chats and never join a call. Keep resources and shortcuts inactive in Preview. Reset clears all custom content and the accent."),
])
# Lead with the updated tours. Keep the original editing, validation and conflict demos.
order = ("wide", "rich", "layout", "before-event", "compact")
draft["children"] = [group["id"] for group in (members, formatting, arrange, examples, saved,
                                                 edit, conflicts, variants, controls, plan)]
draft["flows"].sort(key=lambda f: next((i for i, key in enumerate(order)
                                         if frames[key]["id"] == f["start"]), len(order)))

def markdown_reference():
    sheet = box(controls, "Markdown examples", 40, 206, 840, 634, "Canvas", edge="Edge", radius=12)
    label(sheet, "Markdown examples", 26, 22, 760, 36443)
    label(sheet, "Editor", 26, 76, 365, 38856, "Mint")
    label(sheet, "Member view", 422, 76, 360, 38856, "Mint")
    line(sheet, 396, 75, 1, 527)
    examples = [
        ("# Studio guide", "Studio guide", 48005),
        ("## Before you post", "Before you post", 38819),
        ("**Listen** first. *Be specific.*", "", None),
        ("~~Friday~~ Saturday", "Friday   Saturday", 38868),
        ("- Bring a clip", "•   Bring a clip", 38868),
        ("1. Pick a track", "1.  Pick a track", 38868),
        ("> Leave room for the next voice.", "Leave room for the next voice.", 38868),
        ("`take-02.wav`", "take-02.wav", 38856),
        ("[Radio](https://nightshift.example/radio)", "Radio", 38856),
        ("---", "", None),
        ("Hey {{username}}. This is {{server_name}}.", "Hey alex. This is Night Shift.", 38868),
    ]
    for i, (src, formatted, style) in enumerate(examples):
        y = 117+i*45
        line(sheet, 26, y-10, 788)
        label(sheet, src, 26, y+2, 354)
        if i == 2:
            rich_label(sheet, "Listen first. Be specific.", 422, y+2, 353,
                       [("Listen", "Bold", "Ink"), ("Be specific.", "Italic", "Ink")])
        elif i == 9:
            line(sheet, 422, y+12, 362)
        else:
            left = 422
            if i == 6:
                line(sheet, 422, y, 3, 24, "Avatar lilac")
                left += 13
            if i == 7:
                box(sheet, "Inline code", 422, y-2, 103, 28, "Raised", radius=4)
                left += 10
            value = label(sheet, formatted, left, y+(24-node(style)["height"])/2, 351, style, "Ink")
            if i == 3:
                line(sheet, left, y+12, 37, 1, "Ink")
            if i == 8:
                value["style"]["decoration"] = "underline"
                paint(value, "Avatar lilac")


markdown_reference()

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

# Approved 15 December 2026. Move the sections without cloning nodes or
# renumbering links. Each flow belongs to its starting frame's final page.
for section_id in draft["children"]:
    group = node(section_id)
    page_name, label = group["name"].removeprefix("→ ").split(" · ", 1)
    page = next(node(k) for k in doc["pages"] if node(k)["name"] == page_name)
    bottom = max(node(k).get("transform", [0]*6)[5] + node(k)["height"] for k in page["children"])
    at(group, 0, bottom+120)
    group.update(parent=page["id"], name=label)
    page["children"].append(section_id)
    page.setdefault("flows", []).extend(f for f in draft["flows"] if f["start"] in group["children"])
doc["pages"].remove(draft["id"])
del nodes[str(draft["id"])]
doc["current_page"] = 8798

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
print(f"Promoted T-152 · {len(frames)} screens, {len(links)} links, {len(draft['flows'])} flows")
