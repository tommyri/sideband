"""Move the approved sections from closing-the-window.py to their themed pages.

Run it after closing-the-window.py. Frame IDs, links and flows are kept. The four
Startup frames of the everyday walkthrough (#169) get the same new group.
"""

from copy import deepcopy

from voice_figcraft import clone, doc, kids, link, node, nodes, part, save

pages = {node(i)["name"]: node(i) for i in doc["pages"]}
draft = pages["Drafts · Closing the window"]
moved = []
for section in kids(draft):
    theme, title = section["name"].removeprefix("→ ").split(" · ", 1)
    page = pages[theme]
    bottom = max(n.get("transform", [0] * 6)[5] + n["height"] for n in kids(page))
    section.update(name=title, parent=page["id"], transform=[1, 0, 0, 1, 0, bottom + 180])
    page["children"].append(section["id"])
    moved.append(section)
    ids = {frame["id"] for frame in kids(section)}
    page.setdefault("flows", []).extend(f for f in draft["flows"] if f["start"] in ids)
assert [s["name"] for s in moved] == [
    "Closing the window · desktop",
    "Closing the window · compact",
    "Closing the window",
]
doc["pages"].remove(draft["id"])
del nodes[str(draft["id"])]
doc["current_page"] = pages["Chat and voice"]["id"]

plan = kids(moved[-1])[0]
crumb = part(plan, "INTERACTION PLAN     /     CLOSING THE WINDOW     /     DRAFT")
crumb["characters"] = crumb["name"] = "INTERACTION PLAN     /     CLOSING THE WINDOW"


def content(frame):
    return part(part(frame, "Personal settings"), "Preferences")


GROUP = (
    "Changes apply on the next launch, on this device only.",
    "When you close the window",
    "Keep running in the tray",
    "Quit Sideband",
)
walkthrough = {
    "Startup · Home · desktop": 684077,
    "Startup · Home · compact": 684126,
    "Startup · Night Shift · desktop": 684175,
    "Startup · Night Shift · compact": 684224,
}
for (name, key), section in zip(walkthrough.items(), moved[:2] * 2, strict=True):
    frame = node(key)
    assert frame["name"] == name
    new = kids(section)
    leave = next(f for f in new if f["name"].startswith("Closing · Quit"))
    window = part(frame, "Personal settings")
    for title in (kids(part(window, "Startup"))[0], part(content(frame), "Startup")):
        title["characters"] = title["name"] = "Startup and closing"
    for words in GROUP:
        clone(content(frame), part(content(new[0]), words))
    link(part(content(frame), GROUP[2]), frame)
    link(part(content(frame), GROUP[3]), leave)

# Close and Escape lead where they do in the walkthrough.
for section, key in zip(moved[:2], (684077, 684126), strict=True):
    source = node(key)
    close = part(part(source, "Personal settings"), "Close")["interactions"]
    escape = [i for i in source["interactions"] if i["trigger"].get("key") == "Escape"]
    assert close and escape
    for frame in kids(section):
        part(part(frame, "Personal settings"), "Close")["interactions"] = deepcopy(close)
        frame.setdefault("interactions", []).extend(deepcopy(escape))
save()
print("Moved", [s["name"] for s in moved])
