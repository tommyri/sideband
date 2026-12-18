"""Replay approved connection help and problem reports on the post-207 workspace."""
from copy import deepcopy
from io import BytesIO
from math import cos, pi, sin
import json
from pathlib import Path
import zipfile

WORKSPACE = Path(__file__).resolve().parents[1] / 'Sideband workspace.figcraft'
TITLE = 'Drafts · Troubleshooting and problem reports (#208, #209)'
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


if any(sec['name'] == 'Connection help · #208' for sec in children(node(1964))):
    assert any(sec['name'] == 'Report a problem · #209' for sec in children(node(8644)))
    raise SystemExit('Use the pre-208 workspace to replay the approved flows.')

assert node(219712)['name'] == 'Browser · Invitation · desktop'
assert node(218659)['name'] == 'Domain · Choose names · compact'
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


def walk(root):
    yield root
    for obj in children(root):
        yield from walk(obj)


def discard(obj):
    node(obj['parent'])['children'].remove(obj['id'])
    remove(obj)


def small(parent, text, x, y, w, dest, primary=False):
    obj = at(clone(91117 if primary else 91119, parent), x, y)
    obj.update(width=w, name=text)
    rename(children(obj)[0], text, w)
    return link(obj, dest)


def outline(parent, x, y, w, h):
    obj = field(parent, 'Keyboard focus', x-4, y-4, w+8, h+8, 'Canvas', 'Focus')
    obj['strokes'][0]['weight'] = 2


def screen(group, name, source, width, height, parts=None, start=None):
    # Arrange each family in reading order. Start a new row for a size change.
    assert name not in frames
    prev = children(group)
    x, y = 40, 40
    if prev:
        last = prev[-1]
        left, top = last['transform'][4:]
        if last['width'] == width and last['height'] == height and left < 40+3*(width+40):
            x, y = left+width+40, top
        else:
            y = top+last['height']+40
    f = at(clone(source, group, empty=parts is None, parts=parts), x, y)
    f.update(name=name, width=width, height=height)
    frames[name] = f
    group['width'] = max(group['width'], x+width+40)
    group['height'] = max(group['height'], y+height+40)
    if start:
        page['flows'].append(dict(name=name, start=f['id'], description=start))
    return f


def below(other):
    return other['transform'][5] + other['height'] + 160


def form(f, profile=False):
    wide = f['width'] == 1440
    shell = node((205319 if wide else 204552) if profile else (202625 if wide else 202551))
    header, body = children(shell)
    head = clone(header['id'], f)
    close = next(c for c in children(head) if c['name'] == 'Close')
    link(close, 204997 if wide else 204230)
    return clone(body['id'], f, empty=True)


def shortcut(f, dest, back):
    link(f, dest, 'Enter')
    link(f, back, 'Escape')


# All examples are illustrative. The copy region has exactly four text nodes.
BUILD = 'Sideband 0.1.3  ·  3ecee3b  ·  Windows'
REASONS = {
    'Server details': (
        'Find server', 'The server answered, but its details didn’t load.',
        'We couldn’t load the server details',
        'The server answered. Try again, then ask your host to\ncheck that the web service is running.'),
    'Address lookup': (
        'Find server', 'The server address couldn’t be looked up.',
        'We couldn’t find this address',
        'Check the spelling and your internet connection.\nIf the address looks right, check it with your host.'),
    'Timeout': (
        'Find server', 'The connection timed out.',
        'The server took too long to respond',
        'Check your connection and try again. If you’re still\nwaiting, ask your host if the server is available.'),
    'Invalid details': (
        'Find server', 'The server returned unreadable details.',
        'We couldn’t read the server details',
        'Ask your host to check the server setup and confirm\nwhich version of Sideband to use.'),
    'Different builds': (
        'Find server', 'The app and server use incompatible protocols.',
        'You need a matching build',
        'Ask your host which build to install. Your build is\n3ecee3b. Open the invitation again after installing.'),
    'Unknown': (
        'Find server', 'The connection failed. Cause unknown.',
        'We couldn’t connect',
        'Try again. If this keeps happening, share a short\nsummary with your host so they can investigate.'),
    'Join interrupted': (
        'Join with profile', 'The connection was lost during sign-in.',
        'We lost the connection while joining',
        'Your profile is ready. Try again with the same username.'),
    'Saved server': (
        'Reconnect to saved server', 'The connection timed out.',
        'We couldn’t reconnect in time',
        'Check your connection and try again. If that doesn’t work, ask your host if the server is available.'),
    'Automatic startup': (
        'Automatic startup', 'The connection failed. Cause unknown.',
        'We couldn’t connect at startup',
        'Try again or ask your host for help. Sideband will keep your usual server and profile.'),
}
STATES = ('', 'Summary', 'Copied', 'Manual copy')
summaries = []


