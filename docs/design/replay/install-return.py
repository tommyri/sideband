"""Replay the approved installation handoff on the post-205/206 workspace."""
from copy import deepcopy
from io import BytesIO
import json
from pathlib import Path
import zipfile

WORKSPACE = Path(__file__).resolve().parents[1] / 'Sideband workspace.figcraft'
TITLE = 'Drafts · Install and return (#207)'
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


assert node(202502)['name'] == 'Browser · Invitation'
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


def scene(group, title, index, wide, count, source=87437, parts=None, start=''):
    width, height = (1440, 900) if wide else (760, 600)
    x = 40 + (index % 4) * (width + 40)
    y = 40 + (index // 4) * (height + 40)
    if wide:
        y += ((count+3)//4)*640
    f = at(clone(source, group, empty=parts is None, parts=parts), x, y)
    f.update(name=title, width=width, height=height)
    assert title not in frames
    frames[title] = f
    if start:
        page['flows'].append(dict(name=title, start=f['id'], description=start))
    return f


def heading(f):
    header = clone(202503, f)
    header['width'] = children(header)[0]['width'] = f['width']


def outline(parent, x, y, w, h):
    obj = field(parent, 'Keyboard focus', x-4, y-4, w+8, h+8, 'Canvas', 'Focus')
    obj['strokes'][0]['weight'] = 2
    return obj


# The public server sees /join only. Copy reconstructs the original HTTPS
# link in memory after the address bar has been cleared.
WEB_LINK = 'https://nightshift.example:8443/join#443:NightShiftInviteDemo_Q'
DIRECT = ('sideband://join?address=nightshift.example&https=8443#'
          's.NightShiftInviteDemo_YpHnPSbb7Hf7gEa9iOYqTKs2nlp4MlhHPDtXnN7fZrN')
# Reserved example, matching the website study. Never a clickable external URL.
INSTALL = 'https://get.sideband.example/download/8bf6d914b7c4b6951e720c5db651fb2f37b0f28f/'
browser = section('Join a server · Install and return · #207', 0, 5960, 4780)
private = section('Join a server · Private invitation · #207', 4900, 5960, 3200)
app = section('Join a server · After installation · #207', 8240, 5960, 3200)
plan = section('Interaction plan · Install and return · #207', 11560, 2680, 610)
existing = {n['name']: n['id'] for n in nodes.values() if n['type'] == 'frame'}
browser_states = ['Invitation', 'Back in this tab', 'Open again', 'Copied', 'Copy blocked',
                  'Ask the host', 'Keyboard focus', 'Reopened without link', 'No script',
                  'Copied without download']
host_states = ['Host', 'Copied message', 'Copied link', 'Full message',
               'Host without download', 'Message without download', 'Return to message',
               'Copied link without download']
app_states = ['Review web link', 'Review direct link', 'Paste web link', 'Paste message',
              'Expired invitation', 'New code']


def draft(wide):
    suffix = ' · desktop' if wide else ' · compact'

    def web(state):
        return 'Browser · '+state+suffix

    def host(state):
        return 'Private · '+state+suffix

    def desktop(state):
        return 'After install · '+state+suffix

    for i, state in enumerate(browser_states):
        intro = {
            'Invitation': 'Get Sideband simulates leaving and returning to this tab. Choose Open Sideband or try Copy invitation.',
            'Open again': 'A declined launch stays in this tab. Retry or copy the invitation.',
            'Copy blocked': 'Select the example link to simulate a manual copy and paste.',
            'Ask the host': 'No reviewed site or public release ID. The invitation still works.',
            'Reopened without link': 'A reload lost the fragment. Select the instruction to simulate reopening from chat.',
        }.get(state, '')
        f = scene(browser, web(state), i, wide, len(browser_states), start=intro)
        heading(f)
        body = at(clone(202515, f, empty=True), (f['width']-478)/2, 218 if wide else 84)
        body.update(height=510, clip=False)
        if state in ('Reopened without link', 'No script'):
            missing = state == 'Reopened without link'
            label(body, 87450, 'Reopen the invitation' if missing else 'Use the original link', 0, 89, 478)
            text = ('This tab no longer has the full invitation. Open the link\nfrom your host’s message again.' if missing else
                    'Copy the original link from your host’s message\nand paste it into the Sideband desktop app.')
            link(label(body, 87451, text, 0, 154, 478), web('Invitation') if missing else desktop('Paste web link'))
            label(body, 89367, 'Need the app or a new invitation? Ask your host.', 0, 229, 478)
            continue
        after = state == 'Back in this tab'
        retry = state == 'Open again'
        unavailable = state in ('Ask the host', 'Copied without download')
        blocked = state == 'Copy blocked'
        copied = state.startswith('Copied')
        label(body, 87450, 'You’re invited', 0, 6, 478)
        text = ('Once you’ve installed Sideband, open the invitation\nhere. You’ll review the server before joining.' if after else
                'If nothing opened, try again or copy the invitation\nand paste it into the Sideband desktop app.' if retry else
                'Open this invitation in the Sideband desktop app.\nYou’ll review the server before joining.')
        label(body, 87451, text, 0, 66, 478)
        at(clone(202518, body), 0, 136)
        label(body, 89367, 'Invitation code included', 0, 272, 478, 'Mint')
        if state == 'Keyboard focus':
            outline(body, 0, 314, 192, 42)
        button(body, 'Open Sideband', 0, 314, 192, desktop('Review web link'), 'primary')
        button(body, 'Copy invitation', 204, 314, 168,
               web('Copied without download' if unavailable else 'Copied'))
        if blocked:
            label(body, 89367, 'Couldn’t copy. Select the link below and copy it into Sideband.', 0, 373, 478)
            value = field(body, 'Select invitation manually', 0, 405, 478, 68, 'Raised', 'Focus')
            # A visual line break only. Actual clipboard contents have no newline.
            label(value, 89367, WEB_LINK.replace('#', '#\n'), 12, 12, 448, 'Ink')
            link(value, desktop('Paste web link'))
        else:
            if copied:
                link(label(body, 89367, 'Invitation copied. Paste it into Sideband to continue.',
                           0, 368, 478, 'Mint'), desktop('Paste web link'))
            if unavailable:
                label(body, 87452, 'Need Sideband?', 0, 406, 478)
                label(body, 89367, 'Ask your host for the matching installer, then return to this tab.', 0, 438, 478)
            else:
                y = 407 if copied else 390
                button(body, 'Get Sideband', 0, y, 155, web('Back in this tab'))
                label(body, 89367, 'Opens downloads in a new tab.\nCome back here after installing.', 171, y+1, 306)
                if not copied:
                    link(label(body, 89367, 'If nothing opens, copy the invitation and paste it into Sideband.',
                               0, y+63, 478), web('Open again'))
        link(f, desktop('Review web link'), 'Enter')

    for i, state in enumerate(host_states):
        message = state in ('Full message', 'Message without download', 'Return to message')
        available = 'without download' not in state
        intro = {
            'Host': 'Choose Copy invitation, then select the confirmation to see the message. Copy link stays direct.',
            'Full message': 'Example chat message. Select the direct link or the paste instruction.',
            'Host without download': 'The current build directs guests to their host. Select Copy invitation to see the text.',
        }.get(state, '')
        p = {}
        f = scene(private, host(state), i, wide, len(host_states), 202174,
                  None if message else p, intro)
        if message:
            # Storyboard only. No additional Sideband screen between chat and review.
            x = (f['width']-632)/2
            y = 182 if wide else 40
            label(f, 89366, 'Your host’s message', x, y, 620)
            label(f, 89367, 'After installing · Open the direct link or paste the whole message into Sideband.'
                  if state == 'Return to message' else 'Example in a private chat · Links and clipboard actions are simulated.',
                  x, y+36, 628)
            shift = 0 if available else 58
            card = field(f, 'Full invitation in chat', x, y+88, 632, 392-shift)
            label(card, 89366, 'Join Night Shift on Sideband', 22, 20, 585)
            label(card, 87452, 'Need the app? Install it first, then return to this message.' if available else
                  'Need the app? Ask me for the installer, then come back here.', 22, 74, 590)
            if available:
                install = label(card, 89367, INSTALL, 22, 107, 588, 'Mint')
                if state != 'Return to message':
                    link(install, host('Return to message'))
            link(label(card, 87452, 'Open this link or paste the whole message into Sideband.',
                       22, 175, 588), desktop('Paste message'))
            link(label(card, 89367, DIRECT.replace('#', '#\n'), 22, 208, 588, 'Mint'),
                 desktop('Review direct link'))
            at(clone(17918, card), 22, 276)['width'] = 588
            label(card, 89367, 'Server', 22, 303, 90)
            label(card, 87452, 'nightshift.example', 134, 303, 447)
            label(card, 89367, 'Expires', 22, 343, 90)
            label(card, 87452, '23 Dec 2026 at 18:00 UTC', 134, 343, 447)
            for obj in children(card):
                if obj['transform'][5] >= 175:
                    obj['transform'][5] -= shift
            continue
        if wide:
            p[202175]['width'] = p[202183]['width'] = 1440
            assert all(p[key]['width'] == 3 for key in range(202176, 202180))
            p[202184]['transform'][4] += 680
            for obj in children(f)[1:]:
                obj['transform'][4] += 340
                obj['transform'][5] += 135
        link(p[202184], 202474)
        link(p[202200], 202474)
        link(f, 202474, 'Escape')
        for key in range(202191, 202196):
            p[key]['transform'][5] += 21
        p[202188]['height'] += 21
        msg = ('Need the app? Install it first, then return to this message.' if available else
               'Need the app? Ask me for the installer, then come back here.')
        rename(p[202190], msg+'\nOpen this link or paste the whole message into Sideband.', 586)['height'] = 40
        for key in [202196, 202198, 202200, 202202]:
            p[key]['transform'][5] += 21
        link(p[202196], host('Copied link' if available else 'Copied link without download'))
        link(p[202198], host('Copied message' if available else 'Message without download'))
        feedback = p[202202]
        if state.startswith('Copied'):
            full = state == 'Copied message'
            rename(feedback, 'Invitation copied. Send the whole message to your friend.' if full else
                   'Link copied. Your friend can open it in Sideband.', 632)
            link(paint(feedback, 'Mint'), host('Full message') if full else desktop('Review direct link'))
        else:
            rename(feedback, 'Copy invitation includes an install link. Copy link opens the app directly.' if available
                   else 'Copy invitation tells your friend to ask you for the installer.', 632)

    for i, state in enumerate(app_states):
        p = {}
        expired = i >= 4
        source = ([202600, 202625] if wide else [202526, 202551])[i] if i < 2 else (
            202752 if not expired else existing['Profile · '+('Invite rejected' if i == 4 else 'Retry')+suffix])
        intro = ('Select the code to simulate receiving a fresh one. Retry with the existing profile.' if i == 4 else '')
        f = scene(app, desktop(state), i, wide, len(app_states), source, p, intro)
        if 2 <= i < 4:
            if wide:
                p[202753]['width'] = p[202754]['width'] = 1440
                for obj in children(p[202753])[3:]:
                    obj['transform'][4] += 680
                for obj in children(f)[1:]:
                    obj['transform'][4] += 340
                    obj['transform'][5] += 135
            link(p[202768], desktop('Review web link' if i == 2 else 'Review direct link'))
        else:
            for k, obj in p.items():
                if node(k).get('interactions'):
                    obj['interactions'] = deepcopy(node(k)['interactions'])
                    for inter in obj['interactions']:
                        for action in inter['actions']:
                            if action.get('dest') == existing['Profile · Retry'+suffix]:
                                action['dest'] = 'pending:'+desktop('New code')
            if i == 4:
                for obj in p.values():
                    if obj.get('characters','').startswith('Ask the host for a new code'):
                        rename(obj, 'Ask the host for a new code, then replace this one.', 478)
        if i < 2:
            link(f, existing[('Domain' if not i else 'Profile')+' · Choose names'+suffix], 'Enter')


for wide in (True, False):
    draft(wide)

phone = scene(browser, 'Browser · On a phone', 2, False, 9, start='Open the original message on a computer.')
at(phone, 3360, 40).update(width=390, height=844)
heading(phone)
label(phone, 87577, 'You’re invited', 24, 125, 342)
label(phone, 87451, 'Open your host’s message on the\ncomputer where you’ll use Sideband.', 24, 181, 342)
destination = field(phone, 'Invitation destination', 24, 268, 342, 124)
label(destination, 89367, 'Server address', 18, 14, 306)
label(destination, 89366, 'nightshift.example', 18, 42, 306)
label(destination, 89367, 'Voice port 443    ·    HTTPS port 8443', 18, 82, 306)
label(phone, 87452, 'On your computer', 24, 438, 342)
link(label(phone, 87451, 'Open the invitation link again. If you\nneed the app, choose Get Sideband\nor ask your host for the installer.', 24, 476, 342),
     'Browser · Invitation · desktop')
label(phone, 89367, 'Keep your invitation private.', 24, 613, 342)


def board(index, title, rows):
    p = {}
    f = at(clone(28353, plan, parts=p), 40+index*880, 40)
    f['name'] = title
    rename(p[28354], title, 784)
    for i, (head, text) in enumerate(rows):
        rename(p[28356+3*i], head, 784)
        rename(p[28357+3*i], text, 784)['height'] = 60


board(0, 'Leave the invitation open', [
    ('Already installed', 'Open Sideband asks the operating system to launch the app. The guest reviews the destination before Find server. Only Join with profile joins the server. Voice stays off.'),
    ('Get Sideband', 'Open the reviewed public download guide in a separate tab without a referrer or opener. Send only a public release identifier. Keep the private link in memory in the original tab.'),
    ('Come back after installing', 'Keep Open Sideband and Copy invitation available. Never detect installation, poll, launch on focus or infer success from elapsed time. A cancelled download or launch can be retried.'),
    ('Try both workspaces', 'Get Sideband simulates returning to the first tab. Try the download choices in the website’s Return to your invitation page. Both flows use examples. No installer runs.'),
])
board(1, 'Return from a private message', [
    ('Share privately', 'Copy link keeps the direct app link. Copy invitation adds a separate install instruction for guests without Sideband. If there is no approved site or release, tell them to ask the host.'),
    ('Open the original message', 'After installing, open the direct link or paste the entire message into Sideband. Only the invitation link supplies the address, ports, identity and code. Ignore the install step when joining.'),
    ('Do not spend a use', 'Previews, copying, downloading and launching cannot consume a use. Keep Find server, identity verification and explicit profile confirmation. Never put the code in installer arguments.'),
    ('Try the prototype', 'Choose Copy invitation and select the confirmation to play the guest. In the example chat, select the direct link or the paste instruction. The original message stays in the chat app.'),
])
board(2, 'Recover without starting over', [
    ('Clipboard and keyboard', 'Follow visual order with Tab. Enter or Space activates a focused button. Announce copy feedback. If blocked, focus the selectable link. Copy the original HTTPS invitation with its fragment.'),
    ('Closed tab, reload or scripts off', 'Reopen the host’s message. A reload has no saved code. Without scripts, copy the original link from chat and paste it into Sideband. Never ask for the invitation on the download site.'),
    ('Phone and unavailable builds', 'Reopen the original message on a computer. A phone offers no installer. Without a reviewed match for the operating system and processor, ask the host. Do not suggest another revision.'),
    ('Expired while installing', 'Only the server can reject a code at Join. Ask the host for a fresh code, then retry with the same profile and username. A changed identity still stops sign-in.'),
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
            if isinstance(a['dest'], str):
                a['dest'] = frames[a['dest'].removeprefix('pending:')]['id']
            assert node(a['dest'])['type'] == 'frame'
    if obj.get('parent') == page['id'] or obj == page or not obj.get('visible', True):
        continue
    parent = node(obj['parent'])
    x, y = obj.get('transform', [0]*6)[4:]
    if obj['name'] == 'Keyboard focus':
        assert not parent['clip'] and x == -4
    elif parent.get('type') == 'section' or obj['type'] in ('text','instance','frame'):
        assert x >= -1 and y >= -1 and x+obj['width'] <= parent['width']+1 and y+obj['height'] <= parent['height']+1, (parent['name'],obj['name'],x,y,obj['width'],obj['height'])

def tap(name, control):
    matches = [a['dest'] for n in walk(frames[name]) if n['name'] == control
               for i in n.get('interactions', []) if i['trigger']['type']=='onClick'
               for a in i['actions']]
    assert len(matches) == 1, (name, control, matches)
    return node(matches[0])['name']


for size in [' · desktop', ' · compact']:
    back = tap('Browser · Invitation'+size, 'Get Sideband')
    assert back == 'Browser · Back in this tab'+size
    review = tap(back, 'Open Sideband')
    assert tap(review, 'Find server') == 'Domain · Choose names'+size
    assert tap(back, 'Copy invitation') == 'Browser · Copied'+size
    assert tap('Private · Host'+size, 'Copy invitation') == 'Private · Copied message'+size
    assert tap('After install · Review direct link'+size, 'Find server') == 'Profile · Choose names'+size
    assert tap('After install · Expired invitation'+size, 'Invite code') == 'After install · New code'+size
    assert tap('After install · New code'+size, 'Join with profile') == 'Welcome · First visit'+size
    no_download = 'Browser · Ask the host'+size
    for screen in [no_download, tap(no_download, 'Copy invitation')]:
        assert not any('Get Sideband' in obj['name'] for obj in walk(frames[screen]))

# Keep original frames and their review threads. The old invitation manager,
# clipboard examples and web sharing now enter the approved return flow.
replacements = {
    202174: 'Private · Host · compact', 202416: 'Private · Host · desktop',
    202203: 'Private · Copied link · compact', 202445: 'Private · Copied link · desktop',
    202261: 'Private · Copied message · compact',
    202502: 'Browser · Invitation · compact', 202576: 'Browser · Invitation · desktop',
}
for old in replacements:
    node(old)['name'] = 'Archive · '+node(old)['name']
for obj in walk(node(1964)):
    for interaction in obj.get('interactions', []):
        for action in interaction['actions']:
            if action.get('dest') in replacements:
                action['dest'] = frames[replacements[action['dest']]]['id']
node(1964)['flows'] = [s for s in node(1964)['flows'] if s['start'] not in replacements]
for group in children(page):
    theme, name = group['name'][2:].split(' · ', 1)
    dest = next(node(k) for k in doc['pages'] if node(k)['name'] == theme)
    at(group, 0, max(n['transform'][5]+n['height'] for n in children(dest))+120)
    group.update(parent=dest['id'], name=name)
    dest['children'].append(group['id'])
node(1964)['flows'] = page['flows']+node(1964)['flows']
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
print(f'{len(frames)} screens, 3 interaction boards, {len(page["flows"])} starts')
