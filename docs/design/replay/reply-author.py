"""Replay approved sent replies on the workspace before this change."""

from copy import deepcopy

from voice_figcraft import (
    box, clone, doc, ink, kids, label, link, new_page, node, nodes, part, save, walk,
)


def copy_controls(parent, source):
    item = clone(parent, source)
    for old, new in zip(walk(source), walk(item)):
        if "interactions" in old:
            new["interactions"] = deepcopy(old["interactions"])
    return item


def draw_reply(section, original, in_call):
    source = node(846 if in_call else 928)
    frame = clone(section, source, empty=True)
    for src in kids(source):
        if not src["name"].startswith("Message from "):
            copy_controls(frame, src)
            continue
        row = clone(frame, src, empty=True)
        avatar, author, time, body = kids(src)[:4]
        clone(row, avatar)
        clone(row, author)
        x = time["transform"][4]
        label(row, "@" + author["characters"].lower(), x, 1, 64, 7, "Muted")
        clone(row, time)["transform"][4] += 52
        if src["name"] == "Message from Alex":
            quote = box(row, "Jump to original", 50, 23, 655, 18, None)
            label(quote, "↳", 0, 0, 14, 7)
            name = label(quote, original, 16, 0, 32, 7, "Ink")
            name.pop("styles")
            name["style"].pop("style_id")
            name["style"]["font_style"] = "SemiBold"
            text = kids(part(frame, "Message from " + original))[-1]["characters"]
            label(quote, text, 52, 0, 603, 7)
            clone(row, body)["transform"][5] = 46
        else:
            clone(row, body)
    return frame


def navigate(control, dest, key=None):
    control.pop("interactions", None)
    link(control, dest, key)


chat = node(1)
assert not any(s["name"] == "Sent replies" for s in kids(chat))
# Rebuild the reviewed draft before moving its section to Chat and voice.
page = new_page("Drafts · Reply author (untracked)")
section = clone(page, node(28178), empty=True)
section.update(name="Sent replies", width=3420, height=1380, parent=chat["id"])
section["transform"][4:] = [0, max(s["transform"][5] + s["height"] for s in kids(chat)) + 180]
chat["children"].append(section["id"])
doc["pages"].remove(page["id"])
del nodes[str(page["id"])]
doc["current_page"] = chat["id"]

# Plain sends and converted drafts still use the existing unquoted messages.
node(846)["name"] = "Message sent · compact call"
node(928)["name"] = "Message sent · compact idle"
for column, (author, send, send_in_call) in enumerate([("Mina", 1247, 1166), ("Jules", 843, 762)]):
    idle = draw_reply(section, author, False)
    call = draw_reply(section, author, True)
    navigate(node(send), idle)
    navigate(node(send_in_call), call)
    for index, frame in enumerate([idle, call]):
        frame["name"] = f"Reply to {author} · sent" + (" in voice" if index else "")
        frame["transform"][4:] = [40 + (column * 2 + index) * 860, 40]
        if index:
            navigate(next(i for i in walk(frame) if i["name"] == "Leave"), idle)
        focused = copy_controls(section, frame)
        focused["name"] = frame["name"] + " · original focused"
        focused["transform"][5] = 740
        target = part(focused, "Message from " + author)
        ring = box(focused, "Original message focus", 20, target["transform"][5] - 6,
                   720, 62, None, 6)
        ink(ring, "Focus", "stroke")
        ring["stroke"] = dict(weight=2, align="inside")
        link(part(part(frame, "Message from Alex"), "Jump to original"), focused)
        link(focused, frame, "Escape")
        link(next(i for i in walk(focused) if i["name"] == "Message composer"), frame)

chat["flows"].append(dict(name="Read a reply", start=part(section, "Reply to Mina · sent")["id"],
                          description="Select the name or quote. Escape returns to the composer."))
plan = node(1931)
text = ("Hover or focus for Reply. More holds secondary actions. Keep failed drafts and offer Retry. "
        "Show the original author in semibold before the plain-text excerpt. Select either to focus "
        "the message. Escape returns to the composer.")
plan.update(name=text, characters=text, height=40)
save()
