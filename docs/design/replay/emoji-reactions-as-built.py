"""Draw the emoji, picker and reactions states as built (T-124 to T-128) on a draft page for review.

The maintainer approved the draft page on 2026-12-11. The record is now emoji-reactions-as-built-approved.py, which
runs this script as its drawing stage and then moves the frames onto the themed pages. Do not run this one on its
own any more: the workspace no longer has a draft page, and its frames are already on the themed pages.

Usage, from the repository root (needs figcraft-cli 0.18 on PATH):
    python3 -I docs/design/replay/emoji-reactions-as-built.py IN.figcraft OUT.figcraft

Adds the page "Drafts · Emoji and reactions as built (#78 #99 #79)" at the end of the page list of whatever
IN holds, and writes OUT (which may be the same path). A draft page of that name already in IN is deleted
first, so running the script twice gives one page. No other page changes. The approved designs (#78, #99,
#79, approved 2026-12-07) and their components must be in IN: every node the script copies from or places
an instance of is checked by name first.

The drawings reuse the approved helpers in replay/emoji-and-reactions/ (shells, counters, the picker, the
dialogs) and the components on Design system → Emoji and reactions · components, so the drafts match the
approved frames beside them. What each frame shows was read from the desktop app's components and CSS and
checked in Chromium with the e2e bridge fixture (apps/desktop/e2e). Sections are named after where they will
move on approval. Check exports go to $EMOJI_CHECKS (default: a folder in the system temp directory).
"""
import json
import os
import sys
import tempfile
import zipfile

IN, OUT = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
HERE = os.path.dirname(os.path.abspath(__file__))
os.environ['EMOJI_IN'], os.environ['EMOJI_OUT'] = IN, OUT
os.environ.setdefault('EMOJI_CHECKS', os.path.join(tempfile.gettempdir(), 'emoji-as-built-checks'))
sys.path.insert(0, os.path.join(HERE, 'emoji-and-reactions'))

PAGE_NAME = 'Drafts · Emoji and reactions as built (#78 #99 #79)'

# Nodes copied, or used through the approved helpers, checked by name before anything is drawn.
SOURCES = {
    1: 'Chat and voice', 8798: 'Server administration', 2: 'Design system', 1849: 'Interaction plan',
    8644: 'Settings',
    # shells the approved helpers copy (chatkit.compact_shell, admin.sheet)
    1061: 'Draft only · compact idle', 1062: 'Workspace header', 1066: '# general',
    1100: 'Bottom controls · content-sized stack',
    8826: 'Chosen A · Individual admin tools', 8827: 'Settings header', 8832: 'Settings sections',
    # approved frames copied and changed
    31657: 'Emoji picker · from the composer · desktop',
    18348: 'Discard profile changes? · compact',
    # components used directly
    174: 'Avatar / Jules', 178: 'Avatar / Mina', 182: 'Avatar / Owen', 186: 'Avatar / Alex',
    99: 'Send', 102: 'Send empty',
}
COMPONENT_BOARD = (29202, 'Emoji and reactions · components')

doc = json.loads(zipfile.ZipFile(IN).read('document.json'))
NODES = doc['nodes']
for nid, name in {**SOURCES, COMPONENT_BOARD[0]: COMPONENT_BOARD[1]}.items():
    got = NODES.get(str(nid), {}).get('name')
    assert got == name, f'node {nid} is {got!r}, expected {name!r}'
for nid in (1101, 1102, 1107, 1108, 1109, 18349, 18350, 18352, 18354):
    assert str(nid) in NODES, f'node {nid}, used by the shells and the leave guard, is missing'


def _descendants(nid, out):
    out.add(str(nid))
    for c in NODES[str(nid)].get('children', []):
        _descendants(c, out)
    return out


# Names already used in the workspace, leaving out an earlier copy of this draft page.
OLD_DRAFT = set()
for pid in doc['pages']:
    if NODES[str(pid)]['name'] == PAGE_NAME:
        _descendants(pid, OLD_DRAFT)
TAKEN = {n.get('name') for k, n in NODES.items() if k not in OLD_DRAFT}

# The approved components, by exact name, from the Design system board.
COMPONENTS = {}


def _collect(nid):
    n = NODES[str(nid)]
    if n['type'] == 'component':
        assert n['name'] not in COMPONENTS, f'two components named {n["name"]!r}'
        COMPONENTS[n['name']] = nid
    for c in n.get('children', []):
        _collect(c)


_collect(COMPONENT_BOARD[0])

from common import *          # noqa: E402,F401,F403  (D, ICON, ADDED_BY, ADDED_ON, ANIMATED, CUSTOM_ORDER, fit)
import chatkit                # noqa: E402
from chatkit import (compact_shell, date_divider, message, counter, picker, suggestions, toast,  # noqa: E402
                     corner_toast, scrim, CUSTOM, RECENT, SMILEYS)
import admin                  # noqa: E402
import plan                   # noqa: E402
from reactions import EVERYONE, PARTY, DOORS, DOORS_R  # noqa: E402

# The picker's standard categories follow the catalog, as built (T-125 decision 2): Travel and places
# comes before Activities. Every picker drawn here uses that order.
chatkit.TABS = [('server', 'Night Shift'), ('recent', 'Recently used'), ('😀', 'Smileys and people'),
                ('🐻', 'Animals and nature'), ('🍔', 'Food and drink'), ('🚗', 'Travel and places'),
                ('⚽', 'Activities'), ('💡', 'Objects'), ('🔣', 'Symbols'), ('🏁', 'Flags')]
PICKER_SECTIONS = [('Night Shift', CUSTOM), ('Recently used', RECENT), ('Smileys and people', SMILEYS)]

# A direct message conversation is named with a speech bubble in place of the channel's #.
ICON['message'] = 'M2.2 13.8L3.3 10.6A6.2 6.2 0 1 1 5.5 12.7Z'

AWAITING = 'Wording awaiting approval.'
APPROVED_WORDS = 'Wording approved.'

d = D()
d.frames = {}
NAMES = []          # every frame drawn here, in order


def remember(key, nid):
    name = d.get(nid, ['name'])['name']
    d.frames[key] = nid
    NAMES.append(name)
    return nid


# ---------------------------------------------------------------------------------------------
# the page

for p in d.rc('page.list', {}):
    if p['name'] == PAGE_NAME:
        d.rc('page.delete', {'id': p['id']})
PAGE = d.rc('page.add', {'name': PAGE_NAME})['id']
assert [p['name'] for p in d.rc('page.list', {})][-1] == PAGE_NAME

for name, nid in COMPONENTS.items():
    if name.startswith('Custom emoji / '):
        d.art[name.split(' / ')[1]] = nid
    elif name.startswith('Custom emoji '):
        size, emoji = name[len('Custom emoji '):].split(' / ')
        d.wrap[(int(size), emoji)] = nid
    else:
        d.comp[name] = nid
for need in ['Emoji', 'Message actions · add reaction', 'Reaction / emoji', 'Reaction / emoji · yours',
             'Reaction / custom emoji', 'Reaction / custom emoji · yours', 'Reaction / removed custom emoji',
             'Reaction / add', 'Toast', 'Emoji cell / emoji', 'Emoji cell / custom', 'Emoji cell / emoji · active',
             'Emoji cell / custom · active']:
    assert need in d.comp, f'component {need!r} is missing from {COMPONENT_BOARD[1]!r}'
assert len(d.art) == 7 and len(d.wrap) == 35, (len(d.art), len(d.wrap))


def find(root, name, type_=None):
    """The one layer under root named exactly name."""
    q = {'root': root, 'name': name, 'limit': 1000}
    if type_:
        q['type'] = type_
    ids = [i for i in d.rc('node.find', q)['ids'] if d.get(i, ['name'])['name'] == name]
    # an instance of a custom emoji holds the artwork under the same name: keep the outer layer
    inner = {j for i in ids for j in d.rc('node.find', {'root': i, 'name': name, 'limit': 1000})['ids'] if j != i}
    ids = [i for i in ids if i not in inner]
    assert len(ids) == 1, (name, ids)
    return ids[0]


SECTION_Y = [0]


def section(name, intro):
    d.page(PAGE)
    sec = d.section(PAGE, name, -40, SECTION_Y[0], 4000, 2000)
    d.text(sec, intro, 40, 40, style=None, color='On coral', name='Notes · as built', size=16, w=1600)
    return sec


