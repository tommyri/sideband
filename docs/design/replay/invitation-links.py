"""Replay the approved invitation and verification flows on the pre-T-203 workspace."""
from copy import deepcopy
from io import BytesIO
import json
from pathlib import Path
import zipfile

WORKSPACE = Path(__file__).resolve().parents[1] / 'Sideband workspace.figcraft'
TITLE = 'Drafts · Invitation links and verification (#203, #204)'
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


assert node(89351)['name'] == 'Host · Invitation'
assert node(87565)['name'] == 'B · Check fingerprint'
assert not any(n['name'] == 'Share an invitation · #203' for n in nodes.values())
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


def header(frame, dest=None, host=False, browser=False):
    parts = {}
    bar = clone(89352 if host else 87438, frame, parts=parts)
    delta = frame['width'] - 760
    bar['width'] += delta
    parts[89360 if host else 87439]['width'] += delta
    if browser:
        for i in range(87442, 87449):
            parts[i]['visible'] = False
    for i in ([89361] if host else range(87442, 87449)):
        parts[i]['transform'][4] += delta
    if not browser:
        link(parts[89361 if host else 87448], dest)
        link(frame, dest, 'Escape')


def form(frame):
    return at(clone(87576, frame, empty=True), (frame['width'] - 478)/2,
              64 if frame['width'] == 760 else 200)


def board(group, x, title, rows):
    parts = {}
    obj = at(clone(28353, group, parts=parts), x, 40)
    obj['name'] = title
    rename(parts[28354], title, 784)
    for i, (heading, body) in enumerate(rows):
        rename(parts[28356+3*i], heading, 784)
        rename(parts[28357+3*i], body, 784)


# Keep the server identity inside the private link, including in the full message.
DEMO_LINK = ('sideband://join?address=nightshift.example&https=8443#'
             's.NightShiftInviteDemo_YpHnPSbb7Hf7gEa9iOYqTKs2nlp4MlhHPDtXnN7fZrN')
host = section('Join a server · Share an invitation · #203', 0, 5960, 2260)
share_states = ['Direct link', 'Direct link copied', 'Web invitation copied', 'Invitation copied',
                'Web link', 'Web link copied', 'Clipboard unavailable', 'Link selected']
for wide in (False, True):
    for i, state in enumerate(share_states[:2] if wide else share_states):
        web = state.startswith('Web')
        suffix = ' · desktop' if wide else ''
        title = 'Host · ' + state + suffix
        start = 'Copy a link and select the confirmation to simulate receiving it.' if i in (0, 4, 6) else ''
        f = scene(host, title, i, wide=wide, row=1280 if wide else 0, start=start)
        header(f, 'Invites', host=True)
        x, y = (404, 226) if wide else (64, 97)
        label(f, 87450, 'Your invitation', x, y, 600)
        label(f, 89367, 'Share it privately. You can only copy this invitation while this window is open.',
              x, y+54, 632)
        card = field(f, 'Invitation message', x, y+88, 632, 211)
        label(card, 89366, 'Join Night Shift on Sideband', 22, 18, 583)
        label(card, 89367, 'Open this link or paste the whole message into Sideband.', 22, 52, 586)
        at(clone(17918, card), 22, 92)['width'] = 588
        label(card, 89367, 'Server', 22, 113, 130)
        label(card, 87452, 'nightshift.example', 145, 113, 436)
        label(card, 89367, 'Expires', 22, 157, 130)
        label(card, 87452, '23 Dec 2026 at 18:00 UTC', 145, 157, 436)
        if state in ('Clipboard unavailable', 'Link selected'):
            card['visible'] = False
            box = field(f, 'Manual copy', x, y+88, 632, 211)
            label(box, 89366, 'Copy the link manually', 22, 22, 585)
            label(box, 89367, 'Clipboard access is unavailable. Select the link and use Copy.', 22, 59, 585)
            code = field(box, 'Selectable link', 22, 107, 588, 72,
                         'Raised' if i == 7 else 'Canvas', 'Focus')
            label(code, 89367, DEMO_LINK[:56]+'\n'+DEMO_LINK[56:], 10, 15, 570, 'Ink')
            link(code, 'Host · Link selected' if i == 6 else 'Guest · Direct link')
        button(f, 'Copy link', x, y+316, 148, 'Host · Web link copied' if web else 'Host · Direct link copied'+suffix, 'primary')
        button(f, 'Copy invitation', x+160, y+316, 166,
               'Host · Web invitation copied' if web else 'Host · Invitation copied')
        button(f, 'Back to invites', x+477, y+316, 155, 'Invites')
        msg = {1:'Link copied. Send it privately to your friend.',
               2:'Invitation copied. Your friend can paste the entire message into Sideband.',
               3:'Invitation copied. Your friend can paste the entire message into Sideband.',
               5:'Web link copied. Your friend can open it in a browser.'}.get(i)
        hint = 'This link opens a web page where your friend can launch Sideband.' if web else 'If the link won’t open in chat, your friend can paste it into Sideband.'
        feedback = label(f, 89367, msg or hint, x, y+368, 632, 'Mint' if msg else 'Secondary')
        link(feedback, {1:'Guest · Direct link'+suffix, 2:'Guest · Web link',
                        3:'Guest · Paste', 5:'Browser · Invitation'}.get(i))

