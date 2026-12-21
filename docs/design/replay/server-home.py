"""Rebuild the two approved Home layouts in the one Sideband design file."""

from math import cos, sin, tau
from random import Random
import sys

from voice_figcraft import (
    box, clone, doc, ink, kids, label, link, new_page, node, nodes, save, walk,
)
from welcome_art import path

pages = {node(pid)["name"]: node(pid) for pid in doc["pages"]}
assert not any(s["name"] == "Server home · Saved servers · #60"
               for s in kids(pages["Join a server"])), "Server home is already approved"
page = new_page("Drafts · Server home (#60, #193, #206)")
frames, wires = {}, []
servers = ["Friday Games", "Night Shift", "Norwegian CS", "Work"]
addresses = ["play.friday.games", "radio.nightshift.fm", "cs.oslo.example", "team.example"]
tones = ["Coral", "Avatar lilac", "Mint", "Avatar sand"]
profiles = ["Tommy", "Studio"]
ask = "Ask each time"
handles = [("@riska", "@studio"), (None, "@studio"), ("@tommy", None), ("@tommy", "@studio")]
modes = ("List", "Cards")


def account(i, profile):
    return handles[i][profiles.index(profile)]


def at(item, x, y, scale=1):
    item.update(transform=[scale, 0, 0, scale, x, y])
    return item


def border(obj, color="Edge", width=1):
    ink(obj, color, "stroke")
    obj["stroke"] = dict(weight=width, align="inside")
    return obj


def panel(p, name, x, y, w, h, color="Panel", radius=12):
    return border(box(p, name, x, y, w, h, color, radius))


def rule(p, y, start=0, inset=0):
    box(p, "Divider", start, y, p["width"]-start-inset, 1, "Edge")


def glyph(p, original, x, y, size=18, color="Secondary"):
    src = node(original)
    item = at(clone(p, src), x, y, size / src["width"])
    for child in walk(item):
        if child.get("strokes"):
            ink(child, color, "stroke")
        if child.get("fills"):
            ink(child, color)
    return item


def native(p, name, color, *loops):
    vector = path(lambda key, parent: clone(parent, node(key)), at, p, name, loops)
    if not color.startswith("#"):
        return ink(vector, color)
    vector.pop("bound", None)
    rgb = [int(color[i:i+2], 16)/255 for i in (1, 3, 5)]
    vector["fills"] = [dict(type="solid", visible=True, opacity=1, blend="normal",
                            color=dict(zip("rgb", rgb), a=1))]
    return vector


def rect(x, y, w, h):
    return [(x, y), (x+w, y), (x+w, y+h), (x, y+h)]


def disc(x, y, r):
    return [(x+r*cos(i*tau/48), y+r*sin(i*tau/48)) for i in range(48)]


def logo(p, i, x, y, size):
    mark = box(p, servers[i] + " logo", x, y, size, size, tones[i], round(size*.27))
    if i == 0:
        # Pixel arcade sprite
        sprite = ["00100000100", "00010001000", "00111111100", "01111111110",
                  "11101110111", "11111111111", "10111111101", "10100000101", "00011011000"]
        d = size/18
        native(mark, "Space invader", "Canvas",
               *(rect((3.5+c)*d, (4.5+r)*d, d+.04, d+.04)
                 for r, line in enumerate(sprite) for c, bit in enumerate(line) if bit == "1"))
    elif i == 3:
        d = size/16
        native(mark, "City blocks", "Canvas", rect(3*d, 6*d, 2.5*d, 7*d),
               rect(6.75*d, 3*d, 2.5*d, 10*d), rect(10.5*d, 8*d, 2.5*d, 5*d))
    else:
        glyph(mark, [None, 402261, 402270][i], size*.2, size*.2, size*.6, "Canvas")
    return mark