def close(sec):
    fit(d, sec)
    SECTION_Y[0] += d.get(sec, ['height'])['height'] + 200


class Row:
    """Frames side by side, each with a caption under it."""
    def __init__(self, sec, y):
        self.sec, self.x, self.y, self.bottom = sec, 40, y, y

    def add(self, key, nid, caption, gap=80):
        g = d.get(nid, ['width', 'height', 'name'])
        d.set(nid, x=self.x, y=self.y)
        w = max(g['width'], 360)
        _, _, h = d.text(self.sec, caption, self.x, self.y + g['height'] + 16, 'Detail', 'On coral', w=w,
                         name='Caption · ' + g['name'])
        remember(key, nid)
        self.x += w + gap
        self.bottom = max(self.bottom, self.y + g['height'] + 16 + h)
        return nid

    def note(self, title, body, w=440, gap=80):
        n = d.note(self.sec, self.x, self.y, w, title, body, name=f'Note · {title}')
        h = d.get(n, ['height'])['height']
        self.x += w + gap
        self.bottom = max(self.bottom, self.y + h)
        return n

    def next(self, extra=100):
        return Row(self.sec, self.bottom + extra)


def shadow(nid):
    d.set(nid, effects=[{'type': 'dropShadow', 'color': '#00000066', 'offset': [0, 8], 'radius': 24, 'spread': 0}])


def popover(f, m, idx, lines, w, name, link=None):
    """Who reacted, 10 px under a counter, from its left edge."""
    _, cx, cy, _ = m['pos'][idx]
    return d.tooltip(f, m['x'] + cx, m['y'] + cy + 38, lines, w=w, name=name, link=link)


def toolbar_open(m):
    """The toolbar's Add reaction button while its picker is open, as in the approved frames."""
    d.rect(m['frame'], 'Add reaction · open', d.shell['msg_w'] - 155 + 3, -1, 31, 28, fill='Hover', r=6)
    d.icon(m['frame'], 'react', d.shell['msg_w'] - 155 + 11, 5, color='Ink', name='add reaction')


def dm_shell(sec, name):
    """The compact shell showing a direct message with Mina."""
    f = compact_shell(d, sec, 0, 0, name)
    m = d.shell['map']
    d.rc('text.set', {'id': m[1066], 'characters': 'Mina'})
    d.set(m[1066], x=90)
    d.icon(m[1062], 'message', 66, 33, color='Secondary', size=18, name='Direct message')
    # the app's composer placeholder, as built; no approved frame names a direct message
    d.rc('text.set', {'id': m[1108], 'characters': 'Write a message…'})
    return f


# ---------------------------------------------------------------------------------------------
# A · the picker's category order

def category_order():
    sec = section('→ Chat and voice · Emoji picker · #99 · category order',
                  'Drawn from the desktop app as built, awaiting approval. A correction already decided (T-125 '
                  'decision 2): the standard categories follow the emoji catalog, so Travel and places comes before '
                  'Activities. The frame below replaces “Emoji picker · from the composer · desktop” on Chat and '
                  'voice → Emoji picker · #99, and the same tab order applies to every picker frame there and in '
                  'Reactions · #79. Every picker on this page uses it.')
    r = Row(sec, 120)
    f, _ = d.dup(31657, sec, 0, 0, name='Emoji picker · from the composer · desktop · catalog order')
    d.strip_interactions(f)
    tabs = {n: find(f, n, 'FRAME') for n in ('Activities', 'Travel and places')}
    xa = d.get(tabs['Activities'], ['x'])['x']
    xt = d.get(tabs['Travel and places'], ['x'])['x']
    d.set(tabs['Activities'], x=xt)
    d.set(tabs['Travel and places'], x=xa)
    r.add('a_picker', f, 'Replaces “Emoji picker · from the composer · desktop”. Only the order of the 🚗 and ⚽ tabs '
                         'changes. ' + APPROVED_WORDS)
    r.note('Tab order as built',
           'Night Shift, Recently used, Smileys and people, Animals and nature, Food and drink, Travel and places, '
           'Activities, Objects, Symbols, Flags. The sections in the grid follow the same order. Recently used and '
           'its tab are hidden while empty, and the Night Shift section and tab are hidden when the server has no '
           'custom emoji and the member cannot add one (T-125, gaps). The approved frames show a member who has '
           'used emoji before.')
    close(sec)


# ---------------------------------------------------------------------------------------------
# B · custom emoji in chat (T-124)

SUGG_BUILT = [(('c', 'tapeloop'), ':tapeloop:', 'Night Shift'), ('🍊', ':tangerine:', None), ('🌮', ':taco:', None),
              ('🫔', ':tamale:', None), ('🥡', ':takeout_box:', None), ('🚕', ':taxi:', None),
              ('🎉', ':tada:', None), ('🎋', ':tanabata_tree:', None)]
ROUGH = 'Rough mix is up {} and the room mics caught everything.'


def custom_in_chat():
    sec = section('→ Chat and voice · Custom emoji · #78 · in messages',
                  'Drawn from the desktop app as built, awaiting approval. States the approved frames leave out: an '
                  'emoji image while it loads and after it fails, and the : suggestions as built.')
    r = Row(sec, 120)
    for key, state in (('b_loading', 'loading'), ('b_failed', 'failed')):
        f = compact_shell(d, sec, 0, 0, f'Custom emoji in messages · image {state} · compact')
        y = date_divider(d, f, d.shell['body_top'] + 6, 'Today')
        if state == 'loading':
            m = message(d, f, y, 'Mina', '18:07', ['Rough mix is up ', ('c', 'tapeloop'),
                                                   ' and the room mics caught everything.'])
            d.delete(find(m['frame'], ':tapeloop:', 'INSTANCE'))
            cap = ('While :tapeloop: loads, its 22 px image keeps its place (24 px with its 1 px margins) and shows '
                   'nothing, so the line does not move when it appears. Screen readers read “:tapeloop:” '
                   'throughout. No wording.')
        else:
            m = message(d, f, y, 'Mina', '18:07', ROUGH.format(':tapeloop:'))
            cap = ('If the image fails, the name shows as text in the message colour and the image is tried again '
                   'after 2, 4, 8… seconds, at most a minute apart. No new wording.')
        message(d, f, m['bottom'] + 24, 'Jules', '18:08', ['Looks good to me ', ('c', 'lgtm')])
        r.add(key, f, cap)
    r = r.next()
    for key, failed in (('b_sugg', False), ('b_sugg_failed', True)):
        name = ': suggestions as built · ' + ('image failed · compact' if failed else 'compact')
        f = compact_shell(d, sec, 0, 0, name, composer_text='Rough mix sounds :ta')
        y = date_divider(d, f, d.shell['body_top'] + 6, 'Today')
        message(d, f, y, 'Jules', '18:04', ['Looks good to me ', ('c', 'lgtm')])
        hh = 32 + len(SUGG_BUILT) * 36 + 6
        s = suggestions(d, f, 18, d.shell['composer_y'] - 8 - hh, 724, SUGG_BUILT, query=':ta',
                        name='Suggestions · ' + ('image failed' if failed else 'eight rows'))
        if failed:
            d.delete(find(s, ':tapeloop:', 'INSTANCE'))
            cap = ('When a custom emoji’s image fails in the list, its 22 px place stays empty and the row still '
                   'names the emoji. No new wording.')
        else:
            cap = ('As built: up to 8 rows, 36 px each, 22 px images. The emoji named exactly as typed comes first, '
                   'then the server’s custom emoji by name, then standard emoji in catalog order. ' + APPROVED_WORDS)
        r.add(key, f, cap)
    r.note('Not decided: 8 rows or 5',
           'The approved frames “Custom emoji · : suggestions · compact” and “· desktop” show 5 rows: :tapeloop:, '
           ':tada:, :taco:, :taxi:, :takeout_box:. The app shows up to 8 (the rule kept from T-122) and orders '
           'standard emoji by the catalog, so :tangerine: comes second and :tada: seventh. The approved frames '
           'already use 22 px images, as built. The list grows upwards from the composer, at most 340 px tall.')
    close(sec)


# ---------------------------------------------------------------------------------------------
# C · Add emoji (T-125)

