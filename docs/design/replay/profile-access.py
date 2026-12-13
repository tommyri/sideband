"""Replay T-133 and T-135 from the repository root. Pass --approved to apply the 13 Dec decision."""
from copy import deepcopy
from io import BytesIO
import json
from pathlib import Path
import sys
import zipfile

workspace = Path("docs/design/Sideband workspace.figcraft")
with zipfile.ZipFile(workspace) as archive:
    files = [(i, archive.read(i)) for i in archive.infolist()]
doc = json.loads(next(data for info, data in files if info.filename == "document.json"))
nodes = doc["nodes"]
title = "Drafts · Profile access (#133, #135)"
approved = sys.argv[1:] == ["--approved"]
assert approved or len(sys.argv) == 1
assert not any(nodes[str(i)]["name"] == "Profile access · #133" for i in nodes)
assert nodes["28235"]["name"] == "Profile-first · profile can’t be opened"
assert nodes["2993"]["name"] == "New member entry and recovery"
assert nodes["15118"]["name"].startswith("Per-server profile choice")

instructions = {
    3006: "Review new or changed fingerprints before sign-in. Compare all 32 bytes with the host. On a change, show both fingerprints. Trust resumes the selected profile or returns to profile choice.",
    3009: "Show the Sideband profile and server username. Ask for an invitation only when required and flag invalid characters while typing. If the server lacks profile sign-in, explain why joining is unavailable.",
    3015: "Connect as the remembered username or use a saved session. On success, open an accessible conversation. Closing sign-in returns to the saved server. Back in Add server preserves the address and ports.",
    15129: "Keep the remembered choice after a refusal or outage. For a locked or missing key, explain how to recover. Retry only on request. Never create a profile on a read error.",
}
errors = {
    "No Secret Service": "Start a Secret Service provider such as GNOME Keyring, then try again.",
    "Locked keyring": "Unlock your system keyring, then try again.",
    "Missing key": "Your profile key is missing. Check that you’re using the right system keyring, then try again.",
    "Cancelled request": "Access to your profile was cancelled. Try again when you’re ready.",
}


def clone(source, parent, edits, deep=True):
    node = deepcopy(nodes[str(source)])
    key = doc["next_id"]
    doc["next_id"] += 1
    nodes[str(key)] = node
    node["id"] = key
    if parent:
        node["parent"] = parent["id"]
        parent["children"].append(key)
    if source in edits:
        node["characters"] = node["name"] = edits[source]
    if source == 28255:
        node["name"] = "Try again"
    for field in ["interactions", "reactions"]:
        node.pop(field, None)
    children = node.get("children", [])
    if children:
        node["children"] = []
        if deep:
            for child in children:
                clone(child, node, edits)
    return node


def remove_draft(i):
    for child in nodes.pop(str(i)).get("children", []):
        remove_draft(child)


if approved:
    for key in doc["pages"][:]:
        if nodes[str(key)]["name"] == title:
            doc["pages"].remove(key)
            remove_draft(key)
    # Update the original text in place to keep the two reviewed frames and their links.
    for key, value in instructions.items():
        nodes[str(key)].update(name=value, characters=value)
    page = nodes["1964"]
else:
    assert not any(nodes[str(i)]["name"] == title for i in doc["pages"])
    page = clone(1849, None, {}, False)
    page["name"] = title
    doc["pages"].append(page["id"])
    guide = clone(28192, page, {}, False)
    guide.update(name="→ Interaction plan · Join a server · #135", width=2060)
    guide["transform"][4:] = [0, 0]
    for frame in [2993, 15118]:
        clone(frame, guide, instructions)

states = clone(28367, page, {}, False)
states.update(name="→ Join a server · Profile access · #133", width=1640, height=1360)
states["transform"][4:] = [-40, -3240] if approved else [2180, 0]
if approved:
    states["name"] = "Profile access · #133"
for index, (label, message) in enumerate(errors.items()):
    frame = clone(28235, states, {28254: message, 28256: "Try again"})
    frame["name"] = label
    frame["transform"][4:] = [40 + (index % 2) * 800, 40 + (index // 2) * 680]
    if approved:
        button = nodes[str(frame["children"][-1])]
        assert button["name"] == "Try again"
        button["interactions"] = deepcopy(nodes["28292"]["interactions"])
        button["interactions"][0]["actions"][0]["dest"] = 28259
        page["flows"].append({"name": "Profile access · " + label, "start": frame["id"],
                              "description": "Try again after restoring keyring access."})

doc["current_page"] = 1 if approved else page["id"]
output = BytesIO()
with zipfile.ZipFile(output, "w") as archive:
    for info, data in files:
        if info.filename == "document.json":
            data = json.dumps(doc, ensure_ascii=False, separators=(",", ":")).encode()
        archive.writestr(info, data)
workspace.write_bytes(output.getvalue())
