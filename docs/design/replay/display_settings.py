"""Display settings and light surfaces for #155. All changes stay in the draft."""
from datetime import datetime

LIGHT = {
    "Canvas": "f7f7f5", "Rail": "ebece9", "Panel": "f1f2ef", "Raised": "ffffff",
    "Hover": "e6e8e5", "Edge": "b5bcb9", "Ink": "1a2026", "Secondary": "37444d",
    "Muted": "55636e", "Mint": "165c4e", "Voice tint": "d8eee8",
    "Rose tint": "f7e1e1", "Alert": "862c34", "Focus": "185da4",
}
THEMES = ("Dark", "Light", "Match system")
SIZES = ("90%", "100%", "110%", "125%")
CLOCKS = ("12-hour", "24-hour", "Match system")
DENSITIES = ("Comfortable", "Compact")


def rgb(code):
    return dict(zip("rgb", (int(code[i:i+2], 16)/255 for i in (0, 2, 4))), a=1)


def build(api):
    node, clone, at, paint = api.node, api.clone, api.at, api.paint
    label, box, icon, dot = api.label, api.box, api.icon, api.dot
    link, frames, flow = api.link, api.frames, api.flow
    colors = {ref: name for name, (ref, _) in api.colors.items()}

    def walk(item):
        yield item
        for key in item.get("children", []):
            yield from walk(node(key))

    def find(item, name):
        return next(child for child in walk(item) if child["name"] == name)

    def light(root):
        # Leave shared variables, server artwork and the two fixed swatches alone.
        def apply(item, accent=False):
            if item["name"].startswith(("Cover image ·", "Theme preview ·")):
                return
            accent |= item["name"] == "Welcome content"
            for field in ("fill", "stroke"):
                token = colors.get(item.get("bound", {}).get(field))
                code = LIGHT.get(token)
                if accent and token == "Avatar lilac":
                    code = "675081"
                if code:
                    del item["bound"][field]
                    item[field+"s"][0]["color"] = rgb(code)
            for run in item.get("runs", []):
                for fill in run["style"].get("fills") or []:
                    if fill["color"] == api.colors["Avatar lilac"][1] and accent:
                        fill["color"] = rgb("675081")
                    elif fill["color"] == api.colors["Ink"][1]:
                        fill["color"] = rgb(LIGHT["Ink"])
            for key in item.get("children", []):
                apply(node(key), accent)
        apply(root)

    def resize(item, scale):
        """Keep the samples editable and scale the text, icons and targets together."""
        if scale == 1:
            return
        for child in walk(item):
            if child is not item and "transform" in child:
                child["transform"][4:] = [t*scale for t in child["transform"][4:]]
            for field in ("width", "height"):
                child[field] *= scale
            if "corners" in child:
                child["corners"]["radii"] = [r*scale for r in child["corners"]["radii"]]
            if "stroke" in child:
                child["stroke"]["weight"] *= scale
            if child["type"] == "text":
                style = child["style"]
                style["font_size"] *= scale
                style["line_height"]["value"] *= scale
                style["style_id"] = None
                child.get("styles", {}).pop("text", None)
            if "network" in child:
                for point in child["network"]["vertices"]:
                    point["x"] *= scale
                    point["y"] *= scale
                for edge in child["network"]["segments"]:
                    for field in ("ta", "tb"):
                        edge[field] = [v*scale for v in edge[field]]

    def preview(card, title, width):
        """A tiny editable channel and two messages. Split the same view for system."""
        width -= 14
        inset = box(card, "Theme preview · "+title, 7, 7, width, 44, "Canvas", radius=5)
        for is_light in ([False, True] if title == "Match system" else [title == "Light"]):
            dx = width/2 if is_light and title == "Match system" else 0
            fragment = box(inset, "Light" if is_light else "Dark", dx, 0,
                           width/2 if title == "Match system" else width, 44, "Canvas", radius=0)
            rail = width*.26
            box(fragment, "Sidebar", -dx, 0, rail, 44, "Hover", radius=0)
            box(fragment, "Selected", 5-dx, 8, rail-10, 5, "Mint", radius=2.5)
            for y in (19, 29):
                box(fragment, "Room", 5-dx, y, rail*.58, 4, "Muted", radius=2)
            for i, (token, fraction) in enumerate((("Avatar sage", .5), ("Avatar clay", .71))):
                x, y = rail+7-dx, 7+18*i
                dot(fragment, x, y, 11, token)
                box(fragment, "Author", x+16, y+1, 19, 3, "Ink", radius=1.5)
                box(fragment, "Message", x+16, y+7, (width-rail)*fraction, 3, "Muted", radius=1.5)
            if is_light:
                light(fragment)
            for item in walk(fragment):
                item.pop("bound", None)

    def focus(parent, x, y, w, h):
        ring = at(clone(36905, parent), x-4, y-4)
        ring.update(width=w+8, height=h+8)

    def choices(parent, title, y, options, selected, targets, keyboard=False):
        width = parent["width"]-8
        label(parent, title, 4, y, 180, 38856)
        hint = {SIZES: "Text and controls", CLOCKS: "6:07 PM" if selected == "12-hour" else "18:07"}.get(options)
        if hint:
            label(parent, hint, 4+width-170, y, 170, 38868, "Secondary")["align_h"] = "right"
        step = (width+8)/len(options)
        w = step-8
        h = {THEMES: 86, DENSITIES: 66}.get(options, 38)
        for i, option in enumerate(options):
            active = option == selected
            x = 4+i*step
            if keyboard and active:
                focus(parent, x, y+27, w, h)
            choice = box(parent, option+(" · selected" if active else ""), x, y+27, w, h,
                         "Voice tint" if active else "Panel", edge="Mint" if active else "Edge")
            choice["stroke"] = dict(weight=1.5 if active else 1, align="inside")
            link(choice, targets.get((title, option)))
            token = "Mint" if active else "Ink"
            if options == THEMES:
                preview(choice, option, w)
                label(choice, option, 10, 57, w-30, 38856, token)
                if active:
                    icon(choice, "Selected", w-22, 63, "Mint", [(0, 4), (4, 8), (12, 0)])
            elif options == DENSITIES:
                # One sample per spacing choice, with identical text size.
                for j, color in enumerate(("Avatar sage", "Avatar clay")):
                    space = 24 if not i else 17
                    top = (h-space-12)/2+j*space
                    dot(choice, 11, top, 12, color)
                    box(choice, "Line", 28, top+4, 23-6*j, 4, token, radius=2)
                label(choice, option, 62, 23, w-76, 38856, token)
                if active:
                    icon(choice, "Selected", w-26, 29, "Mint", [(0, 4), (4, 8), (12, 0)])
            else:
                label(choice, option, 0, 9, w, 38867, token)
                if active:
                    box(choice, "Selection mark", (w-24)/2, h-5, 24, 2, "Mint", radius=1)

    settings = api.section(8644, "Display", 0, 0, 4, 4, "#155")
    settings.update(width=3608, height=2580)
    skip = tuple(node(52676)["children"][3:])+(52691,)

    def display(slot, key, state, *, theme="Dark", size="100%", clock="24-hour",
                density="Comfortable", system_light=False, keyboard=False, end=False,
                wide=False, targets=None, close="back"):
        scale = int(size[:-1])/100
        w = min(852, (1440 if wide else 760)/scale-40)
        h = min(556, (900 if wide else 600)/scale-32)
        picker = w+40 <= 650
        parts = api.screen(settings, slot, key, "Display · "+state, 52676,
                           skip=skip+((52682,) if picker else ()))
        frame = parts[52676]
        at(frame, 40+892*(slot % 4), 40+640*(slot//4))
        frame.update(width=w, height=h)
        parts[52677]["width"] = parts[52681]["width"] = w
        at(parts[52679], w-46, 9)
        link(parts[52679], close)
        if picker:
            label(frame, "Settings section", 16, 62, 200)
            select = box(frame, "Settings section · Display", 16, 85, w-32, 36, "Panel", edge="Edge")
            label(select, "Display", 12, 8, 164, 38856)
            icon(select, "Choose section", w-62, 15, "Secondary", [(0, 0), (6, 6), (12, 0)])
            left, top, right = 16, 130, 16
        else:
            nav = parts[52682]
            nav["height"] = parts[52683]["height"] = h-54
            if wide:
                nav["width"] = 230
                for child in nav["children"][1:]:
                    node(child)["width"] += 12
                at(parts[52683], 229, 0)
            api.settings_nav(nav, "Display", audio="light-audio" if theme=="Light" or system_light else "mic-audio")
            left, top, right = nav["width"]+24, 54, 24
        viewport = box(frame, "Scrollable settings", left-4, top, w-left-right+8, h-top, "Canvas", radius=0)
        content_h = 498
        body = box(viewport, "Display choices", 0, min(0, h-top-content_h) if end else 0,
                   viewport["width"], content_h, "Canvas", radius=0)
        frame["children"].remove(parts[52707]["id"])
        body["children"].append(parts[52707]["id"])
        parts[52707]["parent"] = body["id"]
        api.text(at(parts[52707], 4, 18), "Display", 146)
        label(body, "On this device", body["width"]-180, 24, 176, 38868, "Secondary")["align_h"] = "right"
        for title, y, options, value in (("Theme", 65, THEMES, theme), ("Text size", 198, SIZES, size),
                                          ("Time format", 284, CLOCKS, clock),
                                          ("Message spacing", 370, DENSITIES, density)):
            choices(body, title, y, options, value, targets or {}, keyboard and title == "Theme")
        if h-top < content_h:
            thumb = (h-top)**2/content_h
            box(frame, "Scroll position", w-7, h-thumb-4 if end else top+4, 4, thumb-8, "Muted", radius=2)
        if theme == "Light" or system_light:
            light(frame)
        resize(frame, scale)

    # Keep a short route for each control, plus a complete light → time → spacing walkthrough.
    def options(theme=None, clock=None, density=None, sizes=False):
        result = {}
        for title, group in (("Theme", theme), ("Time format", clock), ("Message spacing", density)):
            for value, target in (group or {}).items():
                result[title, value] = target
        if sizes:
            result.update({("Text size", k): v for k, v in
                           zip(SIZES, ("small", "display", "large", "largest"))})
        return result

    normal = {"Dark": "display", "Light": "light", "Match system": "system"}
    times = {"12-hour": "time", "24-hour": "display", "Match system": "local"}
    density = {"Comfortable": "display", "Compact": "dense"}
    display(0, "display", "Dark", targets=options(normal, times, density, True), close="chat-dark")
    display(1, "light", "Light", theme="Light", close="chat-light",
            targets=options(normal, {"12-hour": "light-time"}, {"Compact": "light-dense"}))
    display(2, "system", "Match system in dark", theme="Match system", targets=options(normal))
    display(3, "system-light", "Match system in light", theme="Match system",
            system_light=True, targets=options(normal))
    display(4, "small", "90%", size="90%", targets=options(sizes=True))
    display(5, "large", "110%", size="110%", targets=options(sizes=True))
    display(6, "largest", "125% at 760 × 600", size="125%", targets=options(sizes=True))
    display(7, "scrolled", "125% scrolled", size="125%", end=True, targets=options(sizes=True))
    display(8, "time", "12-hour", clock="12-hour", targets=options({"Light": "light-time"}, times))
    display(9, "local", "System clock", clock="Match system", targets=options(clock=times))
    display(10, "dense", "Compact", density="Compact", close="chat-dense",
            targets=options({"Light": "light-dense"}, density=density))
    display(11, "keyboard", "Keyboard focus", keyboard=True, wide=True, targets=options(normal, times, density, True))
    display(12, "light-time", "Light · 12-hour", theme="Light", clock="12-hour",
            targets=options({"Dark": "time"}, {"24-hour": "light"}, {"Compact": "both"}))
    display(13, "light-dense", "Light · Compact", theme="Light", density="Compact",
            targets=options({"Dark": "dense"}, {"12-hour": "both"}, {"Comfortable": "light"}))
    display(14, "both", "Light · 12-hour · Compact", theme="Light", clock="12-hour", density="Compact",
            close="chat-both", targets=options(clock={"24-hour": "light-dense"}, density={"Comfortable": "light-time"}))
    api.screen(settings, 15, "light-audio", "Light · Audio", frames["mic-audio"]["id"])
    sample = at(frames["light-audio"], 40+3*892, 1960)
    link(find(sample, "Display"), "light")
    link(find(sample, "Close settings"), "back")
    light(sample)
    flow("display", "Choose Light, then 12-hour and Compact. Close Settings to see the same messages.")
    flow("system-light", "The OS switched to light. Match system remains selected.")
    flow("scrolled", "The bottom of Display at 125% on a 760 × 600 window. Choose 100% to restore.")
    flow("keyboard", "Tab focuses the selected theme. Arrow keys choose a theme and update the window.")

    examples = api.section(1, "Display in chat", 0, 2700, 4, 3, "#155")
    examples.update(width=3000, height=1920)

    def chat(slot, key, title, settings_key, *, bright=False, dense=False, twelve=False):
        parts = api.screen(examples, slot, key, title, 34102, skip=(34114, 34395, 34266))
        frame = parts[34102]
        at(frame, 40+1480*(slot%2), 40+940*(slot//2))
        nav = at(clone(47435, frame, parts=parts, skip=(48030, 48034)), 64, 0)
        clone(55651, nav, parts=parts)
        at(clone(34123, nav), 14, 170)
        link(parts[48063], settings_key)
        if bright and not dense:
            link(parts[48026], "welcome")
            link(parts[55656], "room")
        for i, (message, time) in enumerate(((34215, 34220), (34238, 34243), (34275, 34280))):
            if twelve:
                date = datetime.strptime(node(time)["characters"], "%H:%M")
                api.text(parts[time], date.strftime("%I:%M %p").lstrip("0"), 75)
            if dense:
                parts[message]["transform"][5] -= i*28
                for child in parts[message]["children"]:
                    pos = node(child)["transform"]
                    if pos[5] >= 25:
                        pos[5] -= 4 if pos[5] == 25 else 8
        if dense:
            for k in (34272, 34273, 34274):
                parts[k]["transform"][5] -= 44
        if bright:
            light(frame)

    chat(0, "chat-dark", "Chat · Comfortable", "display")
    chat(1, "chat-light", "Light · Comfortable", "light", bright=True)
    chat(2, "chat-dense", "Chat · Compact", "dense", dense=True)
    chat(3, "chat-both", "Light · Compact · 12-hour", "both", bright=True, dense=True, twelve=True)
    flow("chat-dark", "Open Personal settings to compare theme and spacing.")

    gallery = api.section(1, "Light theme", 0, 4740, 4, 2, "#155")
    gallery.update(width=4480, height=1640)

    def example(slot, key, name, source, skip=()):
        parts = api.screen(gallery, slot, key, "Light · "+name, source, skip)
        at(parts[source], 40+(1480*slot if slot<3 else 800*(slot-3)), 40 if slot<3 else 980)
        light(parts[source])
        return parts

    parts = example(0, "welcome", "Welcome", 55613)
    link(parts[55743], "chat-light")
    link(parts[55746], "room")
    link(parts[55682], "light")
    api.text(parts[55677], "Push-to-talk", 184)
    flow("welcome", "Open Green Room chat, join voice and see Mina’s screen share.")
    parts = example(1, "room", "Before voice", 47363)
    link(parts[47484], "sharing")
    api.text(parts[47483], "Push-to-talk · After joining, hold Space to speak.", 1092)
    link(parts[48026], "welcome")
    link(parts[48063], "light")
    source = frames["mic-desktop"]
    member = find(source, "Member · Mina")
    parts = example(2, "sharing", "In voice and screen sharing", source["id"], (member["id"],))
    frame = frames["sharing"]
    mina = at(clone(46551, parts[member["parent"]]), *member["transform"][4:])
    light(mina)
    link(find(frame, "Audio"), "light-audio")
    link(find(frame, "Leave"), "room")
    link(find(frame, "Share screen"), "sources")
    link(find(frame, "Settings wide"), "light")

    parts = example(3, "reactions", "Reactions and focus", 34398)
    link(parts[34464], "who")
    link(parts[34470], "picker")
    flow("reactions", "Open the thumbs-up count for the reaction list or the custom emoji picker sample.")
    parts = example(4, "picker", "Emoji picker", 35112)
    link(parts[35171], "reactions")
    parts = example(5, "who", "Who reacted", 36029)
    link(parts[36122], "reactions")
    parts = example(6, "toast", "Reaction limit toast", 35442)
    link(parts[35568], "reactions")
    flow("toast", "Dismiss the toast to see keyboard focus on a reaction.")
    parts = example(7, "remove", "Remove emoji", 36900)
    link(parts[36906], "picker")
    flow("remove", "Keep emoji returns to the picker.")

    # Existing share source dialog, before a source has been picked.
    dialog = box(gallery, "Light · Choose what to share", 3740, 980, 660, 612, "Panel", edge="Edge", radius=16)
    frames["sources"] = dialog
    label(dialog, "SCREEN SHARE", 24, 22, 180, 52708, "Secondary")
    label(dialog, "Choose what to share", 24, 46, 480, 52707, "Ink")
    link(at(clone(52679, dialog), 600, 24), "sharing")
    label(dialog, "Choose a display or window. Only video is shared. Your microphone stays controlled by voice settings.",
          24, 92, 606, 34221, "Ink")["height"] = 48
    label(dialog, "macOS may ask for Screen Recording access. Allow Sideband in System Settings → Privacy & Security, then reopen the picker. On Wayland, choose and approve a source in the system dialog when sharing starts.",
          24, 151, 606, 38868)["height"] = 60
    api.button(dialog, "Refresh sources", 24, 220, 156)
    label(dialog, "Source", 24, 270, 100, 38856)
    for index, (title, kind) in enumerate([("Built-in display", "display"), ("Night Shift", "window")]):
        row = box(dialog, title, 24, 298+index*66, 612, 58, "Raised")
        dot(row, 14, 21, 16, "Muted")
        dot(row, 16, 23, 12, "Raised")
        label(row, title, 44, 8, 500, 38856)
        label(row, kind, 44, 30, 110, 52708, "Muted")
    label(dialog, "Quality", 24, 449, 86, 38856)
    quality = box(dialog, "Quality", 102, 441, 180, 36, "Raised", edge="Edge")
    label(quality, "1080p · 30 FPS", 12, 8, 135, 38856)
    icon(quality, "Select quality", 152, 15, "Secondary", [(0, 0), (6, 6), (12, 0)])
    box(dialog, "Show cursor · checked", 24, 496, 18, 18, "Mint", radius=4)
    icon(dialog, "Checked", 27, 501, "Canvas", [(0, 3), (4, 7), (12, 0)])
    label(dialog, "Show cursor", 54, 495, 124, 38856)
    api.button(dialog, "Cancel", 335, 552, 96, "sharing")
    api.button(dialog, "Share selected source", 443, 552, 193, primary=True, disabled=True)
    light(dialog)

    guide = api.section(1849, "Display preferences", 3700, 0, 1, 2, "#155")
    guide.update(width=920, height=1190)
    api.board(guide, 40, 40, "Display on this device", [
        ("Choose a display", "Open Personal settings → Display. The four choices apply immediately on this computer. Close or Escape keeps the change and returns focus to the opener."),
        ("Follow the system", "Start with Dark. Match system follows changes while Sideband is open. Apply the saved theme to the window frame and web content before the first paint."),
        ("Use the keyboard", "Tab visits each group once. Arrow keys move the checked option and apply it. Keep focus on that option through a theme or size change. Announce its label and state."),
        ("Keep personal preferences separate", "Emoji and GIF motion follow reduced motion. Skin tone stays in the emoji picker for each server. Display preferences stay on this device across profiles and restarts."),
    ])
    api.board(guide, 40, 610, "Size, time and message spacing", [
        ("Fit the whole interface", "Start at 100%. Text, controls and focus rings scale together. At 125% in a 760 × 600 window the section picker stays above a scrolling settings panel."),
        ("Use one clock", "Start at 24 hours. Show 18:07 or 6:07 PM for the same instant. Match system uses the local clock and date format. Keep Welcome events in each member’s time zone."),
        ("Read a conversation", "Start with Comfortable. Compact reduces the gaps around each message. Preserve avatar, author, timestamp, attachments, reaction targets and reading position."),
        ("Try the prototype", "From Dark, select Light, 12-hour and Compact. Close to compare chat. The prototype links selected examples. The app combines all choices independently."),
    ])