def refusal_dialog(name, msg):
    """The empty Add emoji dialog with an image refused before it is read."""
    f = admin.add_dialog(d, PAGE_HOLDER[0], 0, 0, name, mode='empty', name_state='empty', name_value='name',
                         can_add=False)
    d.set(find(f, 'Choose an image', 'FRAME'), stroke={'$var': 'Alert'}, strokeWeight=1, strokeAlign='inside')
    help_h = [g['height'] for g in (d.get(c['id'], ['type', 'y', 'height']) for c in d.children(f))
              if g['type'] == 'TEXT' and g['y'] == 313][0]
    ey = 313 + help_h + 2
    err, _, eh = d.text(f, msg, 21, ey, 'Detail', 'Alert', w=200, name='Image error')
    grow(f, 380, ey + eh + 28 - 392, keep=err)
    return f


def grow(f, below, by, keep=None):
    """Move the dialog's layers from y = below down by `by` and make it that much taller."""
    for c in d.children(f):
        g = d.get(c['id'], ['y'])
        if g['y'] >= below and c['id'] != keep:
            d.set(c['id'], y=g['y'] + by)
    d.set(f, height=d.get(f, ['height'])['height'] + by)


PAGE_HOLDER = [None]


def add_emoji():
    sec = section('→ Chat and voice · Custom emoji · #78 · Add emoji',
                  'Drawn from the desktop app as built, awaiting approval. Add emoji states the approved frames leave '
                  'out: the two images refused before they are read, the dialog while it adds, the footer errors with '
                  'Add emoji still available, and the name-held message without dates.')
    PAGE_HOLDER[0] = sec
    r = Row(sec, 120)
    f = refusal_dialog('Add emoji · file too large to open',
                       'This file is 28 MiB, too large to open. Choose one under 25 MiB.')
    r.add('c_file', f, 'A file over 25 MiB (the attachment limit) is not read. The image box takes the Alert border; '
                       'the message sits under the help text and the dialog grows. ' + AWAITING)
    f = refusal_dialog('Add emoji · image too large to open',
                       'This image is 20,000 × 9,000 px, too large to open. Choose a smaller one.')
    r.add('c_image', f, 'An image over 50 megapixels or 16,384 px on a side is refused before it is decoded. '
                        + AWAITING)
    f = admin.add_dialog(d, sec, 0, 0, 'Add emoji · adding, cannot be dismissed', mode='crop',
                         name_value='tapeloop')
    for label in ('Cancel', 'Add emoji', 'Close'):
        d.set(find(f, label, 'FRAME'), opacity=0.55)
    r.add('c_adding', f, 'While the image uploads, Close, Cancel and Add emoji are dimmed and marked unavailable, and '
                         'Escape does nothing, because an upload cannot be taken back. Add emoji keeps its label; '
                         'there is no other progress display. No wording.')
    f = admin.add_dialog(d, sec, 0, 0, 'Add emoji · name held after removal · as built', mode='crop',
                         emoji='tapeloop', name_value='old_logo', name_state='invalid',
                         name_msg=':old_logo: was removed less than 30 days ago. Only members with Manage emoji can '
                                  'use this name.', can_add=False)
    grow(f, 490, 16)
    r.add('c_held', f, 'The server gives no removal date, so the message has none. It replaces the approved “:old_logo: '
                       'was removed on 1 Dec. Until 31 Dec only members with Manage emoji can use this name.” '
                       + AWAITING)
    r = r.next()
    f = footer_board()
    r.add('c_footer', f, 'Every footer error leaves Add emoji available, to try again. The approved frame “Add emoji · '
                         'added too many recently” draws it unavailable. Wording approved, except the rate limit line '
                         'without a time, which awaits approval.')
    close(sec)


def footer_board():
    W = 520
    rows = [('Network or server failure, and upload rate limits', 'Couldn’t add :tapeloop:. Check the connection and '
                                                                 'try again.'),
            ('Daily upload quota reached', 'You’ve reached today’s upload limit on Night Shift. Try again tomorrow.'),
            ('Create emoji removed while the dialog was open', 'You can no longer add emoji on Night Shift.'),
            ('Add rate limit, retry time known', 'You’ve added 30 emoji in the last 10 minutes. Try again at 18:52.'),
            ('Add rate limit, retry time unknown', 'You’ve added 30 emoji in the last 10 minutes.'),
            ('Server reached its emoji limit while open', 'Night Shift has 1,000 emoji, the most it allows. Ask someone '
                                                          'with Manage emoji to make room.')]
    f = d.frame(PAGE_HOLDER[0], 'Add emoji · footer errors, Add emoji stays available', 0, 0, W + 48, 100,
                fill='Canvas', stroke='Edge', r=12)
    d.text(f, 'Add emoji · footer errors', 24, 22, 'Heading', 'Ink', measure=False)
    _, _, dh = d.text(f, 'The dialog’s footer as built for each error the server sends after Add emoji. The rest of '
                         'the dialog is unchanged.', 24, 54, 'Detail', 'Secondary', w=W)
    yy = 54 + dh + 20
    for when, msg in rows:
        d.text(f, when, 24, yy, 'Caption', 'Muted', measure=False)
        ft = d.frame(f, 'Footer · ' + when, 24, yy + 24, W, 62, fill='Panel', stroke='Edge', r=8)
        t, _, th = d.text(ft, msg, 21, 0, 'Detail', 'Alert', w=290, name='Add error')
        d.set(t, y=(62 - th) / 2)
        d.button(ft, 'Cancel', 316, 12, w=84, kind='panel', h=38)
        d.button(ft, 'Add emoji', 408, 12, w=92, kind='primary', h=38)
        yy += 24 + 62 + 18
    d.set(f, height=yy + 6)
    return f


# ---------------------------------------------------------------------------------------------
# D · the Emoji page and Emoji limits (T-126)

SUMMARY = '128 KiB · 50 frames · 1,000 emoji · 30 adds per 10 min'
EMOJI_DESC = ('All custom emoji on Night Shift. Members with Create emoji add them from the emoji picker; only '
              'members with Manage emoji see this page.')
LIMITS_DESC = ('Apply to new emoji. Lowering a limit keeps the emoji Night Shift already has. The server operator '
               'sets each maximum.')


def emoji_row(f, cx, cw, y, name, who):
    row = d.frame(f, f':{name}:', cx, y, cw, 56, fill='Panel', r=8)
    d.custom(row, name, 32, 14, 12)
    d.text(row, f':{name}:', 60, 8, 'Control', 'Ink', measure=False)
    sub = f'Added by {who} · {ADDED_ON[name]}' + (' · Animated' if name in ANIMATED else '')
    d.text(row, sub, 60, 28, 'Detail', 'Secondary', measure=False)
    d.button(row, 'Remove', cw - 16 - 96, 10, w=96, kind='secondary', h=36, name=f'Remove :{name}:')
    return y + 64


def emoji_page(sec, name, count=None, alert=None, summary=SUMMARY, empty=False, who=None, body=None):
    f, cx, cw = admin.sheet(d, sec, 0, 0, name)
    yy = admin.page_head(d, f, cx, cw, 'Server administration', 'Emoji', EMOJI_DESC)
    if body:
        body(f, cx, cw, yy)
        return f
    d.text(f, count, cx, yy, 'Caption', 'Muted', measure=False, name='Count')
    yy += 28
    if alert:
        _, _, h = d.text(f, alert, cx, yy - 4, 'Detail', 'Alert', w=cw, name='Over the limit')
        yy += h + 10
    yy = admin.action_row(d, f, cx, cw, yy, 'Limits', summary, name='Emoji limits')
    if empty:
        d.text(f, 'Night Shift has no custom emoji yet.', cx, yy, 'Detail', 'Secondary', w=cw, name='No custom emoji')
        return f
    for n in CUSTOM_ORDER:
        if yy + 56 > 540:
            break
        by = (who or {}).get(n) or ('you' if ADDED_BY[n] == 'Alex' else ADDED_BY[n])
        yy = emoji_row(f, cx, cw, yy, n, by)
    return f