def host_summary(container, reason, state, scene, x, y, width):
    step, cause = REASONS[reason][:2]
    label(container, 87577, 'Summary for your host', x, y, width)
    label(container, 87451, 'Only the text in this box will be copied.', x, y+44, width)
    card = field(container, 'Selectable summary', x, y+86, width, 142, 'Panel',
                 'Focus' if state == 'Manual copy' else 'Edge')
    if state == 'Manual copy':
        paint(card, 'Raised')
    build = BUILD.replace('3ecee3b', 'Unknown revision') if reason == 'Unknown' else BUILD
    for index, value in enumerate((build, 'Step', step, cause)):
        label(card, 87452 if index < 3 else 87451, value,
              (18, 18, 66, 18)[index], (16, 52, 52, 90)[index],
              42 if index == 1 else width-(84 if index == 2 else 36),
              'Secondary' if index in (0, 1) else 'Ink')
    summaries.append((card, build, step, cause))
    label(container, 89367, 'No invitation, address, names, fingerprints or logs.', x, y+242, width)
    feedback = {
        'Summary': 'You choose where to share it. Nothing has been sent.',
        'Copied': 'Copied. Paste the summary in a message to your host.',
        'Manual copy': 'Clipboard blocked. Select the text above and press Ctrl+C.',
    }[state]
    label(container, 87452, feedback, x, y+282, width,
          {'Summary': 'Secondary', 'Copied': 'Mint', 'Manual copy': 'Alert'}[state])
    button(container, 'Copy summary', x, y+334, 174, scene('Copied'), 'primary')
    button(container, 'Back', x+186, y+334, 98, scene(''))
    # Selecting the text in the prototype simulates a denied clipboard.
    link(card, scene('Manual copy'))


def saved_frame(f, wide, startup):
    rail = clone(91092, f)
    rail['height'] = f['height']
    at(children(rail)[-1], 10, f['height']-58)
    x = 216 if wide else 96
    y = 124 if wide else 0
    for src, dy in [(91109, 24), (91110, 62), (91111, 118), (91112, 159), (91113, 153), (91114, 194)]:
        obj = at(clone(src, f), x+(20 if src == 91113 else 0), y+dy)
        if src == 91113:
            rename(obj, 'Auto-connect failed' if startup else 'Disconnected', 380)
        if src == 91114 and wide:
            obj['width'] = 1008
    return x, y+208