def cover(p, i, h):
    """Native, locally drawn covers. Only connected servers display live activity."""
    w = p["width"]
    clip = box(p, servers[i] + " cover", 0, 0, w, h, None)
    if i == 1:
        art = node(402140)
        scale = w/art["width"]
        at(clone(clip, art), 0, (h-art["height"]*scale)*.42, scale)
        return
    sky = at(box(clip, "Landscape", 0, 0, 540, 90, None), 0, 0, w/540)
    sky["transform"][3] = h/90

    def shape(title, color, *loops):
        native(sky, title, "#" + color, *loops)

    rng = Random(i)
    if i == 0:
        for y, tone in [(0, "342449"), (15, "54295a"), (30, "883563"),
                        (42, "c74269"), (53, "f65969"), (61, "261d41")]:
            shape("Afterglow", tone, rect(0, y, 540, 90-y))
        shape("Stars", "ffdfb4", *(rect(rng.randrange(540), rng.randrange(38), 1, 1)
                                   for _ in range(48)))
        shape("Sun", "ffcd87", disc(330, 41, 32))
        shape("Sunset stripes", "ef5366", *(rect(297, y, 66, 1+j*.33)
                                             for j, y in enumerate(range(34, 64, 5))))
        shape("Skyline", "502556", *(rect(x, rng.randrange(25 if abs(x-330)>80 else 52, 59),
                                           13, 40) for x in range(0, 540, 12)))
        shape("Arcade", "221c3c", rect(0, 63, 540, 27),
              *(rect(x, rng.randrange(31 if abs(x-330)>95 else 58, 63), 18, 65)
                for x in range(0, 540, 17)))
        shape("Windows", "ff9774", *(rect(x, rng.randrange(52, 61), 3, 1)
                                      for x in range(12, 530, 9) if abs(x-330)>100))
        shape("Perspective", "904477", *(rect(0, y, 540, 1) for y in [65, 68, 73, 80, 89]),
              *([(330+x*.24, 65), (330+x*.24+.65, 65), (330+x+1.35, 90), (330+x, 90)]
                for x in range(-1380, 920, 46)))
    elif i == 2:
        shape("Sky", "91d8cb", rect(0, 0, 540, 90))
        shape("Morning sun", "ffe7ba", disc(200, 44, 27))
        shape("Distant ridge", "5ba5a7",
              [(0,12),(67,51),(114,20),(187,61),(266,24),(344,60),(422,10),(540,48),(540,90),(0,90)])
        for x, y, span in [(60, 12, 120), (430, 22, 96), (312, 6, 135)]:
            shape("Mountain", "28647b", [(x-span,90),(x,y),(x+span,90)])
            shape("Shadow", "204461", [(x-15,90),(x,y),(x+span,90)])
            shape("Snow", "d9f2ec", [(x-span*.32,y+(90-y)*.32),(x,y),
                                     (x+span*.29,y+(90-y)*.29),(x+9,y+11),(x+1,y+21),(x-8,y+12)])
        shape("Pines", "153745", rect(0, 76, 540, 14),
              *([(x-6,80),(x,rng.randint(46,74)+12*sin(x*.04)),(x+6,80)]
                for x in range(0, 546, 5)))
    else:
        shape("Daybreak", "f1c99b", rect(0, 0, 540, 90))
        shape("Sun", "ffedcb", disc(340, 50, 36))
        for j, (shade, side, start) in enumerate([("d69270", "b76759", 8), ("854356", "58304a", 31)]):
            blocks = [(x, rng.randint(start, 68)) for x in range(-10+j*20, 540, 46)
                      if abs(x-318) > 45+j*36]
            shape("Facades", shade, *(rect(x, y, 46, 90-y) for x, y in blocks))
            shape("Walls", side, *(rect(x, y, 15, 90-y) for x, y in blocks))
            shape("Lit windows", "ffd290",
                  *(rect(x+19+k*6, yy, 3, 4) for x, y in blocks
                    for k in range(4) for yy in range(y+5, 90, 9) if rng.random()<.37))
        shape("Bridge", "34263d", rect(0, 80, 540, 10), rect(0, 72, 540, 2),
              *(rect(x, 72, 2, 10) for x in range(0, 540, 18)))


def avatar(p, name, x, y, d=28):
    tone = "Avatar sage" if name == "Tommy" else "Avatar lilac"
    disk = box(p, name, x, y, d, d, tone, d/2)
    label(disk, name[0], 0, (d-20)/2, d, 5, "Canvas", align="center")


def wire(item, target, key=None, layout=None):
    if target:
        wires.append((item, (layout or mode, target), key))
    return item


def button(p, text, x, y, w, to=None, primary=False, icon=None, h=38):
    b = box(p, text, x, y, w, h, "Coral" if primary else "Raised", 8)
    tone = "On coral" if primary else "Ink"
    if not primary:
        border(b)
    if icon:
        glyph(b, icon, 13, (h-18)/2, 18, tone)
    label(b, text, 26 if icon else 0, (h-20)/2, w-(30 if icon else 0), 5, tone, align="center")
    return wire(b, to)


def heading(p, text, x, y, w):
    label(p, text, x, y, w, 3, "Ink")


def dot(p, x, y, online):
    box(p, "Connected" if online else "Disconnected", x, y, 8, 8,
        "Mint" if online else "Muted", 4)


def section(name, x, y):
    s = at(clone(page, node(202501), True), x, y)
    s.update(name="→ " + name, width=2680, height=40)
    return s


def frame(s, name, w=1280, h=800):
    assert (mode, name) not in frames
    x = 40 + (w+40)*int(mode == "Cards")
    y = s["height"] if mode != "Cards" else frames["List", name]["transform"][5]
    if mode != "Cards":
        s.update(height=y+h+40, width=(w+40)*(2 if mode in modes else 1)+40)
    else:
        assert frames["List", name]["parent"] == s["id"]
    title = mode + " · " + name if mode in modes else name
    f = box(s, title, x, y, w, h, "Canvas")
    frames[mode, name] = f
    return f


def switcher(p, x, y, name):
    tabs = panel(p, "Layout", x, y, 88, 40, "Panel", 9)
    for j, layout in enumerate(modes):
        on = layout == mode
        tone = "Ink" if on else "Muted"
        tab = box(tabs, layout, 4+j*40, 4, 40, 32, "Hover" if on else None, 6)
        if j:
            glyph(tab, 287578, 11, 7, 18, tone)
        else:
            native(tab, "Compact list", tone, *(rect(x, y, w, 2)
                   for y in (9, 15, 21) for x, w in [(11, 2), (16, 13)]))
        if not on:
            wire(tab, name, layout=layout)


def rail(f, saved, connected, home, add, settings):
    h = f["height"]
    r = box(f, "Servers", 0, 0, 64, h, "Rail")
    brand = box(r, "Home", 10, 10, 44, 44, "Hover", 12)
    glyph(brand, 8275, 11, 10, 22, "Mint")
    wire(brand, home)
    rule(r, 66, 12, 12)
    for j, i in enumerate(saved):
        y = 81+j*54
        wire(logo(r, i, 12, y, 40), home)
        if connected[i]:
            border(box(r, "Connected", 43, y+31, 12, 12, "Mint", 6), "Rail", 2)
    y = 81+54*len(saved)
    plus = panel(r, "Add server", 12, y, 40, 40)
    glyph(plus, 402280, 10, 10, 20)
    wire(plus, add)
    wire(glyph(r, 402423, 20, h-44, 24), settings)


