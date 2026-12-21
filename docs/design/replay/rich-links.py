"""Add the rich link review to the current Sideband workspace. Run with python3 -B."""

from math import cos, pi, sin
from random import Random

from voice_figcraft import (
    box,
    clone,
    ink,
    kids,
    label,
    link,
    new_page,
    node,
    part,
    save,
    walk,
)
from welcome_art import path

page = new_page("Drafts · Rich links (#204)")
frames, sections, actions = {}, [], []
modes = ("desktop", "compact")
avatars = {"Mina": 290284, "Owen": 290339, "Jules": 290275, "Alex": 290442}


def at(item, x, y, scale=1):
    item["transform"] = [scale, 0, 0, scale, x, y]
    return item


def copy(p, key, x, y, w):
    return at(clone(p, node(key)), x, y, w / node(key)["width"])


def edge(item, token="Edge", weight=1):
    ink(item, token, "stroke")
    item["stroke"] = {"weight": weight, "align": "inside"}
    return item


def go(src, target, key=None):
    actions.append((src, target, key))
    return src


def section(title, w, h):
    s = clone(page, node(8816), True)
    s.update(name="→ " + title + " · #204", width=w, height=h)
    sections.append(s)
    return s


def txt(p, t, x, y, w, style=6, color="Secondary", align="left", lines=1):
    return label(p, t, x, y, w, style, color, lines, align)


# Original editable sample media. Keep artwork pigments separate from interface tokens.
def pigment(item, color):
    item.pop("bound", None)
    rgba = dict(zip("rgb", (int(color[i : i + 2], 16) / 255 for i in (0, 2, 4))), a=1)
    item["fills"] = [
        {"type": "solid", "visible": True, "opacity": 1, "blend": "normal", "color": rgba}
    ]
    return item


def paint(p, name, color, *loops):
    return pigment(path(lambda k, parent: clone(parent, node(k)), at, p, name, loops), color)


def disc(p, name, color, x, y, r):
    d = at(clone(p, node(43845)), x - r, y - r)
    d.update(name=name, width=2 * r, height=2 * r)
    return pigment(d, color)


def rect(x, y, w, h):
    return [(x, y), (x + w, y), (x + w, y + h), (x, y + h)]


def art(p, name, x, y, w, h, radius=7):
    wrap = box(p, name, x, y, w, h, "Rail", radius)
    if name == "Sunset":
        scale = max(w / 478, h / 268.875)
        at(clone(wrap, node(290294)), (w - 478 * scale) / 2, (h - 268.875 * scale) / 2, scale)
        return wrap
    if name == "Map":
        map_art(wrap, w, h)
        return wrap
    scale = max(w / 480, h / 270)
    a = at(
        box(wrap, "Bergen · " + name, 0, 0, 480, 270, None),
        (w - 480 * scale) / 2,
        (h - 270 * scale) / 2,
        scale,
    )
    night = name in ("Northern lights", "Blue hour")
    town = name in ("Harbour", "Blue hour")
    sky, mist, ridge, water, shade = (
        ("112740", "2c6581", "204567", "164363", "0a2036")
        if night
        else ("78b7d2", "fcdab0", "65879c", "427f98", "203952")
        if town
        else ("488ba3", "c7e4d6", "559196", "3b8892", "143e50")
    )
    pigment(a, sky)
    rng = Random(34)
    for i in range(1, 9):
        c = "".join(
            f"{round(int(sky[j : j + 2], 16) * (1 - i / 8) + int(mist[j : j + 2], 16) * i / 8):02x}"
            for j in (0, 2, 4)
        )
        paint(a, "Haze", c, rect(0, 18 * i, 480, 160 - 18 * i))
    if night:
        paint(
            a,
            "Stars",
            "d6f8ef",
            *[rect(rng.randrange(480), rng.randrange(122), 1.3, 1.3) for _ in range(85)],
        )
        for n, c in enumerate(() if town else ("28748a", "2d989e", "45c6ad", "92edc2")):
            line = [(i, 75 + 24 * sin(i / 56) + 14 * sin(i / 30) + n * 5) for i in range(0, 485, 4)]
            paint(
                a,
                "Aurora",
                c,
                line + [(x + 36 - n * 10, y - (4 - n) * rng.randint(8, 19)) for x, y in line[::-1]],
            )["opacity"] = 0.63
    else:
        disc(a, "Morning light", "fff2bf", 302, 69, 32)
        paint(
            a,
            "Clouds",
            "fff0ce",
            *[
                [(x, y), (x + 66, y - 5), (x + 108, y), (x + 62, y + 1)]
                for x, y in [(80, 58), (265, 82), (310, 92), (363, 35), (40, 66)]
            ],
        )
    paint(
        a,
        "Mountains",
        ridge,
        [
            (0, 58),
            (78, 100),
            (149, 48),
            (198, 95),
            (215, 85),
            (260, 130),
            (316, 98),
            (335, 106),
            (403, 55),
            (480, 99),
            (480, 178),
            (0, 178),
        ],
    )
    if night and town:
        disc(a, "Moon", "fff1c6", 274, 39, 16)
    if not night:
        paint(
            a,
            "Snow line",
            "f7efd8",
            [(98, 86), (149, 48), (182, 80), (154, 68), (141, 77), (144, 62)],
            [(364, 84), (403, 55), (449, 81), (400, 65), (395, 78), (389, 72)],
        )
    paint(a, "Fjord", water, rect(0, 157, 480, 113))
    paint(
        a,
        "Reflections",
        "80ccb9" if night else "a0d8cc",
        *[
            rect(rng.randrange(70, 450), rng.randrange(162, 263), rng.randrange(6, 48), 1.5)
            for _ in range(69)
        ],
    )
    paint(
        a,
        "Headlands",
        shade,
        [(0, 80), (75, 115), (116, 122), (205, 163), (0, 179)],
        [(480, 84), (406, 126), (364, 133), (332, 151), (280, 162), (480, 169)],
    )
    if town:
        for i, c in enumerate(
            (
                "db8357",
                "e8b862",
                "ae4c44",
                "f1d298",
                "be5949",
                "e7ac59",
                "cd694d",
                "ffe2af",
                "a44740",
            )
        ):
            u, b = 7 + i * 52, rng.randint(83, 108)
            if night:
                c = ("65506a", "4b5978", "326281", "3d7391", "86586a")[i % 5]
            paint(
                a,
                "Gabled house",
                c,
                [(u, b + 24), (u + 24, b), (u + 49, b + 24), (u + 49, 200), (u, 200)],
            )
            paint(
                a,
                "Timber",
                shade,
                [
                    (u - 2, b + 24),
                    (u + 24, b - 4),
                    (u + 51, b + 24),
                    (u + 49, b + 27),
                    (u + 24, b + 2),
                    (u, b + 27),
                ],
                *[rect(u + 6 + j * 15, b + 31 + k * 20, 7, 11) for j in range(3) for k in range(3)],
                rect(u + 17, 177, 15, 23),
            )
            if night:
                paint(
                    a,
                    "Windows",
                    "ffda91",
                    *[
                        rect(u + 6 + j * 15, b + 31 + k * 20, 7, 11)
                        for j in range(3)
                        for k in range(3)
                        if rng.random() > 0.33
                    ],
                )
            paint(
                a,
                "Quay reflections",
                "ffce84" if night else c,
                *[
                    rect(u + rng.randint(1, 21), 207 + 7 * j, rng.randint(12, 28), 3)
                    for j in range(6)
                ],
            )["opacity"] = 0.68
        paint(a, "Wharf", shade, rect(0, 197, 480, 8))
    else:
        paint(
            a,
            "Foreshore",
            shade,
            [(0, 168), (106, 218), (225, 244), (267, 270), (0, 270)],
            [(480, 170), (403, 218), (370, 234), (315, 253), (299, 270), (480, 270)],
        )
        paint(
            a,
            "Pines",
            shade,
            *[
                [(x - h * 0.16, y), (x, y - h), (x + h * 0.16, y)]
                for x, y, h in [
                    (38, 220, 175),
                    (74, 240, 139),
                    (106, 239, 80),
                    (135, 254, 52),
                    (421, 237, 102),
                    (454, 242, 155),
                    (386, 249, 69),
                ]
            ],
        )
        paint(
            a,
            "Sail",
            "ffdfa0",
            [(272, 197), (284, 162), (284, 197)],
            [(287, 172), (298, 197), (287, 197)],
        )
        paint(a, "Hull", shade, [(268, 200), (302, 200), (295, 205), (275, 205)])
    return wrap


