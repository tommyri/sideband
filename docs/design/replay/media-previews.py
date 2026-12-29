"""Draft cards for music, podcasts, channels and feeds on their own page (#223).

Run with python3 -B. Each frame is a copy of an approved scene (#204, #219). Only
the messages with links and their cards change. Creators, titles and icons are samples.
A link on a line of its own gives way to its card, which has a button to copy it.
"""

from copy import deepcopy

from display_settings import LIGHT, rgb
from voice_figcraft import (
    box,
    clone,
    colors,
    ink,
    kids,
    label,
    link,
    new_page,
    node,
    nodes,
    part,
    save,
    walk,
)

page = new_page("Drafts · Media previews (#223)")
approved = {
    f["name"]: f
    for p in map(node, [i for i in nodes if nodes[i].get("name") == "Chat and voice"])
    for s in kids(p)
    if s["name"]
    in (
        "Media and invitations · #204",
        "Posts and articles · #204",
        "Link card details · #219",
    )
    for f in kids(s)
}
arts = {
    "Harbour": node(650102),
    "Fjord": node(650147),
    "Northern lights": node(650168),
    "Blue hour": node(652072),
    "Sunset": node(290294),
}
# The plate, the round mark and the bar of each sample site icon.
icons = {
    "Bandcamp": ("2a7f95", "e8f6f8", "a7d8e2"),
    "YouTube Music": ("c93636", "ffffff", "ffc2bd"),
    "Mixcloud": ("4a3fc4", "ffffff", "b9b3ff"),
    "Tidal": ("20262c", "ffffff", "8fa3b0"),
    "Deezer": ("8b3fd1", "ffd0f0", "ffffff"),
    "Apple Podcasts": ("9a45c8", "ffffff", "e7c6f7"),
    "Twitch": ("7d55d8", "ffffff", "d3c1ff"),
    "Kick": ("2f8f2b", "d9ffd2", "ffffff"),
    "Dailymotion": ("14365c", "7cc4ff", "ffffff"),
    "video.example.org": ("d9682b", "fff0d9", "3b2a20"),
    "feeds.fjordradio.example": ("1d5a50", "9be3cd", "ffffff"),
    "visitbergen.com": ("1f6f8b", "ffd27a", "f4f7f8"),
}


def remove(item):
    node(item["parent"])["children"].remove(item["id"])
    for piece in list(walk(item)):
        del nodes[str(piece["id"])]


def say(item, words):
    item.update(name=words, characters=words)


def pigment(item, code):
    item.pop("bound", None)
    item["fills"] = [
        {"type": "solid", "visible": True, "opacity": 1, "blend": "normal", "color": rgb(code)}
    ]
    return item


def light(item):
    """Use the approved light values. Pictures keep their own colours."""
    for field, variable in list(item.get("bound", {}).items()):
        token = next((t for t in LIGHT if colors[t][0] == variable), None)
        if token and item.get(field + "s"):
            del item["bound"][field]
            item[field + "s"][0]["color"] = rgb(LIGHT[token])
    for run in item.get("runs", []):
        run["style"]["fills"][0]["color"] = rgb(LIGHT["Mint"])
    for child in kids(item):
        light(child)


def site_mark(slot, site):
    """The mark Sideband draws itself, or a sample of the site's own icon."""
    if site not in icons:
        drawn = next(n for n in nodes.values() if n.get("name") == site + " mark" and kids(n))
        for child in kids(slot):
            remove(child)
        for child in kids(drawn):
            clone(slot, child)
        slot["name"] = site + " mark"
        return
    for child in kids(slot):
        remove(child)
    slot["name"] = "Site icon"
    plate, mark, bar = icons[site]
    tile = pigment(box(slot, "Icon", 0, 0, 18, 18, "Rail", 4), plate)
    disc = clone(tile, node(43845))
    disc.update(name="Icon mark", width=8, height=8)
    disc["transform"] = [1, 0, 0, 1, 5, 3]
    pigment(disc, mark)
    pigment(box(tile, "Icon base", 3, 12.5, 12, 2.5, "Rail", 1), bar)


