"""Draft cards for music, podcasts, channels and feeds on their own page (#223).

Run with python3 -B. Each frame is a copy of an approved scene (#204, #219). Only
the message with the links and its cards change. Creators, titles and icons are samples.
"""

from display_settings import LIGHT, rgb
from voice_figcraft import (
    box,
    clone,
    colors,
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
    if s["name"] in ("Media and invitations · #204", "Link card details · #219")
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
    message["height"] -= fewer
    # The chat stays at its newest message.
    end = message["transform"][5]
    for other in kids(chat):
        if other["transform"][5] <= end:
            other["transform"][5] += fewer


MUSIC, VIDEO, ARTICLE = (
    "Music links",
    "Shorts, Twitch and Vimeo",
    "Author, date and site icon",
)
dot = "   ·   "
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
    ("News feed", ARTICLE),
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
                if content:
                    words, links, cards, reply = content
                    three(f, words, links, base == MUSIC, cards, reply)
                else:
                    feed(f)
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