def selector(p, i, profile, x, y, w, target, small=False, single=False):
    d = 36 if small else 40
    name = "Default profile · " + servers[i]
    if single or not all(handles[i]):
        item = box(p, name, x, y, w, d, None)
        target = None
    else:
        item = panel(p, name, x, y, w, d, "Raised", 8)
        glyph(item, 402285, w-26, (d-16)/2, 16)
    if profile == ask:
        if w > 160:
            glyph(item, 231593, 11, (d-18)/2, 18)
        left = 37 if w > 160 else 10
        label(item, ask, left, (d-20)/2, w-left-24, 5, "Ink")
    else:
        avatar(item, profile, 9, (d-24)/2, 24)
        label(item, profile, 41, (d-20)/2, 59, 5, "Ink")
        if w >= 192:
            label(item, account(i, profile), 99, (d-20)/2, w-122, 6, "Secondary")
    return wire(item, target)


def activity(p, i, x, y):
    for j, person in enumerate([402128, 402183][:2-i]):
        at(clone(p, node(person)), x+j*17, y, .24)
    label(p, ["3 in voice", "1 in voice"][i], x+50-17*i, y+2, 72, 6)


def connection(p, i, user, x, y, to, small, single):
    dot(p, x, y+6, user)
    if not user:
        label(p, "Disconnected", x+16, y, 112, 6)
        return
    text = account(i, user)
    title = text if small else "Connected as " + text
    width = (68 if i == 1 or user == "Studio" else 60) + (93 if not small else 0)
    label(p, title, x+16, y, width, 5, "Mint")
    if not single and all(handles[i]):
        here = box(p, "Switch profile now", x+16+width, y-7, 68, 34, None)
        label(here, "Switch…", 4, 7, 64, 5, "Ink")
        wire(here, to)


def more(p, i, x, y, target):
    trigger = box(p, "Manage " + servers[i], x, y, 36, 36, None)
    for j in range(3):
        box(trigger, "Dot", 9+7*j, 16, 4, 4, "Secondary", 2)
    wire(trigger, target)


