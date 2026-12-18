"""Replay the approved profile and headset flows on the pre-205 Sideband workspace."""
from copy import deepcopy
from io import BytesIO
import json
from pathlib import Path
import zipfile

WORKSPACE = Path(__file__).resolve().parents[1] / 'Sideband workspace.figcraft'
TITLE = 'Drafts · First profile and headset (#205, #206)'
with zipfile.ZipFile(WORKSPACE) as archive:
    entries = [(e, archive.read(e)) for e in archive.infolist()]
doc = json.loads(next(raw for e, raw in entries if e.filename == 'document.json'))
nodes = doc['nodes']


def node(key):
    return nodes[str(key)]


def children(item):
    return [node(k) for k in item.get('children', [])]


def remove(item):
    for child in children(item):
        remove(child)
    del nodes[str(item['id'])]


assert node(202835)['name'] == 'Guest · Confirm'
assert node(61413)['name'] == 'Audio · Push-to-talk'
for key in doc['pages'][:]:
    if node(key)['name'] == TITLE:
        assert key == doc['pages'][-1]
        doc['pages'].remove(key)
        remove(node(key))
        if max(map(int, nodes)) < key:
            doc['next_id'] = key


def clone(source, parent=None, *, empty=False, parts=None):
    obj = deepcopy(node(source))
    key = doc['next_id']
    doc['next_id'] += 1
    nodes[str(key)] = obj
    obj['id'] = key
    if parent:
        obj['parent'] = parent['id']
        parent['children'].append(key)
    if parts is not None:
        parts[source] = obj
    for field in ('interactions', 'reactions'):
        obj.pop(field, None)
    obj.get('bound', {}).pop('visible', None)
    if 'children' in obj:
        old, obj['children'] = obj['children'], []
        if not empty:
            for part in old:
                clone(part, obj, parts=parts)
    return obj


def at(item, x, y):
    item['transform'] = [1, 0, 0, 1, x, y]
    return item


tokens = {v['name']: (v['id'], next(iter(v['values'].values()))['value'])
          for v in doc['variables']['variables']
          if v['collection'] == 'VariableCollectionId:1' and v['resolvedType'] == 'color'}


def paint(obj, color, prop='fill'):
    ref, value = tokens[color]
    obj.setdefault('bound', {})[prop] = ref
    obj[prop+'s'] = [dict(type='solid', color=value, opacity=1, visible=True, blend='normal')]
    return obj


def rename(obj, text, width):
    obj.update(name=text, characters=text, width=width)
    parent = node(obj['parent'])
    for prop in ('Label', 'Value'):
        if prop in parent.get('props', {}):
            parent['props'][prop] = text
    return obj


def label(parent, source, text, x, y, width, color=None):
    item = rename(at(clone(source, parent), x, y), text, width)
    height = item['style']['line_height'].get('value', 17)
    item['height'] = height * (1 + text.count('\n'))
    return paint(item, color) if color else item


page = clone(1964, empty=True)
page.update(name=TITLE, flows=[])
doc['pages'].append(page['id'])
doc['current_page'] = page['id']
frames, actions = {}, []


def section(title, y, width, height):
    group = at(clone(18068, page, empty=True), 0, y)
    group.update(name='→ ' + title, width=width, height=height)
    return group


def scene(group, title, index, source=87437, *, start='', wide=False, parts=None, row=0):
    width, height = (1440, 900) if wide else (760, 600)
    x, y = 40 + index % 4 * (width + 40), 40 + row + index // 4 * (height + 40)
    frame = at(clone(source, group, empty=parts is None, parts=parts), x, y)
    frame.update(name=title, width=width, height=height)
    assert title not in frames
    frames[title] = frame
    if start:
        page['flows'].append(dict(name=title, start=frame['id'], description=start))
    return frame


def link(item, target, key=None):
    if target:
        actions.append((item, target, key))
    return item


def button(parent, text, x, y, w, dest=None, kind='secondary'):
    source = dict(primary=87482, secondary=89379, disabled=4651)[kind]
    obj = at(clone(source, parent), x, y)
    obj.update(width=w, name=text)
    rename(children(obj)[0], text, w)
    return link(obj, dest)


def field(parent, title, x, y, w, h, fill='Panel', edge='Edge'):
    obj = at(clone(87579, parent, empty=True), x, y)
    obj.update(name=title, width=w, height=h)
    paint(obj, fill)
    return paint(obj, edge, 'stroke')


