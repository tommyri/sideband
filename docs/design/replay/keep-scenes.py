"""Keep the design system, the rules and a selection of scenes in the workspace.

Run: python3 -B docs/design/replay/keep-scenes.py

Every scenario stays in Git history: open the workspace file at commit b3b8308.
SCENES names what stays, by page and area ("*" is a whole section). Everything
else goes, with the links to it. Kept frames keep their IDs, names and sections, and move closer together.
"""

from voice_figcraft import doc, kids, node, nodes, save, walk

ALL = None  # Approved and not built yet, so every scenario stays.
D, C = " · desktop", " · compact"

SCENES = {
    "Chat and voice": {
        "Workspace": {
            667741: ["Together · Night Shift" + D, "Together · Night Shift" + C, "Together · Published introduction" + D],
            667746: ["Read general" + D, "Read general" + C, "Mina on Night Shift" + D, "Search for ridge" + D, "Search for ridge" + C],
            880712: ["New messages" + D],
            64100: ["Chat · Compact"],
            880717: ["*"],
        },
        "Voice": {
            667742: ["Read Green Room" + D, "Switch from Green Room" + D, "Voice activation" + D, "Voice activation" + C, "Joined silently" + D, "Set up later" + D],
            880705: ["People in voice" + D, "People in voice" + C, "Chat icon on hover" + D],
            667743: ["Room chat open" + D],
            667744: ["Network lost" + D, "Manual rejoin" + D],
            667745: ["Long room · Reply · 125%"],
            736424: ["First room · Joining" + D],
            738904: ["After · Could not join" + D],
            747281: ["Message · Unmute refused" + D],
            525458: ["Update · Rejoin offer" + D],
            240888: ["People · Larger group" + D],
            306978: ["Participant · Hover" + D],
        },
        "Screen sharing": {
            260312: ["Broadcast · Live" + D, "Broadcast · Local preview" + D, "Broadcast · Paused" + D],
            359203: ["Quality ready" + D, "Choose quality" + D],
            270883: ["Watch · Room chat" + D, "Watch · Three shares" + D, "Watch · Focus and chat" + D],
            280158: ["Cinema · Mina" + D],
            461529: ["Room · Sound at 50%" + D],
            473587: ["Mini player · Playing" + D],
            483560: ["Fullscreen · Playing" + D],
            485581: ["Pop out · Playing" + D],
            458350: ["Connecting" + D],
        },
        "Channels and people": {
            290040: ["Channels · Mixed order" + D, "Channels · Server menu" + D, "Channels · Create in Game night" + D],
            494355: ["Arrange · Into Shared" + D],
            302214: ["Settings access · Context menu" + D],
            12342: ["Room creator · Settings"],
            12970: ["Private room · Access"],
            246545: ["Members · In voice" + D, "Members · Actions" + D],
            249951: ["Search · Filters" + D],
            793100: ["Picture · Member card" + D, "Picture · Larger" + D],
            486797: ["Inbox · Recent" + D, "Inbox · Raid crew" + D],
            710762: ["Message yourself · New message" + D, "Message yourself · Notes" + D],
            712081: ["Message yourself · New message" + C],
            582159: ["List · Switch · Home"],
        },
        "Messages": {
            83908: ["Inline emoji · Edit" + D],
            734825: ["Suggestions · One letter · dark"],
            31655: ["Emoji picker · from the composer" + D],
            29631: ["Add emoji · crop kept square"],
            34100: ["Reactions · counters and hover" + D, "Who reacted · more than 10 names" + D],
            505769: ["GIF · Search results" + D, "GIF · Added to draft" + D],
            77588: ["Attachments · Gallery", "Attachments · Video"],
            83914: ["Draft · Timed out" + D],
            83911: ["Time out · Choose duration"],
        },
        "Links": {
            650190: ["The meeting point" + D, "A busy conversation" + D],
            655210: ["Bluesky photos" + D, "Wikipedia and GitHub" + D],
            663537: ["Before sending" + D, "Image unavailable" + D],
            834384: ["Author, date and site icon" + D],
            847550: ["Albums, songs and mixes" + D, "Copy link · Pointer over card" + D],
            855698: ["Albums, songs and mixes" + D + " · light"],
            866597: ["Apple Maps place" + D],
            872378: ["One game" + D, "One game" + C],
            826168: ["Viewer · Several images · 1 of 3" + D],
        },
        "Cards and apps": {
            703175: ["Picture on top" + D],
            705376: ["Previews off" + D],
            708978: ["Poster" + D],
            720996: ["Ten episodes, one card" + D, "Following" + D],
            726287: ["Follow below plain text" + D],
            803314: ["Beside chat" + D, "Cards in chat" + D, "A room of its own" + D],
            796457: ["Took too long" + D, "A card in chat stopped" + D],
            836539: ["Answers sealed" + D, "Type it in" + D],
            686402: ["Noon · The catch" + D],
            689088: ["Noon · Depth view" + C],
            816062: ALL,
            842986: ALL,
            846554: ALL,
        },
    },
    "Join a server": {
        "Server home": {
            582157: ["List · Home", "Cards · Home"],
            582160: ["List · Manage · Home"],
            582164: ["List · Small window"],
            582165: ["Cards · First launch"],
            582163: ["List · On startup"],
        },
        "Invitations": {
            219708: ["Browser · Invitation" + D],
            289181: ["Invitation · Paste" + D, "Invitation · Verified domain" + D],
            667749: ["Choose profile" + D],
            204204: ["Profile · Choose names" + D],
            358462: ["Joining · Server password" + D],
            203511: ["Address · Trust" + D],
            203512: ["Stopped · Identity changed" + D],
            221043: ["Connection · Address lookup" + D],
        },
        "Your stats": {
            757936: ["Your stats · Month" + D],
            763380: ["Your stats · Month" + C],
            768477: ["Review · Cover" + D, "Review · Your people" + D],
            774465: ["Review · Cover" + C],
            778702: ["Year · Cover" + D, "Year · Your days" + D, "Year · Picture with names" + D],
        },
    },
    "Settings": {
        "Settings": {
            667747: ["Notifications · Edited" + D, "Notifications · Edited" + C, "Keep or discard" + D],
            62178: ["Display · Dark"],
            515613: ["Privacy · Show link previews on" + D],
            752536: ["Stats · On" + D],
            725666: ["Topics you follow" + D],
            525457: ["Update · Ready in voice" + D],
            578538: ["History · All releases" + D],
            871898: ["Closing · Tray" + D],
            719330: ["Reset · Audio and shortcuts" + D],
        },
        "Audio": {
            373338: ["Audio setup" + D, "Audio setup · 125%", "Advanced audio" + D],
            381048: ["Capture key" + D],
            556458: ["Mic level · Transmitting" + D],
            205740: ["Headset · Mic active" + D],
        },
        "Profiles": {
            398675: ["Profiles · Both accounts" + D, "Check the words" + D, "Manage Alex" + D],
            413349: ["Remove Alex" + D],
            428500: ["Two sync servers" + D],
            441316: ["Edit Alex" + D],
            17237: ["Keep your recovery words · wide"],
        },
        "Support": {
            690250: ["Range · Everything" + D, "Range · Review · Everything" + D],
            691486: ["*"],
        },
    },
    "Server administration": {
        "Community": {
            667748: ["Community settings" + D, "Edit Welcome" + D, "Review before publishing" + D, "Administration sections" + C],
            352722: ["Registration · Choose mode" + D],
            330104: ["Invite a friend" + D],
        },
        "Access and channels": {
            531073: ["Access · Owen" + D, "Access · Check access" + D],
            534030: ["Access · Mod permissions" + D],
            535426: ["Access · Staff chat" + D],
            310972: ["Organize · Manage channels" + D, "Organize · Drop into Weekend" + D],
        },
        "Content": {
            36391: ["Emoji · Manage emoji · wide"],
            81084: ["Storage · Overview", "Files · Largest"],
            81086: ["Retention · Forever"],
        },
        "Apps and webhooks": {
            708137: ["Preview · Ready" + D],
            726158: ["*"],
            862608: ["Before installing" + D, "The list on an ordinary day" + D, "Krillion’s settings" + D],
        },
        "Offline": {
            712621: ["Offline · Role edit" + D],
            714116: ["Changed · Review Welcome changes" + D],
        },
    },
    "Profiles, sync and recovery": {
        "Recovery": {
            8822: ["Relay outage · one copy delivered"],
            629226: ["Keep the recovery words", "Enter recovery words"],
        },
    },
    "Device pairing": {
        "Pairing": {
            629223: ["01 · First launch", "05 · Share a private link", "06 · Compare the three words"],
            8818: ALL,
        },
    },
}