parts = {}
at(scene(host, 'Invites', 3, 3080, row=1280, parts=parts), 3070, 1320)
link(parts[3101], 'Host · Direct link')

guest = section('Join a server · Open an invitation · #203', 2380, 6070, 3820)
for wide in (False, True):
    suffix = ' · desktop' if wide else ''
    for i, state in enumerate(['Browser · Invitation', 'Guest · Web link', 'Guest · Direct link']):
        f = scene(guest, state+suffix, i, row=1920 if wide else 0, wide=wide,
                  start='Review the server address before continuing.' if i in (0,2) else '')
        browser = i == 0
        header(f, 'Guest · Cancelled', browser=browser)
        body = form(f)
        label(body, 87450, 'Join a server' if not browser else 'You’re invited', 0, 52, 478)
        label(body, 87451, ('Open this invitation in the Sideband desktop app.\nYou’ll review the server before joining.' if browser else
                             'Only continue if someone you trust sent you this\ninvitation. Find server checks the address below.'), 0, 114, 478)
        card = field(body, 'Invitation destination', 0, 190, 478, 124)
        label(card, 89367, 'Server address', 19, 14, 435)
        label(card, 89366, 'nightshift.example', 19, 42, 435)
        label(card, 89367, 'Voice port 443    ·    HTTPS port 8443', 19, 82, 435)
        label(body, 89367, 'Invitation code included', 0, 328, 478, 'Mint')
        if browser:
            button(body, 'Open Sideband', 0, 380, 187, 'Guest · Web link'+suffix, 'primary')
            label(body, 89367, 'If nothing opens, copy the original link and paste it in Sideband.', 0, 449, 478)
        else:
            target = ('Domain · Name' if i == 1 else 'Guest · Name')+suffix
            link(button(body, 'Find server', 0, 380, 168, target, 'primary'), target, 'Enter')
            button(body, 'Cancel', 180, 380, 112, 'Guest · Cancelled')

f = scene(guest, 'Guest · Replace invitation', 3, start='Only the chosen invitation is kept.')
header(f, 'Guest · Direct link')
body = form(f)
label(body, 87577, 'Replace your current invitation?', 0, 60, 478)
label(body, 87451, 'You already have an invitation open. Replacing it\nwill discard its code and any verification in progress.', 0, 112, 478)
card = field(body, 'Destinations', 0, 183, 478, 130)
for j, (name, address) in enumerate([('Current', 'nightshift.example'), ('New', 'studio.example')]):
    label(card, 89367, name, 18, 24+58*j, 104)
    label(card, 87452, address, 125, 24+58*j, 330)
at(clone(17918, card), 18, 64)['width'] = 440
button(body, 'Keep current', 0, 357, 158, 'Guest · Direct link', 'primary')
button(body, 'Replace invitation', 170, 357, 184, 'Guest · Studio')
parts = {}
link(scene(guest, 'Guest · Studio', 4, frames['Guest · Web link']['id'], parts=parts),
     'Guest · Cancelled', 'Escape')