def board(group, x, title, rows):
    parts = {}
    obj = at(clone(28353, group, parts=parts), x, 40)
    obj['name'] = title
    rename(parts[28354], title, 784)
    for i, (heading, body) in enumerate(rows):
        rename(parts[28356+3*i], heading, 784)
        rename(parts[28357+3*i], body, 784)


def plain(parent, text, x, y, width, target):
    item = at(clone(202865, parent), x, y)
    item.update(width=width, name=text)
    rename(children(item)[0], text, width-4)
    return link(item, target)


def entry(parent, title, value, x, y, width, target=None, edge='Edge'):
    item = at(clone(202860, parent), x, y)
    item.update(name=title, width=width)
    rename(children(item)[0], value, width-26)
    return link(paint(item, edge, 'stroke'), target)


def expand(frame):
    bar, *items = children(frame)
    bar['width'] = 1440
    for obj in children(bar):
        if obj['name'] == 'Divider':
            obj['width'] = 1440
        elif obj.get('transform', [0]*6)[4] > 400:
            obj['transform'][4] += 680
    for item in items:
        item['transform'][4] += 340
        item['transform'][5] += 146


def title(group, state, wide):
    return group+' · '+state+(' · desktop' if wide else ' · compact')


def group(name, states, y):
    rows = (len(states)+3)//4
    return section(name, y, 5960, 40+rows*1580)


def below(group):
    return group['transform'][5]+group['height']+160