def map_art(p, w, h):
    # Illustrative map, drawn locally for this prototype.
    pigment(p, "303f4a")
    sx, sy = w / 500, h / 144

    def shapes(name, color, *paths):
        paint(p, name, color, *[[(x * sx, y * sy) for x, y in pts] for pts in paths])

    shapes(
        "Parks",
        "365b52",
        [(14, 0), (95, 0), (127, 39), (83, 55)],
        [(395, 0), (500, 0), (500, 88), (434, 68)],
        [(331, 144), (403, 111), (474, 144)],
    )
    for i in range(-2, 15):
        x = i * 42
        shapes(
            "Streets",
            "455561",
            [(x, 0), (x + 3, 0), (x + 86, 144), (x + 83, 144)],
            [(x, 144), (x + 4, 144), (x + 102, 0), (x + 98, 0)],
        )
    for y in (10, 48, 90, 125, 163, 201):
        shapes("Cross streets", "53606a", [(0, y), (0, y + 2), (500, y - 78), (500, y - 80)])
    shapes(
        "Vågen", "1a415b", [(0, 0), (121, 0), (231, 89), (206, 107), (144, 84), (74, 109), (0, 69)]
    )
    shapes(
        "Bryggen",
        "b49a76",
        [
            (147, 0),
            (154, 0),
            (253, 82),
            (266, 104),
            (436, 68),
            (500, 60),
            (500, 64),
            (437, 73),
            (264, 110),
            (246, 84),
        ],
    )
    shapes("Quays", "344955", [(116, 21), (162, 40), (159, 44)], [(154, 52), (191, 60), (187, 65)])
    if w > 260:
        txt(p, "Vågen", w * 0.18, h * 0.4, 76, 7, "Secondary")
        txt(p, "Bergen", w * 0.60, h * 0.61, 88, 5, "Ink")
        txt(p, "Fløyen", w * 0.82, h * 0.12, 76, 7, "Secondary")
    x, y = w * 0.48, h * 0.52
    r = 13 if w > 260 else 9
    disc(p, "Location", "ff766d", x, y - r, r)
    paint(
        p,
        "Pin tip",
        "ff766d",
        [(x - r * 0.9, y - r * 0.55), (x + r * 0.9, y - r * 0.55), (x, y + r * 0.8)],
    )
    disc(p, "Centre", "fff4e8", x, y - r, r * 0.38)