for item in parts.values():
    if item.get('characters') == 'nightshift.example':
        rename(item, 'studio.example', 440)
    if item['name'] == 'Find server' and item['type'] == 'instance':
        link(item, 'Guest · Studio found')
    if item['name'] in ('Cancel', 'Close'):
        link(item, 'Guest · Cancelled')

for i, name in enumerate(['Guest · Paste', 'Guest · Invalid link', 'Guest · Cancelled']):
    p = {}
    f = scene(guest, name, 5+i, 87437, parts=p, start='Try pasting the complete link.' if i == 1 else '')
    rename(p[87451], 'Paste an invitation, a link or a server address.', 490)
    link(p[87453], 'Guest · Direct link')
    if i == 1:
        label(f, 89367, 'This link is incomplete or invalid. Ask your host for the full link.', 141, 277, 478, 'Alert')
        at(p[87455], 141, 309)
        at(p[87457], 141, 363)
    link(p[87448], 'Guest · Cancelled' if i != 2 else None)

# First join follows the approved profile flow. Identity matching needs no extra screen.
welcome = next(int(k) for k,v in nodes.items() if v['name'] == 'Desktop · Off'
               and v['type'] == 'frame' and v['width'] == 1440)


def profile(group, prefix, status, origin, row, wide):
    suffix = ' · desktop' if wide else ''

    def dest(title):
        return prefix+' · '+title+suffix

    for i, (title, source) in enumerate([('Name',87655), ('Name entered',87684),
                                         ('Confirm',87806), ('Existing profile',87713)]):
        p = {}
        f = scene(group, dest(title), i, source, row=row, wide=wide, parts=p)
        bar, *controls = children(f)
        if wide:
            bar['width'] = 1440
            for part in children(bar):
                if part['name'] == 'Divider':
                    part['width'] = 1440
                elif part['transform'][4] > 400:
                    part['transform'][4] += 680
            for part in controls:
                part['transform'][4] += 340
                part['transform'][5] += 146
        for part in children(bar):
            if part['name'] == 'Close':
                link(part, 'Guest · Cancelled')
        link(f, 'Guest · Cancelled', 'Escape')
        rename(p[[87672,87701,87823,87730][i]], status, 470)
        if i != 2:
            description = 'Choose a name for your Sideband profile. You can choose a different username on Night Shift.'
            rename(p[{0:87674,1:87703,3:87732}[i]], description, 478)
        if i < 2:
            if not i:
                link(p[87678], dest('Name entered'))
            else:
                link(p[87709], dest('Confirm'))
            link(p[87675 if i == 0 else 87704], origin+suffix)
            link(p[87682 if i == 0 else 87711], dest('Existing profile'))
        elif i == 2:
            if prefix == 'Address':
                # The address-only example is open for registration.
                p[87842]['visible'] = p[87843]['visible'] = False
                for k in [87838, 87834, 87836]:
                    p[k]['transform'][5] -= 75
            else:
                rename(p[87844], 'NightShiftInviteDemo_Q', 440)
            if prefix == 'Guest':
                label(f, 89367, 'Joining saves this server’s identity on this computer.',
                      481 if wide else 141, 427+(146 if wide else 0), 478)
                p[87838]['transform'][5] += 23
                p[87834]['transform'][5] += 12
                p[87836]['transform'][5] += 10
            link(p[87834], 'Guest · Welcome'+suffix)
            link(p[87836], dest('Name entered'))
        else:
            link(p[87733], dest('Name'))


for wide in (False, True):
    suffix = ' · desktop' if wide else ''
    profile(guest, 'Guest', 'Matches your invitation', 'Guest · Direct link', 2860 if wide else 1280, wide)
    f = scene(guest, 'Guest · Welcome'+suffix, 3, welcome if wide else 88371, wide=wide,
              row=1920 if wide else 0, parts={})
    if not wide:
        at(f, 3300, 40)