GAP, WIDE = 160, 8000
titles = {node(i)["name"]: node(i) for i in doc["pages"]}
assert "Walkthrough index" in titles, "Already reduced"
chat, plans, index = titles["Chat and voice"], titles["Interaction plan"], titles["Walkthrough index"]


def shelve(items, y):
    """Put sections in rows, left to right. Returns the first free line below them."""
    x, tall = 0, 0
    for it in items:
        if x and x + it["width"] > WIDE:
            x, y, tall = 0, y + tall + GAP, 0
        it["transform"] = [1, 0, 0, 1, x, y]
        x, tall = x + it["width"] + GAP, max(tall, it["height"])
    return y + tall + GAP


for name, areas in SCENES.items():
    page, y, kept = titles[name], 0, []
    sections = {s["id"]: s for s in kids(page)}
    for area in areas.values():
        row = []
        for sid, wanted in area.items():
            s = sections[sid]
            if wanted is not ALL and wanted != ["*"]:
                frames = [next(f for f in kids(s) if f["name"] == title) for title in wanted]
                x = 48
                for f in frames:
                    f["transform"] = [1, 0, 0, 1, x, 48]
                    x += f["width"] + 48
                s.update(children=[f["id"] for f in frames], width=x, height=96 + max(f["height"] for f in frames))
            row.append(s)
        y = shelve(row, y) + GAP
        kept += row
    page["children"] = [s["id"] for s in kept]

