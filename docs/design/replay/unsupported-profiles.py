"""Replay the T-143 draft on the single workspace, then use --approved after review."""
from copy import deepcopy
from io import BytesIO
import json
from pathlib import Path
import sys
import zipfile

workspace = Path("docs/design/Sideband workspace.figcraft")
with zipfile.ZipFile(workspace) as archive:
    files = [(info, archive.read(info)) for info in archive.infolist()]
doc = json.loads(next(raw for info, raw in files if info.filename == "document.json"))
nodes = doc["nodes"]
title = "Drafts · Unsupported profiles (#143)"
approved = sys.argv[1:] == ["--approved"]
assert approved or len(sys.argv) == 1
assert nodes["28235"]["name"] == "Profile-first · profile can’t be opened"
assert nodes["28353"]["name"] == "Profile-first join"
assert not any(n["name"] == "Unsupported profiles · #143" for n in nodes.values())
guidance = ("Offer Try again for temporary access errors. If this platform cannot store profiles, "
            "show supported systems and Close. Escape also returns to the opener. "
            "If a server lacks profile sign-in, ask its host to update it.")
copy = {
    28253: "Profiles aren’t supported here",
    28254: "Use Sideband on macOS, Windows or Linux with a Secret Service keyring to open your profile.",
    28256: "Close",
    28363: guidance,
}


def clone(source, parent=None, *, skip=()):
    node = deepcopy(nodes[str(source)])
    key = doc["next_id"]
    doc["next_id"] += 1
    nodes[str(key)] = node
    node["id"] = key
    if parent:
        node["parent"] = parent["id"]
        parent["children"].append(key)
    if source in copy:
        node["characters"] = node["name"] = copy[source]
    if source == 28255:
        node["name"] = "Close"
    for field in ["interactions", "reactions"]:
        node.pop(field, None)
    children = node.get("children", [])
    if children:
        node["children"] = []
        for child in children:
            if child not in skip:
                clone(child, node)
    return node


def remove(key):
    for child in nodes.pop(str(key)).get("children", []):
        remove(child)


def wire_exit(frame, saved):
    assert nodes["14076"]["name"] == "Saved server · no default"
    action = {"type": "navigate", "dest": 14076} if saved else {"type": "back"}
    interaction = {"actions": [action], "transition": {"type": "instant"},
                   "duration_ms": 300, "easing": "easeOut"}
    frame["interactions"] = [dict(interaction, trigger={"type": "keyPress", "key": "Escape"})]
    header = nodes[str(frame["children"][0])]
    for container in (header, frame):
        button, = (nodes[str(key)] for key in container["children"]
                   if nodes[str(key)]["name"] == "Close")
        button["interactions"] = [dict(interaction, trigger={"type": "onClick"})]


for key in doc["pages"][:]:
    if nodes[str(key)]["name"] == title:
        doc["pages"].remove(key)
        remove(key)

if approved:
    page = nodes["1964"]
    nodes["28363"].update(name=guidance, characters=guidance)
else:
    page = clone(1849, skip=nodes["1849"]["children"])
    page.update(name=title, flows=[])
    doc["pages"].append(page["id"])
    plan = clone(28192, page, skip=nodes["28192"]["children"])
    plan.update(name="→ Interaction plan · Join a server · #143", width=920, height=610)
    plan["transform"][4:] = [0, 810]
    board = clone(28353, plan)
    board["transform"][4:] = [40, 40]

states = clone(28367, page, skip=nodes["28367"]["children"])
states.update(name=("Unsupported profiles · #143" if approved else
                    "→ Join a server · Unsupported profiles · #143"), width=1640, height=680)
states["transform"][4:] = [-40, -4080] if approved else [0, 0]
for index, label in enumerate(["First launch", "Saved server"]):
    frame = clone(28235, states, skip=() if index else (28248, 28250, 28251, 28252))
    frame["name"] = "Unsupported profiles · " + label
    frame["transform"][4:] = [40 + index * 800, 40]
    if not index:
        for child in frame["children"][1:]:
            nodes[str(child)]["transform"][5] -= 60
    if approved:
        wire_exit(frame, index)
    page["flows"].append({"name": frame["name"], "start": frame["id"],
                          "description": "Close or press Escape to return. No retry on this platform."})

doc["current_page"] = 1964 if approved else page["id"]
output = BytesIO()
with zipfile.ZipFile(output, "w") as archive:
    for info, raw in files:
        if info.filename == "document.json":
            raw = json.dumps(doc, ensure_ascii=False, separators=(",", ":")).encode()
        archive.writestr(info, raw)
workspace.write_bytes(output.getvalue())