def symbol(p, service, x, y):
    b = box(p, service + " mark", x, y, 18, 18, None)
    if service in ("YouTube", "Vimeo", "Twitch", "Video"):
        c = {"YouTube": "ff4545", "Twitch": "ad84ff"}.get(service, "579cbd")
        pigment(box(b, "Video", 0, 2, 18, 14, None, 4), c)
        paint(b, "Play", "ffffff", [(7, 5), (13, 9), (7, 13)])
    elif service == "Bluesky":
        wing = [(9, 8), (6, 4), (1, 1), (0, 3), (1, 9), (6, 10), (2, 11), (3, 15), (6, 17), (9, 12)]
        paint(b, "Butterfly", "56acff", wing, [(18 - u, v) for u, v in wing])
    elif service == "X":
        paint(
            b,
            "X",
            "f2f5f6",
            [(1, 1), (4, 1), (17, 17), (14, 17)],
            [(15, 1), (17, 1), (3, 17), (1, 17)],
        )
    elif service == "Google Photos":
        for i, c in enumerate(("fabc04", "ea4335", "4285f4", "34a853")):
            angle = i * pi / 2
            paint(
                b,
                "Petal",
                c,
                [
                    (9 + u * cos(angle) - v * sin(angle), 9 + u * sin(angle) + v * cos(angle))
                    for u, v in [(-9, 0), (-9, -2), (-8, -4), (-6, -5), (-3, -5), (-1, -3), (0, 0)]
                ],
            )
    elif service == "Google Maps":
        disc(b, "Pin", "ff766d", 9, 7, 6.5)
        paint(b, "Pin tip", "ff766d", [(3, 10), (15, 10), (9, 18)])
        disc(b, "Centre", "fff4e8", 9, 7, 2.5)
    elif service == "Nostr":
        paint(
            b,
            "Relay",
            "c2a1ff",
            [(1, 15), (3, 5), (7, 1), (13, 2), (17, 7), (16, 16), (12, 13), (9, 17), (5, 13)],
        )
        for cx in (7, 12):
            disc(b, "Eye", "191628", cx, 7, 1.4)
    elif service == "Apple Music":
        pigment(box(b, "Album", 1, 1, 16, 16, None, 4), "ef5067")
        paint(
            b,
            "Notes",
            "ffffff",
            [(6, 5), (14, 3), (14, 12), (13, 12), (13, 6), (7, 7), (7, 14), (6, 14)],
        )
        disc(b, "Note", "ffffff", 5.1, 13.3, 2)
        disc(b, "Note", "ffffff", 12, 11.8, 2)
    elif service == "SoundCloud":
        for i, h in enumerate((4, 7, 5, 10, 13, 14, 12, 7, 5)):
            pigment(box(b, "Wave", i * 2, 15 - h, 1.5, h, None, 0.75), "ff8546")
    elif service == "Spotify":
        disc(b, "Music", "50dc89", 9, 9, 9)
        for cy in (5, 8.5, 12):
            paint(
                b,
                "Sound",
                "152631",
                [(4, cy), (9, cy - 1), (14, cy + 1), (14, cy + 2.5), (9, cy + 0.6), (4, cy + 1.5)],
            )
    elif service == "Wikipedia":
        txt(b, "W", 0, -1, 18, 5, "Ink", "center")
    elif service == "IMDb":
        pigment(box(b, "Film", 0, 2, 18, 14, None, 3), "eac053")
        paint(b, "Film strip", "302a1c", *[rect(3 + 4 * i, 5, 2.5, 8) for i in range(4)])
    elif service == "Reddit":
        disc(b, "Reddit", "ff6135", 9, 9, 9)
        pigment(box(b, "Face", 2, 6, 14, 9, None, 5), "ffffff")
        for cx in (6, 12):
            disc(b, "Eyes", "ff6135", cx, 10, 1.3)
    elif service == "GitHub":
        disc(b, "GitHub", "ecf1f7", 9, 9, 8.5)
        disc(b, "Cat", "263240", 9, 9, 5)
        paint(
            b,
            "Ears",
            "263240",
            [(4, 9), (4, 3), (8, 6)],
            [(14, 9), (14, 3), (10, 6)],
            rect(7, 12, 4, 6),
        )
    elif service == "Steam":
        disc(b, "Steam", "4888b5", 9, 9, 9)
        disc(b, "Wheel", "edf5f9", 12, 6, 4)
        paint(b, "Arm", "edf5f9", [(0, 8), (6, 11), (10, 5), (12, 8), (7, 14), (0, 10)])
        disc(b, "Hub", "295580", 12, 6, 2.5)
        disc(b, "Joint", "edf5f9", 6, 12, 2.5)
    elif service == "Mastodon":
        pigment(box(b, "Mark", 0, 0, 18, 18, None, 5), "7965dd")
        txt(b, "m", 0, -2, 18, 5, "Ink", "center")
    else:
        ring = edge(box(b, "Globe", 1, 1, 16, 16, None, 8), "Muted", 1.4)
        edge(box(ring, "Meridian", 4.5, 0, 7, 16, None, 4), "Muted", 1.2)
        box(ring, "Equator", 0, 7.4, 16, 1.2, "Muted")


def surface(p, name, x, y, w, h):
    return edge(box(p, name, x, y, w, h, "Panel", 12))


def source(p, site, detail, x=14, y=12):
    symbol(p, site, x, y)
    txt(
        p,
        site + ("   ·   " + detail if detail else ""),
        x + 25,
        y,
        p["width"] - x - 68,
        7,
        "Secondary",
    )
    txt(p, "↗", p["width"] - 36, y - 2, 20, 5, "Muted", "center")


def badge(p, title, x, y, w):
    b = box(p, title, x, y, w, 24, "Rail", 6)
    txt(b, title, 0, 3, w, 7, "Ink", "center")


def play(p):
    w, h = p["width"], p["height"]
    b = box(p, "Play", w / 2 - 24, h / 2 - 24, 48, 48, "Rail", 24)
    b["opacity"] = 0.91
    paint(b, "Play icon", "ffffff", [(19, 14), (35, 24), (19, 34)])
    return b


def video(p, y, compact, state):
    w = 352 if compact else 416
    h = w * 9 / 16
    c = surface(p, "Video · YouTube", 0, y, w + 2, h + 78)
    playing = state == "playing"
    a = art(c, "Sunset", 1, 1, w, h, 11)
    if playing:
        bar = box(a, "Playback", 0, h - 42, w, 42, "Rail")
        btn = go(box(bar, "Pause", 4, 3, 36, 36, None), ("video", compact))
        for x in (12, 21):
            box(btn, "Pause", x, 10, 4, 16, "Ink", 1)
        txt(bar, "2:15 / 8:43", 47, 12, 100, 7, "Ink")
        box(bar, "Timeline", 148, 19, w - 166, 4, "Edge", 2)
        box(bar, "Elapsed", 148, 19, (w - 166) * 0.26, 4, "Mint", 2)
    else:
        play(a)
        badge(a, "8:43", w - 55, h - 33, 46)
        go(a, ("playing", compact))
    source(c, "YouTube", "Nordlys Films   ·   Starts at 2:14", 14, h + 12)
    txt(c, "Bergen from the water", 14, h + 36, w - 24, 3, "Ink")
    return c


def place(p, y, compact):
    w, h = (442, 64) if compact else (520, 111)
    c = surface(p, "Google Maps · Place", 0, y, w, h + 78)
    art(c, "Map", 1, 1, w - 2, h, 11)
    symbol(c, "Google Maps", 14, h + 17)
    txt(c, "Bryggen", 40, h + 12, 205, 3, "Ink")
    txt(c, "Bryggen 5, Bergen, Norway", 40, h + 40, 240)
    txt(c, "Open in Maps ↗", w - 159, h + 26, 144, 5, "Mint", "right")
    return c


