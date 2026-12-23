"""Replace the open questions on the approved Krillion board with the answers.

Run it after approve-krillion-day.py. Only text on that board changes.
"""

from voice_figcraft import doc, ink, kids, node, save

pages = {node(i)["name"]: node(i) for i in doc["pages"]}
doc["current_page"] = pages["Chat and voice"]["id"]
section = next(s for s in kids(pages["Interaction plan"]) if s["name"] == "Krillion day · #246")
board = kids(section)[0]
answers = {
    "To decide": "Decided",
    "Does a dive close when Krillion resets or at the server’s midnight?": "A dive closes when Krillion itself resets.",
    "Does the recap belong in #general, in Krillion or nowhere by default?": "Whoever installs Krillion chooses where the recap goes.",
    "Can a late dive still be added after it closes?": "A dive can’t be added after it closes.",
    "Should a group in voice be able to reveal together?": "Revealing together in voice isn’t in the first version.",
}
marks = 0
for item in kids(board):
    text = item.get("characters")
    if text in answers:
        item["characters"] = item["name"] = answers.pop(text)
    elif text == "?":
        item["characters"] = item["name"] = "✓"
        ink(item, "Mint")
        marks += 1
assert not answers and marks == 4, (answers, marks)
save()
