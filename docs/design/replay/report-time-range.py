"""Draft how far back a problem report goes. Run with python3 -B.

The app now keeps 12 hours of diagnostics on the computer, so a report made
after a problem can still show it. The draft adds one row of choices to the
approved report, and says in Diagnostics what is kept. (#288)
"""

from voice_figcraft import clone, kids, label, link, new_page, node, part, save

page = new_page("Drafts · Report time range (#288)")
NOTE = "The sound was gone when I came back after an hour away."
FAILED = "19:32   Audio output failed: device not available"
BACK = "19:33   Microphone open; audio output open"
# Name, first minute covered and what the copied text lists.
RANGES = [
    ("15 minutes", "19:59", []),
    ("1 hour", "19:14", [FAILED, BACK]),
    ("6 hours", "14:14", [FAILED, BACK]),
    ("Everything", "08:14", ["11:20   Connection interrupted", "11:21   Connection restored", FAILED, BACK]),
]
DETAIL = "Includes connection, voice and events. Screen sharing covers the last minute."
NOW = 1798053240000  # 23 December 2026, 20:14 in Oslo
frames = {}


def section(title, x, y, w, h):
    group = clone(page, node(223405), True)
    group.update(name=title, width=w, height=h, transform=[1, 0, 0, 1, x, y])
    return group


def words(item, text):
    """Change a label, and the name its button shows in the layer list."""
    item.update(name=text, characters=text)
    return item


def text(parent, old, new):
    return words(next(c for c in kids(parent) if c.get("characters") == old), new)


def move(item, y):
    item["transform"][5] = y


def screen(group, source, name, x, y):
    f = clone(group, node(source))
    f.update(name=name, transform=[1, 0, 0, 1, x, y])
    frames[name] = f
    return f


def ranges(f, chosen, y):
    label(f, "How far back", 24, y + 9, 120, color="Ink")
    for i, (name, *_) in enumerate(RANGES):
        item = clone(f, node(62276 if name == chosen else 62274))
        item.update(name=name + " · selected" * (name == chosen), width=132)
        item["transform"][4:] = [150 + i * 140, y]
        words(kids(item)[0], name)["width"] = 132
        if name == chosen:
            kids(item)[1]["transform"][4] = 54


def start(group, name, source, wide, chosen, coverage, x, y):
    """The first screen. Compact moves the note down to make room."""
    f = screen(group, source, name, x, y)
    lead = kids(f)[6]
    words(lead, coverage)
    words(kids(f)[7], DETAIL)
    ranges(f, chosen, 232)
    if not wide:
        move(part(f, "What happened?"), 292)
        move(part(f, "Optional"), 296)
        note = part(f, "Note")
        move(note, 326)
        note["height"] = 84
        move(kids(note)[1], 54)
        move(part(f, "Include my note when copying or saving"), 416)
        move(next(c for c in kids(f) if c["name"].startswith("Check your words")), 452)
    return f


def review(group, name, source, first, events, x, y):
    f = screen(group, source, name, x, y)
    # The tab comes first and has the same name.
    sample = [c for c in kids(f) if c["name"] == "Text to copy"][1]
    details, body = kids(sample)[1:3]
    words(details, "23 Dec 2026, 20:14 CET    ·    0.1.4-alpha.8    ·    469fc4f    ·    Windows x64")
    lines = [f"Covers {first} to 20:14. " + ("Latest problems:" if events else "No problems recorded.")]
    lines += events + ["Now: round trip 24 ms. Voice encoder 64 kbps. Speaker buffer 40 ms."]
    words(body, "\n".join(lines))
    body["height"] = 24 * len(lines)
    return f


def files(group, name, source, first, x, y):
    f = screen(group, source, name, x, y)
    box_ = part(f, "Files in this ZIP")
    text(box_, "Build, time and measurements from the last minute.", "Build, time and details from the last minute.")
    text(box_, "Redacted events from the same snapshot.", f"Events and readings from {first} to 20:14.")
    return f


def log(group, name, source, first, events, x, y):
    f = screen(group, source, name, x, y)
    words(kids(f)[6], f"Events and readings from {first} to 20:14. No names, addresses or messages.")
    view = part(f, "File preview")
    pattern = kids(view)[0]
    shown = [("event", e.split("   ")[1]) for e in events[-2:]]
    hour, minute = map(int, first.split(":"))

    def reading(at):
        return [f'{{"kind":"reading","atMs":{at},"connection":"Connected","link":{{"rttMs":24.1, …}},',
                '     "voice":{"outputRateHz":48000,"underruns":0, …}}']

    # 20:14 is the moment of the report.
    lines = reading(NOW - ((20 - hour) * 60 + 14 - minute) * 60_000)
    for i, (kind, message) in enumerate(shown):
        lines.append(f'{{"kind":"{kind}","atMs":{1798050730000 + i * 41000},"atSeconds":{18300 + i * 41},')
        lines.append(f'     "message":"{message}"}}')
    lines += reading(NOW - 10_000)
    for old in kids(view)[1:]:
        if old["type"] == "text":
            old["visible"] = False
    for i, line in enumerate(lines):
        item = clone(view, pattern)
        words(item, line)
        item["transform"][5] = 14 + 22 * i
    pattern["visible"] = False
    return f