def album(p, y, compact, single=False):
    w, h = (412, 138) if compact else (500, 186)
    c = surface(p, "Google Photos · Shared album", 0, y, w, h + 74)
    if single:
        art(c, "Harbour", 1, 1, w - 2, h, 10)
    else:
        a = box(c, "Album cover", 1, 1, w - 2, h, None, 10)
        cut = round(w * 0.645)
        art(a, "Harbour", 0, 0, cut, h, 0)
        art(a, "Fjord", cut + 3, 0, w - cut - 5, h / 2 - 1, 0)
        art(a, "Northern lights", cut + 3, h / 2 + 2, w - cut - 5, h / 2 - 2, 0)
        badge(a, "+23", w - 57, h - 34, 44)
    source(c, "Google Photos", "Shared album" if single else "26 photos", 14, h + 11)
    txt(c, "A weekend in Bergen", 14, h + 35, w - 30, 3, "Ink")
    return c


# Reuse the same horizontal treatment for secondary links and compact website cards.
items = {
    "map": ("Google Maps", "Bryggen", "Bryggen 5, Bergen, Norway", "Map"),
    "ferry": ("skyss.no", "Bergen to Flåm by boat", "Timetable and boarding points", "Fjord"),
    "guide": (
        "visitbergen.com",
        "A walk along the old wharf",
        "A short guide to the wooden houses of Bryggen.",
        "Harbour",
    ),
    "album": ("Google Photos", "A weekend in Bergen", "26 photos shared by Mina", "Harbour"),
    "movie": (
        "YouTube",
        "Bergen from the water",
        "Nordlys Films   ·   8:43   ·   Starts at 2:14",
        "Sunset",
    ),
    "live": ("Twitch", "Live from the harbour", "quayradio   ·   Live now", "Harbour"),
    "short": (
        "YouTube",
        "The last boat home",
        "Shorts   ·   Nordlys Films   ·   0:38",
        "Northern lights",
    ),
    "vimeo": ("Vimeo", "A morning on the fjord", "Jules Meyer   ·   3:08", "Fjord"),
    "spotify": (
        "Spotify",
        "Last ferry",
        "North Pier   ·   Harbour Lights   ·   4:12",
        "Northern lights",
    ),
    "apple": ("Apple Music", "Harbour Lights", "North Pier   ·   Album   ·   10 tracks", "Sunset"),
    "sound": ("SoundCloud", "Pier 3, field recording", "Owen Cole   ·   2:38", "Harbour"),
    "steam": ("Steam", "The Silent Fjord", "Co-op exploration   ·   1–4 players", "Fjord"),
    "imdb": ("IMDb", "Northern Skies (2026)", "Documentary   ·   1 h 24 min", "Northern lights"),
    "repo": ("GitHub", "nightshift / trip-map", "Plan a group route with offline maps.", None),
    "wiki": ("Wikipedia", "Bryggen", "The historic harbour district of Bergen, Norway.", "Harbour"),
    "reddit": (
        "Reddit",
        "Best place to watch the sunset?",
        "r/Bergen   ·   Posted by u/fjordwalks",
        "Sunset",
    ),
    "weather": ("yr.no", "Bergen weather forecast", "Hourly forecast for the next 48 hours.", None),
    "nostr": (
        "Nostr",
        "Along the coast by night",
        "Long-form article by Liv Strand   ·   6 min read",
        "Northern lights",
    ),
    "photos": ("Google Photos", "Shared album", "Open in Google Photos", None),
    "trail": (
        "ut.no",
        "Mount Fløyen walking route",
        "Distance, elevation and route description.",
        None,
    ),
    "route": ("Google Maps", "Bryggen to Fløibanen", "Walking directions   ·   Open in Maps", None),
    "event": (
        "bergenfest.no",
        "Music on the wharf",
        "Saturday, 20:00   ·   Bergenhus Fortress",
        "Sunset",
    ),
    "recipe": ("matprat.no", "Bergen fish soup", "40 min   ·   Serves 4", None),
    "shop": ("outdoors.example", "Waterproof daypack", "22 litres   ·   NOK 699", None),
}


def small_card(p, y, key, w):
    site, title, sub, pic = items[key]
    c = surface(p, "Compact · " + site, 0, y, w, 92)
    x = 14
    if pic:
        tw = 70 if key in ("spotify", "sound", "apple") else 48 if key in ("short", "imdb") else 104
        art(c, pic, 11, 11, tw, 70)
        x = tw + 25
    source(c, site, "", x, 10)
    txt(c, title, x, 33, w - x - 10, 5, "Ink")
    txt(c, sub, x, 57, w - x - 10)
    return c


def social(p, y, compact, service, feature):
    w = 446 if compact else 520
    author, handle, post, pic = {
        "Bluesky": (
            "Liv Strand",
            "@liv.bsky.social",
            "Blue hour at the harbour. Worth the early start.",
            "Blue hour",
        ),
        "X": (
            "Bergen by Boat",
            "@bergenbyboat",
            "The 07:30 ferry leaves from pier 3 this morning.",
            "Harbour",
        ),
        "Nostr": (
            "Liv Strand",
            "npub1c4sk…x9qu",
            "The sky cleared just as we came around the point.",
            "Northern lights",
        ),
        "Mastodon": (
            "Ola Vik",
            "@ola@bergen.social",
            "The upper trail is open again. Still wet near the top.",
            None,
        ),
    }[service]
    quote = feature == "quote"
    profile = feature == "profile"
    photos = feature == "media"
    h = 104 if compact else 150
    ch = 132 + (h + 12 if photos else 0) + (68 if quote else 0)
    c = surface(p, service + (" · Profile" if profile else " · Post"), 0, y, w, ch)
    art(c, pic or "Fjord", 14, 14, 36, 36, 18)
    txt(c, author, 60, 11, w - 182, 5, "Ink")
    txt(c, handle, 60, 31, w - 182, 7, "Muted")
    sw = {"X": 40, "Bluesky": 92, "Mastodon": 106, "Nostr": 76}[service]
    symbol(c, service, w - sw, 18)
    if service != "X":
        txt(c, service, w - sw + 24, 18, sw - 30, 7)
    txt(
        c,
        "Photographer on the west coast of Norway." if profile else post,
        14,
        60,
        w - 26,
        4,
        "Ink",
    )
    if photos:
        if service == "Bluesky":
            art(c, pic, 14, 94, w - 28, h)
        else:
            cut = (w - 32) * 0.62
            art(c, pic, 14, 94, cut, h)
            art(c, "Fjord" if service == "X" else "Sunset", 18 + cut, 94, w - cut - 32, h)
    if quote:
        q = edge(box(c, "Quoted note", 14, 91, w - 28, 61, "Canvas", 8))
        txt(q, "Ola Vik", 12, 9, w - 55, 5, "Ink")
        txt(q, "Look north after ten. The clouds are moving out.", 12, 31, w - 55)
    txt(
        c,
        "Nostr profile"
        if profile
        else "14 Oct   ·   22:15"
        if service == "Nostr"
        else "14 Jun   ·   07:12",
        14,
        ch - 33,
        w - 180,
        7,
        "Muted",
    )
    txt(
        c, "Open profile ↗" if profile else "Open post ↗", w - 150, ch - 34, 136, 6, "Mint", "right"
    )
    return c


