"""Promote the reviewed idle-sharing.py page, then pass --built to keep its key scene."""

import sys

from voice_figcraft import doc, kids, node, nodes, part, save, walk

chat, plan = node(1), node(1849)
scene_name = "Share details · #197, #198"
rule_name = "Idle sharing · #197, #198"


def promote(group, target, name):
    bottom = max(item["transform"][5] + item["height"] for item in kids(target))
    group.update(parent=target["id"], name=name)
    group["transform"][-2:] = [0, bottom + 160]
    target["children"].append(group["id"])


if sys.argv[1:] == ["--built"]:
    scenes = part(chat, scene_name)
    idle, measuring, live = kids(scenes)
    for item in walk(idle):
        item.pop("interactions", None)
    for frame in (measuring, live):
        for item in list(walk(frame)):
            del nodes[str(item["id"])]
    scenes.update(width=1536, children=[idle["id"]])
    flow = next(f for f in chat["flows"] if f["start"] == idle["id"])
    flow.update(name=idle["name"], description="Chat and voice · " + scene_name)
    card = kids(part(plan, rule_name))[0]
    title, body = kids(card)[-2:]
    title.update(name="Desktop and compact", characters="Desktop and compact")
    text = "Use the same wording at both widths. Update automatically without moving focus. Escape closes Share details and returns focus to the LIVE button."
    body.update(name=text, characters=text)
else:
    assert not sys.argv[1:]
    draft = node(doc["pages"][-1])
    assert draft["name"] == "Drafts · Idle sharing (#197, #198)"
    assert not any(item["name"] == scene_name for item in kids(chat))
    scenes, rules = kids(draft)
    promote(scenes, chat, scene_name)
    promote(rules, plan, rule_name)
    chat["flows"].extend(draft["flows"])
    plan["flows"].append({
        "name": "When nobody is watching",
        "start": kids(rules)[0]["id"],
        "description": "Interaction plan · " + rule_name,
    })
    doc["pages"].pop()
    del nodes[str(draft["id"])]
    doc["current_page"] = chat["id"]
save()
