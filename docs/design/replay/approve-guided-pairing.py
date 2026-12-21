"""Promote the reviewed sections after guided-pairing.py, preserving frame IDs."""
from copy import deepcopy
from voice_figcraft import clone, doc, kids, link, node, nodes, part, save, walk

pages = {node(i)["name"]: node(i) for i in doc["pages"]}
draft = pages["Drafts · Guided pairing (#47, #52, #206)"]
pairing = pages["Device pairing"]
review = {}
for section in kids(draft):
    theme, name = section["name"].removeprefix("→ ").split(" · ", 1)
    page = pages[theme]
    y = max(n.get("transform", [0]*6)[5] + n["height"] for n in kids(page)) + 180
    section.update(name=name, parent=page["id"], transform=[1, 0, 0, 1, 0, y])
    page["children"].append(section["id"])
    for frame in kids(section):
        review[frame["name"]] = frame
        for flow in draft["flows"]:
            if flow["start"] == frame["id"]:
                page.setdefault("flows", []).append(flow)
doc["pages"].remove(draft["id"])
del nodes[str(draft["id"])]
doc["current_page"] = pairing["id"]
for i in (8816, 8817, 28189):
    node(i)["name"] = "Archive · " + node(i)["name"]
pairing["flows"] = [f for f in pairing["flows"] if f["start"] != 3976]
pairing["flows"].insert(0, dict(name="Set up another computer", start=review["01 · First launch"]["id"],
                                description="Start on Windows. Use All paths for setup and recovery."))
# Retain the approved server walkthroughs and their original Add server targets.
for i in (599273, 625224):
    root = node(i)
    old = part(root, "Join a server")
    old.update(visible=False, name="Archive · Invitation first")
    card = clone(root, part(review["Welcome · 1280 × 800"], "Join a server"))
    part(card, "Join a server")["interactions"] = deepcopy(part(old, "Add server")["interactions"])
    link(part(card, "I already use Sideband"), review["02 · Find your profile"])
    link(part(card, "Restore from backup"), review["Choose a file"])
for f in review.values():
    for obj in walk(f):
        for event in obj.get("interactions", []):
            for action in event["actions"]:
                assert action["dest"] in {v["id"] for v in review.values()}
save()