# The rules stay. Rules for designs that were replaced long ago go.
plans["children"] = [s["id"] for s in kids(plans) if not s["name"].startswith("Archive")]

# Two answered questions move from the walkthrough index to the rules.
decisions = next(s for s in kids(index) if s["name"] == "Design decisions")
bottom = max(s["transform"][5] + s["height"] for s in kids(plans))
decisions.update(parent=plans["id"], transform=[1, 0, 0, 1, 0, bottom + GAP])
plans["children"].append(decisions["id"])
for board in kids(decisions):
    # Below the decision itself, the boards only point at drawings that are gone.
    words = next(t for t in kids(board) if t.get("characters") in ("Approved drawing", "Inspect the drawings"))
    line = words["transform"][5]
    board["children"] = [t["id"] for t in kids(board) if t["transform"][5] < line]
    board["height"] = line - 8
    for t in walk(board):
        if t.get("characters") == "The grouped version is retained on the review page for comparison.":
            t["characters"] = t["name"] = "The grouped version stays in Git history."
for comment in doc["comments"]:
    issue = comment["text"].split(" ")[0]
    board = next(f for f in kids(decisions) if issue in f["name"])
    comment.update(page=plans["id"], anchor=board["id"], x=0, y=0)
doc["pages"].remove(index["id"])

alive = {it["id"] for i in doc["pages"] for it in walk(node(i))}


def leads(it):
    return [a["dest"] for i in it.get("interactions") or [] for a in i["actions"] if "dest" in a]


# A button on a board of rules does nothing without the scene it opened.
for it in list(walk(plans)):
    if leads(it) and it["type"] != "section" and it["width"] <= 440 and not set(leads(it)) & alive:
        node(it["parent"])["children"].remove(it["id"])
alive = {it["id"] for i in doc["pages"] for it in walk(node(i))}
for key in [k for k in nodes if int(k) not in alive]:
    del nodes[key]
for it in nodes.values():
    if it.get("interactions"):
        it["interactions"] = [i for i in it["interactions"] if all(a.get("dest", it["id"]) in alive for a in i["actions"])]
for i in doc["pages"]:
    page = node(i)
    if page.get("flows"):
        page["flows"] = [
            f
            for f in page["flows"]
            if f["start"] in alive and any(set(leads(it)) - {f["start"]} for it in walk(node(f["start"])))
        ]
doc["current_page"] = chat["id"]

lost = {it["name"] for it in nodes.values() if it["type"] == "instance" and it["component"] not in alive}
assert not lost, lost
print(len(nodes), "layers,", sum(len(kids(s)) for n in SCENES for s in kids(titles[n])), "scenes")
save()