def small_card(card, site, title, line, picture, square):
    """An approved compact card (#204) with other words, mark and picture."""
    card["name"] = "Compact · " + site
    mark = next(k for k in kids(card) if k["name"].endswith(" mark"))
    old = next(k for k in kids(card) if k["type"] == "frame" and k is not mark)
    words = [k for k in kids(card) if k["type"] == "text"]
    remove(old)
    wide = 70 if square else 104
    art = box(card, picture, 11, 11, wide, 70, "Rail", 7)
    piece = clone(art, arts[picture])
    scale = max(wide / piece["width"], 70 / piece["height"])
    piece["transform"] = [scale, 0, 0, scale] + [
        (wide - piece["width"] * scale) / 2,
        (70 - piece["height"] * scale) / 2,
    ]
    x = wide + 25
    mark["transform"][4] = x
    site_mark(mark, site)
    for item, text, left in zip(words, (site, None, title, line), (x + 25, None, x, x), strict=True):
        if text:
            say(item, text)
            item["transform"][4] = left
            item["width"] = card["width"] - left - (43 if text is site else 10)


def chat_of(frame):
    return next(k for k in kids(part(frame, "Conversation")) if k["name"].endswith("Messages"))


def three(frame, words, links, square, cards, reply):
    for item in walk(chat_of(frame)):
        if item.get("characters") == "Saved all three. Thanks!":
            say(item, reply)
    message = part(chat_of(frame), "Message from Jules")
    _, _, text, addresses = [k for k in kids(message) if k["type"] == "text"]
    say(text, words)
    say(addresses, "   ".join(links))
    drawn = [k for k in kids(message) if k["name"].startswith("Compact · ")]
    for card, content in zip(drawn, cards, strict=True):
        small_card(card, *content, square)


def feed(frame):
    chat = chat_of(frame)
    message = part(chat, "Message from Mina")
    _, _, text, address = [k for k in kids(message) if k["type"] == "text"]
    say(text, "Follow this for what’s on.")
    say(address, "https://visitbergen.com/news.rss")
    card = next(k for k in kids(message) if k["name"].startswith("Article"))
    card["name"] = "Feed · visitbergen.com"
    remove(part(card, "Harbour"))
    source, _, title, about = [k for k in kids(card) if k["type"] == "text"]
    say(source, "visitbergen.com   ·   Feed")
    say(title, "News from the wharf")
    say(about, "Concerts, markets and boat trips in Bergen.")
    fewer = card["height"] - 99
    card["height"] -= fewer
    shorten(chat, message, fewer)


def shorten(chat, message, by):
    """The chat stays at its newest message."""
    message["height"] -= by
    end = message["transform"][5]
    for other in kids(chat):
        if other["transform"][5] <= end:
            other["transform"][5] += by


def address_line(message):
    """The line with nothing but links."""
    return next(
        (k for k in kids(message) if k["type"] == "text" and k["transform"][5] == 47), None
    )


def tidy(frame):
    """Links on a line of their own go away when they have a card."""
    chat = chat_of(frame)
    for message in kids(chat):
        for card in kids(message):
            if card["name"] == "Sideband invitation":
                # Always at the bottom, so it is clear of the buttons and never moves.
                part(card, "Review invitation")["transform"][5] = 54
        cards = [k for k in kids(message) if k["type"] == "frame" and k["transform"][5] > 40]
        line = address_line(message)
        if cards and line:
            remove(line)
            for card in cards:
                card["transform"][5] -= 21
            shorten(chat, message, 21)


def article(frame):
    message = part(chat_of(frame), "Message from Mina")
    return next(k for k in kids(message) if k["name"].startswith("Article"))


def tools(frame, copied=False, focus=False):
    """The buttons on a card under the pointer. The arrow makes room for them."""
    card = article(frame)
    remove(part(card, "↗"))
    buttons(card, copied, focus)
    if not copied and not focus:
        # The words that show when the pointer rests on the button.
        x = card["width"] - 98
        tip = box(card, "Tooltip · Copy link", x, 44, 72, 28, "Raised", 6)
        ink(tip, "Edge", "stroke")
        tip["stroke"] = {"weight": 1, "align": "inside"}
        label(tip, "Copy link", 0, 5, 72, 7, "Ink", 1, "center")