p = {}
studio = at(scene(guest, 'Guest · Studio found', 3, 87655, row=1920, parts=p), 4100, 40)
rename(p[87670], 'Studio', 415)
rename(p[87671], 'studio.example:443', 415)
rename(p[87669], 'S', 40)
rename(p[87674], 'Your invitation is ready. Name your Sideband profile. You’ll confirm your username on Studio next.', 478)
link(p[87675], 'Guest · Studio')
link(studio, 'Guest · Studio', 'Escape')

domain = section('Join a server · Verified domain · #203', 6320, 5960, 1620)
for wide in (False, True):
    profile(domain, 'Domain', 'Verified domain', 'Guest · Web link', 640 if wide else 0, wide)

manual = section('Join a server · First visit by address · #204', 8060, 5960, 3200)
errors = section('Join a server · Connection stopped · #204', 11380, 5960, 1620)
current = [node(i)['characters'] for i in (87581,87582)]
old = ['C592 AE3D 412D 2390  AD21 4E5B 8B12 DCEF', '7702 DE91 09C2 5959  2331 F17E 7806 2D91']


def fingerprint(parent, title, lines, y):
    box = field(parent, title, 0, y, 478, 90)
    label(box, 87452, title, 14, 9, 448)
    for j, line in enumerate(lines):
        label(box, 87581, line, 14, 36+22*j, 448)


def manual_entry(wide):
    suffix = ' · desktop' if wide else ''
    row = 1280 if wide else 0
    def dest(name):
        return 'Address · '+name+suffix

    p = {}
    f = scene(manual, dest('Entered'), 0, 87462, wide=wide, row=row, parts=p,
              start='Find a new server using only its address.')
    bar, *controls = children(f)
    if wide:
        bar['width'] = 1440
        for part in children(bar):
            if part['name'] == 'Divider':
                part['width'] = 1440
            elif part['transform'][4] > 400:
                part['transform'][4] += 680
        for part in controls:
            part['transform'][4] += 340
            part['transform'][5] += 146
    p[87487]['visible'] = False
    rename(p[87476], 'Paste an invitation, a link or a server address.', 478)
    link(link(p[87482], dest('Trust')), dest('Trust'), 'Enter')
    link(p[87473], 'Guest · Cancelled')
    link(f, 'Guest · Cancelled', 'Escape')
    for expanded in (False, True):
        f = scene(manual, dest('Security details' if expanded else 'Trust'), 1+int(expanded),
                  wide=wide, row=row)
        header(f, dest('Entered'))
        body = form(f)
        label(body, 87577, 'Trust this server?', 0, 36, 478)
        label(body, 87451, 'Only continue if you got this address from someone\nyou trust. Sideband can’t verify it on its own.', 0, 86, 478)
        card = field(body, 'New address', 0, 158, 478, 61)
        label(card, 89366, 'nightshift.example', 16, 17, 446)
        label(body, 89367, 'We’ll remember this server on this computer and stop if its identity changes.',
              0, 233, 478)
        button(body, 'Hide security details' if expanded else 'Security details', 0, 275, 184,
               dest('Trust' if expanded else 'Security details'))
        if expanded:
            fingerprint(body, 'Server fingerprint (SHA-256)', current, 330)
        y = 446 if expanded else 357
        button(body, 'Trust and continue', 0, y, 190, dest('Name'), 'primary')
        button(body, 'Cancel', 202, y, 106, dest('Entered'))
    profile(manual, 'Address', 'Trusted on this computer', 'Address · Entered',
            row+(940 if wide else 640), wide)


