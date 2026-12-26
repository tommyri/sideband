"""Shared drawing tools for the Audio settings replays."""

import json
import re
import zipfile
from copy import deepcopy
from hashlib import sha256
from io import BytesIO
from pathlib import Path

FILE = Path(__file__).resolve().parents[1] / "Sideband workspace.figcraft"
digest = sha256(FILE.read_bytes()).digest()
with zipfile.ZipFile(FILE) as z:
    entries = [(e, z.read(e)) for e in z.infolist()]
doc = json.loads(next(data for e, data in entries if e.filename == "document.json"))
nodes = doc["nodes"]
colors = {
    v["name"]: (v["id"], next(iter(v["values"].values()))["value"])
    for v in doc["variables"]["variables"]
    if v["collection"] == "VariableCollectionId:1" and v["resolvedType"] == "color"
}


def node(key):
    return nodes[str(key)]


def kids(it):
    return [node(k) for k in it.get("children", [])]


def walk(it):
    yield it
    for child in kids(it):
        yield from walk(child)


def add(parent, item, x, y):
    k = doc["next_id"]
    doc["next_id"] += 1
    item.update(id=k, transform=[1, 0, 0, 1, x, y])
    if parent:
        item.update(parent=parent["id"])
        parent["children"].append(k)
    nodes[str(k)] = item
    return item


def clone(parent, src, empty=False):
    item = deepcopy(src)
    for key in ("interactions", "reactions", "flows"):
        item.pop(key, None)
    add(parent, item, 0, 0)
    if "transform" in src:
        item["transform"] = src["transform"][:]
    if "children" in item:
        item["children"] = []
        if not empty:
            for child in kids(src):
                clone(item, child)
    return item


def ink(it, color, attr="fill"):
    ref, value = colors[color]
    it.setdefault("bound", {})[attr] = ref
    it[attr + "s"] = [
        {
            "type": "solid",
            "color": value,
            "opacity": 1,
            "visible": True,
            "blend": "normal",
        }
    ]
    return it


def box(parent, name, x, y, w, h, color, r=0):
    it = add(
        parent,
        {
            "name": name,
            "type": "frame",
            "children": [],
            "width": w,
            "height": h,
            "clip": True,
            "corners": {"radii": [r] * 4, "smoothing": 0},
        },
        x,
        y,
    )
    return ink(it, color) if color else it


def label(
    parent, title, x, y, width, style=6, color="Secondary", lines=1, align="left"
):
    font = deepcopy(doc["styles"][style - 1]["style"])
    font["style_id"] = f"S:{style}"
    return ink(
        add(
            parent,
            {
                "type": "text",
                "name": title,
                "characters": title,
                "width": width,
                "height": font["line_height"]["value"] * lines,
                "style": font,
                "styles": {"text": font["style_id"]},
                "auto_resize": "height",
                "align_h": align,
            },
            x,
            y,
        ),
        color,
    )


def link(source, dest, key=None):
    trigger = {"type": "keyPress", "key": key} if key else {"type": "onClick"}
    source.setdefault("interactions", []).append(
        {
            "trigger": trigger,
            "actions": [{"type": "navigate", "dest": dest["id"]}],
            "transition": {"type": "instant"},
            "duration_ms": 300,
            "easing": "easeOut",
        }
    )


def part(parent, name):
    return next(c for c in kids(parent) if c["name"] == name)


def caption(item, title, color):
    item.update(name=title, characters=title)
    ink(item, color)


def new_page(title):
    # Rebuild only our own uncommented draft. Never disturb other concurrent work.
    for root in doc["pages"][:]:
        if node(root)["name"] == title:
            # Whole numbers, so that an ID never matches the end of a timestamp.
            comments = set(re.findall(r"\d+", json.dumps(doc.get("comments", []))))
            ids = [it["id"] for it in walk(node(root))]
            assert not any(str(i) in comments for i in ids), "Preserve review threads"
            doc["pages"].remove(root)
            for i in ids:
                del nodes[str(i)]
            if max(map(int, nodes)) < root:
                doc["next_id"] = root

    page = clone(None, node(1964), True)
    page.update(name=title, flows=[])
    doc["pages"].append(page["id"])
    doc["current_page"] = page["id"]
    return page


def save():
    result = BytesIO()
    with zipfile.ZipFile(result, "w") as archive:
        for entry, data in entries:
            if entry.filename == "document.json":
                data = json.dumps(doc, separators=(",", ":"), ensure_ascii=False).encode()
            # The strongest level keeps the file under the repository's size limit.
            archive.writestr(entry, data, compresslevel=9)
    assert zipfile.ZipFile(result).testzip() is None
    assert sha256(FILE.read_bytes()).digest() == digest, "Workspace changed during replay"
    FILE.write_bytes(result.getvalue())