def connection_states(wide):
    w, h, end = (1440, 900, ' · desktop') if wide else (760, 600, ' · compact')
    base = 'Connection · '
    invitation = base+'Invitation'+end
    profile = base+'Profile ready'+end
    cancel = 204997 if wide else 204230
    welcome = 210205 if wide else 205742
    start = screen(connect, invitation, 202625 if wide else 202551, w, h, {},
                   'Find server, preview the host summary and copy it. Return and try again.')
    head, body = children(start)
    find, stop = children(body)[-2:]
    link(find, base+'Server details'+end)
    link(stop, cancel)
    link(children(head)[-1], cancel)
    shortcut(start, base+'Server details'+end, cancel)

    ready = screen(connect, profile, 205148 if wide else 204381, w, h, {},
                   'Join with profile. A lost connection keeps both names for the next attempt.')
    for control in walk(ready):
        if control['name'] == 'Join with profile' and control['type'] == 'instance':
            link(control, base+'Join interrupted'+end)
        elif control['name'] in ('Close', 'Back') and control['type'] == 'frame':
            link(control, invitation)
    shortcut(ready, base+'Join interrupted'+end, invitation)

    blocked = screen(connect, base+'Identity changed'+end, 204034 if wide else 203740, w, h, {})
    header, body = children(blocked)
    link(children(header)[-1], cancel)
    link(children(body)[-2], cancel)
    link(children(body)[-1], 204074 if wide else 203780)
    link(blocked, cancel, 'Escape')

    focus = screen(connect, base+'Keyboard focus'+end, 202551, w, h)
    box = form(focus)
    outline(box, 150, 440, 184, 42)
    at(clone(202565, box), 0, 42)
    at(clone(202567, box), 0, 114)
    at(clone(202571, box), 0, 250)
    label(box, 87577, REASONS['Server details'][2], 0, 302, 478)
    label(box, 87451, REASONS['Server details'][3], 0, 351, 478)
    button(box, 'Try again', 0, 440, 138, 205062 if wide else 204295, 'primary')
    button(box, 'Summary for host', 150, 440, 184, base+'Server details · Summary'+end)
    button(box, 'Back', 346, 440, 104, invitation)
    shortcut(focus, base+'Server details · Summary'+end, invitation)

    for reason, (_, _, title, advice) in REASONS.items():
        reconnect = reason in ('Saved server', 'Automatic startup')
        startup = reason == 'Automatic startup'
        joining = reason == 'Join interrupted'
        manual = reason == 'Address lookup'
        mismatch = reason == 'Different builds'
        back = (203807 if wide else 203513) if manual else invitation
        success = (203833 if wide else 203539) if manual else (205062 if wide else 204295)
        if reconnect or joining:
            success = welcome

        def name(state):
            return base+reason+(' · '+state if state else '')+end

        for state in STATES:
            desc = 'Review a failed connection and retry with the same profile.' if reconnect and not state else None
            f = screen(rejoin if reconnect else connect, name(state), 202551, w, h, start=desc)
            if reason == 'Server details' and not state:
                link(f, base+'Keyboard focus'+end, 'Tab')
            if reconnect:
                box = f
                x, y = saved_frame(f, wide, startup)
            else:
                box = form(f, joining)
                x, y = 0, 64
            if state:
                host_summary(box, reason, state, name, x, y, 628 if reconnect else 478)
                shortcut(f, name('Copied'), name(''))
                continue
            if reconnect:
                label(box, 87577, title, x, y+24, 628)
                label(box, 89367, advice, x, y+72, 628)
                small(box, 'Try again', x, y+146, 128, success, True)
                small(box, 'Summary for host', x+140, y+146, 172, name('Summary'))
                if startup:
                    small(box, 'Turn off auto-connect', x+324, y+146, 200, 90945)
                else:
                    small(box, 'Back', x+324, y+146, 92, 8302)
                shortcut(f, success, 91061 if startup else 8302)
                continue
            if joining:
                for src in (204566, 204568, 204569, 204570, 204571):
                    clone(src, box)
                for src in (204572, 204575, 204576):
                    item = clone(src, box)
                    item['transform'][5] -= 10
                label(box, 87452, 'Username on Night Shift', 0, 195, 478)
                at(clone(204579, box), 0, 221)
                at(clone(204582, box), 0, 280)
                link(at(clone(204583, box), 168, 271), 205695 if wide else 204928)
                at(clone(204586, box), 0, 308)
                label(box, 87452, title, 0, 366, 478, 'Alert')
                label(box, 89367, advice, 0, 393, 478)
                top = 440
            else:
                label(box, 87450, 'Join a server', 0, 42, 478)
                if manual:
                    label(box, 87452, 'Server address or invitation', 0, 126, 478)
                    link(at(clone(203529, box), 0, 154), back)
                else:
                    at(clone(202567, box), 0, 114)
                    at(clone(202571, box), 0, 250)
                label(box, 87577, title, 0, 242 if manual else 302, 478)
                label(box, 87451, advice, 0, 292 if manual else 351, 478)
                top = 378 if manual else 440
            button(box, 'Back' if mismatch else 'Try again', 0, top, 138, back if mismatch else success, 'primary')
            button(box, 'Summary for host', 150, top, 184, name('Summary'))
            button(box, 'Cancel' if mismatch else 'Back', 346, top, 104, cancel if mismatch else back)
            shortcut(f, back if mismatch else success, back)


connect = section('Join a server · Connection help · #208', 0, 0, 0)
rejoin = section('Join a server · Reconnect · #208', 0, 0, 0)
for size in (False, True):
    connection_states(size)
at(rejoin, 0, below(connect))


def help_entry(group, title, wide, dest):
    """Help on the disconnected server rail. The offline example has no readings."""
    w, h = (1440, 900) if wide else (760, 600)
    f = screen(group, title, 91091, w, h, start='Choose Report a problem while offline. Try a note, then review it.')
    x, y = saved_frame(f, wide, False)
    paint(children(f)[4], 'Muted')
    label(f, 89366, 'Connect to see text channels and voice rooms.', x, y+34, 608)
    small(f, 'Connect', x, y+118, 132, None, True)
    small(f, 'Manage', x+12+132, y+118, 132, None)
    rail = children(f)[0]
    help_button = at(clone(91104, rail, empty=True), 10, 378)
    help_button.update(name='Help')
    paint(help_button, 'Hover')
    # Lucide CircleQuestionMark geometry at the same size as the app control.
    icon = at(clone(91105, help_button), 13, 13)
    icon.update(name='Help icon', width=18, height=18)
    points = [(9+9*cos(i*pi/8), 9+9*sin(i*pi/8)) for i in range(16)]
    points.extend([(6.42, 6.3), (7.05, 5.25), (8, 4.7), (9.1, 4.55), (10.2, 4.85),
                   (11.15, 5.58), (11.55, 6.67), (11.3, 7.84), (10.65, 8.6),
                   (9, 9.8), (9, 10.25), (9, 13.5), (9, 13.55)])
    pairs = [(i, (i+1) % 16) for i in range(16)] + [(i, i+1) for i in range(16, 26)] + [(27, 28)]
    icon['network'] = dict(vertices=[dict(x=x, y=y, radius=0) for x, y in points],
                           segments=[dict(a=a, b=b, ta=[0, 0], tb=[0, 0]) for a, b in pairs], regions=[])
    icon['stroke']['weight'] = 1.65
    menu = at(clone(20000, f, empty=True), 64, min(377, h-299))
    menu.update(height=281, name='Help menu')
    clone(20001, menu)
    item = at(clone(20008, menu), 4, 30)
    rename(children(item)[0], 'Join a server', 140)
    item['name'] = 'Join a server'
    for src in (20004, 20006, 20008):
        clone(src, menu)
    entry = at(clone(20002, menu), 4, 174)
    entry['name'] = 'Report a problem'
    rename(children(entry)[0], entry['name'], 140)
    for src in (20010, 20011, 20012):
        shifted = clone(src, menu)
        shifted['transform'][5] += 36
    link(entry, dest)
    shortcut(f, dest, 8302)
    link(help_button, 8302)


