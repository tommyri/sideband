"""Microphone controls and voice vocabulary for the shared Display review."""


def build(api):
    clone, at, text, label = api.clone, api.at, api.text, api.label
    section, screen, flow, link = api.section, api.screen, api.flow, api.link
    button, box, paint = api.button, api.box, api.paint
    chat = section(1, "Speaking in voice", 0, 6400, 4, 3)
    chat["height"] = 2260
    settings = section(8644, "Talking mode", 0, 8780, 4, 4)
    guide = section(1849, "Microphone controls", 3360, 6400, 1, 2)
    guide.update(width=920, height=1180)
    vocabulary = section(1, "Voice connection", 3360, 7700, 1, 3, issue="#131")
    states = section(1, "Voice controls", 3360, 9780, 1, 1)
    states["height"] = 508

    def status(dock, value):
        """Passive status, with the same width reserved as the retired control."""
        x = 865 if dock["width"] > 760 else 185
        if value == "Set up key":
            button(dock, value, x, 21, 110, "mic-record")
        elif value == "Transmitting":
            api.dot(dock, x+2, 35, 8, "Mint")
            label(dock, value, x+15, 29, 95, 38856, "Mint")
        elif value in ("Voice activation", "Key unavailable"):
            label(dock, value, x, 29, 110, token="Secondary")["align_h"] = "center"
        else:
            label(dock, value, x, 29, 110, 38867, "Secondary")

    def compact(slot, key, name, state, audio, *, group=chat):
        items = screen(group, slot, key, name, 50074, skip=(50149,))
        status(items[50125], state)
        items[50126]["name"] = "Voice details"
        link(items[50143], audio)
        if state == "Muted":
            items[50131]["name"] = "Unmute"
            items[50134]["visible"] = True
            link(items[50131], "mic-ready")
        elif state in ("Hold Space", "Transmitting"):
            link(items[50131], "mic-muted")
        return items

    for slot, key, hint, target in [
        (0, "mic-join", "You’ll choose a key after joining. Your microphone stays off until then.", "mic-prompt"),
        (1, "mic-rejoin", "After joining, hold Space to speak.", "mic-ready"),
    ]:
        name = "First join" if slot == 0 else "Key assigned"
        items = screen(chat, slot, key, name + " · before voice", 50019)
        text(items[50070], "Push-to-talk · " + hint, 728)
        link(items[50071], target)

    items = compact(2, "mic-prompt", "First join · choose a key", "Mic off", None)
    base = items[50074]
    box(base, "Modal backdrop", 0, 0, 760, 600, "Canvas", radius=0)["opacity"] = .76
    dialog = at(clone(16844, base, empty=True), 160, 196)
    dialog["name"] = "Set up push-to-talk"
    label(dialog, "Set up push-to-talk", 24, 22, 392, 16845)
    label(dialog, "You’re in Green Room. You can listen, but your microphone stays off until you set up and hold a key.",
          24, 65, 392, 16846)
    at(clone(16847, dialog), 20, 140)
    button(dialog, "Set up key", 24, 144, 192, "mic-record", primary=True)
    button(dialog, "Later", 224, 144, 192, "mic-silent")
    for slot, key, name, value, audio, leave in [
        (3, "mic-silent", "First join · listening", "Set up key", "mic-key", "mic-join"),
        (4, "mic-ready", "Push-to-talk · compact", "Hold Space", "mic-audio", "mic-rejoin"),
        (5, "mic-sending", "Transmitting · compact", "Transmitting", "mic-audio", "mic-rejoin"),
        (6, "mic-muted", "Muted · compact", "Muted", "mic-audio", "mic-rejoin"),
        (7, "mic-voice", "Voice activation · compact", "Voice activation", "mic-vad", None),
    ]:
        items = compact(slot, key, name, value, audio)
        link(items[50146], leave)

    for x, key, name, value in [
        (40, "mic-desktop", "Push-to-talk · desktop", "Hold Space"),
        (1560, "mic-live", "Transmitting · desktop", "Transmitting"),
    ]:
        items = screen(chat, 0, key, name, 47487, skip=(47639,))
        at(items[47487], x, 1320)
        items[47616]["name"] = "Voice details"
        status(items[47615], value)
        link(items[47633], "mic-wide")

    # Dock references use the same compact row as the room walkthrough.
    for y, source, name, value in [
        (40, 50125, "Global shortcut", "Hold F9"),
        (157, 50125, "Global shortcut unavailable", "Key unavailable"),
        (274, 52590, "Server muted", "Server muted"),
        (391, 52619, "Listen only", "Listen only"),
    ]:
        parts = {}
        dock = at(clone(source, states, parts=parts, skip=(source+24,)), 40, y)
        dock["name"] = "Voice controls · " + name
        parts[source+1]["name"] = "Voice details"
        at(parts[source+26], 135, 21)
        status(dock, value)

    # Reuse the #103 Audio shell and #68 active/pending panel at both widths.
    ptt, vad = "Push-to-talk", "Voice activation"
    listening = "Your microphone transmits when it detects speech."
    assigned = "Hold Space to speak while Sideband is focused."
    silent = "Choose an in-app key to speak while Sideband is focused."

    def audio(slot, key, title, active, guidance, *, selected=None, close=None, menu=None, wide=False):
        source, nav, exit_id, picker, card = (
            (16980, 16228, 16225, 16991, 16994) if wide else (52676, 52682, 52679, 52717, 52720)
        )
        items = screen(settings, slot, key, "Audio · " + title, source, skip=(card+4,))
        frame, panel = items[source], items[card]
        api.settings_nav(items[nav])
        link(items[exit_id], close)
        link(items[picker], menu)
        text(items[picker+1], selected or active, 220)
        text(items[card+2], "Active now · " + active, 326)
        text(items[card+3], guidance, panel["width"]-32)
        return frame, panel

    def focus(parent, x, y, width):
        at(clone(16847, parent), x-4, y-4)["width"] = width+8

    # First join and a deliberate change from voice activation use the same capture.
    for pending, slot, start, recording, captured, cancel in [
        (False, 0, "mic-key", "mic-record", "mic-captured", "mic-silent"),
        (True, 4, "mic-switch", "mic-listen", "mic-choice", "mic-discard"),
    ]:
        active = vad if pending else ptt
        prefix = "switch" if pending else "setup"
        guidance = listening if pending else silent
        _, panel = audio(slot, start, prefix+" · key needed", active, guidance,
                         selected=ptt, close=cancel)
        label(panel, "Push-to-talk needs a key." if pending else "Your microphone is off.", 16, 86, 246)
        focus(panel, 292, 78, 146)
        button(panel, "Set up key", 292, 78, 146, recording, primary=True)
        _, panel = audio(slot+1, recording, prefix+" · recording a key", active, guidance, selected=ptt)
        focus(panel, 16, 78, 314)
        button(panel, "Press a key or mouse button", 16, 78, 314, captured)
        button(panel, "Cancel", 342, 78, 96, start)
        _, panel = audio(slot+2, captured, prefix+" · Space selected", active,
                         listening if pending else "Apply settings to use Space while Sideband is focused.",
                         selected=ptt, close=cancel)
        button(panel, "In-app key · Space", 16, 78, 186, recording)
        button(panel, "Apply settings", 302, 78, 136, "mic-audio", primary=True)

    _, panel = audio(3, "mic-audio", "Push-to-talk", ptt, assigned, close="mic-ready", menu="mic-to-vad")
    button(panel, "In-app key · Space", 16, 78, 186, "mic-record")
    _, panel = audio(7, "mic-failed", "apply failed", vad, listening, selected=ptt, close="mic-discard")
    label(panel, "Couldn’t apply settings. Check your mic.", 16, 86, 300, token="Alert")
    button(panel, "Retry", 342, 78, 96, "mic-audio", primary=True)
    _, panel = audio(8, "mic-moved", "updated talking mode", vad, listening, close="mic-voice", menu="mic-menu")
    label(panel, "Voice activation has replaced Open microphone.", 16, 86, 306)
    button(panel, "Got it", 336, 78, 102, "mic-vad")
    _, panel = audio(9, "mic-vad", "Voice activation", vad, listening, close="mic-voice", menu="mic-menu")
    label(panel, "This mode is in use.", 16, 86, 306, token="Muted")
    parent, panel = audio(10, "mic-menu", "choose talking mode", vad, listening, menu="mic-vad")
    label(panel, "This mode is in use.", 16, 86, 306, token="Muted")
    menu = box(parent, "Talking modes", 242, 309, 454, 86, "Panel", edge="Edge")
    for y, title, dest in [(5, ptt, "mic-switch"), (43, vad, "mic-vad")]:
        row = box(menu, title, 5, y, 444, 38, "Hover" if title == vad else "Panel")
        label(row, title, 12, 9, 324, 38856, "Ink")
        link(row, dest)
    label(row, "✓", 410, 9, 20, 38856, "Mint")
    _, panel = audio(11, "mic-to-vad", "Voice activation selected", ptt, assigned,
                     selected=vad, close="mic-discard-vad")
    label(panel, "Selected · Voice activation", 16, 86, 246)
    button(panel, "Apply settings", 302, 78, 136, "mic-vad", primary=True)
    _, panel = audio(12, "mic-wide", "Push-to-talk · desktop", ptt, assigned,
                     close="back", wide=True)
    button(panel, "In-app key · Space", 16, 78, 186)
    frame, panel = audio(13, "mic-global", "global shortcut unavailable", ptt,
                         "Your global shortcut is unavailable. Your microphone is off.", close="back")
    at(frame, 960, 1960)
    label(panel, "Check your shortcut permissions.", 16, 86, 246)
    button(panel, "Global shortcuts", 272, 78, 166, "mic-shortcuts")
    items = screen(settings, 14, "mic-shortcuts", "Global shortcuts · check permissions", 7971)
    at(items[7971], 1750, 1960)
    api.settings_nav(items[7977], current="Global shortcuts")
    paint(text(items[8003], "Listening is off.", 448), "Alert")
    text(items[8004], "Check Input Monitoring permission on this Mac.", 454)
    link(items[7974], "back")
    link(items[7985], "mic-global")
    for y, key, name, keep, discard in [
        (1960, "mic-discard", "Push-to-talk", "mic-switch", "mic-voice"),
        (2250, "mic-discard-vad", "Voice activation", "mic-to-vad", "mic-ready"),
    ]:
        items = screen(settings, 0, key, "Discard changes · "+name, 16844)
        at(items[16844], 2560, y)
        link(items[16848], keep)
        link(items[16850], discard)

    # Use the #103 named switch notice and #131 microphone guidance.
    items = screen(vocabulary, 0, "mic-room", "Switch voice rooms", 50295, skip=(50370,))
    items[50347]["name"] = "Voice details"
    status(items[50346], "Hold Space")
    link(items[50364], "mic-audio")
    link(items[50376], "mic-backstage")
    items = screen(vocabulary, 0, "mic-backstage", "In voice · Backstage", 50212, skip=(50287,))
    at(items[50212], 40, 680)
    items[50264]["name"] = "Voice details"
    status(items[50263], "Hold Space")
    items = compact(0, "mic-reconnect", "Voice reconnecting", "Mic off", None, group=vocabulary)
    at(items[50074], 40, 1320)
    text(items[50128], "Reconnecting", 103)
    for item in (50127, 50128):
        paint(items[item], "Alert")
    for item in (50131, 50137, 50151):
        items[item]["opacity"] = .55
    at(items[50113], 0, 407)["height"] = 193
    items[50114].update(height=116)
    items[50114]["layout"]["gap"] = 12
    at(items[50125], 0, 116)
    label(items[50114], "Your microphone is off while voice reconnects.", 18, 78, 550)

    api.board(guide, 40, 40, "Set up push-to-talk", [
        ("Join voice", "On a first join or a saved profile without a key, join silently. Focus Set up key. Later or Escape returns to the room. Reopen setup in the dock. Reading chat never prompts."),
        ("Choose a key", "In Audio, choosing Push-to-talk without a key focuses Set up key. Keep the active mode visible until Apply settings succeeds. A missing key blocks Apply. Keep the last working binding until replaced."),
        ("Capture", "Press a key or a supported mouse button. Escape cancels. Suspend shortcuts while recording. Select the recording field in this prototype to try Space. Apply settings, then close Audio."),
        ("Global shortcuts", "An active global shortcut takes priority. Use Global shortcuts for permission or system setup. Stay silent when unavailable. Temporary suspension during capture or password entry keeps the binding."),
    ])
    api.board(guide, 40, 610, "Microphone status and voice controls", [
        ("Voice activation", "Move saved Open microphone preferences to Voice activation. Explain the change once in Audio. Keep saved devices, level and bindings. Only transmit when voice is detected and the member can speak."),
        ("In voice", "Show the configured shortcut or current mode. Transmitting reflects actual speech. Status is text and takes no focus. Mute, deafen, server mute, listen-only and connection loss override the mode."),
        ("Keyboard and focus", "Use in-app bindings only while focused, outside editors and dialogs. Preserve native button activation. Release on key up, focus loss or interruption. Closing Audio restores focus to its opener."),
        ("Voice vocabulary", "Use Voice details, In voice and Leave voice. Name the room being left when switching. Explain reconnection in the dock. For updates say “Leave voice and stop audio tests before updating.”"),
    ])
    for key, description in [
        ("mic-join", "Join voice, choose Set up key, record Space and apply. Try Later to stay silent."),
        ("mic-moved", "Read the one-time notice. Choose Got it, then change Talking mode to Push-to-talk."),
        ("mic-sending", "The microphone is transmitting. Mute, unmute and open Audio."),
        ("mic-desktop", "Compare desktop voice controls and open Audio."),
        ("mic-live", "See the desktop indicator during speech."),
        ("mic-failed", "Retry a failed change while voice activation remains active."),
        ("mic-global", "Open Global shortcuts to check permission."),
        ("mic-room", "See which voice room you will leave."),
        ("mic-reconnect", "See how connection loss affects the microphone."),
    ]:
        flow(key, description)