def feature_card(p, y, compact, key):
    w = 446 if compact else 520
    if key in ("loading", "failed", "article", "focus", "hover"):
        h = 114 if compact else 183
        c = surface(p, "Article · visitbergen.com", 0, y, w, 112 + h)
        source(c, "visitbergen.com", "Travel guide")
        txt(c, "A walk along the old wharf", 14, 36, w - 28, 3, "Ink")
        txt(c, "A short guide to the wooden houses of Bryggen.", 14, 65, w - 26)
        if key in ("failed", "loading"):
            a = box(c, "Preview image", 14, 94, w - 28, h, "Rail", 8)
            if key == "failed":
                txt(a, "Image unavailable", 16, h / 2 - 23, w - 186, 5, "Ink")
                txt(a, "The link still works.", 16, h / 2 + 1, w - 186)
                retry = go(
                    edge(box(a, "Try again", w - 150, h / 2 - 18, 104, 36, "Raised", 8)),
                    ("loading", compact),
                )
                txt(retry, "Try again", 0, 8, 104, 5, "Ink", "center")
            else:
                txt(a, "Loading image…", 0, h / 2 - 10, w - 28, 6, "Muted", "center")
                go(a, ("article", compact))
        else:
            art(c, "Harbour", 14, 94, w - 28, h)
        if key in ("focus", "hover"):
            edge(c, "Muted")
            hide = go(
                edge(box(c, "Hide link preview", w - 40, 4, 36, 36, "Raised", 8)),
                ("hidden", compact),
            )
            ink(copy(hide, 141, 13, 13, 10), "Ink", "stroke")
            if key == "focus":
                edge(hide, "Focus", 2)
        return c
    if key == "hidden":
        b = go(box(p, "Restore preview", 0, y, 168, 36, "Raised", 8), ("article", compact))
        txt(b, "Show link preview", 0, 8, 168, 5, "Mint", "center")
        return b
    if key == "invite":
        c = surface(p, "Sideband invitation", 0, y, w, 102)
        icon = box(c, "Server", 14, 14, 50, 50, "Voice tint", 12)
        copy(icon, 4158, 13, 12, 24)
        txt(c, "Sideband invitation", 78, 13, 210, 7)
        txt(c, "Fjord Radio", 78, 35, 198, 3, "Ink")
        txt(c, "radio.example.org", 78, 64, 196)
        b = box(c, "Review invitation", w - 136, 33, 122, 36, "Raised", 8)
        txt(b, "View invite", 0, 8, 122, 5, "Ink", "center")
        return c
    if key in ("photo", "clip"):
        h = 180 if compact else 242
        c = surface(p, "Direct media", 0, y, w, h + 44)
        a = art(c, "Fjord" if key == "photo" else "Northern lights", 1, 1, w - 2, h, 11)
        if key == "clip":
            play(a)
            badge(a, "0:24", w - 61, h - 34, 50)
        txt(
            c,
            "media.example.org   ·   " + ("pier.jpg" if key == "photo" else "lights.mp4"),
            14,
            h + 12,
            w - 60,
            6,
        )
        txt(c, "↗", w - 33, h + 12, 18, 5)
        return c
    if key in ("video", "playing"):
        return video(p, y, compact, key)
    if key == "place":
        return place(p, y, compact)
    if key in ("gallery", "cover"):
        return album(p, y, compact, key == "cover")
    if isinstance(key, tuple):
        return social(p, y, compact, *key)
    return small_card(p, y, key, w)


def message(p, y, compact, author, time, body, links="", cards=()):
    group = box(p, "Message from " + author, 0, y, p["width"], 1, None)
    x = 20 if compact else 24
    copy(group, avatars[author], x, 0, 38)
    x += 50
    txt(group, author, x, 0, 48, 5, "Ink")
    txt(group, time, x + 54, 1, 66, 7, "Muted")
    top = 22
    if body:
        txt(group, body, x, top, p["width"] - x - 15, 4, "Ink")
        top += 24
    if links:
        for url in links.split("|"):
            txt(group, url, x, top + 1, p["width"] - x - 12, 6, "Mint")
            top += 21
    for key in cards:
        top += 8
        card = feature_card(group, top, compact, key)
        card["transform"][4] = x
        top += card["height"]
    group["height"] = top
    return top


