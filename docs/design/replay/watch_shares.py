"""Member-row states and native viewer entry points for the #102 prototype."""

from copy import deepcopy


def build(ui):
    node, clone, at, text = (ui[k] for k in ("node", "clone", "at", "text"))
    screen, flow, link = (ui[k] for k in ("screen", "flow", "link"))
    group = ui["section"](1, "Watching screen shares · #102", 0, 3740, 3120, 1900)
    source = ui["watch_source"]
    colors = {
        v["name"]: (v["id"], next(iter(v["values"].values()))["value"])
        for v in ui["doc"]["variables"]["variables"]
        if v["collection"] == "VariableCollectionId:1" and v["resolvedType"] == "color"
    }

    def paint(item, name, channel="fill"):
        token, color = colors[name]
        item.setdefault("bound", {})[channel] = token
        item[channel + "s"] = [dict(type="solid", color=color, opacity=1, visible=True, blend="normal")]

    def box(parent, label, x, y, w, h, fill, radius):
        shape = at(clone(11294, parent, empty=True), x, y)
        shape.update(name=label, width=w, height=h)
        shape["corners"]["radii"] = [radius] * 4
        paint(shape, fill)
        return shape

    def control(row, label, x, y, width, height, fill, ink, edge, focus):
        radius = 4 if label == "LIVE" else 8
        if focus:
            box(row, "Focus ring", x - 2, y - 2, width + 4, height + 4, "Focus", radius + 2)
        button = box(row, label, x, y, width, height, fill, radius)
        if edge:
            paint(button, edge, "stroke")
        title = text(clone(11296, button), label, width)
        at(title, 0, 0)
        title.update(height=height)
        title.pop("styles")
        style = title["style"]
        style.pop("style_id")
        style["line_height"]["value"] = height
        style["font_size"] = 10 if label == "LIVE" else 13
        if label == "LIVE":
            style["font_style"] = "Bold"
        paint(title, ink)
        return button

    def share(parts, state, roster=False):
        own = state == "Your share"
        if roster:
            # Remove the focused member state inherited from the #61 example.
            alex = parts[11314]
            for field in ("fills", "strokes", "bound"):
                alex.pop(field)
            paint(parts[11317], "Panel")
            paint(parts[11318], "Mint")
            parts[11318]["name"] = "online"
            text(parts[11300], "@mina.s", 104)
            text(parts[11320], "@alex · you")
            key = 11314 if own else 11294
        else:
            text(parts[44142], "@mina.s", 46)
            key = 44150 if own else 44138
        if state == "Share ended":
            return []
        row = parts[key]
        # Reserve the lower edge for LIVE, clear of initials and the speaking
        # ring. Presence stays attached to the top right of the same avatar.
        if roster:
            at(parts[key + 1], 8, 3)
            at(parts[key + 2], 8, 11)
            at(parts[key + 3], 34, 1)
            at(parts[key + 4], 36, 3)
            parts[key + 5]["width"] = 132 if not own else 220
            x, y = 10, 40
        else:
            at(parts[key + 1], 13, 1).update(width=26, height=26)
            at(clone(11297, row), 31, 0)
            dot = parts[key + 5]
            row["children"].remove(dot["id"])
            row["children"].append(dot["id"])
            at(dot, 33, 2).update(width=8, height=8)
            x, y = 10, 28
        focused = state == "Focus"
        badge = control(row, "LIVE", x, y, 32, 14, "Coral", "On coral", None, focused)
        if own:
            return []
        label, width, fill, ink, edge = {
            "Ready": ("Watch", 62, "Raised", "Ink", "Muted"),
            "Hover": ("Watch", 62, "Hover", "Ink", "Secondary"),
            "Focus": ("Watch", 62, "Raised", "Ink", "Muted"),
            "Opening": ("Opening…", 86, "Raised", "Secondary", "Edge"),
            "Watching": ("Watching", 84, "Voice tint", "Mint", "Mint"),
            "Outside voice": ("Join to watch", 104, "Panel", "Muted", "Edge"),
        }[state]
        button = control(row, label, row["width"] - width - 6, (row["height"] - 32) / 2,
                         width, 32, fill, ink, edge, focused)
        return [badge, button]

    # Full contexts use the new room header, including the Members control.
    desktops = {}
    for col, state in enumerate(("Ready", "Watching")):
        label = "Watch" if state == "Ready" else state
        parts = screen(group, source[44011]["id"], f"{label} · Channels", 40 + col * 1480, 40)
        by_source = {k: parts[v["id"]] for k, v in source.items() if v["id"] in parts}
        desktops[state] = by_source, share(by_source, state)

    # Pair the same state in the actual 240 px channel list and 310 px
    # Members sheet. Clip the sidebar to the voice-room part of the list.
    panels = {}
    states = ("Ready", "Hover", "Focus", "Opening", "Watching", "Outside voice", "Your share", "Share ended")
    for index, state in enumerate(states):
        x, y = 40 + index % 4 * 740, 990 + index // 4 * 442
        sidebar = at(clone(44100, group, empty=True), x, y)
        sidebar.update(name=f"Channels · {state}", height=376)
        parts = {}
        for key in (44118, 44119, 44123, 44124, 44138, 44144, 44150, 44125):
            if key == 44150 and state == "Outside voice":
                continue
            entry = clone(key, sidebar, parts=parts)
            entry["transform"][5] -= 288
        if state == "Outside voice":
            text(parts[44124], "2")
            parts[44125]["transform"][5] -= 44
        panels["Channels", state] = sidebar, share(parts, state)
        members = screen(group, 11287, f"Members · {state}", x + 274, y)
        for key in (11287, 11289):
            members[key]["interactions"] = deepcopy(node(key)["interactions"])
        panels["Members", state] = members[11287], share(members, state, roster=True)

    for surface in ("Channels", "Members"):
        opening = panels[surface, "Opening"][0]
        for state in ("Ready", "Hover", "Focus"):
            for hit in panels[surface, state][1]:
                link(hit, opening)
        link(opening, panels[surface, "Watching"][0])
        opening["interactions"][0]["trigger"] = {"type": "afterDelay", "ms": 900}

    ready, targets = desktops["Ready"]
    for target in targets:
        link(target, desktops["Watching"][0][44011])
    for state, (parts, _) in desktops.items():
        opener = parts[44029]
        opener["interactions"] = deepcopy(node(11043)["interactions"])
        opener["interactions"][0]["actions"][0]["dest"] = panels["Members", state][0]["id"]
    flow(ready[44011], "Choose LIVE or Watch beside Mina, or open Members to watch from the roster. Watching brings the native viewer forward.")
    flow(panels["Channels", "Ready"][0], "Choose LIVE or Watch for Mina. Opening changes to Watching when the viewer is ready.")