def diagnostics_entry(group, title, wide, dest):
    p = {}
    w, h = (960, 704) if wide else (760, 600)
    f = screen(group, title, 77111, w, h, p, 'Choose Report a problem while sharing. Try a note, then preview both exports.')
    if not wide:
        discard(p[77154])
        # Retain the approved compact geometry with dark theme bindings.
        for desktop, compact in zip(walk(f), walk(node(77545)), strict=True):
            if desktop == f:
                continue
            assert desktop['type'] == compact['type']
            for prop in ('transform', 'width', 'height', 'network'):
                if prop in compact:
                    desktop[prop] = deepcopy(compact[prop])
    rename(p[77149], 'Alpha   ·   3ecee3b', w-267)
    rename(p[77151], 'Windows   ·   x64', w-267)
    rename(p[77131], 'Reports stay on this computer until you share them.', w-400)
    link(p[77132], 77368)
    for src, target in zip((77119, 77121, 77123, 77125, 77127), (77160, 77203, 77244, 77285, 77328)):
        link(p[src], target)
    small(f, 'Report a problem', w-362, h-58, 164, dest)


def report_frame(group, name, wide, offline):
    w, h = (960, 704) if wide else (760, 600)
    f = screen(group, name, 77111, w, h)
    clone(77112, f)
    label(f, 87452, 'Offline' if offline else 'Night Shift   /   Green Room', 245, 26, 270, 'Secondary')
    label(f, 87452, 'Snapshot at 20:14', w-164, 26, 147, 'Mint')
    for y in (68, h-80):
        rule = at(clone(77116, f), 0, y)
        rule['width'] = w
    return f


def choice(parent, title, x, y, checked, target, disabled=False):
    obj = at(clone(204586, parent), x, y)
    obj['name'] = title
    square, check, caption = children(obj)
    check['visible'] = checked
    if checked:
        paint(square, 'Voice tint')
        paint(square, 'Mint', 'stroke')
    if disabled:
        paint(caption, 'Muted')
    rename(caption, title, 432)
    return link(obj, target)