def buttons(card, copied=False, focus=False):
    ink(card, "Muted", "stroke")
    x = card["width"] - 40
    for name, icon, left in (("Copy link", 33639, x - 40), ("Hide link preview", 665919, x)):
        done = copied and name == "Copy link"
        wide = 88 if done else 36
        b = box(card, name, left + 36 - wide, 4, wide, 36, "Raised", 8)
        ring = focus and name == "Copy link"
        ink(b, "Focus" if ring else "Edge", "stroke")
        b["stroke"] = {"weight": 2 if ring else 1, "align": "inside"}
        mark = clone(b, node(32858 if done else icon))
        mark["transform"][4:] = [
            12 if done else (36 - mark["width"]) / 2,
            (36 - mark["height"]) / 2,
        ]
        if done:
            label(b, "Copied", 30, 8, 54, 6, "Ink")


def over_post(frame):
    """The site's name is in the corner of a post. It fades while the buttons show."""
    message = part(chat_of(frame), "Message from Owen")
    card = part(message, "Bluesky · Post")
    remove(part(card, "Bluesky mark"))
    remove(part(card, "Bluesky"))
    buttons(card)


def over_invitation(frame):
    message = part(chat_of(frame), "Message from Owen")
    buttons(part(message, "Sideband invitation"))


def stays(frame):
    """Links that are still written out, and a message that is only a link."""
    chat = chat_of(frame)
    compact = frame["width"] == 760
    mina = part(chat, "Message from Mina")
    if compact:
        # The compact scene has room for one more message.
        source = part(chat_of(approved[f"{ARTICLE} · desktop"]), "Message from Jules")
        jules = clone(chat, source)
        jules["width"] = chat["width"]
        jules["transform"][5] = mina["transform"][5] - 66
        for item in kids(jules):
            item["transform"][4] -= 4
        # In reading order.
        chat["children"].remove(jules["id"])
        chat["children"].insert(chat["children"].index(mina["id"]), jules["id"])
    else:
        jules = part(chat, "Message from Jules")
        alex = part(chat, "Message from Alex")
        text = next(k for k in kids(alex) if k.get("characters") == "We’ll start here.")
        remove(text)
        card = next(k for k in kids(alex) if k["name"].startswith("Compact · "))
        card["transform"][5] -= 26
        shorten(chat, alex, 26)
    text = [k for k in kids(jules) if k["type"] == "text"][2]
    say(text, "The ferry times are on our own page.")
    line = clone(jules, node(address_id))
    say(line, "https://ferry.example/times")
    line["transform"][4:] = [text["transform"][4], 47]
    shorten(chat, jules, -21)
    words = [k for k in kids(mina) if k["type"] == "text"][2]
    before, url = "I found ", "https://visitbergen.com/bryggen"
    say(words, before + url + " for before lunch.")
    style = deepcopy(words["style"])
    style["fills"] = [
        {
            "type": "solid",
            "color": colors["Mint"][1],
            "opacity": 1,
            "visible": True,
            "blend": "normal",
        }
    ]
    words["runs"] = [{"start": len(before), "end": len(before + url), "style": style}]