def stopped(wide):
    suffix = ' · desktop' if wide else ''
    for i, (state, title, reason, action) in enumerate([
        ('Invitation mismatch', 'The server doesn’t match your invite',
         'We stopped before sharing your invitation code.\nAsk your friend for a new invitation in a chat you trust.', 'Back'),
        ('Identity changed', 'This server’s identity changed',
         'This might be a different server. Check with your host\nbefore trying to connect again.', 'Stay disconnected'),
        ('Domain unverified', 'We couldn’t verify this address',
         'Sideband stopped the connection. Check the address\nwith your host or try again later.', 'Back'),
        ('Security details', 'Server identity changed',
         'Check with your host in a conversation you trust.\nYour saved identity has stayed the same.', 'Back'),
    ]):
        f = scene(errors, 'Stopped · '+state+suffix, i, row=640 if wide else 0, wide=wide,
                  start='See what happens when the server cannot be verified.' if i<3 else '')
        back = ['Guest · Cancelled', 'Startup · Disconnected', 'Guest · Cancelled',
                'Stopped · Identity changed'+suffix][i]
        header(f, back)
        body = form(f)
        label(body, 87452, 'nightshift.example', 0, 36, 478, 'Secondary')
        label(body, 87577, title, 0, 72, 478, 'Alert')
        label(body, 87451, reason, 0, 126, 478)
        if i == 3:
            fingerprint(body, 'Saved fingerprint', old, 197)
            fingerprint(body, 'Fingerprint received', current, 296)
        button(body, action, 0, 424 if i == 3 else 226, 188 if i == 1 else 119, back, 'primary')
        if i == 1:
            button(body, 'Security details', 200, 226, 163, 'Stopped · Security details'+suffix)


for wide in (False, True):
    manual_entry(wide)
    stopped(wide)

startup = section('Join a server · Certificate change · #204', 13120, 1640, 680)
for i, (title, source) in enumerate([('Identity changed',91121), ('Disconnected',91151)]):
    p = {}
    f = scene(startup, 'Startup · '+title, i, source, parts=p,
              start='Automatic connection stops when a saved identity changes.' if not i else '')
    heading = p[91175 if i else 91145]
    hint = p[91176 if i else 91146]
    rename(heading, 'You’re disconnected' if i else 'Night Shift’s identity changed', 606)
    rename(hint, 'Ask your host why the server changed before reconnecting.' if i else
           'Sideband stopped before signing you in. Check with your host.', 608)
    control = p[91177 if i else 91147]
    control['name'] = 'Review change'
    rename(children(control)[0], 'Review change', 192)
    link(control, 'Stopped · Identity changed')
    if not i:
        p[91149]['name'] = 'Stay disconnected'
        rename(children(p[91149])[0], 'Stay disconnected', 202)
        link(p[91149], 'Startup · Disconnected')
        link(f, 'Startup · Disconnected', 'Escape')