def flow(group, size, wide):
    w, h = (960, 704) if wide else (760, 600)
    src = (225398, 225473, 225499, 225701) if wide else (223458, 223533, 223559, 223761)
    for row, (name, first, events) in enumerate(reversed(RANGES)):
        y = 40 + row * (h + 60)
        cover = f"Your report covers {first} to 20:14."
        start(group, f"Range · {name} · {size}", src[0], wide, name, cover, 40, y)
        review(group, f"Range · Review · {name} · {size}", src[1], first, events, 100 + w, y)
        files(group, f"Range · ZIP contents · {name} · {size}", src[2], first, 160 + 2 * w, y)
        log(group, f"Range · diagnostics.log · {name} · {size}", src[3], first, events, 220 + 3 * w, y)
    y = 40 + 4 * (h + 60)
    noted, offline = (225448, 226375) if wide else (223508, 224435)
    f = start(group, f"Range · With note · {size}", noted, wide, "Everything",
              "Your report covers 08:14 to 20:14.", 40, y)
    words(kids(part(f, "Note"))[0], NOTE)
    words(kids(part(f, "Note"))[1], f"{len(NOTE)} / 4,000")
    start(group, f"Range · Short history · {size}", src[0], wide, "Everything",
          "Your report covers 19:34 to 20:14. There is no earlier history.", 100 + w, y)
    start(group, f"Range · Offline · {size}", offline, wide, "Everything",
          "You’re offline. Your report covers 08:14 to 20:14.", 160 + 2 * w, y)


def button(f, name):
    return next(c for c in kids(f) if c["name"] == name and c["type"] in ("instance", "frame"))


def connect(size):
    def at(kind, name=None):
        return frames[f"Range · {kind}" + (f" · {name}" if name else "") + f" · {size}"]

    for name, *_ in RANGES:
        first, second, third, last = (at(name), at("Review", name), at("ZIP contents", name),
                                      at("diagnostics.log", name))
        for other, *_ in RANGES:
            if other != name:
                link(button(first, other), at(other))
        link(button(first, "Review report"), second)
        tabs = [c for c in kids(second) if c["name"] == "ZIP contents"]
        link(tabs[0], third)
        link([c for c in kids(third) if c["name"] == "Text to copy"][0], second)
        link(button(part(third, "Files in this ZIP"), "View diagnostics.log"), last)
        link(button(last, "Back to files"), third)
        for f, back in ((second, first), (third, first), (last, third)):
            link(f, back, "Escape")
        for f in (second, third):
            link(button(f, "Edit"), first)
    for kind in ("With note", "Short history", "Offline"):
        for other, *_ in RANGES[:-1]:
            link(button(at(kind), other), at(other))
        link(button(at(kind), "Review report"), at("Review", "Everything"))


desktop = section("→ Settings · Report a problem · Time range · #288 · desktop", 0, 0, 4100, 3900)
flow(desktop, "desktop", True)
connect("desktop")
compact = section("→ Settings · Report a problem · Time range · #288 · compact", 4260, 0, 3300, 3380)
flow(compact, "compact", False)
connect("compact")

storage = section("→ Settings · Diagnostics · Storage · #288", 0, 4060, 1040, 784)
f = screen(storage, 77285, "History · Storage · desktop", 40, 40)
logs = [c for c in kids(f) if c["name"] == "Logs"][1]  # after the tab
logs["height"] = 124
text(logs, "Unavailable   ·   No file logs on this device", "0.8 MiB   ·   ~/Library/Logs/com.socialspeak.desktop")
label(logs, "History", 18, 84, 178)
value = clone(logs, next(c for c in kids(logs) if c["name"].startswith("0.8 MiB")))
move(words(value, "Events and readings from the last 12 hours. Stays on this computer."), 84)
clone(logs, part(part(f, "Device data"), "Open folder"))

plan = section("→ Interaction plan · Report a problem · #288", 1200, 4060, 920, 610)
board = clone(plan, node(227317))
board.update(name="Choose how far back", transform=[1, 0, 0, 1, 40, 40])
rows = [
    ("How far back", "One radio group, starting on Everything: up to 12 hours, also from before a restart. Tab reaches the checked choice and arrows move it. The covered times change at once. The choice is not remembered."),
    ("Say what is there", "Show the times the history really covers, with the date when it began on an earlier day. A longer choice than the history gives the same report. Offline reports have the same choices. Without history, use the last minute as before."),
    ("One moment", "Freeze the full history when the report opens. A new choice only trims it, so readings never change while someone writes. Keep the note and its checkbox. Opening Report a problem again returns to the same draft."),
    ("What goes where", "The copied text lists up to four of the latest problems and recoveries. diagnostics.log has every event and reading in the period. report.json keeps the last minute in detail. Nothing is sent."),
]
labels = [c for c in kids(board) if c["type"] == "text"]
words(labels[0], "Choose how far back")
for i, (head, body) in enumerate(rows):
    words(labels[1 + 2 * i], head)
    words(labels[2 + 2 * i], body)

page["flows"] = [
    {"name": "Choose how far back", "start": frames["Range · Everything · desktop"]["id"],
     "description": "Desktop"},
    {"name": "Choose how far back · compact", "start": frames["Range · Everything · compact"]["id"],
     "description": "Compact"},
]
save()
print({name: f["id"] for name, f in frames.items()}, plan["id"], page["id"])
