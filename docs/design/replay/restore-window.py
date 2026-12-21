"""Resume only on restoration of the original automatically minimized window.

Run after window-close.py and minimized-quality.py. Keep the deliberate pause
route for Change source → Cancel, including its queued quality and Resume.
"""
from copy import deepcopy

from voice_figcraft import clone, doc, kids, new_page, node, nodes, part, save, walk

page = node(1)
title = "Restore a shared window · #199, #200"
if any(c["name"] == title for c in kids(page)):
    raise SystemExit("Restore a shared window is already in the workspace.")


def copy_text(item, text):
    item.update(name=text, characters=text)


previous = doc["current_page"]
draft = new_page("Drafts · Restore a shared window (#199, #200)")
quality = part(page, "Quality on resume · #199, #200")
section = clone(draft, quality, True)
section.update(name=title, height=4960)
section["transform"][5] = max(c["transform"][5] + c["height"] for c in kids(page)) + 200

for size, minimized, paused, live, notice in (
    ("desktop", 151468, 136261, 135897, 151641),
    ("compact", 163869, 137853, 137675, 163951),
):
    old = [node(minimized)] + [
        part(quality, f"{name} · {size}") for name in
        ("Minimized details", "Minimized options", "Minimized at 720p", "Queued options")
    ]
    auto = [clone(section, frame) for frame in old]
    targets = {a["id"]: b["id"] for a, b in zip(old, auto, strict=True)}
    targets[paused] = targets[part(quality, f"Restored at 720p · {size}")["id"]] = live
    for i, (source, frame) in enumerate(zip(old, auto, strict=True)):
        frame["name"] = "Auto pause · " + source["name"]
        frame["transform"][4:] = [old[1]["transform"][4], 72 + i * 972]
        for src, dest in zip(walk(source), walk(frame), strict=True):
            if "interactions" in src:
                dest["interactions"] = deepcopy(src["interactions"])
                for interaction in dest["interactions"]:
                    for action in interaction["actions"]:
                        if action.get("dest") in targets:
                            action["dest"] = targets[action["dest"]]
            if src["id"] == notice:
                copy_text(dest, "Studio is minimized. Sharing resumes when you restore it.")
                copy_text(src, "Studio is minimized. Restore it, then select Resume.")
            elif src.get("characters") == "Picture and sound are paused. Restore the window to resume.":
                copy_text(dest, "Picture and sound resume when you restore this window.")
                copy_text(src, "Picture and sound are paused. Restore the window, then select Resume.")
    for index, name in enumerate(("Window · Minimized", "Quality on resume")):
        flow = next(f for f in page["flows"] if f["name"] == f"{name} · {size}")
        flow.update(start=auto[index]["id"], description=(
            "Select the notice or panel title to restore Studio and go live. "
            "Change source and Cancel keep the share paused."
        ))
    page["flows"].append(dict(start=minimized, name=f"Manual pause · Minimized · {size}",
                              description="Restore Studio. Sharing waits for Resume."))

copy_text(node(165961), "Resume automatically only after restoring the same window paused by minimizing. Pause, Change source or access loss require Resume. Closing a window ends sharing unless deliberately paused or switching.")
copy_text(node(289144), "Keep Pause and Stop one click away. Clear stale pictures on stop, switch or pause. Restore a minimized live window to resume. Manual pauses stay private. Restore alerts on stop without replaying them.")
copy_text(node(398556), "Apply the chosen quality on automatic or manual resume. Selection alone never starts capture. Keep viewers, microphone and sound consent unchanged. Discard pending quality on Stop or replacement.")
copy_text(node(398580), "Restore a window paused by minimizing to resume it automatically. Pause, Change source and failed recovery require explicit Resume. Closing ends an automatic pause. During a deliberate pause, offer a replacement or Stop.")

section["parent"] = page["id"]
page["children"].append(section["id"])
doc["pages"].remove(draft["id"])
del nodes[str(draft["id"])]
doc["current_page"] = previous
save()