def limits_page(sec, name, size='128', saved=False):
    f, cx, cw = admin.sheet(d, sec, 0, 0, name)
    yy = admin.page_head(d, f, cx, cw, 'Emoji', 'Emoji limits', LIMITS_DESC)
    colw = (cw - 24) / 2
    a = admin.limit_block(d, f, cx, yy, colw, 'Image size', size, 'KiB', '1 to 512 KiB')
    b = admin.limit_block(d, f, cx + colw + 24, yy, colw, 'Animation frames', '50', 'frames', '1 to 100')
    yy = max(a, b) + 18
    a = admin.limit_block(d, f, cx, yy, colw, 'Emoji on Night Shift', '1,000', 'emoji', '1 to 5,000')
    b = admin.limit_block(d, f, cx + colw + 24, yy, colw, 'Adds per member', '30', 'per 10 min', '1 to 100')
    yy = max(a, b) + 22
    d.button(f, 'Save limits', cx, yy, w=120, kind='primary')
    note = 'Emoji limits saved.' if saved else 'Changes apply to the next upload and are recorded in the audit log.'
    d.text(f, note, cx + 136, yy + 8, 'Detail', 'Secondary', w=cw - 136, measure=False, name='Save note')
    return f


def manage_emoji():
    sec = section('→ Server administration · Custom emoji · #78',
                  'Drawn from the desktop app as built, awaiting approval. The Emoji page and Emoji limits in states '
                  'the approved frames leave out. Dates and numbers follow the system’s formats; “2 Dec” and “1,000” '
                  'are the English forms.')
    r = Row(sec, 120)

    def loading(f, cx, cw, yy):
        d.text(f, 'Loading emoji…', cx, yy, 'Body', 'Ink', measure=False, name='Loading')

    def failed(f, cx, cw, yy):
        _, tw, _ = d.text(f, 'Couldn’t load emoji from Night Shift.', cx, yy + 8, 'Detail', 'Alert', name='Load error')
        d.button(f, 'Retry', cx + tw + 16, yy, w=62)

    r.add('d_loading', emoji_page(sec, 'Emoji · loading · compact', body=loading),
          'Before the set arrives. ' + AWAITING)
    r.add('d_failed', emoji_page(sec, 'Emoji · could not load · compact', body=failed),
          'No set from the server within 10 seconds. Retry asks again; the app keeps asking on its own too. A failed '
          'read shows the server’s message instead, and while disconnected the line is the existing “Reconnect to '
          'manage this server.” ' + AWAITING)
    r.add('d_empty', emoji_page(sec, 'Emoji · no custom emoji yet · compact', count='0 of 1,000 emoji', empty=True),
          'No custom emoji on the server. ' + AWAITING)
    r.add('d_over', emoji_page(sec, 'Emoji · more emoji than the limit · compact', count='7 of 4 emoji',
                               alert='Night Shift has 7 emoji, more than its limit of 4. Members can’t add more '
                                     'until you remove some or raise the limit.',
                               summary='128 KiB · 50 frames · 4 emoji · 30 adds per 10 min'),
          'After the emoji limit was lowered below the number of emoji. ' + AWAITING)
    r = r.next()
    r.add('d_unknown', emoji_page(sec, 'Emoji · creator no longer a member · compact', count='7 of 1,000 emoji',
                                  who={'tapeloop': 'Unknown member'}),
          'The member who added :tapeloop: is not in the member list. The remove dialog says “Unknown member added it '
          'on 2 Dec. …”. ' + AWAITING)
    r.add('d_kib', emoji_page(sec, 'Emoji · image size not a whole KiB · compact', count='7 of 1,000 emoji',
                              summary='97.65625 KiB · 50 frames · 1,000 emoji · 30 adds per 10 min'),
          'An image size limit of 100,000 bytes shows exactly, in the Limits row and in Emoji limits. No new wording.')
    r.add('d_limits_kib', limits_page(sec, 'Emoji limits · image size not a whole KiB · compact', size='97.65625'),
          'A typed fraction of a KiB is accepted only when it is a whole number of bytes. No new wording.')
    r.add('d_saved', limits_page(sec, 'Emoji limits · saved · compact', size='256', saved=True),
          'After a save that sent changes, the note beside Save limits says so. ' + AWAITING)
    r = r.next()
    f, _ = d.dup(18348, sec, 0, 0, name='Discard the emoji limit changes? · compact')
    d.strip_interactions(f)
    title = find(f, 'Discard profile changes?', 'TEXT')
    d.rc('text.set', {'id': title, 'characters': 'Discard the emoji limit changes?'})
    d.set(title, textAutoResize='widthAndHeight')
    body = find(f, 'Your profile has unsaved changes. Return to your profile to save them, or discard them and close '
                   'Settings.', 'TEXT')
    d.rc('text.set', {'id': body, 'characters': 'Your emoji limits have unsaved changes. Return to Emoji limits to '
                                                'save them, or discard them.'})
    d.set(title, name='Discard the emoji limit changes?')
    d.set(body, name='Your emoji limits have unsaved changes.')
    r.add('d_guard', f, 'Leaving Emoji limits with unsaved edits (Back, Escape or another section) asks first, through '
                        'the shared Settings leave guard drawn for #75, over the dimmed sheet. Focus starts on Keep '
                        'editing. ' + AWAITING)
    close(sec)


# ---------------------------------------------------------------------------------------------
# E1 · reaction limits in Server settings (T-127)

LIMIT_STATES = [
    ('unchanged', 'nothing changed', 'Opened, nothing edited: Save reaction limits is dimmed and unavailable. '),
    ('edited', 'edited', 'A value edited: Save reaction limits is available. '),
    ('saving', 'saving', 'While saving, the button reads “Saving…” and narrows to its 130 px minimum. It is marked '
                         'unavailable for screen readers but keeps its full colour. '),
    ('saved', 'saved', 'After a save: the note beside the button says so, and the button is dimmed again. '),
    ('failed', 'save failed', 'A refused or failed save shows the shell’s message beside the button, in Alert. '),
    ('invalid', 'value above the maximum', 'Above the maximum: the field and its range turn Alert. '),
    ('loading', 'loading', 'Before the limits arrive: the heading and one line. '),
    ('loadfail', 'could not load', 'If they cannot be read: the shell’s message, in Secondary, not Alert. '),
]


def settings_dialog(sec, name, state):
    W, H = 760, 600
    f = d.frame(sec, name, 0, 0, W, H, fill='Canvas')
    scrim(d, f, W, H)
    dl = d.frame(f, 'Server settings', 20, 20, 720, 560, fill='Panel', stroke='Edge', r=12)
    shadow(dl)
    # scrolled to the end of the server's own settings
    d.field(dl, 25, 24, 670, 'Invite only', name='Registration')
    d.vec(dl, 'chevron', 'M0 0L5 5L10 0', 671, 43, stroke='Secondary')
    d.text(dl, 'New members need a valid invite. Anyone with an invite can register until it expires or is revoked.',
           25, 74, 'Caption', 'Muted', w=670, measure=False)
    b = d.button(dl, 'Save settings', 25, 113, w=670, kind='primary')
    d.set(b, opacity=0.55)
    d.rect(dl, 'Divider', 25, 165, 670, 1, fill='Edge')
    sx = d.frame(dl, 'Reactions', 25, 166, 670, 100, clip=False)
    d.text(sx, 'Reactions', 0, 16, 'Heading', 'Ink', measure=False)
    if state in ('loading', 'loadfail'):
        line = 'Loading reaction limits…' if state == 'loading' else 'That server is not connected.'
        d.text(sx, line, 0, 50, 'Detail', 'Secondary', measure=False, name='Status')
        end = 166 + 86
    else:
        d.text(sx, 'Limits for each message. Any number of members can add the same emoji. Lowering a limit keeps '
                   'reactions already on messages.', 0, 50, 'Detail', 'Secondary', w=670, measure=False)
        first = {'unchanged': '50', 'invalid': '120'}.get(state, '40')
        fstate = {'edited': 'focused', 'invalid': 'invalid'}.get(state, 'filled')
        admin.limit_block(d, sx, 0, 108, 215, 'Different emoji per message', first, 'emoji',
                          'Enter a number from 1 to 100.' if state == 'invalid' else '1 to 100', state=fstate)
        admin.limit_block(d, sx, 239, 108, 431, 'Reactions per member', '23', 'per message', '1 to 50')
        label = 'Saving…' if state == 'saving' else 'Save reaction limits'
        bw = 130 if state == 'saving' else 158
        b = d.button(sx, label, 0, 228, w=bw, kind='primary', name='Save reaction limits')
        if state in ('unchanged', 'saved'):
            d.set(b, opacity=0.55)
        note = {'saved': ('Reaction limits saved.', 'Secondary'),
                'failed': ('The server did not answer in time. The change may still have happened.', 'Alert')
                }.get(state, ('The server operator sets each maximum.', 'Secondary'))
        d.text(sx, note[0], bw + 16, 236, 'Detail', note[1], w=654 - bw, measure=False, name='Save note')
        end = 166 + 280
    d.set(sx, height=end - 166)
    d.rect(dl, 'Divider', 25, end, 670, 1, fill='Edge')
    d.text(dl, 'Server identity', 25, end + 17, 'Heading', 'Muted', measure=False)
    d.text(dl, 'Version', 25, end + 43, 'Detail', 'Secondary', measure=False)
    d.text(dl, '0.1.0', 25, end + 67, 'Body', 'Muted', measure=False)
    d.text(dl, 'Approved TLS fingerprint', 25, end + 107, 'Detail', 'Secondary', measure=False)
    d.text(dl, '9f2c41d07be3a85c16f04e9d2b7a63c8e51f0d94a26b7c3e8d05f19a4c62b7e3', 25, end + 131, 'Body', 'Muted',
           measure=False, extra={'fontFamily': 'Menlo', 'fontSize': 14})
    d.text(dl, 'This is the certificate identity approved on this computer. Names and icons do not change that trust.',
           25, end + 172, 'Detail', 'Secondary', w=670, measure=False)
    d.text(dl, 'Name changes appear in new connections and refreshed server details. Your local server label is '
               'unchanged.', 25, end + 210, 'Caption', 'Muted', w=670, measure=False)
    return f


