"""Move the approved sections from krillion-looks-back.py to their themed pages.

Run it after krillion-looks-back.py. Frame IDs, links and flows are kept.
"""

from voice_figcraft import doc, kids, node, nodes, part, save, walk

pages = {node(i)["name"]: node(i) for i in doc["pages"]}
draft = pages["Drafts · Krillion looks back (#246)"]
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
    "Krillion looks back · #246",
    "Krillion looks back on compact screens · #246",
    "Krillion looks back · #246",
]
doc["pages"].remove(draft["id"])
del nodes[str(draft["id"])]
doc["current_page"] = pages["Chat and voice"]["id"]

plan = kids(moved[-1])[0]
crumb = part(plan, "INTERACTION PLAN     /     KRILLION LOOKS BACK     /     DRAFT")
crumb["characters"] = crumb["name"] = "INTERACTION PLAN     /     KRILLION LOOKS BACK"
answers = {
    "To decide": "Decided on 29 December 2026",
    "When does a week start? Drawn: on Monday.": "A week starts with Monday’s dive.",
    "Does every day count? Drawn: yes, and a missed day adds nothing.": "Every day counts, and a missed day adds nothing.",
    "Two posts on Sunday? Drawn: no, the week replaces the day.": "On Sunday, the week’s recap replaces the daily one.",
    "Who sees look-alikes? Drawn: you only see your own.": "You only see your own look-alikes.",
}
for old, new in answers.items():
    text = part(plan, old)
    text["characters"] = text["name"] = new
for text in kids(plan):
    if text["name"] == "?":
        text["characters"] = text["name"] = "✓"

frames = {f["id"] for s in moved for f in kids(s)}
assert len(frames) == 10
for s in moved:
    for item in walk(s):
        for event in item.get("interactions", []):
            for action in event["actions"]:
                assert action["dest"] in frames
save()