def reports(group, wide, offline):
    prefix = 'Offline · ' if offline else 'Report · '
    end = ' · desktop' if wide else ' · compact'
    width, height = (960, 704) if wide else (760, 600)
    right = width-24

    def name(state):
        return prefix+state+end

    def frame(state):
        return report_frame(group, name(state), wide, offline)

    origin = name('Help' if offline else 'Diagnostics')
    if offline:
        help_entry(group, origin, wide, name('Start'))
    else:
        diagnostics_entry(group, origin, wide, name('Start'))

    description = ('I can’t reconnect after waking up my computer.' if offline
                   else 'The stream froze when I switched to fullscreen. I could still hear everyone.')
    snapshot = ('You’re offline. There are no connection readings to include.' if offline else
                'Your report covers the last 60 seconds of this connection.')
    detail = ('This report has your app build, operating system and capture time.' if offline else
              'Includes connection, voice and screen sharing measurements, plus recent diagnostic events.')
    for index, mode in enumerate(['Start', 'Private note', 'Include note']):
        typed, included = index > 0, index == 2
        f = frame(mode)
        label(f, 87577, 'Report a problem', 24, 94, width-48)
        label(f, 87451, snapshot, 24, 140, width-48, 'Ink')
        label(f, 89367, detail, 24, 173, width-48)
        label(f, 89367, 'No chat messages, recordings, screenshots or server addresses.', 24, 198, width-48)
        top = 290 if wide else 248
        label(f, 89366, 'What happened?', 24, top, 212)
        label(f, 89367, 'Optional', 201, top+4, 110)
        high = 131 if wide else 94
        box = field(f, 'Note', 24, top+38, width-48, high, 'Panel', 'Edge' if included else 'Focus')
        label(box, 87451, description if typed else 'What were you doing, and what went wrong?',
              14, 14, width-80, 'Ink' if typed else 'Muted')
        label(box, 89367, f'{len(description) if typed else 0} / 4,000', width-147, high-31, 92, 'Muted')
        link(box, name('Private note' if mode != 'Private note' else 'Start'))
        t = top+high+48
        choice(f, 'Include my note when copying or saving', 24, t, included,
               name('Private note' if included else 'Include note') if typed else None, not typed)
        label(f, 89367, 'Check your words for names or private details. The note stays separate from diagnostics.',
              56, t+38, width-86)
        label(f, 87452, 'Nothing is sent automatically.', 24, height-51, 320, 'Secondary')
        small(f, 'Discard', right-278, height-58, 100, origin)
        review = name(('Review', 'Note excluded', 'Note included')[index])
        small(f, 'Review report', right-166, height-58, 166, review, True)
        link(f, origin, 'Escape')

    for index, edit in enumerate(['Start', 'Private note', 'Include note']):
        # Separate prototype branches keep the selection, note and snapshot intact.
        included = index == 2
        variant = ('', ' · Private', ' · With note')[index]
        review = name(('Review', 'Note excluded', 'Note included')[index])

        def result(action):
            return name(action+variant)

        msg = 'Your note is included.' if included else ('Your note is left out.' if index else 'No note included.')
        outputs = ['Copy text', 'ZIP contents', 'Copied', 'Saved', 'Clipboard blocked', 'Save failed']
        for output in outputs:
            is_text = output in ('Copy text', 'Copied', 'Clipboard blocked')
            state = review if output == 'Copy text' else result(output)
            f = report_frame(group, state, wide, offline)
            label(f, 87577, 'Review your report', 24, 90, width-48)
            label(f, 87452, msg, 24, 135, 202, 'Mint' if included else 'Secondary')
            label(f, 89367, 'Nothing is sent. You decide who gets a copy.', 230, 135, width-254)
            for tab, (caption, x, w) in enumerate([('Text to copy', 24, 133), ('ZIP contents', 165, 135)]):
                active = is_text == (tab == 0)
                item = at(clone(77117 if active else 77119, f), x, 173)
                item.update(name=caption, width=w)
                rename(children(item)[0], caption, w)
                if not active:
                    link(item, review if tab == 0 else result('ZIP contents'))
            if is_text:
                sample = field(f, 'Text to copy', 24, 221, width-48, height-348,
                               'Panel', 'Focus' if output == 'Clipboard blocked' else 'Edge')
                label(sample, 89366, 'Sideband problem report', 18, 16, width-84)
                label(sample, 87452, '18 Dec 2026, 20:14 CET    ·    0.1.3    ·    3ecee3b    ·    Windows x64', 18, 52, width-84, 'Secondary')
                lines = (['Offline. No connection readings were available.'] if offline else
                         ['Connected for the last 60 seconds. Round trip 24 ms.',
                          'Voice encoder 64 kbps. Speaker buffer 40 ms.',
                          'Sharing one screen and watching two.'])
                label(sample, 87451, '\n'.join(lines), 18, 91, width-84, 'Ink')
                if included:
                    y = 142 if offline else 179
                    label(sample, 87452, 'My note', 18, y, width-84, 'Mint')
                    label(sample, 87451, description, 18, y+27, width-84, 'Ink')
                link(sample, result('Clipboard blocked'))
            else:
                rows = [
                    ('report.json', 'Build and time. No connection samples.' if offline else 'Build, time and measurements from the last minute.'),
                    ('diagnostics.log', 'Empty. No events available.' if offline else 'Redacted events from the same snapshot.'),
                    ('schema.json', 'How to read the report. No personal data.'),
                    ('notes.txt', 'Your reviewed note only.' if included else 'Empty. Your words stay out of the ZIP.'),
                ]
                box = field(f, 'Files in this ZIP', 24, 221, width-48, height-348)
                for j, (file, text) in enumerate(rows):
                    y = 18+46*j
                    label(box, 87452, file, 18, y, 154)
                    label(box, 89367, text, 170, y, width-323)
                    view = small(box, 'View', width-156, y-8, 88, result(file))
                    view['name'] = 'View '+file
                    if j < 3:
                        at(clone(77116, box), 18, y+33)['width'] = width-84
                if included:
                    label(box, 87451, description, 18, 198, width-84, 'Ink')

            status, color = {
                'Copy text': ('Copy text copies only what’s above. The ZIP also includes diagnostic files.', 'Secondary'),
                'ZIP contents': ('Save ZIP opens a file chooser on this computer.', 'Secondary'),
                'Copied': ('Copied. Paste the report wherever you want to share it.', 'Mint'),
                'Saved': ('ZIP saved on this computer. No file was sent.', 'Mint'),
                'Clipboard blocked': ('Clipboard blocked. Select the text above and press Ctrl+C.', 'Alert'),
                'Save failed': ('Couldn’t save the ZIP. Try another folder. Your report hasn’t changed.', 'Alert'),
            }[output]
            notice = label(f, 87452, status, 24, height-112, width-48, color)
            if output == 'ZIP contents':
                link(notice, result('Save failed'))
            y = height-58
            small(f, 'Edit', 24, y, 84, name(edit))
            small(f, 'Done' if output in ('Saved', 'Copied') else 'Discard', 120, y, 104, origin)
            small(f, 'Copy text', right-278, y, 128, result('Copied'))
            small(f, 'Save ZIP', right-138, y, 138, result('Saved'), True)
            link(f, name(edit), 'Escape')

        # The file views illustrate the beginning of long, scrollable documents.
        # The note never goes into the machine-generated files.
        evidence = {
            'report.json': [
                '{',
                '    "schemaVersion": 1,',
                '    "runId": "06245c37-b6fd-4688-baa7-3544e49c1261",',
                '    "testId": "diagnostics",',
                '    "acceptanceTasks": [],',
                '    "startedAt": "2026-12-18T19:14:00Z",' if offline else '    "startedAt": "2026-12-18T19:13:00Z",',
                '    "endedAt": "2026-12-18T19:14:00Z",',
                '    "build": {',
                '        "schemaVersion": 1,',
                '        "channel": "alpha",',
                '        "version": "0.1.3",',
                '        "commit": "3ecee3b",',
            ],
            'diagnostics.log': ['[]'] if offline else [
                '[',
                '    {',
                '        "atMs": 18500,',
                '        "atSeconds": 18.5,',
                '        "message": "Screen sharing started"',
                '    }',
                ']',
            ],
            'schema.json': [
                '{',
                '    "$schema": "https://json-schema.org/draft/2020-12/schema",',
                '    "$id": "https://socialspeak.local/schemas/voice-report-v1.json",',
                '    "title": "Sideband voice test report v1",',
                '    "type": "object",',
                '    "required": [',
                '        "schemaVersion",',
                '        "runId",',
                '        "testId",',
                '        "acceptanceTasks",',
                '        "startedAt",',
                '        "endedAt",',
            ],
            'notes.txt': [description] if included else [],
        }
        for filename, lines in evidence.items():
            f = frame(filename+variant)
            label(f, 87577, filename, 24, 94, width-48)
            caption = {
                'report.json': 'The diagnostic snapshot. Your note is always kept out of this file.',
                'diagnostics.log': 'No diagnostic events were available.' if offline else 'Events from the snapshot. No chat messages or notes.',
                'schema.json': 'The definition of the report format. It contains no session data.',
                'notes.txt': 'Your separate note, exactly as it will be saved.' if included else 'This file will be empty.',
            }[filename]
            label(f, 87451, caption, 24, 144, width-48)
            filebox = field(f, 'File preview', 24, 190, width-48, height-300)
            if not lines:
                label(filebox, 89367, 'Empty file', 18, 18, width-84, 'Muted')
            for j, line in enumerate(lines):
                label(filebox, 87451 if filename == 'notes.txt' else 89367, line,
                      18, 14+22*j, width-84, 'Ink')
            if filename.endswith('.json'):
                thumb = at(clone(77116, filebox), width-59, 5)
                thumb.update(name='Scroll position', width=6, height=46)
                paint(thumb, 'Muted')
            small(f, 'Back to files', 24, height-58, 142, result('ZIP contents'))
            link(f, result('ZIP contents'), 'Escape')