MUSIC, VIDEO, ARTICLE = (
    "Music links",
    "Shorts, Twitch and Vimeo",
    "Author, date and site icon",
)
dot = "   ·   "
# A line with a link, before the scenes that use it lose theirs.
address_id = address_line(
    part(chat_of(approved[f"{ARTICLE} · desktop"]), "Message from Mina")
)["id"]
rows = [
    (
        "Albums, songs and mixes",
        MUSIC,
        "For the ferry ride.",
        ("northpier.bandcamp.com/…", "music.youtube.com/…", "mixcloud.com/…"),
        (
            ("Bandcamp", "Harbour Lights", dot.join(("North Pier", "Album", "10 tracks")), "Sunset"),
            ("YouTube Music", "Last ferry", dot.join(("North Pier", "Song")), "Northern lights"),
            ("Mixcloud", "Night on the pier", dot.join(("Owen Cole", "Mix", "1:02:14")), "Harbour"),
        ),
        "Saved all three. Thanks!",
    ),
    (
        "Tidal, Deezer and Spotify",
        MUSIC,
        "The same band, wherever you listen.",
        ("tidal.com/album/…", "deezer.com/track/…", "open.spotify.com/playlist/…"),
        (
            ("Tidal", "Harbour Lights", dot.join(("North Pier", "Album")), "Sunset"),
            ("Deezer", "Last ferry", dot.join(("North Pier", "Song", "4:12")), "Northern lights"),
            ("Spotify", "By the water", dot.join(("Jules Meyer", "Playlist", "42 tracks")), "Fjord"),
        ),
        "Saved all three. Thanks!",
    ),
    (
        "Podcasts and episodes",
        MUSIC,
        "Something to listen to on the way.",
        ("podcasts.apple.com/…", "open.spotify.com/episode/…", "feeds.fjordradio.example/…"),
        (
            ("Apple Podcasts", "The Quay Hour", dot.join(("Fjord Radio", "Podcast")), "Blue hour"),
            ("Spotify", "Why the ferry still runs", dot.join(("The Quay Hour", "Episode", "25:26")), "Harbour"),
            ("feeds.fjordradio.example", "Fjord News in Brief", dot.join(("Fjord Radio", "Podcast")), "Fjord"),
        ),
        "I’ll start with the ferry one.",
    ),
    (
        "Channels, recordings and streams",
        VIDEO,
        "A channel, last night’s show and the harbour camera.",
        ("twitch.tv/quayradio", "kick.com/quayradio/videos/…", "video.example.org/w/…"),
        (
            ("Twitch", "quayradio", "Channel", "Harbour"),
            ("Kick", "Night on the harbour", dot.join(("quayradio", "Recording", "3:27:44")), "Blue hour"),
            ("video.example.org", "Harbour camera", dot.join(("Bergen by Boat", "Stream")), "Sunset"),
        ),
        "I missed that one. Thanks!",
    ),
    (
        "Videos and a YouTube channel",
        VIDEO,
        "Two short films, and where to find more.",
        ("dailymotion.com/video/…", "video.example.org/w/…", "youtube.com/@nordlysfilms"),
        (
            ("Dailymotion", "The last boat home", dot.join(("Nordlys Films", "0:38")), "Northern lights"),
            ("video.example.org", "A morning on the fjord", dot.join(("Jules Meyer", "3:08")), "Fjord"),
            ("YouTube", "Nordlys Films", "Channel", "Sunset"),
        ),
        "Saved all three. Thanks!",
    ),
    ("News feed", ARTICLE, feed),
    ("Copy link · Pointer over card", ARTICLE, tools),
    ("Copy link · Copied", ARTICLE, lambda f: tools(f, copied=True)),
    ("Copy link · Keyboard focus", ARTICLE, lambda f: tools(f, focus=True)),
    ("Copy link · Pointer over a post", "Bluesky photos", over_post),
    ("Copy link · Pointer over an invitation", "Sideband invitation", over_invitation),
    ("Links that stay written out", ARTICLE, stays),
]

made = {}
for t, theme in enumerate(("dark", "light")):
    section = clone(page, node(8816), True)
    section.update(
        name=f"→ Chat and voice · Media previews · {theme} · #223",
        width=2344,
        height=48 + 960 * len(rows),
    )
    section["transform"] = [1, 0, 0, 1, 0, t * (section["height"] + 150)]
    for i, (name, base, *content) in enumerate(rows):
        for c, size in enumerate(("desktop", "compact")):
            if theme == "dark":
                f = clone(section, approved[f"{base} · {size}"])
                if len(content) > 1:
                    words, links, cards, reply = content
                    three(f, words, links, base == MUSIC, cards, reply)
                else:
                    content[0](f)
                tidy(f)
            else:
                f = clone(section, made["dark", i, c])
                light(f)
                # The number on the green badge.
                for item in walk(f):
                    if item.get("characters") == "3":
                        pigment(item, "ffffff")
            f["name"] = f"{name} · {size}" + (" · light" if t else "")
            f["transform"] = [1, 0, 0, 1, 1544 if c else 48, 48 + 960 * i]
            made[theme, i, c] = f

for (theme, i, c), f in made.items():
    link(f, made[theme, (i - 1) % len(rows), c], "ArrowLeft")
    link(f, made[theme, (i + 1) % len(rows), c], "ArrowRight")
    link(f, made[theme, i, 1 - c], "ArrowUp" if c else "ArrowDown")
    link(f, made["light" if theme == "dark" else "dark", i, c], "T")
page["flows"] = [
    {
        "name": "Media previews" + (" · compact" if c else "") + (" · light" if t else ""),
        "start": made["light" if t else "dark", 0, c]["id"],
    }
    for t in (0, 1)
    for c in (0, 1)
]
save()
for f in made.values():
    print(f["id"], f["name"])