def draw(parent, states, name, state, wide, source=87437, parts=None, start=''):
    return scene(parent, title(name, state, wide), states.index(state), source, wide=wide,
                 row=((len(states)+3)//4)*640 if wide else 0, parts=parts, start=start)


edit_routes = {'Choose names': 'Edit before naming', 'Profile named': 'Edit after naming',
               'Ready': 'Edit code', 'Remember': 'Edit and remember', 'Retry': 'Edit on retry'}
profile_states = ['Invitation', 'Choose names', 'Profile named', 'Ready',
                  'Remember', 'Invalid username', 'Username taken', 'Retry', 'Keyring locked',
                  'Invite rejected', 'Existing profile', 'Link', 'Restore', 'Cancelled',
                  'Saved profile', *edit_routes.values()]
profiles = group('Join a server · First profile · #205', profile_states, 0)


def profile_flow(wide):
    def dest(state):
        return title('Profile', state, wide)

    def frame(state, source=87437, parts=None, start=''):
        return draw(profiles, profile_states, 'Profile', state, wide, source, parts, start)

    p = {}
    f = frame('Invitation', 202625 if wide else 202551, p,
              'Find server, choose both names and join. Try Check your headset on Welcome.')
    link(p[202646 if wide else 202572], dest('Choose names'))
    link(f, dest('Choose names'), 'Enter')
    link(p[202648 if wide else 202574], dest('Cancelled'))
    link(p[202636 if wide else 202562], dest('Cancelled'))
    link(f, dest('Cancelled'), 'Escape')

    for state, source, control, back in [('Cancelled', 202752, 202768, None),
                                         ('Link', 89025, 89034, 89041),
                                         ('Restore', 89102, 89111, 89116)]:
        p = {}
        f = frame(state, source, p)
        if wide:
            expand(f)
        link(p[control], dest('Saved profile' if back else 'Invitation'))
        if back:
            link(p[back], dest('Existing profile'))
            link(f, dest('Existing profile'), 'Escape')

    for view in profile_states:
        if view in ('Invitation', 'Cancelled', 'Link', 'Restore'):
            continue
        state = next((k for k, v in edit_routes.items() if v == view), view)
        starts = {
            'Invalid username': 'Select the username to fix the space.',
            'Username taken': 'Select the taken name to retry without creating another profile.',
            'Keyring locked': 'Simulate unlocking and retry joining.',
            'Invite rejected': 'Replace the rejected code and retry.',
            'Saved profile': 'An existing profile still needs a username on a new server.',
        }
        f = frame(view, start=starts.get(view, ''))
        p = {}
        bar = clone(202836, f, parts=p)
        if wide:
            bar['width'] = p[202837]['width'] = 1440
            for i in range(202840, 202847):
                p[i]['transform'][4] += 680
        link(p[202846], dest('Cancelled'))
        link(f, dest('Cancelled'), 'Escape')
        form = at(clone(87576, f, empty=True), (f['width']-478)/2, 209 if wide else 64)
        at(clone(202848, form), 0, 14)
        at(clone(202850, form), 52, 14)
        at(clone(202851, form), 52, 35)
        at(clone(202852, form), 0, 64)
        at(clone(202853, form), 0, 88)
        if state == 'Existing profile':
            label(form, 89367, 'Use your existing profile to join Night Shift.', 0, 139, 478)
            button(form, 'Link this computer', 0, 188, 200, dest('Link'))
            button(form, 'Restore from backup', 212, 188, 208, dest('Restore'))
            plain(form, 'Back', 0, 248, 74, dest('Choose names'))
            continue

        saved = state in ('Saved profile', 'Username taken', 'Retry', 'Invite rejected')
        blank = state in ('Choose names', 'Profile named', 'Saved profile')
        invalid = state in ('Invalid username', 'Username taken')
        editing = state != view or state == 'Invite rejected'
        if saved:
            at(clone(202854, form), 0, 141)
            at(clone(202857, form), 56, 141)
            label(form, 89367, 'Your Sideband profile', 56, 163, 415)
        else:
            label(form, 87452, 'Profile name', 0, 138, 104)
            label(form, 89367, 'For your devices and backups', 115, 138, 359)
            name = '' if state == 'Choose names' else 'Tommy'
            entry(form, 'Profile name', name, 0, 164, 478, dest('Profile named') if not name else None,
                  'Focus' if not name else 'Edge')
        label(form, 87452, 'Username on Night Shift', 0, 220, 185)
        label(form, 89367, 'What friends will see', 194, 220, 280)
        user = '' if blank else 'night owl' if state == 'Invalid username' else (
            'owl' if state == 'Username taken' else 'nightowl')
        next_state = {'Profile named': 'Ready', 'Saved profile': 'Retry', 'Username taken': 'Retry',
                      'Invalid username': 'Ready'}.get(state)
        entry(form, 'Username', user, 0, 246, 478, dest(next_state) if next_state else None,
              'Alert' if invalid else 'Focus' if blank and state != 'Choose names' else 'Edge')
        hint = {'Invalid username': 'Usernames can’t contain spaces.',
                'Username taken': 'That username is already taken. Choose another.',
                'Keyring locked': 'Unlock your system keyring, then try again.',
                'Invite rejected': 'Ask the host for a new code, then replace this one.'}.get(state)
        label(form, 89367, hint or '3–32 lowercase letters, digits, underscores or dots.',
              0, 292, 478, 'Alert' if hint else 'Secondary')
        if editing:
            label(form, 87452, 'Invite code', 0, 335, 85)
            entry(form, 'Invite code', 'NightShiftInviteDemo_Q', 96, 324, 308,
                  dest('Retry' if saved else state), 'Alert' if state == 'Invite rejected' else 'Focus')
            if state != 'Invite rejected':
                plain(form, 'Done', 420, 327, 58, dest(state))
        else:
            label(form, 89367, 'Invitation code included', 0, 332, 162)
            plain(form, 'Edit', 168, 324, 54, dest(edit_routes[state]) if state in edit_routes else None)
        label(form, 89367, 'Joining saves this server’s identity on this computer.', 0, 374, 478)
        remember = at(clone(202867, form), 0, 401)
        if state in ('Ready', 'Remember'):
            children(remember)[1]['visible'] = state == 'Remember'
            link(remember, dest('Ready' if state == 'Remember' else 'Remember'))
        disabled = blank or invalid or state == 'Invite rejected'
        join = None if disabled else title('Welcome', 'First visit', wide)
        button(form, 'Join with profile', 0, 444, 200, join, 'disabled' if disabled else 'primary')
        if join:
            link(f, join, 'Enter')
        if not saved:
            button(form, 'I already have a profile', 212, 444, 230, dest('Existing profile'))
        plain(form, 'Back', 0, 493, 72, dest('Invitation'))


for wide in (False, True):
    profile_flow(wide)


def small(parent, text, x, y, width, target=None):
    item = at(clone(61471, parent), x, y)
    item.update(name=text, width=width)
    rename(children(item)[0], text, width)
    return link(item, target)


welcome_states = ['First visit', 'Dismissed', 'After setup', 'Reading chat']
audio_states = ['Audio settings', 'From Audio', 'Audio meter', 'In a call', 'Audio cue']
routes = {'USB': 'USB headset', 'Output': 'USB output', 'Input': 'USB microphone'}
test_states = {'cue': 'Test sound', 'meter': 'Mic active', 'stopped': 'Mic stopped',
               'key': 'Set up key', 'ready': 'Key selected'}
variants = {route+' '+step: (route, sample) for route in routes
            for step, sample in test_states.items()}
check_states = ['Start', 'Test sound', 'Mic active', 'Mic stopped',
                'Choose output', 'USB output', 'Choose microphone', 'USB headset',
                'Set up key', 'Key selected', 'Access denied', 'No signal',
                'Disconnected', 'Voice activation', 'Keyboard focus', 'No devices',
                'Choose input first', 'USB microphone', 'Choose output second', *variants]
welcome = group('Chat and voice · Headset on Welcome · #206', welcome_states, below(profiles))
headset = group('Settings · Headset check · #206', check_states, below(welcome))
audio = group('Settings · Return to the check · #206', audio_states, below(headset))


def dim(frame):
    layer = field(frame, 'Backdrop', 0, 0, frame['width'], frame['height'], 'Rail', 'Rail')
    layer['opacity'] = 0.78


def first_visit(wide):
    def dest(state):
        return title('Welcome', state, wide)

    for state in welcome_states:
        p = {}
        chat = state == 'Reading chat'
        start = 'Check your headset, dismiss the offer or go directly to chat.' if state == 'First visit' else ''
        source = (90552 if wide else 49965) if chat else (89862 if wide else 89417)
        f = draw(welcome, welcome_states, 'Welcome', state, wide, source, p, start)
        if chat:
            continue
        link(p[89931 if wide else 89427], title('Headset', 'Audio settings', wide))
        link(p[89976 if wide else 89439], dest('Reading chat'))
        if wide:
            link(p[89896], dest('Reading chat'))
            rename(p[89929], 'nightowl', 114)
            for item in p.values():
                if item.get('characters') == 'T':
                    rename(item, 'N', item['width'])
            if state != 'After setup':
                rename(p[89927], 'Set up a key to speak.', 216)
        if state != 'First visit':
            continue
        # Leave server-authored content and the primary chat action in place.
        x, y = (412, 746) if wide else (90, 399)
        for key in ((89980, 89981, 89985) if wide else (89443, 89444, 89448)):
            p[key]['transform'][5] += 54 if wide else 50
        at(clone(61055, f), x, y+11)
        label(f, 89367, 'Before your first call', x+25, y+8, 148)
        small(f, 'Check your headset', x+178, y, 182, title('Headset', 'Start', wide))
        plain(f, 'Dismiss', x+376, y, 88, dest('Dismissed'))


def audio_settings(wide):
    for state in ['Audio settings', 'In a call']:
        active = state == 'In a call'
        f = draw(audio, audio_states, 'Headset', state, wide,
                 start='Local tests are unavailable during an existing call.' if active else
                       'Run the local check again from Audio.')
        bg = clone(89862 if wide else 89417, f)
        at(bg, 0, 0)
        dim(f)
        p = {}
        at(clone(61413, f, parts=p), (f['width']-720)/2, (f['height']-556)/2)
        for key in (61462, 61463):
            p[key]['visible'] = False
        parent = node(p[61462]['parent'])
        if active:
            label(parent, 87452, 'Check your headset', 242, 473, 266)
            label(parent, 89367, 'Leave voice to run a local check.', 242, 495, 312)
        else:
            small(parent, 'Check your headset', 242, 480, 192, title('Headset', 'From Audio', wide))
            link(p[61416], title('Welcome', 'Dismissed', wide))
            link(f, title('Welcome', 'Dismissed', wide), 'Escape')


def check_panel(state, wide):
    def dest(name):
        return title('Headset', name, wide)

    from_audio = state in audio_states
    parent, states = (audio, audio_states) if from_audio else (headset, check_states)
    start = {
        'Start': 'Play the cue, test the microphone, stop it and set up a key.',
        'Access denied': 'Simulate granting microphone access in system settings and retry.',
        'No signal': 'Check the hardware mute switch or choose another device.',
        'Disconnected': 'Review the choice after a device disappears.',
        'No devices': 'Reconnect a device and recheck with no automatic capture.',
        'Keyboard focus': 'Follow keyboard focus from the output selector. Escape cancels.',
        'Voice activation': 'Review a setup with voice activation instead of push-to-talk.',
    }.get(state, '')
    f = draw(parent, states, 'Headset', state, wide, start=start)
    base = frames[dest('Audio settings') if from_audio else title('Welcome', 'First visit', wide)]
    for item in children(base):
        clone(item['id'], f)
    # Testing a single USB device must not change the other device.
    route, state = variants.get(state, ('', state))
    if not route:
        route = {'USB output': 'Output', 'Choose microphone': 'Output',
                 'USB microphone': 'Input', 'Choose output second': 'Input',
                 'USB headset': 'USB', 'Disconnected': 'USB'}.get(state, '')

    def sample(step):
        return dest(route+' '+step if route else test_states[step])

    dim(f)
    box = at(clone(1819, f, empty=True), (f['width']-544)/2, (f['height']-556)/2)
    box.update(name='Local headset check', width=544, height=556)
    cancel = dest('Audio settings') if from_audio else title('Welcome', 'First visit', wide)
    finish = dest('Audio settings') if from_audio else title(
        'Welcome', 'After setup' if state == 'Key selected' else 'Dismissed', wide)
    listening = state == 'Set up key'
    initial = dest(routes.get(route, 'Start'))
    link(f, initial if listening else cancel, 'Escape')
    label(box, 1821, 'Check your headset', 24, 19, 432)
    close = at(clone(61042, box), 491, 17)
    close['name'] = 'Close headset check'
    link(close, cancel)
    label(box, 89367, 'Only on this device. Nothing is recorded or sent to the room.', 24, 60, 496)
    at(clone(17918, box), 24, 95)['width'] = 496

    active = state in ('Mic active', 'Audio meter', 'No signal')
    key_ready = state == 'Key selected' or from_audio
    vad = state == 'Voice activation'
    missing = state in ('Disconnected', 'No devices')
    usb_out = route in ('USB', 'Output')
    usb_in = route in ('USB', 'Input')
    def selector(source, name, top, target):
        at_item = at(clone(source, box), 24, top)
        at_item.update(width=305, height=36)
        text, arrow = children(at_item)
        rename(text, name, 262)
        at(arrow, 280, 15)
        if state == 'Keyboard focus' and source == 61076:
            paint(at_item, 'Focus', 'stroke')
        if missing:
            paint(at_item, 'Alert', 'stroke')
        return link(at_item, target)

    label(box, 87452, 'Output device', 24, 111, 490)
    output = 'No output device' if state == 'No devices' else (
        'USB Headset' if usb_out else 'System default · Speakers')
    choose_out = 'Choose output second' if usb_in else 'Choose output'
    selector(61076, output, 138, dest(choose_out) if not from_audio else None)
    mic = 'No microphone' if state == 'No devices' else (
        'USB Headset mic' if usb_in else 'System default · Microphone')
    label(box, 87452, 'Microphone', 24, 219, 490)
    choose_in = 'Choose microphone' if usb_out else 'Choose input first'
    selector(61072, mic, 246, dest(choose_in) if not from_audio else None)
    if missing:
        for caption, y in [('Play test sound', 135), ('Test microphone', 243)]:
            button(box, caption, 343, y, 177, kind='disabled')
    else:
        cue = dest('Audio cue') if from_audio else sample('cue')
        test = (dest('From Audio' if active else 'Audio meter') if from_audio
                else sample('stopped' if active else 'meter'))
        small(box, 'Play test sound', 343, 138, 177, cue)
        small(box, 'Stop test' if active else 'Test microphone', 343, 246, 177, test)

    sound = 'Listen for a short sound in the selected device.'
    if state in ('Test sound', 'Audio cue'):
        sound = 'Did you hear it? If not, try another output device.'
    if missing:
        sound = 'Device unavailable. Reconnect it or choose another output.'
    label(box, 89367, sound, 24, 181, 492, 'Alert' if missing else 'Secondary')

    for i in range(36):
        lit = active and state != 'No signal' and i < 22
        piece = at(clone(1823 if lit else 1846, box), 24+i*14, 301)
        piece.update(width=6, height=15)
    hint = {
        'Mic active': 'Input detected. Speak to check the level. The test stops in 10 seconds.',
        'Mic stopped': 'Test stopped. Your microphone is off.',
        'No signal': 'No sound yet. Check the mute switch or choose another microphone.',
        'Access denied': 'Allow microphone access in system settings, then try again.',
        'Disconnected': 'Test stopped. Reconnect the headset or select another microphone.',
        'No devices': 'Connect a headset, then choose its microphone and output.',
    }.get('Mic active' if state == 'Audio meter' else state,
          'Microphone off. Start the test to see your input level.')
    color = ('Alert' if missing or state in ('Access denied', 'No signal') else
             'Mint' if active else 'Secondary')
    label(box, 89367, hint, 24, 328, 496, color)

    readiness = field(box, 'Voice readiness', 24, 372, 496, 88, 'Canvas')
    at(clone(61084, readiness), 17, 20)
    label(readiness, 87452, 'Voice activation' if vad else 'Push-to-talk', 42, 16, 220)
    if vad:
        copy = 'When you join voice, speaking will open your microphone.'
    elif listening:
        copy = 'Press a key or mouse button. Escape cancels.'
        small(readiness, 'Cancel key', 366, 26, 113, initial)
        selected = sample('ready')
        link(f, selected, 'Space')
        # A pointer can stand in for the key press in presentation mode.
        link(readiness, selected)
    elif key_ready:
        copy = 'Hold Space to speak while Sideband is focused.'
        small(readiness, 'Space', 381, 26, 98, None if from_audio else sample('key'))
    else:
        copy = 'Choose a key before you can speak in voice.'
        small(readiness, 'Set up key', 358, 26, 121, sample('key'))
    label(readiness, 89367, copy, 16, 46, 464 if vad else 339)
    at(clone(17918, box), 24, 480)['width'] = 496
    changed = state == 'Key selected' or (not missing and (usb_out or usb_in))
    button(box, 'Cancel', 258, 496, 120, cancel)
    button(box, 'Apply' if changed else 'Done', 390, 496, 130, None if listening else finish,
           'disabled' if listening else 'primary')

    if state.startswith('Choose '):
        output_menu = state.startswith('Choose output')
        menu = field(box, 'Output options' if output_menu else 'Input options',
                     24, 177 if output_menu else 285, 305, 92, 'Raised')
        other_usb = usb_in if output_menu else usb_out
        fallback = 'USB microphone' if output_menu else 'USB output'
        plain(menu, 'System default', 10, 6, 277, dest(fallback if other_usb else 'Start'))
        at(clone(17918, menu), 10, 45)['width'] = 284
        plain(menu, 'USB Headset' if output_menu else 'USB Headset mic', 10, 49, 277,
              dest('USB headset' if other_usb else 'USB output' if output_menu else 'USB microphone'))


for wide in (False, True):
    first_visit(wide)
    audio_settings(wide)
    for state in check_states+['From Audio', 'Audio meter', 'Audio cue']:
        check_panel(state, wide)


profile_plan = section('Interaction plan · First profile · #205', below(audio), 1800, 624)
board(profile_plan, 40, 'Choose two names on one screen', [
    ('After Find server', 'Keep the destination and verification result visible. Focus Profile name. It identifies the profile on your devices and in backups. Let the guest enter their own name in any supported script.'),
    ('Let the guest choose', 'Tab to a blank Username on Night Shift. Friends see that name at first. Never suggest or copy a username from the profile. Keep the guest’s exact choice when the profile name changes.'),
    ('Keep the invitation private', 'Show that a code is included. Edit reveals the code without changing the destination. A missing required code stays visible. Hide the row for open registration. Never log the code.'),
    ('Join with profile', 'Validate both names and the code first. Enter submits once. Create the profile once, then join. Remember this profile is optional. Only a successful join saves the server identity.')
])
board(profile_plan, 920, 'Retry without starting over', [
    ('Fix the field in place', 'Show the first useful correction beside the field. Focus it after a failed submit. Check availability only on Join. On conflict, keep the created profile and change just the username.'),
    ('Keep the destination', 'For a refused invite, reveal its field for replacement. Keep both names through keyring cancellation or connection failure. Keep provisional trust only while this invitation is pending.'),
    ('Already have a profile?', 'Offer linking and restore. Cancelling either returns to the form with edits intact. Preserve the existing multiple-profile choice and skip creation when a profile is already available.'),
    ('Back and exit', 'Back revisits the destination. Keep edits for the same invitation. Closing clears the pending invitation and trust. A created profile stays available. Offer backup after the first acknowledged message.')
])
headset_plan = section('Interaction plan · First headset check · #206', below(profile_plan), 1800, 624)
board(headset_plan, 40, 'Before the first call', [
    ('Make it optional', 'On default and custom Welcome pages, keep chat and voice available immediately. Offer Check your headset until dismissal, completion or first voice join on this device. Never request access on arrival.'),
    ('Check the output', 'Play one short local cue on the chosen output. Ask the guest to listen. Playback finishing cannot tell us if they heard it. Output works even if microphone access was refused.'),
    ('Check the microphone', 'Only Test microphone requests access. Show input level and text for up to ten seconds. Stop early with Stop test. No recording, loopback, transmission or voice connection.'),
    ('Before talking', 'Show the current talking mode. A missing push-to-talk key keeps the microphone closed in voice. Reuse Audio’s shortcut checks. An in-app binding works only while Sideband has focus.')
])
board(headset_plan, 920, 'Stop safely and return', [
    ('Choose and save', 'Test with the current device choices. Changing a device stops the test. Only Apply saves changes. Done finishes without edits. Cancel and Escape discard changes and return focus to the opener.'),
    ('Handle interruptions', 'Stop on close, device loss or a requested voice join. Release pending and open devices first. Never switch or restart capture automatically. Allow an explicit retry after access or hardware returns.'),
    ('Reopen from Settings', 'Keep Check your headset in Audio after dismissal or completion. During a call, explain why the check is unavailable. Leave the call, mute, conversation and any draft untouched.'),
    ('Try the prototype', 'Select the output and microphone to try a USB headset. For a shortcut, choose Set up key, then Space or click the waiting prompt. The examples simulate sound, level, keys and permissions.')
])

for item, target, key in actions:
    trigger = dict(type='keyPress', key=key) if key else dict(type='onClick')
    interactions = item.setdefault('interactions', [])
    assert all(i['trigger'] != trigger for i in interactions)
    interactions.append(dict(trigger=trigger, actions=[dict(type='navigate', dest=frames[target]['id'])],
                             transition=dict(type='instant'), duration_ms=300, easing='easeOut'))

# All draft transitions stay local. Validate every route from a start.
def walk(item):
    yield item
    for child in children(item):
        yield from walk(child)


reached = set()
pending = [start['start'] for start in page['flows']]
while pending:
    key = pending.pop()
    if key in reached:
        continue
    reached.add(key)
    for obj in walk(node(key)):
        for interaction in obj.get('interactions', []):
            pending.append(interaction['actions'][0]['dest'])
assert reached == {v['id'] for v in frames.values()}, [t for t, v in frames.items() if v['id'] not in reached]


def follow(source, control):
    targets = [interaction['actions'][0]['dest'] for obj in walk(frames[source])
               if obj.get('props', {}).get('Label', obj['name']) == control
               for interaction in obj.get('interactions', [])
               if interaction['trigger']['type'] == 'onClick']
    assert len(targets) <= 1, (source, control)
    return node(targets[0])['name'] if targets else None


for wide in (False, True):
    def at_size(view):
        return view+(' · desktop' if wide else ' · compact')

    def path(view, *steps):
        start = at_size(view)
        for control, expected in steps:
            actual = follow(start, control)
            assert actual == at_size(expected), (start, control, actual, expected)
            start = actual

    path('Profile · Invitation', ('Find server', 'Profile · Choose names'),
         ('Profile name', 'Profile · Profile named'), ('Username', 'Profile · Ready'),
         ('Edit', 'Profile · Edit code'), ('Done', 'Profile · Ready'),
         ('Join with profile', 'Welcome · First visit'), ('Open #general', 'Welcome · Reading chat'))
    path('Profile · Username taken', ('Username', 'Profile · Retry'),
         ('Join with profile', 'Welcome · First visit'))
    path('Profile · Invite rejected', ('Invite code', 'Profile · Retry'))
    for state in ('Choose names', 'Profile named', 'Saved profile'):
        name = at_size('Profile · '+state)
        fields = [obj for obj in walk(frames[name]) if obj['name'] == 'Username']
        assert len(fields) == 1 and children(fields[0])[0]['characters'] == ''
        assert not follow(name, 'Join with profile')
    path('Welcome · First visit', ('Check your headset', 'Headset · Start'),
         ('Play test sound', 'Headset · Test sound'), ('Test microphone', 'Headset · Mic active'),
         ('Stop test', 'Headset · Mic stopped'), ('Set up key', 'Headset · Set up key'),
         ('Voice readiness', 'Headset · Key selected'), ('Apply', 'Welcome · After setup'))
    path('Headset · Start', ('Output device selection', 'Headset · Choose output'),
         ('USB Headset', 'Headset · USB output'), ('Play test sound', 'Headset · Output cue'),
         ('Microphone selection', 'Headset · Choose microphone'),
         ('USB Headset mic', 'Headset · USB headset'), ('Test microphone', 'Headset · USB meter'),
         ('Stop test', 'Headset · USB stopped'), ('Set up key', 'Headset · USB key'),
         ('Voice readiness', 'Headset · USB ready'), ('Apply', 'Welcome · After setup'))
    path('Welcome · First visit', ('Dismiss', 'Welcome · Dismissed'))
    path('Headset · Audio settings', ('Check your headset', 'Headset · From Audio'),
         ('Test microphone', 'Headset · Audio meter'), ('Cancel', 'Headset · Audio settings'))
    for state in ('After setup', 'Dismissed'):
        assert not follow(at_size('Welcome · '+state), 'Check your headset')


for parent in [page, *children(page)]:
    for i, a in enumerate(children(parent)):
        x, y = a['transform'][4:]
        right, bottom = x+a['width'], y+a['height']
        if parent is not page:
            assert right <= parent['width'] and bottom <= parent['height'], a['name']
        for b in children(parent)[i+1:]:
            left, top = b['transform'][4:]
            assert right <= left or bottom <= top or left+b['width'] <= x or top+b['height'] <= y, (a['name'],b['name'])

# Keep the approved verification screens and link them to the combined
# form. Domain and manual entry retain their distinct trust and code rules.
def redirect(root, previous, target):
    for obj in walk(root):
        for interaction in obj.get('interactions', []):
            for action in interaction['actions']:
                if action.get('dest') == previous:
                    action['dest'] = target


variants_group = section('Join a server · Profile after verification · #205', below(headset_plan),
                         5960, 6360)
for wide in (False, True):
    suffix = ' · desktop' if wide else ''
    direct = frames[title('Profile', 'Choose names', wide)]
    redirect(node(202501), 202972 if wide else 202777, direct['id'])
    for j, (kind, status, back, old) in enumerate([
        ('Domain', 'Verified domain', 202600 if wide else 202526, 203383 if wide else 203255),
        ('Address', 'Trusted on this computer', 203807 if wide else 203513, 203887 if wide else 203593)
    ]):
        copies = {}
        for i, state in enumerate(['Choose names', 'Profile named', 'Ready', 'Remember',
                                   'Edit before naming', 'Edit after naming', 'Edit code', 'Edit and remember']):
            if i >= 4 and kind == 'Address':
                continue
            parts = {}
            src = frames[title('Profile', state, wide)]
            obj = at(clone(src['id'], variants_group, parts=parts),
                     40+i%4*(src['width']+40), 40+3160*j+(1280 if wide else 0)+i//4*(src['height']+40))
            obj['name'] = title(kind, state, wide)
            copies[src['id']] = obj
            for key, item in parts.items():
                if 'interactions' in node(key):
                    item['interactions'] = deepcopy(node(key)['interactions'])
                if item.get('characters') == 'Matches your invitation':
                    rename(item, status, 470)
                if item.get('characters','').startswith('Joining saves'):
                    item['visible'] = False
                if kind == 'Address' and item['name'] in ('Edit', 'Invitation code included'):
                    item['visible'] = False
                    item.pop('interactions', None)
            for item in children(children(obj)[1]):
                if item['transform'][5] >= 401:
                    item['transform'][5] -= 76 if kind == 'Address' else 32
        for obj in copies.values():
            for previous, updated in copies.items():
                redirect(obj, previous, updated['id'])
            redirect(obj, frames[title('Profile', 'Invitation', wide)]['id'], back)
        redirect(node(1964), old, copies[direct['id']]['id'])

for key in (202501, 203254, 203511):
    for obj in children(node(key)):
        if obj['name'].split(' · ')[1] in ('Name', 'Name entered', 'Confirm', 'Existing profile', 'Welcome'):
            obj['name'] = 'Archive · '+obj['name']
rename(node(203244), 'Choose your profile name and the username friends will see on Studio.', 478)
rename(node(204174), 'Choose Copy link and select the confirmation to play the guest’s part. Fill in both names and choose Join with profile. All copy, lookup and join actions are simulated.', 784)
rename(node(8683), 'Join a server → First profile', node(8683)['width'])
rename(node(8714), 'Check your headset in Audio', node(8714)['width'])
for key, frame in [(8681, 'Profile · Invitation · compact'), (8712, 'Headset · Audio settings · compact')]:
    for interaction in node(key).get('interactions', []):
        for action in interaction['actions']:
            if action.get('type') == 'navigate':
                action['dest'] = frames[frame]['id']

for item in children(page):
    theme, name = item['name'][2:].split(' · ', 1)
    dest = next(node(k) for k in doc['pages'] if node(k)['name'] == theme)
    at(item, 0, max(c['transform'][5]+c['height'] for c in children(dest))+120)
    item.update(parent=dest['id'], name=name)
    dest['children'].append(item['id'])
    starts = [flow for flow in page['flows'] if node(flow['start'])['parent'] == item['id']]
    if starts:
        dest['flows'] = starts+dest.get('flows', [])
doc['pages'].remove(page['id'])
del nodes[str(page['id'])]
doc['current_page'] = 1964

out = BytesIO()
with zipfile.ZipFile(out, 'w') as archive:
    for info, raw in entries:
        if info.filename == 'document.json':
            raw = json.dumps(doc, ensure_ascii=False, separators=(',', ':')).encode()
        archive.writestr(info, raw)
with zipfile.ZipFile(out) as check:
    assert check.testzip() is None
if out.getvalue() != WORKSPACE.read_bytes():
    WORKSPACE.write_bytes(out.getvalue())
print(f'{len(frames)} review frames, {len(actions)} actions, {len(page["flows"])} starts')