live = section('Settings · Report a problem · #209', 0, 0, 0)
offline = section('Settings · Report offline · #209', 0, 0, 0)
for size in (False, True):
    reports(live, size, False)
    reports(offline, size, True)
# Line up the three main entry points across the top of the canvas.
at(live, connect['width']+160, 0)
at(offline, live['transform'][4]+live['width']+160, 0)


def board(group, index, title, rows):
    p = {}
    f = at(clone(28353, group, parts=p), 40+index*880, 40)
    f['name'] = title
    rename(p[28354], title, 784)
    for i, (head, text) in enumerate(rows):
        rename(p[28356+3*i], head, 784)
        rename(p[28357+3*i], text, 784)['height'] = 60


recovery = section('Interaction plan · Connection help · #208', below(rejoin), 1800, 610)
board(recovery, 0, 'Recover in place', [
    ('Find server', 'Keep the reviewed destination in view. Announce the failed step once. Keep the invitation private. Retry only when asked. Cancel a pending attempt on exit and ignore late results.'),
    ('What we know', 'Distinguish a failed address lookup, timeout, unreadable reply and a web request that failed after the server answered. Ask for a matching build only on confirmed incompatibility. Never guess at a firewall or outage.'),
    ('Join and reconnect', 'Keep the code, profile and username on retry. Never create a second profile. Reconnect and startup use only the chosen membership. Escape does not turn off auto-connect. Voice stays off.'),
    ('Stop safely', 'Identity changes, a failed domain check and invitation mismatches still block sign-in. Keep profile unlock, username, rejected invitation and sign-in recovery ahead of generic help. Never send credentials to check availability.'),
])
board(recovery, 1, 'Share only a summary', [
    ('Summary for host', 'Replace the explanation in place. Focus the preview title. Only the box is copied. Show app version, short revision, OS family, step and a fixed reason. Use “Unknown” for a missing value.'),
    ('What stays out', 'No names, addresses, ports, fingerprints, links, codes, profile or server IDs, logs, file paths, raw errors or free text. No extra network checks. No automatic clipboard writes, storage or sending.'),
    ('Copy and return', 'Announce success without moving focus. If blocked, focus the selectable text and show the platform copy shortcut. Back or Escape restores focus to Summary for host. A retry clears the old status.'),
    ('Try this draft', 'Start at Invitation and choose Find server. Tab highlights Summary for host. Select the summary box to simulate clipboard denial. Try again succeeds. From Profile ready, join to simulate a lost connection.'),
])
report_plan = section('Interaction plan · Report a problem · #209', below(live), 1800, 610)
at(report_plan, live['transform'][4], below(live))
board(report_plan, 0, 'Capture the moment', [
    ('Help and Diagnostics', 'Both actions open or focus the same Diagnostics window. Leave the call, chat and any guided test running. If a draft is open, bring it forward without replacing its snapshot or note.'),
    ('Available evidence only', 'Freeze the available readings from this session, up to one minute. On first open, take one reading if available. Show the actual interval or a single reading. Offline, show the build and time without inventing data.'),
    ('Keep the snapshot still', 'Keep time, build, report ID and measurements fixed across edits, reconnects and failed exports. Live diagnostics stay independent. Do not start a recorder or send a report in the background.'),
    ('A separate note', 'The note is optional and starts excluded. Limit it to 4,000 characters. Disable inclusion for an empty note. Editing clears consent. Mask recognized secrets before review. Remind people that personal details can remain.'),
])
board(report_plan, 1, 'Review before sharing', [
    ('Text to copy', 'Show the exact selectable text. Copy only that text on request. An included note appears separately at the end. Keep it out of automatic fields, event logs and report.json. Never attach chat, recordings or screenshots.'),
    ('ZIP contents', 'View each file before saving. Long previews scroll. Keep notes.txt empty unless checked. The file then contains only the reviewed note. The other files are report.json, diagnostics.log and schema.json.'),
    ('Change your mind', 'Edit or Escape returns to the same draft. Tab follows reading order. Space toggles the checkbox. Enter in the note adds a line. Discard, Done or closing the window clears the draft. Restore focus to the opener.'),
    ('Try this draft', 'Select the note box to add or clear an example. Select the copy preview for clipboard denial or the file chooser hint for a failed save. Cancelling keeps the review open. Retry uses the same data.'),
])