def composer(p, compact, removed):
    w = p["width"] - 24
    # Recognize the pasted link locally. No unpublished message goes to the provider.
    h = 123 if removed else 156
    r = edge(box(p, "Composer", 12, p["height"] - 14 - h, w, h, "Panel", 12))
    if removed:
        undo = go(box(r, "Restore preview", 12, 8, 226, 32, "Raised", 7), ("draft", compact))
        txt(undo, "Preview removed    Undo", 0, 6, 226, 5, "Mint", "center")
    else:
        b = box(r, "Preview on send", 12, 10, w - 24, 60, "Raised", 8)
        symbol(b, "Google Maps", 14, 20)
        txt(b, "Google Maps", 45, 8, 304, 5, "Ink")
        txt(b, "Add a preview when sent", 45, 31, 350, 6)
        hide = go(box(b, "Remove preview", w - 70, 12, 36, 36, None), ("removed", compact))
        ink(copy(hide, 141, 13, 13, 10), "Ink", "stroke")
    txt(r, "Meet me by the red house.", 49, h - 66, w - 202, 4, "Ink")
    txt(r, "https://maps.app.goo.gl/6Xv3…", 49, h - 37, w - 202, 6, "Mint")
    copy(r, 290359, 5, h - 46, 36)
    txt(r, "GIF", w - 127, h - 39, 40, 5, "Secondary", "center")
    copy(r, 290365, w - 83, h - 46, 36)
    b = copy(r, 290371, w - 43, h - 46, 36)
    b["opacity"] = 1
    ink(b, "Coral")
    for part_ in list(walk(b))[1:]:
        if part_.get("strokes"):
            ink(part_, "On coral", "stroke")
        if part_.get("fills"):
            ink(part_, "On coral")
    go(b, ("sent" if removed else "place", compact))
    return r


# Each list represents the visible portion of one #general history.
def scenes(k, small):
    def row(who, time, body, url="", *cards):
        return who, time, body, url, cards

    def wide(*messages):
        return [] if small else list(messages)

    m, o, j, a = "Mina", "Owen", "Jules", "Alex"
    boat = "https://youtu.be/5bGjW7d37oE?t=134"
    pin = "https://maps.app.goo.gl/6Xv3…"
    photos = "https://photos.app.goo.gl/vQ8t…"
    guide = "https://visitbergen.com/bryggen"
    bluesky = "https://bsky.app/profile/liv.bsky.social/post/3ku…"
    note = "nostr:nevent1qqs8chv…7d2k"
    first = row(o, "18:02", "Where are we meeting tomorrow?")
    film = row(m, "18:03", "You can see the pier at 2:14.", boat, "video")
    meet = row(a, "18:04", "Meet me by the red house.", pin, "place")
    pier = row(j, "18:06", "That’s right by the fish market. I’ll bring coffee.")
    walk = row(m, "18:08", "We can do this walk before lunch.", guide, "article")
    post = row(o, "18:12", "Look at that light.", bluesky, ("Bluesky", "media"))
    roll = row(m, "18:14", "Found my photos from last year.", photos, "gallery")
    if k == "weekend":
        if small:
            return [row(m, "18:03", "You can see the pier at 2:14.", boat, "movie"), meet]
        return [first, film, meet]
    if k in ("video", "playing"):
        return (
            wide(first) + [row(m, "18:03", "You can see the pier at 2:14.", boat, k)] + wide(meet)
        )
    if k == "place":
        return wide(row(m, "18:01", "Here’s the ferry.", boat, "movie")) + [first, meet, pier]
    if k == "photos":
        return (
            [roll, row(j, "18:15", "The one with the sailboat is my favourite.")]
            if small
            else [post, roll]
        )
    if k == "social":
        return (
            wide(row(m, "18:10", "Was anyone down there this morning?"))
            + [post]
            + wide(row(m, "18:13", "That’s our pier!", pin, "map"))
        )
    if k == "bundle":
        urls = pin + "   " + guide + "   https://skyss.no/boat"
        return (
            wide(first)
            + [
                row(
                    m,
                    "18:03",
                    "Everything for tomorrow in one place.",
                    urls,
                    "map" if small else "place",
                    "guide",
                    "ferry",
                )
            ]
            + wide(pier)
        )
    if k == "busy":
        return (
            wide(
                row(m, "18:03", "", boat, "movie"),
                row(o, "18:04", "Is the pier within walking distance?"),
            )
            + [
                row(a, "18:05", "Ten minutes from the hotel.", pin, "map"),
                row(j, "18:06", "Great. I’ll grab us a table."),
                row(m, "18:07", "Looks like a dry morning.", "https://yr.no/bergen", "weather"),
            ]
            + wide(row(j, "18:08", "", photos, "album"))
        )
    if k == "posts":
        return (
            wide(row(o, "18:17", "Are we still boarding at pier 2?"))
            + [
                row(
                    m,
                    "18:18",
                    "They changed the departure point.",
                    "https://x.com/bergenbyboat/status/…",
                    ("X", "media"),
                ),
                row(a, "18:19", "Pier 3 it is. I’ll tell the others."),
            ]
            + wide(
                row(
                    j,
                    "18:20",
                    "Is the upper trail open?",
                    "https://bergen.social/@ola/…",
                    ("Mastodon", "text"),
                )
            )
        )
    if k == "note":
        return (
            wide(row(a, "18:19", "Was it dark enough to see the lights?"))
            + [row(j, "18:20", "Liv saw them in October.", note, ("Nostr", "media"))]
            + wide(
                row(o, "18:22", "She wrote about that trip too.", "nostr:naddr1qq…ghw2", "nostr")
            )
        )
    if k == "identity":
        return wide(row(m, "18:21", "Who took those pictures?")) + [
            row(j, "18:22", "Here’s her profile.", "nostr:nprofile1qq…c8na", ("Nostr", "profile")),
            row(o, "18:24", "And her write-up.", "nostr:naddr1qq…ghw2", "nostr"),
        ]
    if k == "quote":
        return (
            wide(row(o, "18:22", "Do you have the original note?"))
            + [row(j, "18:23", "There’s a tip in the quoted note.", note, ("Nostr", "quote"))]
            + wide(
                row(
                    m,
                    "18:24",
                    "Trail report just came in.",
                    "https://bergen.social/@ola/…",
                    ("Mastodon", "text"),
                )
            )
        )
    if k == "sources":
        return (
            wide(walk)
            + [
                row(
                    j,
                    "18:26",
                    "A few more details.",
                    "https://en.wikipedia.org/wiki/Bryggen   https://github.com/nightshift/trip-map",
                    "wiki",
                    "repo",
                )
            ]
            + wide(row(m, "18:28", "The map works offline too."))
        )
    if k == "maps":
        return wide(meet) + [
            row(
                o, "18:07", "How far is the station?", "https://maps.google.com/maps/dir/…", "route"
            ),
            row(a, "18:08", "Not far. Here’s the trail.", "https://ut.no/tur/…", "trail"),
        ]
    if k == "cover":
        return (
            wide(pier)
            + [row(m, "18:14", "Found the album.", photos, "cover")]
            + wide(
                row(
                    j,
                    "18:15",
                    "This one only has a title.",
                    "https://photos.app.goo.gl/H4p…",
                    "photos",
                )
            )
        )
    if k in ("photo", "clip"):
        return wide(roll if k == "photo" else post) + [
            row(
                a,
                "18:31",
                "Here’s the original." if k == "photo" else "Watch the sky on the left.",
                "https://media.example.org/" + ("pier.jpg" if k == "photo" else "lights.mp4"),
                k,
            )
        ]
    if k in ("music", "watch", "games", "more"):
        options = {
            "music": (
                "For the ferry ride.",
                "open.spotify.com/track/…   music.apple.com/album/…   soundcloud.com/owen/…",
                "spotify",
                "apple",
                "sound",
            ),
            "watch": (
                "A short clip, the live feed and my film.",
                "youtube.com/shorts/…   twitch.tv/quayradio   vimeo.com/…",
                "short",
                "live",
                "vimeo",
            ),
            "games": (
                "For the cabin if it rains.",
                "store.steampowered.com/app/…   imdb.com/title/…   reddit.com/r/Bergen/…",
                "steam",
                "imdb",
                "reddit",
            ),
            "more": (
                "Gig tickets, dinner and a waterproof bag.",
                "bergenfest.no/…   matprat.no/…   outdoors.example/…",
                "event",
                "recipe",
                "shop",
            ),
        }
        return (
            wide(row(a, "18:34", "Any more ideas for the weekend?"))
            + [row(j, "18:35", *options[k])]
            + wide(
                row(m, "18:36", "Saved all three. Thanks!"),
                row(
                    o,
                    "18:37",
                    "We can use this server while we’re there.",
                    "https://join.example.org/#…",
                    "invite",
                ),
            )
        )
    if k == "invite":
        return wide(
            row(
                j,
                "18:38",
                "The crew has a server for the festival.",
                "https://bergenfest.no/program",
                "event",
            )
        ) + [
            row(o, "18:39", "Here’s the invite.", "https://join.example.org/#…", "invite"),
            row(a, "18:40", "Thanks. I’ll join after dinner."),
        ]
    if k in ("draft", "removed", "sent"):
        return (
            wide(row(m, "18:01", "Here’s the ferry.", boat, "movie"))
            + [first]
            + ([row(a, "18:04", "Meet me by the red house.", pin)] if k == "sent" else [])
        )
    if k == "off":
        return [
            first,
            row(m, "18:03", "You can see the pier at 2:14.", boat),
            row(a, "18:04", "Meet me by the red house.", pin),
            pier,
            row(m, "18:08", "We can do this walk before lunch.", guide),
        ]
    if k == "private":
        return (
            wide(first)
            + [
                row(m, "18:03", "Is this still visible?", "https://x.com/bergenbyboat/status/…"),
                row(j, "18:05", "It’s private now. Try the album instead.", photos, "photos"),
            ]
            + wide(pier)
        )
    return (
        wide(first, row(a, "18:04", "We’ll start here.", pin, "map"), pier)
        + [row(m, "18:08", "We can do this walk before lunch.", guide, k)]
        + wide(row(j, "18:09", "I’m in!"))
    )


