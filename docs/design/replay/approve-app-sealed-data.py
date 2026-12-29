"""Move the approved sections from app-sealed-data.py to their themed pages.

Run it after app-sealed-data.py. Frame IDs, links and flows are kept.
"""

from voice_figcraft import doc, kids, node, nodes, part, save, walk

pages = {node(i)["name"]: node(i) for i in doc["pages"]}
draft = pages["Drafts · Sealed data in apps (#243)"]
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
    "Sealed data in apps · #243",
    "Sealed data in apps on compact screens · #243",
    "Sealed data in apps · #243",
]
doc["pages"].remove(draft["id"])
del nodes[str(draft["id"])]
doc["current_page"] = pages["Chat and voice"]["id"]

plan = kids(moved[-1])[0]
crumb = part(plan, "INTERACTION PLAN     /     SEALED DATA IN APPS     /     DRAFT")
crumb["characters"] = crumb["name"] = "INTERACTION PLAN     /     SEALED DATA IN APPS"
answers = {
    "To decide": "Decided on 29 December 2026",
    "Can someone fix a mistake after sharing? Drawn: yes, with a mark.": "Mistakes can be fixed after sharing, words and points, always with a mark.",
    "Who writes the line about who can see it? Drawn: always Sideband.": "Sideband always writes the line about who can see it.",
    "Who is “everyone”? Proposed: those in any of the last seven rounds.": "“Everyone” is those in any of the last seven rounds.",
    "How long do earlier days stay? Proposed: until the app is removed.": "Earlier days stay until the app is removed.",
}
for old, new in answers.items():
    text = part(plan, old)
    text["characters"] = text["name"] = new
for text in kids(plan):
    if text["name"] == "?":
        text["characters"] = text["name"] = "✓"

frames = {f["id"] for s in moved for f in kids(s)}
assert len(frames) == 16
for s in moved:
    for item in walk(s):
        for event in item.get("interactions", []):
            for action in event["actions"]:
                assert action["dest"] in frames
save()
