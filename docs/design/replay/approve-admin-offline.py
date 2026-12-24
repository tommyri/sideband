"""Move the approved sections from admin-offline.py to their themed pages.

Run it after admin-offline.py. The maintainer chose to keep the edits when a
save is interrupted, and to reload a role that changed on the server. The two
options that were not chosen move to an archive on Server administration.
Frame IDs are kept.
"""

from voice_figcraft import clone, doc, kids, link, node, nodes, save, walk

pages = {node(i)["name"]: node(i) for i in doc["pages"]}
draft = pages["Drafts · Keep administration edits (#267, #273)"]
admin = pages["Server administration"]
SIZES = {"desktop": (1440, 900), "compact": (760, 600)}
frames = {f["name"]: f for s in kids(draft) for f in kids(s)}


def place(page, section, title):
    bottom = max(n.get("transform", [0] * 6)[5] + n["height"] for n in kids(page))
    section.update(name=title, parent=page["id"], transform=[1, 0, 0, 1, 0, bottom + 180])
    page["children"].append(section["id"])


def move(frame, section, x, y):
    node(frame["parent"])["children"].remove(frame["id"])
    frame.update(parent=section["id"], transform=[1, 0, 0, 1, x, y])
    section["children"].append(frame["id"])


def walkthrough(page, title, names, size):
    """Replace the arrow keys between frames that are no longer side by side."""
    path = [frames[f"{n} · {size}"] for n in names]
    for i, f in enumerate(path):
        f["interactions"] = [
            e for e in f.get("interactions", []) if e["trigger"].get("key") not in ("ArrowLeft", "ArrowRight")
        ]
        link(f, path[i - 1], "ArrowLeft")
        link(f, path[(i + 1) % len(path)], "ArrowRight")
    page.setdefault("flows", []).append({
        "name": title + (" · compact" if size == "compact" else ""),
        "start": path[0]["id"],
        "description": size.capitalize(),
    })


# The options that were not chosen.
unused = ["Interrupted save · A · Offline", "Interrupted save · A · Back online", "Changed · Role · B · Compare"]
archives = []
for size, (w, h) in SIZES.items():
    archive = clone(draft, node(frames[f"{unused[0]} · {size}"]["parent"]), True)
    archive.update(width=48 + 3 * (w + 60) - 12, height=h + 96)
    for i, name in enumerate(unused):
        move(frames[f"{name} · {size}"], archive, 48 + i * (w + 60), 48)
    draft["children"].remove(archive["id"])
    archives.append((archive, f"Archive · Interrupted save and role changes · #267 · {size}"))

for section in kids(draft):
    size = section["name"].rsplit(" · ", 1)[1]
    if "· Cleared when offline ·" in section["name"]:
        section["name"] = section["name"].replace("Cleared when offline", "New credentials and interrupted saves")
        w, h = SIZES[size]
        for f in kids(section):
            if f["name"].startswith("Interrupted save"):
                f["transform"][5] -= h + 72
        section["height"] -= h + 72
    if "· Changed while offline ·" in section["name"]:
        section["width"] -= SIZES[size][0] + 60

for name in ("Interrupted save · B · Offline", "Interrupted save · B · Not saved", "Interrupted save · B · Saved",
             "Changed · Role · A · Reload"):
    for size in SIZES:
        f = frames.pop(f"{name} · {size}")
        f["name"] = f["name"].replace(" · B · ", " · ").replace(" · A · ", " · ")
        frames[f["name"]] = f

rule = next(t for t in walk(draft) if t.get("characters", "").startswith("Never send it again without a click."))
text = ("Never send it again without a click. Keep the edits and compare them with the server’s version after "
        "reconnecting. Then show Saved, Try again or the message that it changed.")
rule.update(name=text, characters=text)

moved = []
for section in kids(draft):
    theme, title = section["name"].removeprefix("→ ").split(" · ", 1)
    page = pages[theme]
    place(page, section, title)
    moved.append(section)
    for frame in kids(section):
        for flow in draft["flows"]:
            if flow["start"] == frame["id"] and not flow["name"].startswith(("Changed while", "Interrupted save")):
                page.setdefault("flows", []).append(flow)
for archive, title in archives:
    place(admin, archive, title)

for size in SIZES:
    walkthrough(admin, "Changed while offline",
                ["Changed · Welcome edit", "Changed · Review Welcome changes", "Changed · Role · Reload"], size)
    walkthrough(admin, "Interrupted save", ["Interrupted save · Offline", "Interrupted save · Not saved",
                                            "Interrupted save · Saved"], size)
    walkthrough(admin, "Archive · Interrupted save and role changes", unused, size)

doc["pages"].remove(draft["id"])
del nodes[str(draft["id"])]
doc["current_page"] = admin["id"]

current = {f["id"] for s in moved for f in kids(s)}
retired = {f["id"] for a, _ in archives for f in kids(a)}
assert (len(current), len(retired)) == (53, 6), (len(current), len(retired))
for group, allowed in ((moved, current), ([a for a, _ in archives], retired)):
    for section in group:
        for item in walk(section):
            for event in item.get("interactions", []):
                for action in event["actions"]:
                    assert action["dest"] in allowed, (item["name"], node(action["dest"])["name"])
save()
print("Moved", [s["name"] for s in moved], [t for _, t in archives])
