"""Extend the approved paused details and quality menu for minimized windows."""

from voice_figcraft import clone, doc, kids, link, new_page, node, nodes, part, save, walk

page = node(1)
title = "Quality on resume · #199, #200"
if any(it["name"] == title for it in kids(page)):
    raise SystemExit("Quality on resume is already in the workspace.")


def rename(item, name):
    item["name"] = name
    if "characters" in item:
        item["characters"] = name


def move(item, x, y):
    item["transform"][4:] = [x, y]


previous = doc["current_page"]
draft = new_page("Drafts · Quality on resume (#199, #200)")
section = clone(draft, node(370149), True)
section.update(name=title, height=5932)
move(section, 0, max(it["transform"][5] + it["height"] for it in kids(page)) + 200)

for size, minimized, details, picker, live, stopped in (
    ("desktop", 151468, 372345, 151644, 135897, 136620),
    ("compact", 163869, 372702, 163954, 137675, 138028),
):
    frames = []
    for index, state in enumerate(("Minimized details", "Minimized options",
                                   "Minimized at 720p", "Restored at 720p",
                                   "Queued options", "Restored options")):
        frame = clone(section, node(details))
        rename(frame, f"{state} · {size}")
        move(frame, frame["transform"][4], 72 + index * 972)
        window = part(frame, "Window")
        panel = part(window, "Sharing paused")
        heading, body, quality, resume, change, stop = kids(panel)
        restored = index in (3, 5)
        rename(heading, "Studio is paused" if restored else "Studio is minimized")
        if not restored:
            rename(body, "Picture and sound are paused. Restore the window to resume.")
        rename(quality, "Quality on resume")
        quality["width"] = 190
        toggle = clone(panel, node(367835))
        move(toggle, 232, 95)
        toggle["width"] = 156
        kids(toggle)[0]["width"] = 154
        for item in (toggle, kids(toggle)[0]):
            rename(item, ("1080p" if index < 2 else "720p") + " · 30 FPS   ⌄")
        if restored:
            for item in (resume, kids(resume)[0]):
                rename(item, "Resume Studio")
            link(resume, node(live))
        else:
            resume["visible"] = False
            move(change, 16, 138)
            change.update(fills=resume["fills"], bound=resume.get("bound", {}))
            for key in ("fills", "bound"):
                kids(change)[0][key] = kids(resume)[0][key]
        link(change, node(picker))
        link(stop, node(stopped))
        dock = next(it for it in walk(window) if it["name"] == (
            "Account and voice" if size == "desktop" else "Voice bar"))
        link(part(dock, "Stop sharing"), node(stopped))
        if restored:
            link(part(dock, "Resume"), node(live))
        else:
            part(dock, "Resume")["opacity"] = 0.38
        link(part(dock, "PAUSED"), node(minimized if not restored else
                                       (136261 if size == "desktop" else 137853)))
        frames.append((frame, toggle, heading))

    start, menu, queued, ready, pending_menu, ready_menu = [f for f, _, _ in frames]
    restored = node(136261 if size == "desktop" else 137853)
    link(frames[0][2], restored)
    link(frames[2][2], ready)
    for i, opened, current, low, high in (
        (0, menu, start, queued, start),
        (2, pending_menu, queued, queued, start),
        (3, ready_menu, ready, ready, restored),
    ):
        link(frames[i][1], opened)
        link(current, restored if current is ready else node(minimized), "Escape")
        link(opened, current, "Escape")
        options = clone(part(opened, "Window"), node(367841))
        move(options, 242 if size == "desktop" else 388, 351 if size == "desktop" else 113)
        lower = part(options, "720p · 30 FPS")
        higher = part(options, "1080p · 30 FPS")
        if i:
            check = part(higher, "✓")
            higher["children"].remove(check["id"])
            lower["children"].append(check["id"])
            check["parent"] = lower["id"]
        link(lower, low)
        link(higher, high)
    trigger = next(it for it in walk(node(minimized)) if it["name"] == "Share details")
    trigger["interactions"][0]["actions"][0]["dest"] = start["id"]
    page["flows"].append(dict(start=start["id"], name=f"Quality on resume · {size}",
                              description="Choose 720p, select the title to restore Studio, then Resume."))

rename(node(398556), "While minimized, choose quality for the paused window. Restore it and select Resume to apply. Never start capture on selection or restore. Keep viewers, microphone and sound consent unchanged. Discard pending quality on Stop or replacement.")
rename(node(398580), "Keep minimized windows paused and allow quality selection. Restore before Resume. Closing the window ends an automatic pause. During Pause or Change source, offer another source or Stop if the original closes.")

# Promote the approved section, retaining all older privacy and quality states.
section["parent"] = page["id"]
page["children"].append(section["id"])
doc["pages"].remove(draft["id"])
del nodes[str(draft["id"])]
doc["current_page"] = previous
save()