for obj, dest, key in actions:
    trigger = dict(type='keyPress', key=key) if key else dict(type='onClick')
    entries_for_node = obj.setdefault('interactions', [])
    assert all(i['trigger'] != trigger for i in entries_for_node)
    target = dest if isinstance(dest, int) else frames[dest]['id']
    entries_for_node.append(dict(trigger=trigger, actions=[dict(type='navigate', dest=target)],
                                 transition=dict(type='instant'), duration_ms=300, easing='easeOut'))
for obj in walk(page):
    for inter in obj.get('interactions', []):
        for a in inter['actions']:
            assert node(a['dest'])['type'] == 'frame'
    if obj.get('parent') == page['id'] or obj == page or not obj.get('visible', True):
        continue
    parent = node(obj['parent'])
    x, y = obj.get('transform', [0]*6)[4:]
    if parent.get('type') == 'section' or obj['type'] in ('text','instance','frame'):
        assert x >= -1 and y >= -1 and x+obj['width'] <= parent['width']+1 and y+obj['height'] <= parent['height']+1, (parent['name'],obj['name'],x,y,obj['width'],obj['height'])

def tap(name, control):
    matches = [a['dest'] for n in walk(frames[name]) if n['name'] == control
               for i in n.get('interactions', []) if i['trigger']['type']=='onClick'
               for a in i['actions']]
    assert len(matches) == 1, (name, control, matches)
    return node(matches[0])['name']