groups = [
    (
        "Weekend plans",
        [
            ("weekend", "The meeting point"),
            ("bundle", "Three links in one message"),
            ("busy", "A busy conversation"),
            ("photos", "Photos from last year"),
            ("video", "YouTube at 2:14"),
            ("playing", "Playback study"),
            ("place", "Google Maps"),
            ("maps", "Directions without a map"),
            ("cover", "One album cover"),
        ],
    ),
    (
        "Posts and articles",
        [
            ("social", "Bluesky photos"),
            ("posts", "X post"),
            ("note", "Nostr note"),
            ("identity", "Profile and long read"),
            ("quote", "Quoted note"),
            ("article", "Featured article"),
            ("sources", "Wikipedia and GitHub"),
            ("more", "Event, recipe and product"),
            ("private", "Restricted post"),
        ],
    ),
    (
        "Media and invitations",
        [
            ("watch", "Shorts, Twitch and Vimeo"),
            ("music", "Music links"),
            ("games", "Steam, IMDb and Reddit"),
            ("photo", "Direct image"),
            ("clip", "Direct video"),
            ("invite", "Sideband invitation"),
        ],
    ),
    (
        "Preview controls",
        [
            ("draft", "Before sending"),
            ("removed", "Remove and undo"),
            ("sent", "Sent without preview"),
            ("loading", "Loading image"),
            ("failed", "Image unavailable"),
            ("hover", "Pointer over card"),
            ("focus", "Keyboard focus"),
            ("hidden", "Hidden on this device"),
            ("off", "Previews off"),
        ],
    ),
]
directory = section("Walkthrough index · Rich links", 1520, 980)
index = frames["index"] = box(directory, "Start here · Rich links", 40, 40, 1440, 900, "Canvas")
txt(
    index,
    "SIDEBAND    /    CHAT AND VOICE                                      DESIGN REVIEW     ·     #204",
    52,
    40,
    840,
    7,
    "Mint",
)
txt(index, "A weekend in Bergen", 52, 78, 840, 1, "Ink")
txt(
    index,
    "Follow the plans in #general. Choose a scene, then compare the two window sizes.",
    52,
    140,
    850,
    4,
)
for i, name in enumerate(("Harbour", "Fjord", "Northern lights")):
    art(index, name, 937 + 151 * i, 40, 144, 118)