plans = section('Interaction plan · Invitation links and verification · #203, #204', 13920, 2680, 610)
board(plans, 40, 'Share an invitation', [
    ('Give the host two ways to share', 'Show the server and expiry. Copy link copies the private link. Copy invitation includes that same link in a message. Show the full selectable value if clipboard access fails. Keep the existing limits.'),
    ('Use the verified address', 'Use HTTPS for the exact public endpoint verified in this session. Open Sideband hands off from the browser. A self-signed server or edited endpoint uses a direct link. Both can be pasted.'),
    ('One invitation from a friend', 'For a self-signed server, include the whole expected identity from the connected, trusted session in the private link. Copy invitation includes the same link. The host never sends a separate fingerprint.'),
    ('Try the prototype', 'Choose Copy link and select the confirmation to play the guest’s part. Select the name field, Continue and Join with profile. All copy, lookup and join actions are simulated.')
])
board(plans, 920, 'Open a link safely', [
    ('Put the invitation first', 'A valid link pauses automatic startup for this launch. Keep its saved preference. Bring the app forward once. Never interrupt an existing call, lose a draft or replace a pairing request.'),
    ('Review the destination', 'Show the address and ports. Focus Find server. Wait for the guest to activate it before probing. A browser first loads the host’s HTTPS page. A preview cannot use the invitation.'),
    ('Keep control on a second link', 'Ignore repeats. For a different invitation, focus Keep current. Escape keeps the first one. Replace clears the old code and comparison. An invalid link never echoes a code or replaces a valid setup.'),
    ('Join explicitly', 'The link alone cannot save trust. Only Join with profile submits proof and the invitation code. Land on Welcome with no open channel or audio. Cancel returns to the prior task.')
])
board(plans, 1800, 'Verify a server', [
    ('Join from a trusted friend', 'Compare the full invitation identity with both live connections. Put “Matches your invitation” next to the address during profile setup. This depends on who sent the invitation. Skip the extra trust screen.'),
    ('Remember the server on Join', 'Keep the match in memory. Clear it if the user leaves or changes the address. Check the identity again before sending anything private. Only the normal Join action can save new trust.'),
    ('First visit with an address alone', 'For a new self-signed server, show the address and Trust and continue. Security details reveals the fingerprint on request. Cancel or Escape leaves trust unchanged. Verified domains and returning members continue as usual.'),
    ('Stop on a conflict', 'An invitation mismatch, changed saved identity or failed public verification stops sign-in. No override in this flow. Explain how to reach the host. A new invitation cannot replace an existing trust decision.')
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


for size in ('', ' · desktop'):
    assert follow('Guest · Direct link'+size, 'Find server') == 'Guest · Name'+size
    assert follow('Browser · Invitation'+size, 'Open Sideband') == 'Guest · Web link'+size
    assert follow('Guest · Web link'+size, 'Find server') == 'Domain · Name'+size
    assert follow('Address · Entered'+size, 'Find server') == 'Address · Trust'+size
    assert follow('Address · Trust'+size, 'Security details') == 'Address · Security details'+size
    for state in ('Trust','Security details'):
        assert follow('Address · '+state+size, 'Trust and continue') == 'Address · Name'+size
        assert follow('Address · '+state+size, 'Cancel') == 'Address · Entered'+size
    for prefix in ('Guest','Domain','Address'):
        assert follow(prefix+' · Name entered'+size, 'Continue') == prefix+' · Confirm'+size
        assert follow(prefix+' · Confirm'+size, 'Join with profile') == 'Guest · Welcome'+size

# No invitation screen asks a person to handle fingerprints. No warning can approve trust.
for name, frame in frames.items():
    if name.startswith(('Stopped ·','Startup ·')):
        for obj in walk(frame):
            for interaction in obj.get('interactions', []):
                target = node(interaction['actions'][0]['dest'])['name']
                assert target.startswith(('Stopped ·','Startup ·','Guest · Cancelled')), target
    if 'Security details' not in name:
        assert all('fingerprint' not in obj.get('characters','').lower() for obj in walk(frame)), name
    if name.startswith('Guest · Name') or name.startswith('Guest · Confirm'):
        assert any(obj.get('characters') == 'Matches your invitation' for obj in walk(frame))

assert follow('Guest · Replace invitation', 'Keep current') == 'Guest · Direct link'
assert follow('Guest · Replace invitation', 'Replace invitation') == 'Guest · Studio'
assert follow('Startup · Identity changed', 'Stay disconnected') == 'Startup · Disconnected'
for parent in [page, *children(page)]:
    for i, a in enumerate(children(parent)):
        x, y = a['transform'][4:]
        right, bottom = x+a['width'], y+a['height']
        if parent is not page:
            assert right <= parent['width'] and bottom <= parent['height'], a['name']
        for b in children(parent)[i+1:]:
            left, top = b['transform'][4:]
            assert right <= left or bottom <= top or left+b['width'] <= x or top+b['height'] <= y, (a['name'],b['name'])

# Preserve the trial routes and approval history. Direct the active starts
# and walkthrough index to the approved flows.
join = node(1964)
for key in (28184, 89350, 87436):
    node(key)['name'] = 'Archive · '+node(key)['name']
for flow in join['flows']:
    if flow['start'] in (87437,87514,87744,89351,91121,2532,3028,3277):
        flow['name'] = 'Archive · '+flow['name']
for interaction in node(8681)['interactions']:
    for action in interaction['actions']:
        if action.get('dest') == 87437:
            action['dest'] = frames['Guest · Direct link']['id']
for group in children(page):
    theme, name = group['name'][2:].split(' · ', 1)
    dest = next(node(k) for k in doc['pages'] if node(k)['name'] == theme)
    y = max(c['transform'][5]+c['height'] for c in children(dest))
    at(group, 0, y+120)
    group.update(parent=dest['id'], name=name)
    dest['children'].append(group['id'])
join['flows'] = page['flows']+join['flows']
doc['pages'].remove(page['id'])
del nodes[str(page['id'])]
doc['current_page'] = join['id']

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