for card, build, step, cause in summaries:
    assert [item['characters'] for item in children(card)] == [build, 'Step', step, cause]
for suffix in (' · desktop', ' · compact'):
    def connection(case):
        return 'Connection · '+case+suffix

    assert tap(connection('Invitation'), 'Find server') == connection('Server details')
    assert tap(connection('Profile ready'), 'Join with profile') == connection('Join interrupted')
    for case in REASONS:
        detail = tap(connection(case), 'Summary for host')
        assert detail == connection(case+' · Summary')
        assert tap(detail, 'Back') == connection(case)
        assert tap(detail, 'Copy summary') == connection(case+' · Copied')
        assert tap(detail, 'Selectable summary') == connection(case+' · Manual copy')
        assert tap(connection(case+' · Manual copy'), 'Back') == connection(case)
    for prefix, entry in [('Report · ', 'Diagnostics'), ('Offline · ', 'Help')]:
        start = tap(prefix+entry+suffix, 'Report a problem')
        assert tap(start, 'Discard') == prefix+entry+suffix
        private = tap(start, 'Note')
        consent = 'Include my note when copying or saving'
        included = tap(private, consent)
        assert tap(included, consent) == private
        for draft in (start, private, included):
            review = tap(draft, 'Review report')
            assert tap(review, 'Edit') == draft
            files = tap(review, 'ZIP contents')
            assert tap(files, 'Text to copy') == review
            copied = tap(tap(review, 'Text to copy'), 'Copy text')
            saved = tap(tap(files, 'Save ZIP opens a file chooser on this computer.'), 'Save ZIP')
            for filename in ('report.json', 'diagnostics.log', 'schema.json', 'notes.txt'):
                view = tap(files, 'View '+filename)
                assert tap(view, 'Back to files') == files
                text = [o.get('characters') for o in walk(frames[view])]
                has_note = any((t or '').startswith(('I can’t', 'The stream froze')) for t in text)
                assert has_note == (filename == 'notes.txt' and draft == included)
            for name in [review, files, copied, saved]:
                assert tap(name, 'Edit') == draft
                words = [o.get('characters') for o in walk(frames[name])]
                note = next(o['characters'] for o in walk(frames[private]) if o['name'].startswith(('I can’t', 'The stream froze')))
                assert (note in words) == (draft == included)

assert len(set(item['id'] for item in walk(page))) == len(list(walk(page)))
print(f'{len(frames)} screens, 4 interaction boards, {len(page["flows"])} starts, {len(actions)} actions')

# The original screens keep their IDs and review threads. Route existing
# entry points to the approved flows without replacing other failure cases.
for group in children(page):
    theme, name = group['name'][2:].split(' · ', 1)
    dest = next(node(k) for k in doc['pages'] if node(k)['name'] == theme)
    at(group, 0, max(n['transform'][5]+n['height'] for n in children(dest))+120)
    group.update(parent=dest['id'], name=name)
    dest['children'].append(group['id'])

for page_id in (1964, 8644):
    theme = node(page_id)
    starts = [s for s in page['flows'] if node(node(s['start'])['parent'])['parent'] == page_id]
    theme['flows'] = starts+[s for s in theme['flows'] if s['start'] != 91091]
node(91091)['name'] = 'Archive · Launch · Offline'


def route(control, target):
    control['interactions'] = [dict(trigger=dict(type='onClick'),
        actions=[dict(type='navigate', dest=frames[target]['id'])],
        transition=dict(type='instant'), duration_ms=300, easing='easeOut')]


# The standard Help menu and all Diagnostics tabs should reach the same task.
menu = node(20000)
menu['height'] = 281
for src in (20010, 20011, 20012):
    node(src)['transform'][5] += 36
entry = at(clone(20008, menu), 4, 174)
entry['name'] = 'Report a problem'
rename(children(entry)[0], entry['name'], 140)
route(entry, 'Offline · Start · compact')
for src in (77111, 77160, 77203, 77244, 77285, 77328, 77458, 77505, 77545):
    f = node(src)
    note = next(c for c in children(f) if c['name'].startswith('Reports omit'))
    rename(note, 'Reports stay on this computer until you share them.', f['width']-400)
    item = small(f, 'Report a problem', f['width']-362, f['height']-58, 164, None)
    if src == 77545:
        # Use the compact light overview's own panel, border and text colors.
        for target, example in [(item, node(77580)), (children(item)[0], node(77581))]:
            for key in ('bound', 'fills', 'strokes'):
                if key in example:
                    target[key] = deepcopy(example[key])
    route(item, ('Offline' if src == 77458 else 'Report')+' · Start · '+('compact' if src == 77545 else 'desktop'))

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