def reaction_limits():
    sec = section('→ Server administration · Reactions · #79 · reaction limits',
                  'Drawn from the desktop app as built, awaiting approval. Reaction limits are a Reactions section in '
                  'the existing Server settings dialog, with its own Save reaction limits, not the nested “Server '
                  'settings” page the approved frames on Server administration → Reactions · #79 draw (that page does '
                  'not exist yet). The dialog is shown scrolled to the section. Unsaved limits join the dialog’s own '
                  'discard question.')
    r = Row(sec, 120)
    for i, (key, label, cap) in enumerate(LIMIT_STATES):
        if i == 4:
            r = r.next()
        words = APPROVED_WORDS if key in ('unchanged', 'edited', 'invalid') else AWAITING
        if key in ('unchanged', 'edited', 'invalid'):
            words = 'Wording approved, except the button name “Save reaction limits” (maintainer, 2026-12-11).'
        f = settings_dialog(sec, f'Server settings · Reactions · {label} · compact', key)
        r.add('e_' + key, f, cap + words)
    close(sec)


# ---------------------------------------------------------------------------------------------
# E2 · reactions in chat (T-127)

TOASTS = [
    ('A limit refusal without the number · different emoji', 'Couldn’t add 🎸. This message already has the most '
                                                              'different reactions Night Shift allows.'),
    ('A limit refusal without the number · per member', 'Couldn’t add 🎸. You’ve added the most reactions one member '
                                                        'can add to this message.'),
    ('Rate limited', 'Couldn’t add 🎸. You’re reacting too quickly. Wait a moment and try again.'),
    ('Disconnected', 'Couldn’t add 🎸. Night Shift isn’t connected. Try again when it reconnects.'),
    ('Message deleted', 'Couldn’t add 🎸. The message was deleted.'),
    ('Custom emoji removed', 'Couldn’t add :old_logo:. This custom emoji was removed from Night Shift.'),
    ('Timed out', 'Couldn’t add 🎸. Night Shift didn’t answer in time.'),
    ('Anything else', 'Couldn’t add 🎸. Try again.'),
    ('Removing refused for permission (the other reasons read “Couldn’t remove 🎸.” with the same ending)',
     'Couldn’t remove 🎸. Try again.'),
    ('Direct message, adding refused for permission', 'Couldn’t add 🎸. You can’t add reactions in this conversation '
                                                      'any more.'),
]

FULL_ROW = [('g', '🥇', 12, False), ('g', '🥈', 3, True), ('g', '🥉', 2, False), ('g', '🔥', 5, False),
            ('c', 'tapeloop', 4, False), ('g', '🎸', 2, False), ('g', '🥁', 2, False), ('g', '🎹', 2, False),
            ('g', '🎤', 3, False), ('g', '🙌', 2, False), ('g', '💯', 2, False)]
SETLIST = 'Friday set list is up in #setlists. React with the opener you want.'
OWEN = 'That last chorus still sounds huge. Can we keep it in the Friday set?'
OWEN_R = [('g', '👍', 5, True), ('t', ':old_logo:', 2, False), ('c', 'lgtm', 2, False)]