order = [k for title, rows in groups for k, _ in rows]
errors = []
for group_id, (title, rows) in enumerate(groups):
    s = section("Chat and voice · " + title, 2344, 48 + 960 * len(rows))
    x = 52 + (group_id % 2) * 680
    y = 203 + (group_id // 2) * 316
    txt(index, title, x, y, 360, 3, "Ink")
    for i, (key, name) in enumerate(rows):
        iy = y + 38 + 28 * i
        box(index, "Divider", x, iy, 634, 1, "Edge")
        txt(index, str(order.index(key) + 1).zfill(2), x, iy + 5, 34, 7, "Muted")
        txt(index, name, x + 38, iy + 4, 375, 5, "Secondary")
        for compact, mode in enumerate(modes):
            dest = (key, bool(compact))
            control = box(index, name + " · " + mode, x + 436 + compact * 99, iy + 1, 98, 27, None)
            txt(control, "Compact ↗" if compact else "Desktop ↗", 0, 4, 96, 6, "Mint", "right")
            go(control, dest)
            ref = node(501650 if compact else 501255)
            f = frames[dest] = at(clone(s, ref, True), 1544 if compact else 48, 48 + 960 * i)
            f["name"] = name + " · " + mode
            for child in kids(ref):
                if child["name"] != "Conversation":
                    clone(f, child)
                    continue
                pane = clone(f, child, True)
                header = clone(pane, part(child, "Conversation header"))
                if key in ("draft", "removed"):
                    field = composer(pane, compact, key == "removed")
                    go(f, ("sent" if key == "removed" else "place", compact), "Enter")
                else:
                    field = clone(pane, part(child, "Composer"))
                y0 = header["height"]
                available = field["transform"][5] - y0
                history = box(pane, "#general · Messages", 0, y0, pane["width"], available, None)
                rows_here = scenes(key, compact)
                gap = 12 if compact else 20
                total = sum(message(history, 0, compact, *msg) for msg in rows_here)
                gap = (
                    min(gap, (available - total - 16) / (len(rows_here) - 1))
                    if len(rows_here) > 1
                    else gap
                )
                if gap < 8 or total > available - 16:
                    errors.append((dest, total, available, gap))
                top = available - total - gap * (len(rows_here) - 1)
                cursor = max(8, top - min(20, top / 2))
                for row in kids(history):
                    at(row, 0, cursor)
                    cursor += row["height"] + gap
            for trigger, step in [("ArrowLeft", -1), ("ArrowRight", 1)]:
                go(f, (order[(order.index(key) + step) % len(order)], compact), trigger)
            go(f, (key, not compact), "ArrowDown" if not compact else "ArrowUp")
            go(f, "index", "Escape")
            if key == "focus":
                go(f, ("hidden", compact), "Enter")
            if key == "article":
                go(f, ("focus", compact), "Tab")

assert not errors, errors
txt(
    index,
    "←  →    Browse scenes             ↓    Compact             ↑    Desktop             Esc    All scenes",
    52,
    842,
    944,
    5,
)
go(txt(index, "Interaction plan  ↗", 1080, 840, 286, 5, "Mint", "right"), "plan")

plans = section("Interaction plan · Rich links", 1520, 980)
plan = frames["plan"] = box(plans, "Reading and sharing links", 40, 40, 1440, 900, "Canvas")
txt(plan, "INTERACTION PLAN     /     RICH LINKS", 52, 40, 840, 7, "Mint")
txt(plan, "Reading and sharing links", 52, 80, 940, 1, "Ink")
go(txt(plan, "All scenes  ↗", 1100, 54, 284, 5, "Mint", "right"), "index")
go(plan, "index", "Escape")
rules = [
    (
        "Keep the destination clear",
        "Retain the sender’s text and selectable link. Show the real hostname for unknown sites. Open the original URL on click or Enter. Preview images, titles and descriptions cannot change the destination.",
        "weekend",
    ),
    (
        "Keep short messages short",
        "Use one featured card, then compact rows in link order. At 760 × 600, use three compact rows for three links. Preserve all other URLs, including duplicates. Let chat scroll independently of the composer and call bar.",
        "bundle",
    ),
    (
        "Public content only",
        "Respect access restrictions, post visibility and server policy. Render returned data as text and images. Omit missing fields. Show a plain link for private posts and login walls. Avoid quoting more than one level.",
        "private",
    ),
    (
        "Protect the draft",
        "Recognize the provider locally. Fetch after sending. Remove affects only this URL and keeps the text. Undo restores it. Suppressed links arrive without a card for everyone. Do not resolve an invitation code to preview it.",
        "draft",
    ),
    (
        "Reader controls",
        "On hover or keyboard focus, offer Hide link preview. Keep the link. Show link preview restores the card. The device’s Privacy switch still overrides individual cards. No thumbnail requests when previews are off.",
        "focus",
    ),
    (
        "Fetch through Sideband",
        "Only fetch thumbnails for visible messages through the server. Reserve space when dimensions are known. Retry in place. Ignore stale results after edits or deletions. Keep the scroll position stable when content arrives.",
        "failed",
    ),
    (
        "Video and audio study",
        "Proposed option for review only. The play control simulates starting at the shared time. Keep links available, never autoplay and never load a third-party player while reading. Fall back to opening the source if playback is unavailable.",
        "video",
    ),
    (
        "Keyboard and motion",
        "Use Tab in reading order. Keep a visible focus ring. Announce removal, retry and failure once. Restore focus after hiding or restoring a card. Keep loading still under reduced motion. Arrow shortcuts on this page are for review only.",
        "loading",
    ),
]
for i, (title, body, key) in enumerate(rules):
    x, y = 52 + 680 * (i % 2), 162 + 178 * (i // 2)
    box(plan, "Divider", x, y, 630, 1, "Edge")
    txt(plan, title, x, y + 16, 480, 3, "Ink")
    go(txt(plan, "See scene ↗", x + 479, y + 19, 149, 5, "Mint", "right"), (key, False))
    txt(plan, body, x, y + 54, 620, 4, "Secondary", lines=5)

y = 0
for s in sections:
    at(s, 0, y)
    y += s["height"] + 150
# Check that every scene can be entered from the index without knowing a shortcut.
assert set(frames) - {"index"} == {
    dest for control, dest, key in actions if control.get("parent") == index["id"] and key is None
}
for control, dest, key in actions:
    link(control, frames[dest], key)
for title, key in [
    ("Review rich links", "index"),
    ("Weekend plans", ("weekend", False)),
    ("Three links in compact chat", ("bundle", True)),
    ("Share a link", ("draft", False)),
]:
    page["flows"].append(
        {"name": title, "start": frames[key]["id"], "description": frames[key]["name"]}
    )
assert len(frames) == len(order) * 2 + 2
for s in sections:
    print(s["name"])
    for f in kids(s):
        print(f["id"], f["name"])
save()