def home(s, name, current="Tommy", pref="Tommy", *, small=False, saved=range(4),
         single=False, extra=None, rename=False, boot=None, work=None, work_pref=ask,
         norway=False, night=True):
    """One fixture drives both surfaces. Other servers keep their own memberships."""
    w, h = (760, 600) if small else (1280, 800)
    f = frame(s, name, w, h)
    users = [current, "Studio" if night else None, "Tommy" if norway else None, work]
    prefs = [pref, "Studio", "Tommy", work_pref]
    settings = "Your profiles" if name == "Home" else extra
    add = "Add server" if name == "Home" else None
    rail(f, saved, users, name, add, settings)
    x = 84 if small else 120
    right = w-(x-64)
    width = right-x
    if not small:
        top = box(f, "Home toolbar", 64, 0, w-64, 64, "Canvas")
        glyph(top, 227550, x-64, 22, 20)
        label(top, "Home", x-32, 22, 160, 5, "Ink")
        wire(glyph(top, 402107, right-186, 22, 20), settings)
        entry = label(top, "Your profiles", right-155, 22, 91, 5, "Ink")
        wire(entry, settings)
        rule(top, 63)
    total = sum(bool(users[i]) for i in saved)
    label(f, "Your servers", x, 20 if small else 88, 250, 2 if small else 1, "Ink")
    if not small:
        label(f, f"{len(saved)} saved   ·   {total} connected", x, 135, 290, 6)
    switcher(f, right-238, 16 if small else 101, name)
    button(f, "Add server", right-134, 16 if small else 101, 134, add, True, 402280, 40)
    y0 = 76 if small else 176
    rows = mode == "List"
    if rows:
        rh, head = (94, 40) if small else (90, 46)
        grid = panel(f, "Saved servers", x, y0, width, head+rh*len(saved))
        cols = [14, 199, 352] if small else [24, 350, 655]
        for title, col in zip(["Server", "Connection", "Default profile"], cols):
            label(grid, title, col, (head-20)/2, 135, 5, "Secondary")
    for j, i in enumerate(saved):
        title = "Friday Club" if not i and rename else servers[i]
        user = users[i]
        action = "Open" if user else "Connect"
        menu, change, switch, visit = None, None, None, None
        if i == 0 and name in states:
            menu = "Manage · " + name
            change = "Default · " + name
            if user:
                switch = "Switch · " + name
                visit = "Open · " + name
            else:
                visit = "Choose for this visit" if pref == ask else state(pref, pref)
        elif not i and single:
            menu = change = "Manage · " + name
            visit = "Open · " + name
        elif not i and name == "Two accounts":
            menu, change, switch = "Manage · Two accounts", "Default · Two accounts", "Switch · Two accounts"
        elif not i and name == "Small window":
            menu, change, switch = "Manage · Small", "Default · Small", "Switch · Small"
        elif not i and name == "Renamed":
            menu = "Manage · " + name
        elif name == "Home":
            menu = change = "Manage · " + title
            visit = ["", "Open · Night Shift", "CS connected", "Pick a Work profile"][i]
            if i == 3:
                change = "Default · Work"
        elif name.startswith("Work default · ") and i == 3:
            change = "Default · "+name
            visit = "Connect Work · "+work_pref
        elif name.startswith("Work as ") and i == 3:
            switch = "Switch · " + name
            menu = "Manage · " + name
        elif (name == "CS connected" and i == 2) or (name == "Night offline" and i == 1):
            menu = "Manage · " + name
            if not user:
                visit = "Home"
        if rows:
            bs = box(grid, title, 0, head+j*rh, width, rh, None)
            rule(bs, 0, 1, 1)
            d = 36 if small else 46
            logo(bs, i, cols[0], (rh-d)/2, d)
            text_x = cols[0]+d+(10 if small else 16)
            label(bs, title, text_x, rh/2-23, 137 if small else 230, 5 if small else 3, "Ink")
            label(bs, addresses[i], text_x, rh/2+3, 137 if small else 230, 7 if small else 6)
            cy = rh/2-10
            live = user and i < 2
            connection(bs, i, user, cols[1], cy-12 if live else cy, switch, small, single)
            if live:
                if small:
                    label(bs, ["3 in voice", "1 in voice"][i], cols[1]+16, cy+11, 90, 7)
                else:
                    activity(bs, i, cols[1]+16, cy+11)
            selector(bs, i, prefs[i], cols[2], (rh-(36 if small else 40))/2,
                     151 if small else 238, change, small=small, single=single)
            button(bs, action, width-(142 if small else 176), rh/2-18,
                   86 if small else 106, visit, h=36)
            more(bs, i, width-(46 if small else 56), rh/2-18, menu)
        else:
            gap, bh, art = (12, 216, 48) if small else (20, 252, 80)
            bw = (width-gap)/2
            bs = panel(f, title, x+(bw+gap)*(j%2), y0+(bh+gap)*(j//2), bw, bh)
            cover(bs, i, art)
            inset = 14 if small else 20
            d = 36 if small else 46
            logo(bs, i, inset, art+13, d)
            tx = inset+d+12
            label(bs, title, tx, art+10, 200, 3, "Ink")
            label(bs, addresses[i], tx, art+35, 200, 6)
            more(bs, i, bw-inset-30, art+16, menu)
            connection(bs, i, user, inset, art+65, switch, small, single)
            if user and i < 2:
                activity(bs, i, bw-inset-(112 if i == 0 else 95), art+63)
            rule(bs, art+97, inset, inset)
            if small:
                label(bs, "Default profile", inset, art+102, 180, 7)
                selector(bs, i, prefs[i], inset, bh-48, 186, change, small=True, single=single)
                button(bs, action, bw-inset-96, bh-48, 96, visit, h=36)
            else:
                label(bs, "Default profile", inset, bh-47, 110, 5)
                selector(bs, i, prefs[i], inset+112, bh-57, 228, change, single=single)
                button(bs, action, bw-inset-111, bh-57, 111, visit, h=40)
    bottom = y0 + (head+len(saved)*rh if rows else ((len(saved)+1)//2)*(bh+gap)-gap)
    by = bottom+(12 if small else 24)
    glyph(f, 227487, x, by+9, 20)
    label(f, "On startup", x+32, by+9, 94, 5, "Ink")
    startup = "Connect to "+boot if boot else "Show Home on this computer"
    label(f, startup, x+128, by+9, width-235, 6)
    target = "On startup" if name == "Home" else "On startup · "+name if boot else None
    wire(label(f, "Change…", right-92, by+9, 92, 5, "Secondary", align="right"), target)
    return f


def layer(s, name, base, back=None, dim=.68):
    src = frames[mode, base]
    f = frame(s, name, src["width"], src["height"])
    for c in kids(src):
        clone(f, c)
    shade = clone(f, node(402428))
    shade.update(width=f["width"], height=f["height"], opacity=dim)
    wire(shade, back or base)
    wire(f, back or base, "Escape")
    return f


def modal(s, name, base, title, height, back=None, w=484):
    f = layer(s, name, base, back)
    p = panel(f, title, (f["width"]-w)/2, (f["height"]-height)/2, w, height)
    label(p, title, 26, 22, w-76, 2, "Ink")
    wire(glyph(p, 229067, w-44, 26, 21), back or base)
    return p


def footer(p, action, to, back, width=174):
    x, y = p["width"]-26-width, p["height"]-64
    button(p, "Cancel", x-104, y, 92, back)
    button(p, action, x, y, width, to, True)


def pair(p, i, name, x, y, offset=116):
    avatar(p, name, x, y, 32)
    label(p, name, x+44, y+6, 70, 5, "Ink")
    label(p, account(i, name), x+offset, y+6, 110, 6)


def option(p, i, name, y, to, selected=False, x=10):
    row = box(p, name, x, y, p["width"]-2*x, 48, "Hover" if selected else None, 7)
    if name == ask:
        glyph(row, 231593, 16, 14, 20)
        label(row, name, 54, 14, 170, 5, "Ink")
    else:
        pair(row, i, name, 10, 8, 123)
    if selected:
        glyph(row, 260692, row["width"]-32, 14, 20, "Mint")
    return wire(row, to)


def dropdown(s, base, user, pref, small=False, i=0):
    name = "Default · " + ("Small" if small else "Work" if i == 3 and base == "Home" else base)
    f = layer(s, name, base, dim=.28)
    field = next(c for c in walk(f) if c["name"] == "Default profile · "+servers[i])
    border(field, "Focus", 2)
    if i == 3:
        x, y = (775, 255) if mode == "List" else (814, 381)
    elif small:
        x, y = (280, 189) if mode == "List" else (84, 287)
    else:
        x, y = (775, 295) if mode == "List" else (252, 419)
    p = panel(f, "Default profile choices", x, y, 350, 254, "Raised")
    heading(p, "Default for "+servers[i], 20, 16, 310)
    detail = ("You’ll stay connected as "+account(i,user)+". This applies next time on paired devices."
              if user else "Use this profile next time you connect from any paired device.")
    label(p, detail, 20, 46, 310, 6, lines=2)
    rule(p, 94, 12, 12)
    for j, person in enumerate(profiles+[ask]):
        to = ["Small window", "Small · Studio next", "Small · Ask next"][j] if small else state(user, person)
        if i == 3:
            to = "Home" if person == ask else "Work default · "+person
        elif base == "Two accounts":
            to = ["Two accounts", "First · Studio next", "First · Ask next"][j]
        option(p, i, person, 101+48*j, to, pref == person)


def switch_dialog(s, base, user, pref, small=False, work=False):
    i = 3 if work else 0
    other = profiles[1-profiles.index(user)]
    name = "Switch · " + ("Small" if small else base)
    p = modal(s, name, base, "Switch on " + servers[i] + "?", 400)
    target = "Work as " + other if work else ("Small · Studio now" if small else state(other, pref))
    if base == "Two accounts":
        target = "First · Studio now"
    for j, person in enumerate([user, other]):
        row = panel(p, person, 26, 76+64*j, 432, 56, "Raised", 8)
        label(row, ["From", "To"][j], 16, 18, 80, 6)
        pair(row, i, person, 110, 12)
    label(p, "Your drafts stay with " + account(i, user) +
          ". Any call on this server will end. Your other servers stay connected.", 26, 214, 432, 4, lines=3)
    default = pref if pref == ask else pref + "  " + account(i, pref)
    label(p, "Default stays", 26, 288, 118, 5)
    label(p, default, 144, 288, 282, 5, "Ink")
    footer(p, "Switch to " + account(i, other), target, base)


def picker(s, name, base, i, outcomes):
    p = modal(s, name, base, "Connect to " + servers[i], 290)
    label(p, "Choose a profile for this visit. We’ll ask again next time.", 26, 65, 432, 6)
    for j, person in enumerate(profiles):
        option(p, i, person, 101+j*54, outcomes[j], x=16)
        glyph(p, 227408, 428, 115+j*54)
    button(p, "Cancel", 370, 228, 88, base)


def manage(s, base, i, user, pref, *, only=False, small=False):
    key = ("Small" if small else base) if base != "Home" or not i else servers[i]
    name = "Manage · " + key
    f = layer(s, name, base, dim=.5)
    title = servers[i] if base != "Renamed" else "Friday Club"
    width = 414
    p = panel(f, "Manage " + title, f["width"]-width, 0, width, f["height"], "Panel", 0)
    heading(p, "Manage server", 24, 24, 292)
    wire(glyph(p, 229067, width-45, 26, 21), base)
    rule(p, 70)
    logo(p, i, 24, 94, 48)
    heading(p, title, 86, 94, 270)
    label(p, addresses[i], 86, 121, 278)
    rule(p, 164, 24, 24)
    live = "Connected as " + account(i, user) if user else "Disconnected"
    dot(p, 24, 196, user)
    label(p, live, 42, 190, 210, 5, "Mint" if user else "Secondary")
    if user and all(handles[i]) and not only:
        button(p, "Switch…", 286, 182, 104, "Switch · "+key if base in states or small or i == 3 or base == "Two accounts" else None, h=36)
    label(p, "Default profile", 24, 238, 170, 5, "Ink")
    if only or not all(handles[i]):
        pair(p, i, pref, 24, 273)
        label(p, "The only profile with an account here.", 24, 314, 360, 6)
    else:
        selector(p, i, pref, 24, 270, 366, "Default · "+key if base in states or small or base == "Two accounts" else None)
        label(p, "Applies next time on paired devices.", 24, 319, 360)
    rule(p, 357, 24, 24)
    close = None
    if base in states and not i:
        close = state(None, pref) if user else ("Choose for this visit" if pref == ask else state(pref, pref))
    if i == 1:
        close = "Night offline" if user else "Home"
    if i == 2:
        close = "Home" if user else "CS connected"
    if i == 3:
        close = "Home" if user else "Pick a Work profile"
    rows = [
        ("Disconnect" if user else "Connect", close),
        ("Join with another profile…", {"One server": "Create Studio", "Studio ready":"Join as Studio"}.get(base)),
        ("Connect on startup…", "On startup" if base == "Home" else None),
        ("Rename on this computer…", {"Home":"Rename", "Renamed":"Name saved"}.get(base) if not i else None),
        ("Remove from this computer…", "Remove Friday Games" if base=="Home" and not i else None),
    ]
    for j, (title, dest) in enumerate(rows):
        item = box(p, title, 12, 365+j*44, 390, 42, None)
        label(item, title, 12, 11, 330, 5, "Alert" if j==4 else "Ink")
        if j != 4:
            glyph(item, 227408, 352, 12)
        wire(item, dest)


def welcome(s, base, user, i=0):
    f = frame(s, "Open · "+(base if i == 0 else servers[i]))
    rail(f, [0] if base in ("One server", "Studio ready") else range(4),
         [user if not i else "Tommy", "Studio", None, None], base, None, None)
    wire(label(f, "Home", 95, 22, 58, 5, "Secondary"), base)
    label(f, " /     "+servers[i], 145, 22, 280, 5, "Ink")
    avatar(f, user, 1104, 16, 32)
    label(f, account(i, user), 1148, 22, 110, 5, "Ink")
    rule(f, 63, 64)
    body = panel(f, "Welcome", 256, 128, 832, 510)
    cover(body, i, 140)
    logo(body, i, 36, 164, 56)
    label(body, "Welcome to "+servers[i], 36, 248, 750, 1, "Ink")
    label(body, "Connected as "+account(i, user)+". Open #general to say hello, or choose a channel.",
          36, 308, 750, 4)
    label(body, "Voice stays off until you join a room.", 36, 342, 750, 4)
    button(body, "Open #general", 36, 420, 156, primary=True)
    button(body, "Open Channels", 206, 420, 156)
    wire(f, base, "Escape")


def field(p, name, value, y, dest=None):
    label(p, name, 26, y, 432, 5, "Ink")
    control = panel(p, name, 26, y+28, 432, 42, "Canvas", 8)
    label(control, value, 13, 10, 392, 5, "Ink" if not dest else "Muted")
    if dest:
        border(control, "Focus", 2)
        wire(control, dest)


def management(s):
    home(s, "Renamed", rename=True)
    manage(s, "Renamed", 0, "Tommy", "Tommy")
    for base, changed in [("Home", False), ("Renamed", True)]:
        name = "Name saved" if changed else "Rename"
        p = modal(s, name, base, "Rename on this computer", 278, "Manage · "+base)
        label(p, "Other people will still see Friday Games.", 26, 65, 432, 6)
        field(p, "Server name", "Friday Club" if changed else "Friday Games", 108,
              None if changed else "New name")
        footer(p, "Save", base, "Manage · "+base, 102)
    p = modal(s, "New name", "Home", "Rename on this computer", 278, "Manage · Home")
    label(p, "Other people will still see Friday Games.", 26, 65, 432, 6)
    field(p, "Server name", "Friday Club", 108)
    footer(p, "Save", "Renamed", "Manage · Home", 102)
    p = modal(s, "Remove Friday Games", "Home", "Remove Friday Games?", 286, "Manage · Home")
    label(p, "Disconnect @riska and remove this server from Home on this computer?",
          26, 74, 425, 4, lines=2)
    label(p, "Tommy and Studio keep their accounts on Friday Games. Your other servers stay connected.",
          26, 144, 425, 6, lines=2)
    footer(p, "Remove server", "Removed", "Manage · Home", 158)
    home(s, "Removed", saved=[1, 2, 3])


def startup(s):
    # Choosing a row saves one explicit device preference. Show Home clears it.
    choices = [(None, None)] + [(i, who) for i in range(4) for who in profiles if account(i, who)]

    def title(i, who):
        return "Home" if i is None else "Start · "+servers[i]+" · "+who

    for i, who in choices:
        base = title(i, who)
        if i is not None:
            home(s, base, boot=servers[i]+" as "+account(i, who))
        name = "On startup" if i is None else "On startup · "+base
        p = modal(s, name, base, "When Sideband starts", 600, w=526)
        label(p, "On this computer only. Choosing an account connects you automatically with voice off. Manual defaults stay the same.",
              26, 70, 476, 4, lines=2)
        for j, (server, person) in enumerate(choices):
            dest = title(server, person)
            selected = dest == base
            row = box(p, dest, 16, 145+54*j, 494, 50, "Hover" if selected else None, 8)
            if server is None:
                glyph(row, 227550, 15, 15, 20)
                label(row, "Show Home", 58, 15, 164, 5, "Ink")
            else:
                logo(row, server, 10, 9, 32)
                label(row, servers[server], 58, 15, 156, 5, "Ink")
                pair(row, server, person, 221, 9)
            if selected:
                glyph(row, 260692, 455, 15, 20, "Mint")
            wire(row, dest)
        rule(p, 532, 26, 26)
        button(p, "Cancel", 396, 546, 104, base)


def profile_dialog(s, name, base, both):
    p = modal(s, name, base, "Your profiles", 350 if both else 274)
    label(p, "Each profile has its own devices and backup.", 26, 65, 430, 6)
    for j, person in enumerate(profiles if both else profiles[:1]):
        row = panel(p, person, 26, 106+j*76, 432, 66, "Raised", 8)
        avatar(row, person, 14, 14, 38)
        label(row, person, 66, 11, 180, 5, "Ink")
        counts = "3 accounts" if base == "Home" else ("No accounts" if j else "1 account")
        label(row, counts, 66, 33, 190, 6)
        label(row, "Devices and backup", 261, 23, 164, 5)
    y = p["height"]-64
    rule(p, y-16, 26, 26)
    button(p, "Create profile", 26, y, 152, "Create Studio" if not both else None, True, 402280)
    button(p, "Link computer", 190, y, 144)
    button(p, "Restore", 346, y, 112)


def getting_started(s):
    f = frame(s, "First launch")
    rail(f, [], [], None, "First invitation", None)
    hero = panel(f, "Join a server", 380, 130, 584, 490)
    cover(hero, 1, 146)
    label(hero, "Welcome to Sideband", 36, 182, 512, 1, "Ink")
    label(hero, "Use an invitation or a server address to get started. You’ll choose your name before joining.",
          36, 246, 501, 4, lines=2)
    button(hero, "Add server", 36, 330, 155, "First invitation", True, 402280, 42)
    label(hero, "Already have a profile?", 36, 420, 186, 6)
    label(hero, "Link a computer or restore a backup", 198, 420, 320, 5, "Mint")
    for filled, name in enumerate(["First invitation", "Invitation entered"]):
        p = modal(s, name, "First launch", "Add server", 258)
        field(p, "Invitation or server address", "play.friday.games/i/t3wm" if filled else "Paste an invitation",
              80, None if filled else "Invitation entered")
        footer(p, "Find server", "First profile" if filled else "Invitation entered", "First launch", 136)
    p = modal(s, "First profile", "First launch", "Join Friday Games", 390, "Invitation entered")
    label(p, "play.friday.games   ·   Invitation accepted", 26, 66, 432, 6)
    field(p, "Profile name on your devices", "Tommy", 110)
    field(p, "Username on Friday Games", "riska", 210)
    footer(p, "Join with profile", "Open · One server", "Invitation entered")
    for name, profile_view in [("One server", "One profile"), ("Studio ready", "Two profiles")]:
        home(s, name, saved=[0], single=True, extra=profile_view)
        manage(s, name, 0, "Tommy", "Tommy", only=True)
        welcome(s, name, "Tommy")
        profile_dialog(s, profile_view, name, name == "Studio ready")
    for filled, name in enumerate(["Create Studio", "Studio named"]):
        p = modal(s, name, "One server", "Create profile", 314, "One profile")
        label(p, "A separate profile starts with no server accounts. You’ll stay connected as @riska.",
              26, 70, 432, 4, lines=2)
        field(p, "Profile name on your devices", "Studio" if filled else "Enter a name", 145,
              None if filled else "Studio named")
        footer(p, "Create profile", "Two profiles" if filled else "Studio named", "One profile", 148)
    for filled, name in enumerate(["Join as Studio", "New invitation"]):
        p = modal(s, name, "Studio ready", "Join Friday Games as Studio", 416, "Manage · Studio ready")
        label(p, "Studio needs its own account. Use a new invitation for this server. Tommy will stay connected.",
              26, 72, 430, 4, lines=2)
        field(p, "Invitation", "play.friday.games/i/e8qt" if filled else "Paste a new invitation", 140,
              None if filled else "New invitation")
        field(p, "Username on Friday Games", "studio", 240)
        footer(p, "Join as Studio", "Two accounts" if filled else "New invitation", "Manage · Studio ready")
    home(s, "Two accounts", saved=[0])
    manage(s, "Two accounts", 0, "Tommy", "Tommy")
    switch_dialog(s, "Two accounts", "Tommy", "Tommy")
    dropdown(s, "Two accounts", "Tommy", "Tommy")
    home(s, "First · Studio next", pref="Studio", saved=[0])
    home(s, "First · Ask next", pref=ask, saved=[0])
    home(s, "First · Studio now", current="Studio", saved=[0])
    p = modal(s, "Add server", "Home", "Add server", 258)
    field(p, "Invitation or server address", "Paste an invitation or enter a server address", 80, "Add example")
    footer(p, "Find server", "Add example", "Home", 134)
    p = modal(s, "Add example", "Home", "Friday Games is already saved", 270)
    label(p, "play.friday.games is on Home. You’re connected as @riska. Open this server to pick up where you left off.",
          26, 83, 432, 4, lines=3)
    footer(p, "Open Friday Games", "Open · Home", "Home", 186)

states = {
    "Home": ("Tommy", "Tommy"),
    "Studio next": ("Tommy", "Studio"),
    "Studio now": ("Studio", "Tommy"),
    "Studio now and next": ("Studio", "Studio"),
    "Tommy · Ask next": ("Tommy", ask),
    "Studio · Ask next": ("Studio", ask),
    "Offline · Tommy": (None, "Tommy"),
    "Offline · Studio": (None, "Studio"),
    "Offline · Ask": (None, ask),
}


def state(user, pref):
    return next(k for k, pair in states.items() if pair == (user, pref))


def other_servers(s):
    for i, name in enumerate(servers[1:], 1):
        manage(s, "Home", i, "Studio" if i==1 else None, ["","Studio","Tommy",ask][i])
    welcome(s, "Home", "Studio", 1)
    home(s, "Night offline", night=False)
    manage(s, "Night offline", 1, None, "Studio")
    home(s, "CS connected", norway=True)
    manage(s, "CS connected", 2, "Tommy", "Tommy")
    picker(s, "Pick a Work profile", "Home", 3, ["Work as Tommy", "Work as Studio"])
    dropdown(s, "Home", None, ask, i=3)
    for person in profiles:
        work_base = "Work default · "+person
        home(s, work_base, work_pref=person)
        dropdown(s, work_base, None, person, i=3)
        home(s, "Connect Work · "+person, work_pref=person, work=person)
        home(s, "Work as "+person, work=person)
        manage(s, "Work as "+person, 3, person, ask)
        switch_dialog(s, "Work as "+person, person, ask, work=True)


def small_window(s):
    home(s, "Small window", small=True)
    dropdown(s, "Small window", "Tommy", "Tommy", True)
    manage(s, "Small window", 0, "Tommy", "Tommy", small=True)
    switch_dialog(s, "Small window", "Tommy", "Tommy", small=True)
    home(s, "Small · Studio next", pref="Studio", small=True)
    home(s, "Small · Ask next", pref=ask, small=True)
    home(s, "Small · Studio now", current="Studio", small=True)


def comparison(s):
    f = frame(s, "Compare server layouts", 1600, 884)
    glyph(f, 8275, 42, 36, 32, "Mint")
    label(f, "Compare server layouts", 94, 30, 720, 1, "Ink")
    label(f, "On Friday Games, set Studio as the default. Then switch to @studio and see what changes.", 42, 96, 1270, 4)
    for j, layout in enumerate(modes):
        x = 42+772*j
        title = ["Compact list", "Server cards"][j]
        label(f, title, x, 166, 324, 2, "Ink")
        label(f, ["Scan accounts and defaults in columns.", "Recognize a server by its cover and activity."][j],
              x, 203, 559, 4)
        button_item = button(f, "Try "+layout.lower(), x+614, 174, 130, primary=True)
        wire(button_item, "Home", layout=layout)
        item = panel(f, title + " preview", x, 244, 744, 466, "Rail")
        at(clone(item, frames[layout,"Home"]), 2, 2, 740/1280)
        wire(item, "Home", layout=layout)
    label(f, "Try another starting point", 42, 750, 360, 3, "Ink")
    label(f, "Use L for list, C for cards and B to come back here.", 42, 788, 485, 6)
    for title, name, x, w, layout in [
        ("First launch", "First launch", 624, 140, "List"), ("Small window", "Small window", 780, 158, "List"),
        ("Manage server", "Manage · Home", 954, 150, "List"), ("Startup", "On startup", 1120, 120, "Cards"),
        ("Interaction notes", "Home and profile choices", 1256, 174, "Review"),
    ]:
        wire(button(f, title, x, 768, w), name, layout=layout)
    return f


def notes(s):
    f = frame(s, "Home and profile choices", 1220, 786)
    label(f, "Home and profile choices", 40, 30, 854, 1, "Ink")
    button(f, "Back to comparison", 952, 34, 218, "Compare server layouts")
    for j, (title, body, dest) in enumerate([
        ("Return to Home", "Select the Sideband mark to see saved servers. Keep live connections, calls and drafts. Restore the last layout and scroll position. Show activity only when it’s known.", "Home"),
        ("Change the default", "Offer accounts on this server and Ask each time. Apply to future manual connections on paired devices. A single membership doesn’t need a choice. Handle missing or conflicting defaults explicitly.", "Default · Home"),
        ("Switch now", "Name the destination account and server. Focus Cancel. Warn about active voice and sharing before ending them. Keep drafts, permissions and messages with the original account. Leave other servers connected.", "Switch · Studio next"),
        ("Use another profile", "Create or link a profile from Your profiles. To join a particular server, use its menu. Check invitations, registration rules and passwords. Never silently substitute another profile.", "Manage · Studio ready"),
        ("Manage one server", "Expose the address, connection, default, startup and local name together. When removing a server, confirm what leaves this computer. Keep the server accounts and profiles.", "Manage · Home"),
        ("Connect on startup", "One optional server and profile per computer. Start with voice off. Keep this choice separate from manual defaults. If verification or sign-in fails, show Home and explain what needs attention.", "On startup"),
        ("Keyboard and focus", "Move through servers in reading order. Enter or Space opens the focused control. Arrow keys move through choices. Escape closes the top surface and returns focus. Announce the updated account or default.", "Small window"),
        ("Compare the drafts", "List and Cards show the same servers. In Present, L and C jump to the matching state. B returns to the comparison. These shortcuts belong to the review only.", "Home"),
    ]):
        x, y = 40+(j%2)*582, 108+(j//2)*162
        rule_node = box(f, title, x, y, 554, 152, None)
        rule(rule_node, 0)
        heading(rule_node, title, 0, 15, 500)
        glyph(rule_node, 227408, 524, 20, 18, "Mint")
        label(rule_node, body, 0, 53, 523, 6, lines=4)
        wire(rule_node, dest, layout=modes[j%2])


index = section("Walkthrough index · Server home · #60", 0, 0)
plan = section("Interaction plan · Server home · #60, #193, #206", 1800, 0)
catalog = section("Join a server · Saved servers · #60", 0, 1080)
default = section("Join a server · Default profile · #60", 2800, 1080)
switch = section("Chat and voice · Switch now · #60", 5600, 1080)
manage_group = section("Join a server · Manage server · #60", 8400, 1080)
opened = section("Chat and voice · Return home · #60", 0, 9760)
local = section("Join a server · Local server changes · #60", 2800, 9760)
boot = section("Join a server · Startup · #193", 5600, 9760)
narrow = section("Join a server · Small window · #60", 8400, 9760)
first = section("Join a server · First and second profiles · #60, #206", 0, 17280)
others = section("Join a server · Other servers · #60", 2800, 17280)
for mode in modes:
    for base, (user, pref) in states.items():
        home(catalog, base, user, pref)
        dropdown(default, base, user, pref)
        manage(manage_group, base, 0, user, pref)
        if user:
            switch_dialog(switch, base, user, pref)
            welcome(opened, base, user)
    picker(catalog, "Choose for this visit", "Offline · Ask", 0, ["Tommy · Ask next", "Studio · Ask next"])
    profile_dialog(opened, "Your profiles", "Home", True)
    management(local)
    startup(boot)
    other_servers(others)
    small_window(narrow)
    getting_started(first)

mode = "Review"
start = comparison(index)
notes(plan)
for (layout, name), f in frames.items():
    if layout in modes:
        wire(f, name, "c" if layout=="List" else "l", modes[1-modes.index(layout)])
    if f is not start:
        wire(f, "Compare server layouts", "b", "Review")
for item, target, key in wires:
    link(item, frames[target], key)
for layout, name, title, detail in [
    ("Review", "Compare server layouts", "Compare server layouts", "Choose either preview. Use L and C to compare the same state. Press B to return."),
    ("List", "Home", "Compact list", "Choose the default for Friday Games, then try Switch or the three dots."),
    ("Cards", "Home", "Server cards", "Choose the default for Friday Games, then try Switch or the three dots."),
    ("Cards", "First launch", "First server", "Join Friday Games, open Home, create Studio and join again."),
    ("Cards", "Small window", "Small window", "Compare both layouts in a 760 × 600 window."),
]:
    page["flows"].append(dict(start=frames[layout, name]["id"], name=title, description=detail))

# Every state must be reachable in Present, and all interactions stay on the draft.
seen, queue = set(), [start["id"]]
while queue:
    source = queue.pop()
    if source in seen:
        continue
    seen.add(source)
    for item in walk(node(source)):
        for event in item.get("interactions", []):
            queue.append(event["actions"][0]["dest"])
missing = [key for key, obj in frames.items() if obj["id"] not in seen]
assert not missing, missing
assert len(seen) == len(frames)

if "--approve" in sys.argv:
    # Keep the review comparison and both alternatives. Launch Home in cards.
    owners = {}
    for group in kids(page):
        topic, title = group["name"].removeprefix("→ ").split(" · ", 1)
        dest = pages[topic]
        y = max(c.get("transform", [0]*6)[5] + c.get("height", 0) for c in kids(dest))
        group.update(name="Server home · "+title.removeprefix("Server home · "), parent=dest["id"])
        at(group, 0, y+180)
        dest["children"].append(group["id"])
        for f in kids(group):
            owners[f["id"]] = dest
    for flow in page["flows"]:
        dest = owners[flow["start"]]
        dest["flows"].append(flow)
    pages["Join a server"]["flows"].insert(0, dict(
        start=frames["Cards", "Home"]["id"], name="Home · Your servers",
        description="Cards open first. Use the layout control to switch to list. Remember the last layout on this computer."))
    doc["pages"].remove(page["id"])
    del nodes[str(page["id"])]
    doc["current_page"] = pages["Join a server"]["id"]
save()