def everyone(parent, x, y, h, name, subtitle, groups):
    """The full list of who reacted; a group's names may be 'loading' or 'failed'."""
    W = 520
    f = d.frame(parent, name, x, y, W, h, fill='Panel', stroke='Edge', r=12, clip=True)
    d.text(f, 'Reactions', 21, 17, 'Heading', 'Ink', measure=False)
    d.text(f, subtitle, 21, 48, 'Detail', 'Secondary', measure=False, name='Subtitle')
    cl = d.frame(f, 'Close', W - 58, 16, 38, 38)
    d.icon(cl, 'close', 14, 14, size=10)
    d.rect(f, 'Divider', 0, 86, W, 1, fill='Edge')
    lst = d.frame(f, 'Everyone who reacted', 0, 87, W, h - 87, clip=True)
    yy = 16
    for gi, (kind, val, count, names) in enumerate(groups):
        g = d.frame(lst, f'Group {val}', 21, yy, W - 42, 28)
        if kind == 'g':
            d.glyph(g, val, 0, 2, size=20)
            shown = val
        elif kind == 'c':
            d.custom(g, val, 22, 0, 3)
            shown = f':{val}:'
        else:
            d.text(g, val, 0, 4, 'Control', 'Secondary', measure=False)
            shown = val
        d.text(g, str(count), 34 if kind != 't' else 92, 4, 'Control', 'Ink', measure=False)
        if gi == 0:
            d.focus_ring(lst, 21, yy, 60, 28, r=6)
        yy += 36
        if names in ('loading', 'failed'):
            line = (f'Loading who reacted with {shown}…' if names == 'loading' else
                    f'{count} reaction{"" if count == 1 else "s"} with {shown}. Names couldn’t load.')
            d.text(lst, line, 21, yy, 'Detail', 'Muted', w=W - 42, name='Group status')
            yy += 26 + 14
        else:
            for k, n in enumerate(names):
                row, col = divmod(k, 3)
                d.text(lst, n, 21 + col * 160, yy + row * 26, 'Detail', 'Muted' if 'left' in n else 'Ink', w=156,
                       measure=False)
            yy += ((len(names) + 2) // 3) * 26 + 14
        d.rect(lst, 'Divider', 21, yy - 6, W - 42, 1, fill='Edge')
        yy += 10
    return f


def action_menu(parent, x, y, items, name):
    """The app's message menu as built: its existing items with Add reaction first."""
    h = 10 + len(items) * 36 + (5 if 'Delete' in items else 0)
    m = d.frame(parent, name, x, y, 168, h, fill='Panel', stroke='Edge', r=8)
    shadow(m)
    yy = 5
    for i, label in enumerate(items):
        if label == 'Delete':
            d.rect(m, 'Divider', 5, yy + 2, 158, 1, fill='Edge')
            yy += 5
        row = d.frame(m, label, 5, yy, 158, 36, fill='Hover' if i == 0 else None, r=6)
        d.text(row, label, 12, 8, 'Detail', 'Ink', measure=False)
        yy += 36
    d.rect(m, 'Keyboard focus', 5, 5, 158, 36, stroke='Focus', r=6, sw=2)
    return m


def reactions_in_chat():
    sec = section('→ Chat and voice · Reactions · #79',
                  'Drawn from the desktop app as built, awaiting approval. Reaction states the approved frames leave '
                  'out, and the places where the app differs from them.')
    r = Row(sec, 120)

    # toasts
    b = d.frame(sec, 'Reaction not added · toast messages as built', 0, 0, 760, 100, fill='Canvas')
    d.text(b, 'Reaction not added · toast messages as built', 24, 20, 'Heading', 'Ink', measure=False)
    _, _, dh = d.text(b, 'Each refusal the approved copy leaves out. The counter goes back and the toast in the '
                         'bottom-right corner says why, as approved.', 24, 52, 'Detail', 'Secondary', w=712)
    yy = 52 + dh + 20
    for label, text in TOASTS:
        _, _, lh = d.text(b, label, 24, yy, 'Caption', 'Muted', w=712)
        t = toast(d, b, 24, yy + lh + 4, text, name='Toast · ' + label)
        yy += lh + 4 + d.get(t, ['height'])['height'] + 18
    d.set(b, height=yy + 4)
    r.add('e_toasts', b, 'All ten lines. ' + AWAITING)

    # message menu
    for key, own in (('e_menu', False), ('e_menu_own', True)):
        name = 'Message menu · Add reaction first · ' + ('your own message · compact' if own else 'compact')
        f = compact_shell(d, sec, 0, 0, name)
        y = date_divider(d, f, d.shell['body_top'] + 6, 'Today')
        author, time, text = ('Alex', '18:05', 'Load-in is at 17:30. I’ll bring the van keys.') if own else \
            ('Owen', '19:48', OWEN)
        m = message(d, f, y, author, time, text, reactions=[('g', '👍', 2, False)], hover=True)
        items = ['Add reaction', 'Edit', 'Copy', 'Copy link', 'Copy ID', 'Delete'] if own else \
            ['Add reaction', 'Copy', 'Copy link', 'Copy ID']
        action_menu(f, 760 - 8 - 168, m['y'] + 34, items, 'Message menu')
        cap = ('The menu keeps its items, with Add reaction first. ' +
               ('On your own message: Edit and Delete too (Delete also with the permission to delete others’). '
                if own else 'It opens under More, kept 8 px inside the window. ') +
               'It is the app’s existing menu: 168 px, 13 px text, no heading and no icons, unlike the approved '
               '“Message menu · Add reaction” (Add reaction, Copy message link, Copy text). “Add reaction” is '
               'approved wording; the other items are the app’s existing ones, from before #79, and have no '
               'approved frame.')
        r.add(key, f, cap)
    r = r.next()

    # direct messages
    f = dm_shell(sec, 'Reactions · direct message, without Add reactions · compact')
    y = date_divider(d, f, d.shell['body_top'] + 6, 'Today')
    m = message(d, f, y, 'Mina', '18:07', 'Are you bringing the recorder on Friday?',
                reactions=[('g', '👍', 1, False), ('g', '🎉', 2, True)], focus=0)
    popover(f, m, 0, [('Mina reacted with 👍', 'Detail', 'Ink'),
                      ('You can’t add reactions in this conversation.', 'Caption', 'Secondary')],
            320, 'Who reacted · cannot add here')
    r.add('e_dm', f, 'Direct messages use the same counters, picker, toast and list. Copy says “this conversation”, '
                     'not the person’s name (maintainer, 2026-12-11). No approved frame shows a DM conversation: the header '
                     'is drawn like a channel’s with a speech bubble, and the composer shows the app’s own “Write a '
                     'message…”. Review the reactions only. ' + AWAITING)
    f = dm_shell(sec, 'Who reacted · everyone · direct message · compact')
    y = date_divider(d, f, d.shell['body_top'] + 6, 'Today')
    message(d, f, y, 'Mina', '18:07', 'Are you bringing the recorder on Friday?',
            reactions=[('g', '👍', 1, False), ('g', '🎉', 2, True)])
    scrim(d, f, 760, 600)
    everyone(f, 120, 20, 300, 'Reactions · everyone · direct message',
             'Mina’s message in this conversation · 3 reactions',
             [('g', '👍', 1, ['Mina']), ('g', '🎉', 2, ['Alex (you)', 'Mina'])])
    r.add('e_dm_list', f, 'The full list’s subtitle in a direct message; on your own, “Your message in this '
                          'conversation · 3 reactions”. ' + AWAITING)

    # own message
    f = compact_shell(d, sec, 0, 0, 'Add reaction · picker on your own message · compact')
    y = date_divider(d, f, d.shell['body_top'] + 6, 'Today')
    m = message(d, f, y, 'Alex', '18:05', 'Load-in is at 17:30. I’ll bring the van keys.',
                reactions=[('g', '🎉', 3, False)], hover=True, add_chip=True)
    toolbar_open(m)
    picker(d, f, d.shell['msg_x'] + d.shell['msg_w'] - 352, m['y'] + 36, 'Emoji picker · add reaction · own message',
           sections=PICKER_SECTIONS, focus='search', height=380,
           footer=(None, 'Choose an emoji to react to your message.', None))
    r.add('e_own_picker', f, 'On your own message the footer line drops the author’s name. ' + AWAITING)
    f = compact_shell(d, sec, 0, 0, 'Who reacted · everyone · your own message · compact')
    y = date_divider(d, f, d.shell['body_top'] + 6, 'Today')
    message(d, f, y, 'Alex', '12:30', DOORS, reactions=DOORS_R)
    scrim(d, f, 760, 600)
    everyone(f, 120, 20, 560, 'Reactions · everyone · your own message', 'Your message in #general · 35 reactions',
             [(k, v, len(n), n) for (k, v), n in EVERYONE])
    r.add('e_own_list', f, 'On your own message the subtitle says “Your message”. You come first in a group as “Alex '
                           '(you)”; in the popover you come last, as approved. ' + AWAITING)
    r = r.next()

    # singular forms, and the full list while a group loads or fails
    w = d.frame(sec, 'Who reacted · singular forms', 0, 0, 760, 200, fill='Canvas')
    d.text(w, 'Who reacted · singular forms', 24, 20, 'Heading', 'Ink', measure=False)
    yy = 64
    for label, lines, width, link in [
            ('Eleven names, one not shown', [('Mina, Owen, Jules, Sam, Riley, Kai, Noor, Lee, Ada, Theo and 1 other '
                                              'reacted with 🎉', 'Detail', 'Ink')], 560, 'and 1 other'),
            ('Names unavailable, one reaction', [('1 reaction with 🎉. Names couldn’t load.', 'Detail', 'Secondary')],
             300, None)]:
        d.text(w, label, 24, yy + 5, 'Caption', 'Muted', w=130)
        t = d.tooltip(w, 170, yy, lines, w=width, name='Who reacted · ' + label, link=link)
        yy += d.get(t, ['height'])['height'] + 20
    d.set(w, height=yy + 4)
    r.add('e_singular', w, 'One reaction or one other name. The full list uses the same “1 reaction” in a group that '
                           'could not load. ' + AWAITING)
    for key, state, name in (('e_list_loading', 'loading', 'Reactions · everyone · a group loading'),
                             ('e_list_failed', 'failed', 'Reactions · everyone · names couldn’t load')):
        groups = [(k, v, len(n), n) for (k, v), n in EVERYONE]
        groups[0] = ('g', '🎉', 24, state)
        f = everyone(sec, 0, 0, 440, name, 'Owen’s message in #general · 35 reactions', groups)
        r.add(key, f, 'Each group reads its names on its own; this one is ' +
              ('still loading. ' if state == 'loading' else 'the one that failed. ') +
              'The line is in Muted here, where the popover uses Secondary. The popover’s approved wording.')
    r = r.next()

    # removed custom emoji, another member's
    f = compact_shell(d, sec, 0, 0, 'Reactions · removed custom emoji, not a button · compact')
    y = date_divider(d, f, d.shell['body_top'] + 6, 'Today')
    m = message(d, f, y, 'Owen', '19:48', OWEN, reactions=OWEN_R)
    popover(f, m, 1, [('Mina and Jules reacted with :old_logo:', 'Detail', 'Ink'),
                      ('This custom emoji was removed from Night Shift.', 'Caption', 'Secondary')],
            310, 'Who reacted · removed custom emoji')
    r.add('e_removed', f, 'Pointer over another member’s :old_logo: counter: it is not a button, so it has no hover '
                          'fill and a click does nothing (the server would refuse it). The approved frame draws it '
                          'with a hover fill. Your own stays a button, to take it back. Screen readers: “:old_logo:, 2 '
                          'reactions, removed emoji” (in Copy to approve). The visible wording is approved.')

    # a full row and the add chip
    for key, hovered in (('e_row', False), ('e_row_hover', True)):
        name = 'Reactions · full row' + (', hovered, add chip on a new line' if hovered else '') + ' · compact'
        f = compact_shell(d, sec, 0, 0, name)
        y = date_divider(d, f, d.shell['body_top'] + 6, 'Today')
        m = message(d, f, y, 'Mina', '18:07', SETLIST, reactions=FULL_ROW, hover=hovered, add_chip=hovered)
        if hovered:
            assert m['pos']['add'][2] > m['pos'][0][2], ('the add chip should wrap', m['pos'])
        message(d, f, m['bottom'] + 24, 'Jules', '18:08', 'Count me in.')
        cap = ('Eleven counters fill the row. ' if not hovered else
               'On hover or focus the 36 px add chip appears after the counters. With no room left it wraps to a new '
               'line, so the message grows by 34 px and Jules’s message moves down. ') + 'No wording.'
        r.add(key, f, cap)
    r = r.next()

    # the picker from Add reaction in a compact and a short window
    for key, H in (('e_picker_380', 600), ('e_picker_short', 440)):
        name = ('Add reaction · picker 380 px tall · compact' if H == 600 else
                'Add reaction · picker shrunk to fit · 760 × 440')
        f = compact_shell(d, sec, 0, 0, name)
        if H != 600:
            d.set(f, height=H)
            d.set(d.shell['map'][1100], y=H - 84)
        y = date_divider(d, f, d.shell['body_top'] + 6, 'Today')
        m = message(d, f, y, 'Owen', '19:48', OWEN, reactions=OWEN_R, hover=True, add_chip=True)
        toolbar_open(m)
        top = m['y'] + 36
        ph = 380 if H == 600 else H - 8 - top
        picker(d, f, d.shell['msg_x'] + d.shell['msg_w'] - 352, top, 'Emoji picker · add reaction · ' + str(ph),
               sections=PICKER_SECTIONS, focus='search', height=ph,
               footer=(None, 'Choose an emoji to react to Owen’s message.', None))
        cap = ('In a compact window (narrower than 900 px or lower than 700 px) the picker is 380 px tall, 6 px under '
               'the toolbar and right-aligned with it, as approved; only the tab order differs. '
               if H == 600 else
               f'When neither below nor above the toolbar has room for 380 px, the picker shrinks to the larger side '
               f'(here {ph} px, 200 px at least), so it stays beside its message and never covers the button that '
               f'opened it; it may cover the composer. The emoji list gives up the height. ') + APPROVED_WORDS
        r.add(key, f, cap)
    close(sec)


# ---------------------------------------------------------------------------------------------
# F · the open question: “and N others”

def open_question():
    sec = section('→ Chat and voice · Reactions · #79 · open question',
                  'Not decided. “and 14 others” is a link to the full list. As approved it is Mint and underlined only '
                  'on hover; against the sentence’s Ink text Mint has a contrast of 1.49:1, so colour alone barely '
                  'marks it as a link (WCAG 1.4.1 asks for 3:1 or another cue). Drawn both ways for a decision; the '
                  'app has the approved form.')
    r = Row(sec, 120)
    line = 'Mina, Owen, Jules, Sam, Riley, Kai, Noor, Lee, Ada, Theo and 14 others reacted with 🎉'
    for key, always in (('f_hover', False), ('f_always', True)):
        name = ('Who reacted · and 14 others · underline on hover only (approved, built)' if not always else
                'Who reacted · and 14 others · underline always')
        f = compact_shell(d, sec, 0, 0, name)
        y = date_divider(d, f, d.shell['body_top'] + 6, 'Today')
        m = message(d, f, y, 'Owen', '12:30', DOORS, reactions=DOORS_R, focus=0)
        t = popover(f, m, 0, [(line, 'Detail', 'Ink')], 560, 'Who reacted · popover with link', link='and 14 others')
        if always:
            tid = d.children(t)[0]['id']
            a = len(line[:line.index('and 14 others')].encode('utf-16-le')) // 2
            n = len('and 14 others'.encode('utf-16-le')) // 2
            d.rc('text.style', {'id': tid, 'start': a, 'end': a + n, 'textDecoration': 'underline'})
        r.add(key, f, ('As approved and as built: Mint, underlined while the pointer is over it. Tab from the counter '
                       'reaches it.' if not always else
                       'Alternative: the same link, always underlined, so it reads as a link without relying on '
                       'colour.') + ' ' + APPROVED_WORDS)
    close(sec)


# ---------------------------------------------------------------------------------------------
# G · copy to approve

COPY = [
    ('Copy to approve · Custom emoji #78 (T-124 and T-126)', [
        ('Message, emoji tooltip', 'Your own custom emoji', '“Added by you”'),
        ('Message, emoji tooltip', 'The member who added it is not in the member list', 'Only the name, “:soundcheck:”, '
                                                                                         'with no “Added by” line'),
        (': suggestions, for screen readers', 'The list’s name', '“Emoji matching :ta”, in the case typed (the visible '
                                                                  'heading stays “EMOJI MATCHING :TA”)'),
        ('Emoji page, Alert line above Limits', 'More emoji than a lowered limit', '“Night Shift has 7 emoji, more than '
         'its limit of 4. Members can’t add more until you remove some or raise the limit.”'),
        ('Emoji page, below Limits', 'No custom emoji', '“Night Shift has no custom emoji yet.”'),
        ('Emoji page, below the count', 'Before the set arrives', '“Loading emoji…”'),
        ('Emoji page, in place of the list, with Retry', 'No set from the server within 10 s', '“Couldn’t load emoji '
         'from Night Shift.” (while disconnected: the existing “Reconnect to manage this server.”)'),
        ('Emoji page row, and the remove dialog', 'The creator is no longer a member', '“Added by Unknown member · '
         '2 Dec”, “Unknown member added it on 2 Dec. …”'),
        ('Emoji page row, for screen readers', 'An animated emoji', '“:vinyl_spin:, added by Mina, 4 December, '
                                                                    'animated”'),
        ('Emoji limits, in place of the note beside Save', 'After a save that sent changes', '“Emoji limits saved.”'),
        ('Leave guard over Settings', 'Leaving Emoji limits with unsaved edits', '“Discard the emoji limit changes?”, '
         '“Your emoji limits have unsaved changes. Return to Emoji limits to save them, or discard them.”, Keep '
         'editing, Discard changes'),
    ]),
    ('Copy to approve · Emoji picker #99 (T-125)', [
        ('Add emoji, under the image', 'A file over 25 MiB', '“This file is 28 MiB, too large to open. Choose one under '
                                                             '25 MiB.”'),
        ('Add emoji, under the image', 'An image over 50 megapixels or 16,384 px on a side', '“This image is 20,000 × '
         '9,000 px, too large to open. Choose a smaller one.”'),
        ('Add emoji, under Name', 'A name removed less than 30 days ago (the server sends no dates)', '“:old_logo: was '
         'removed less than 30 days ago. Only members with Manage emoji can use this name.” In place of the approved '
         '“:old_logo: was removed on 1 Dec. Until 31 Dec only members with Manage emoji can use this name.”'),
        ('Add emoji, footer', 'Add rate limit, retry time unknown', '“You’ve added 30 emoji in the last 10 minutes.”'),
        ('Add emoji, footer', 'Upload rate limit, too many transfers, or rate limited', 'The approved failure line '
         '“Couldn’t add :tapeloop:. Check the connection and try again.”'),
        ('Picker, search results', 'Nothing matches and no shorter word does', '“No emoji match “zzz”.” (without the '
                                                                               'approved “Try a shorter word …”)'),
        ('Picker, for screen readers', 'The search field’s clear button; one emoji’s tone', '“Clear search”, “Skin '
                                                                                            'tone for :thumbsup:”'),
        ('Picker, for screen readers', 'An emoji with a skin tone', 'From the shortcode: “thumbsup, medium skin tone” '
                                                                    '(not Unicode names, unlike reactions)'),
    ]),
    ('Copy to approve · Reactions #79 (T-127)', [
        ('Toast', 'A limit refusal without the limit', '“Couldn’t add 🎸. This message already has the most different '
         'reactions Night Shift allows.”, “Couldn’t add 🎸. You’ve added the most reactions one member can add to this '
         'message.”'),
        ('Toast', 'Rate limited', '“Couldn’t add 🎸. You’re reacting too quickly. Wait a moment and try again.”'),
        ('Toast', 'Disconnected', '“Couldn’t add 🎸. Night Shift isn’t connected. Try again when it reconnects.”'),
        ('Toast', 'Message deleted', '“Couldn’t add 🎸. The message was deleted.”'),
        ('Toast', 'Custom emoji removed', '“Couldn’t add :old_logo:. This custom emoji was removed from Night Shift.”'),
        ('Toast', 'Timed out', '“Couldn’t add 🎸. Night Shift didn’t answer in time.”'),
        ('Toast', 'Anything else', '“Couldn’t add 🎸. Try again.”'),
        ('Toast', 'Removing is refused', '“Couldn’t remove 🎸. …” with the same reasons, but a removal refused for '
                                         'permission reads “Couldn’t remove 🎸. Try again.”'),
        ('Toast', 'A DM, adding refused for permission', '“Couldn’t add 🎸. You can’t add reactions in this '
                                                         'conversation any more.”'),
        ('Toast', 'The server’s or channel’s name is unknown', '“This server”, “#channel”'),
        ('Toast, full list', 'Close button’s name', '“Close”'),
        ('Popover', 'A DM, without Add reactions', '“You can’t add reactions in this conversation.”'),
        ('Popover, full list', 'One', '“1 reaction”, “and 1 other”'),
        ('Picker footer', 'Reacting to your own message', '“Choose an emoji to react to your message.”'),
        ('Picker footer, full list subtitle', 'The author has no name', '“Unknown author”'),
        ('Full list subtitle', 'Your own message', '“Your message in #general · 35 reactions”'),
        ('Full list subtitle', 'A message in a DM', '“Mina’s message in this conversation · 3 reactions”, “Your message '
                                                    'in this conversation · 3 reactions”'),
        ('Full list', 'A group loading or failed', '“Loading who reacted with 🎉…”, “24 reactions with 🎉. Names '
                                                   'couldn’t load.” (the popover’s approved lines)'),
        ('Who reacted, full list', 'A reactor with no name', '“Unknown member”'),
        ('Reaction limits', 'The section’s button (maintainer, 2026-12-11)', '“Save reaction limits”'),
        ('Reaction limits', 'Before they arrive', '“Loading reaction limits…”'),
        ('Reaction limits, Save reaction limits', 'While saving', '“Saving…”'),
        ('Reaction limits, beside Save reaction limits', 'After a save', '“Reaction limits saved.”'),
        ('Reaction limits', 'A read or save fails', 'The shell’s message: “That server is not connected.”, “The server '
         'did not answer in time. The change may still have happened.”, “The request failed.”, “This server has no '
         'reactions.”, “The server sent no limits.”, or the server’s own message'),
        ('Screen readers: counters, announcements, full-list headings', 'A standard emoji (maintainer: Unicode names)',
         '“thumbs up, 4 reactions”, “Added party popper”, “hundred points, 2 reactions”, “party popper, 24 reactions”'),
        ('Screen readers: counter names', 'Skin tones', '“thumbs up, medium-dark skin tone”; two people: “handshake, '
                                                        'light and medium-light skin tones”'),
        ('Screen readers: counters, full-list headings', 'A removed custom emoji', '“:old_logo:, 2 reactions, removed '
                                                                                  'emoji”'),
        ('Screen readers: counter row', 'Always', 'toolbar “Reactions”'),
    ]),
]


def copy_boards():
    sec = section('→ emoji-and-reactions.md · Copy to approve',
                  'Every string the app shows that is not in the approved frames or the approved copy list, word for '
                  'word, grouped by where it appears. Taken from the task files and checked against the code. Server '
                  'and people names are samples. On approval these move into “Copy used” in '
                  'docs/design/emoji-and-reactions.md.')
    r = Row(sec, 120)
    W = 1100
    for i, (title, rows) in enumerate(COPY):
        f = d.frame(sec, title, 0, 0, W, 100, fill='Canvas', stroke='Edge', r=12)
        d.text(f, title, 24, 22, 'Heading', 'Ink', measure=False)
        yy = 70
        for hdr, xx in [('WHERE', 24), ('WHEN', 264), ('COPY', 544)]:
            d.text(f, hdr, xx, yy, 'Caption', 'Muted', measure=False)
        yy += 26
        for where, when, text in rows:
            d.rect(f, 'Divider', 24, yy - 6, W - 48, 1, fill='Edge')
            _, _, h0 = d.text(f, where, 24, yy, 'Control', 'Ink', w=220)
            _, _, h1 = d.text(f, when, 264, yy, 'Detail', 'Secondary', w=260)
            _, _, h2 = d.text(f, text, 544, yy, 'Detail', 'Ink', w=W - 568)
            yy += max(h0, h1, h2, 20) + 14
        d.set(f, height=yy + 10)
        r.add(f'g_{i}', f, AWAITING)
        if i == 1:
            r = r.next()
    close(sec)


# ---------------------------------------------------------------------------------------------
# H · interaction plan entries

PLAN = [
    ('Escape hides who reacted from anywhere',
     'While the popover shows, Escape hides it wherever focus is (WCAG 1.4.13), before anything else hears the key. '
     'From inside the popover, on “and 14 others”, focus goes back to the counter; elsewhere it stays where it is. '
     'The popover stays hidden for that counter until focus leaves it.'),
    ('Focus when a counter goes away',
     'When the focused counter goes away (your last reaction of that emoji taken back) or stops being a button '
     '(another member’s counter once you lose Add reactions or its custom emoji is removed), focus moves to the '
     'counter now in its place. When the whole row goes, focus moves to the message.'),
    ('Who reacted reads names again',
     'The popover reads who reacted afresh each time it shows, because names can change while every count stays the '
     'same. The full list reads a group again when its count or the message’s reactions change, at most count / 100 '
     '+ 2 pages a group, and stops when it closes. A click on a counter does not show the popover at once; hover '
     'after 500 ms and keyboard focus do.'),
    ('The picker shrinks to fit',
     'From the toolbar, the menu or the add chip the picker is 420 px tall, 380 px in a compact window (narrower than '
     '900 px or lower than 700 px). When neither below nor above the opener has room, it shrinks to the larger side, '
     'at least 200 px, so it stays beside its message and never covers the control that opened it. From the add chip '
     'it is left-aligned with the chip; from the toolbar and menu, right-aligned with the toolbar.'),
    ('Leaving unsaved limits',
     'Leaving Emoji limits with unsaved edits, by Back, Escape or another Settings section, opens the shared Settings '
     'leave guard “Discard the emoji limit changes?” with focus on Keep editing. Keep editing returns to the page with '
     'the edits; Discard changes drops them and goes on. Unsaved reaction limits join the Server settings dialog’s '
     'own discard question.'),
    ('Add emoji while it adds',
     'During an upload, Cancel, Close and Escape do nothing and the buttons are marked unavailable until the server '
     'answers, as an upload cannot be taken back. After a connection, rate limit or quota error, Add emoji stays '
     'available to try again.'),
    ('The Emoji page when the set does not come',
     'With no set from the server within 10 seconds, or a failed read, the page shows the error with Retry; Retry '
     'moves focus to the page heading. The shell keeps asking on its own and the set shows when it arrives. Losing '
     'Manage emoji while the page is open returns to the Server administration list, focus on its heading.'),
]


def interaction_plan():
    sec = section('→ Interaction plan · Emoji and reactions',
                  'Drawn from the desktop app as built, awaiting approval. Behaviour the app has beyond the approved '
                  'interaction plan (Interaction plan → Emoji and reactions · #78 #99 #79). On approval these join '
                  'those boards.')
    r = Row(sec, 120)
    f, _ = plan.board(d, sec, 0, 0, 'Emoji and reactions · as built', PLAN)
    r.add('h_plan', f, AWAITING)
    close(sec)


category_order()
custom_in_chat()
add_emoji()
manage_emoji()
reaction_limits()
reactions_in_chat()
open_question()
copy_boards()
interaction_plan()

# ---------------------------------------------------------------------------------------------
# checks and save

d.rc('page.select', {'id': PAGE})
assert len(NAMES) == len(set(NAMES)), [n for n in NAMES if NAMES.count(n) > 1]
clash = [n for n in NAMES if n in TAKEN]
assert not clash, f'frame names already used in the workspace: {clash}'
pages = d.rc('page.list', {})
assert [p['name'] for p in pages].count(PAGE_NAME) == 1 and pages[-1]['name'] == PAGE_NAME
d.save(OUT)
print(f'Added {PAGE_NAME!r} with {len(NAMES)} frames to {OUT} ({d.calls} commands)')
checks = os.environ['EMOJI_CHECKS']
os.makedirs(checks, exist_ok=True)
for key, nid in d.frames.items():
    d.export(nid, os.path.join(checks, f'{key}.png'))
print('Checks exported to', checks)
