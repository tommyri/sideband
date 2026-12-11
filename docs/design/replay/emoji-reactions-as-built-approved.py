"""Move the emoji, picker and reactions states as built (T-124 to T-128) onto the themed pages, as approved.

Usage, from the repository root (needs figcraft-cli 0.18 on PATH):
    python3 -I docs/design/replay/emoji-reactions-as-built-approved.py IN.figcraft OUT.figcraft

This is the record of the change. The maintainer approved the draft page “Drafts · Emoji and reactions as built
(#78 #99 #79)” as drawn on 2026-12-11. IN is the workspace before that approval (main before this change); OUT
may be the same path. The script:

1. runs emoji-reactions-as-built.py on IN into a temporary file, which draws the draft page; that script is only
   this one's drawing stage now and is not run on its own;
2. moves each draft frame into its themed section (Chat and voice and Server administration → Custom emoji · #78,
   Emoji picker · #99, Reactions · #79; Interaction plan → Emoji and reactions · #78 #99 #79), with plain names and
   captions, below the frames approved on 2026-12-07;
3. replaces the approved frames the app differs from, so no page shows two versions: the picker tab order in every
   picker, the 8-row ``:`` suggestions, the name held after removal without dates, Add emoji available after a rate
   limit, the message menus, another member's removed custom emoji without a hover fill, and reaction limits as a
   section of the Server settings dialog. docs/design/decisions.md lists each replacement;
4. leaves out the unchosen always-underlined link and the copy boards (their strings are in
   docs/design/emoji-and-reactions.md), deletes the draft page and saves with Chat and voice open.

No component is added: the drafts use the components on Design system → Emoji and reactions · components, whose
size labels now say the : suggestions use the 22 px wrappers.
Every old frame is checked by id and name first, so the script refuses a workspace it has already changed.
Check exports of every moved or replaced frame go to $EMOJI_CHECKS (default: a folder in the system temp directory).
"""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import zipfile

IN, OUT = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
HERE = os.path.dirname(os.path.abspath(__file__))
CHECKS = os.environ.setdefault('EMOJI_CHECKS', os.path.join(tempfile.gettempdir(), 'emoji-as-built-approved-checks'))
DRAFT_PAGE = 'Drafts · Emoji and reactions as built (#78 #99 #79)'
CHAT, ADMIN, PLAN_PAGE = 1, 8798, 1849
SEC = {'chat_custom': 29631, 'chat_picker': 31655, 'chat_react': 34100, 'admin_custom': 36391,
       'admin_react': 37016, 'plan': 37220}

# The approved frames this script replaces or changes, checked before anything happens.
OLD = {
    37227: None, 37279: None, 37255: None, 37267: None, 30772: None, 29314: None, 29364: None,
    29631: 'Custom emoji · #78', 31655: 'Emoji picker · #99', 34100: 'Reactions · #79',
    36391: 'Custom emoji · #78', 37016: 'Reactions · #79', 37220: 'Emoji and reactions · #78 #99 #79',
    29844: 'Custom emoji · : suggestions · compact', 29936: 'Custom emoji · : suggestions · desktop',
    30526: 'Add emoji · name held after removal', 30689: 'Add emoji · added too many recently',
    30769: 'Add emoji', 30770: 'Add emoji · validation messages', 30799: None,
    35422: 'Message menu · Add reaction', 35434: 'Message menu · no Add reaction',
    34248: 'Reaction :old_logo: 2', 34102: 'Reactions · counters and hover · desktop',
    37018: 'Server settings · reaction limits · compact',
    37085: 'Server settings · reaction limit above the maximum · compact',
    37152: 'Server settings · reaction limits · wide', 37217: 'Note · Who sees this', 37219: None,
    29632: 'Notes · approval', 31656: 'Notes · approval', 34101: 'Notes · approval', 36392: 'Notes · approval',
    37017: 'Notes · approval', 37221: 'Notes · approval', 29202: 'Emoji and reactions · components',
}
HELD_DATED = ':old_logo: was removed on 1 Dec. Until 31 Dec only members with Manage emoji can use this name.'
HELD = ':old_logo: was removed less than 30 days ago. Only members with Manage emoji can use this name.'

doc = json.loads(zipfile.ZipFile(IN).read('document.json'))
for nid, name in OLD.items():
    n = doc['nodes'].get(str(nid))
    assert n is not None, f'node {nid} is missing: is this the workspace before the 2026-12-11 approval?'
    assert name is None or n['name'] == name, f'node {nid} is {n["name"]!r}, expected {name!r}'
assert doc['nodes']['30799'].get('characters') == HELD_DATED, 'the validation board already has the new copy'
assert DRAFT_PAGE not in [doc['nodes'][str(p)]['name'] for p in doc['pages']], 'IN already has the draft page'

# 1 · draw the draft page into a temporary file
STAGE_DIR = tempfile.mkdtemp(prefix='emoji-approved-')
STAGE = os.path.join(STAGE_DIR, 'stage.figcraft')
subprocess.run([sys.executable, '-I', os.path.join(HERE, 'emoji-reactions-as-built.py'), IN, STAGE], check=True,
               env={**os.environ, 'EMOJI_CHECKS': os.path.join(STAGE_DIR, 'draft-checks')})

os.environ['EMOJI_IN'], os.environ['EMOJI_OUT'] = STAGE, OUT
sys.path.insert(0, os.path.join(HERE, 'emoji-and-reactions'))
from common import D, fit          # noqa: E402
from chatkit import suggestions    # noqa: E402

stage = json.loads(zipfile.ZipFile(STAGE).read('document.json'))
NODES = stage['nodes']
DRAFT = next(p for p in stage['pages'] if NODES[str(p)]['name'] == DRAFT_PAGE)
DRAFT_FRAMES = {}
for s in NODES[str(DRAFT)]['children']:
    for c in NODES[str(s)].get('children', []):
        if NODES[str(c)]['type'] == 'frame':
            DRAFT_FRAMES[NODES[str(c)]['name']] = c


def kids(nid):
    return NODES[str(nid)].get('children', [])


def child(nid, name=None, chars=None):
    """The one direct child of nid with this name or these characters."""
    hits = [c for c in kids(nid) if (name is None or NODES[str(c)]['name'] == name)
            and (chars is None or NODES[str(c)].get('characters') == chars)]
    assert len(hits) == 1, (nid, name, chars, hits)
    return hits[0]


def descendants(nid, out=None):
    out = [] if out is None else out
    for c in kids(nid):
        out.append(c)
        descendants(c, out)
    return out


d = D()
for name, nid in ((NODES[str(k)]['name'], k) for k in descendants(29202)):
    if NODES[str(nid)]['type'] != 'component':
        continue
    if name.startswith('Custom emoji ') and ' / ' in name and not name.startswith('Custom emoji / '):
        size, emoji = name[len('Custom emoji '):].split(' / ')
        d.wrap[(int(size), emoji)] = nid

MOVED = {}       # final frame name -> id, every frame moved, replaced or changed here
REPLACED = []    # (old name, new name, page, section)


def place(old_name, nid, sec, x, y, name=None):
    d.rc('node.reparent', {'ids': [nid], 'parent': sec})
    d.set(nid, x=x, y=y, **({'name': name} if name else {}))
    MOVED[name or old_name] = nid
    return nid


def bottom(sec):
    n = d.f.tool('get_node', {'id': sec, 'depth': 1})
    return max(c['y'] + c['height'] for c in n.get('children') or [])


class Flow:
    """Frames left to right below what a section already holds, each with a caption, wrapping at maxw."""

    def __init__(self, sec, maxw, heading):
        self.sec, self.maxw = sec, maxw
        y = bottom(sec) + 160
        d.text(sec, heading, 40, y, style=None, color='On coral', name='Notes · approval 2026-12-11', size=16,
               measure=False)
        self.x, self.y, self.row_bottom = 40, y + 60, y + 60

    def add(self, draft_name, name, caption, gap=80):
        nid = DRAFT_FRAMES[draft_name]
        w, h = NODES[str(nid)]['width'], NODES[str(nid)]['height']
        cw = max(w, 360)
        if self.x > 40 and self.x + cw > self.maxw:
            self.newline()
        place(draft_name, nid, self.sec, self.x, self.y, name=name)
        _, _, th = d.text(self.sec, caption, self.x, self.y + h + 16, 'Detail', 'On coral', w=cw)
        self.row_bottom = max(self.row_bottom, self.y + h + 16 + th)
        self.x += cw + gap
        return nid

    def newline(self):
        self.x, self.y = 40, self.row_bottom + 100
        self.row_bottom = self.y


ADDED = 'Added 2026-12-11: states the desktop app has beyond the frames above, approved as built.'

# 2 · the picker's tab order in every picker on Chat and voice: Travel and places before Activities
swapped = 0
for k in descendants(CHAT):
    if NODES[str(k)]['name'] == 'Travel and places' and NODES[str(k)]['type'] == 'frame':
        parent = NODES[str(k)]['parent']
        act = child(parent, 'Activities')
        xt, xa = NODES[str(k)]['transform'][4], NODES[str(act)]['transform'][4]
        assert xa < xt, 'Activities already follows Travel and places'
        d.set(k, x=xa)
        d.set(act, x=xt)
        swapped += 1
        frame = k
        while NODES[str(NODES[str(frame)]['parent'])]['type'] != 'section':
            frame = NODES[str(frame)]['parent']
        MOVED[NODES[str(frame)]['name']] = frame
assert swapped == 18, swapped

# 3 · Chat and voice → Custom emoji · #78
sec = SEC['chat_custom']
place(None, DRAFT_FRAMES[': suggestions as built · compact'], sec, 40 + 2020, 120,
      name='Custom emoji · : suggestions · compact')
REPLACED.append(('Custom emoji · : suggestions · compact (5 rows)', 'Custom emoji · : suggestions · compact (8 rows)',
                 'Chat and voice', 'Custom emoji · #78'))
d.delete(29844)

# the desktop list, redrawn in place with the same 8 rows
SUGG_BUILT = [(('c', 'tapeloop'), ':tapeloop:', 'Night Shift'), ('🍊', ':tangerine:', None), ('🌮', ':taco:', None),
              ('🫔', ':tamale:', None), ('🥡', ':takeout_box:', None), ('🚕', ':taxi:', None),
              ('🎉', ':tada:', None), ('🎋', ':tanabata_tree:', None)]
old_list = child(29936, ': suggestions · desktop')
ox, oy = NODES[str(old_list)]['transform'][4:6]
assert NODES[str(old_list)]['height'] == 6 + 5 * 36 + 6 + 26
d.delete(old_list)
suggestions(d, 29936, ox, oy - 3 * 36, 1016, SUGG_BUILT, query=':ta', name=': suggestions · desktop')
MOVED['Custom emoji · : suggestions · desktop'] = 29936
REPLACED.append(('Custom emoji · : suggestions · desktop (5 rows)', 'Custom emoji · : suggestions · desktop (8 rows, '
                 'redrawn in place)', 'Chat and voice', 'Custom emoji · #78'))

place(None, DRAFT_FRAMES['Add emoji · name held after removal · as built'], sec, 900, 1800,
      name='Add emoji · name held after removal')
d.delete(30526)
REPLACED.append(('Add emoji · name held after removal (with dates)', 'Add emoji · name held after removal (no dates)',
                 'Chat and voice', 'Custom emoji · #78'))

# Add emoji stays available after a rate limit: its button becomes the primary one again
btn = doc['nodes']['30769']['parent']
assert doc['nodes'][str(btn)]['name'] == 'Add emoji'
d.set(btn, fill={'$var': 'Coral'})
d.set(30769, fill={'$var': 'On coral'})
MOVED['Add emoji · added too many recently'] = 30689
REPLACED.append(('Add emoji · added too many recently (Add emoji unavailable)',
                 'Add emoji · added too many recently (Add emoji available, changed in place)',
                 'Chat and voice', 'Custom emoji · #78'))
d.rc('text.set', {'id': 30799, 'characters': HELD})
MOVED['Add emoji · validation messages'] = 30770

f = Flow(sec, 4360, ADDED)
f.add('Custom emoji in messages · image loading · compact', 'Custom emoji in messages · image loading · compact',
      'While :tapeloop: loads, its 22 px image keeps its place (24 px with its 1 px margins) and shows nothing, so the '
      'line does not move when it appears. Screen readers read “:tapeloop:” throughout.')
f.add('Custom emoji in messages · image failed · compact', 'Custom emoji in messages · image failed · compact',
      'If the image fails, the name shows as text in the message colour and the image is tried again after 2, 4, 8… '
      'seconds, at most a minute apart.')
f.add(': suggestions as built · image failed · compact', 'Custom emoji · : suggestions · image failed · compact',
      'Up to 8 rows: the emoji named exactly as typed, then the server’s custom emoji by name, then standard emoji in '
      'catalog order. A failed image leaves its 22 px place empty and the row still names the emoji.')
f.newline()
f.add('Add emoji · file too large to open', 'Add emoji · file too large to open',
      'A file over 25 MiB (the attachment limit) is not read. The image box takes the Alert border; the message sits '
      'under the help text and the dialog grows.')
f.add('Add emoji · image too large to open', 'Add emoji · image too large to open',
      'An image over 50 megapixels or 16,384 px on a side is refused before it is decoded.')
f.add('Add emoji · adding, cannot be dismissed', 'Add emoji · adding, cannot be dismissed',
      'While the image uploads, Close, Cancel and Add emoji are dimmed and marked unavailable, and Escape does nothing, '
      'because an upload cannot be taken back. Add emoji keeps its label; there is no other progress display.')
f.add('Add emoji · footer errors, Add emoji stays available', 'Add emoji · footer errors',
      'Every footer error leaves Add emoji available, to try again.')
board = MOVED['Add emoji · footer errors']
intro = next(c for c in kids(board) if (NODES[str(c)].get('characters') or '').startswith('The dialog’s footer as built'))
d.rc('text.set', {'id': intro, 'characters': 'The dialog’s footer for each error the server sends after Add emoji. The '
                                             'rest of the dialog is unchanged.'})

# 4 · Chat and voice → Emoji picker · #99
sec = SEC['chat_picker']
note = DRAFT_FRAMES['Note · Tab order as built']
d.rc('text.set', {'id': child(note, 'Tab order as built'), 'characters': 'Tab order'})
body = [c for c in kids(note) if NODES[str(c)]['type'] == 'text' and NODES[str(c)]['name'] != 'Tab order as built']
assert len(body) == 1
d.rc('text.set', {'id': body[0], 'characters':
                  'Night Shift, Recently used, Smileys and people, Animals and nature, Food and drink, Travel and '
                  'places, Activities, Objects, Symbols, Flags, the catalog’s order (T-125). The sections in the grid '
                  'follow the same order. Recently used and its tab are hidden while empty, and the Night Shift '
                  'section and tab are hidden when the server has no custom emoji and the member cannot add one. The '
                  'frames show a member who has used emoji before.'})
place(None, note, sec, 800, 1120, name='Note · Tab order')
REPLACED.append(('Every picker frame with Activities before Travel and places',
                 'The same frames with Travel and places before Activities (changed in place, 18 pickers)',
                 'Chat and voice', 'Custom emoji · #78, Emoji picker · #99, Reactions · #79'))

# 5 · Chat and voice → Reactions · #79
sec = SEC['chat_react']
d.delete([35422, 35434])
d.set(34248, fill={'$var': 'Panel'})
MOVED['Reactions · counters and hover · desktop'] = 34102
REPLACED.append(('Reactions · counters and hover · desktop (another member’s :old_logo: with a hover fill)',
                 'Reactions · counters and hover · desktop (no hover fill, changed in place)',
                 'Chat and voice', 'Reactions · #79'))

# the menu without Add reactions: the built menu without its first item, and the plain toolbar
src = DRAFT_FRAMES['Message menu · Add reaction first · compact']
dup = d.rc('edit.duplicate', {'ids': [src], 'map': True})
no_react = dup['ids'][0] if 'ids' in dup else dup['selection'][0]
idmap = {int(k): v for k, v in dup.get('map', {}).items()}
menu = child(src, 'Message menu')
rows = [c for c in kids(menu) if NODES[str(c)]['type'] == 'frame']
assert [NODES[str(r)]['name'] for r in rows] == ['Add reaction', 'Copy', 'Copy link', 'Copy ID'], rows
d.delete(idmap[rows[0]])
for r in rows[1:]:
    d.set(idmap[r], y=NODES[str(r)]['transform'][5] - 36)
d.set(idmap[rows[1]], fill={'$var': 'Hover'})
d.set(idmap[menu], height=NODES[str(menu)]['height'] - 36)
msg = next(c for c in kids(src) if NODES[str(c)]['name'].startswith('Message from'))
tb = child(msg, 'Message actions · add reaction')
tx, ty = NODES[str(tb)]['transform'][4:6]
d.delete(idmap[tb])
d.inst(210, idmap[msg], tx + 36, ty, name='Message actions')
d.rc('node.reparent', {'ids': [no_react], 'parent': SEC['chat_react']})
d.set(no_react, name='Message menu · no Add reaction · compact')
NODES[str(no_react)] = dict(NODES[str(src)])
DRAFT_FRAMES['Message menu · no Add reaction · compact'] = no_react

f = Flow(sec, 4100, ADDED)
f.add('Message menu · Add reaction first · compact', 'Message menu · Add reaction · compact',
      'The app’s message menu, opened from More and kept 8 px inside the window, with Add reaction first and its '
      'other items as before: 168 px, 13 px text, no heading and no icons.')
f.add('Message menu · Add reaction first · your own message · compact', 'Message menu · Add reaction · your own '
      'message · compact', 'On your own message the menu adds Edit, and Delete after a divider (Delete also with the '
      'permission to delete others’ messages).')
f.add('Message menu · no Add reaction · compact', 'Message menu · no Add reaction · compact',
      'Without Add reactions the menu has no Add reaction and the toolbar no Add reaction button; Copy comes first.')
f.add('Reaction not added · toast messages as built', 'Reaction not added · more toast messages',
      'Every other refusal, beside the three in “Reaction not added · toast messages”.')
REPLACED.append(('Message menu · Add reaction (266 × 167 menu with Copy message link and Copy text)',
                 'Message menu · Add reaction · compact and · your own message · compact', 'Chat and voice',
                 'Reactions · #79'))
REPLACED.append(('Message menu · no Add reaction (266 × 128)', 'Message menu · no Add reaction · compact',
                 'Chat and voice', 'Reactions · #79'))
f.newline()
f.add('Reactions · direct message, without Add reactions · compact',
      'Reactions · direct message, without Add reactions · compact',
      'Direct messages use the same counters, picker, toast and list. Copy says “this conversation”, not the '
      'person’s name. The header names the person beside a speech bubble.')
f.add('Who reacted · everyone · direct message · compact', 'Who reacted · everyone · direct message · compact',
      'The full list’s subtitle in a direct message; on your own, “Your message in this conversation · 3 reactions”.')
f.add('Add reaction · picker on your own message · compact', 'Add reaction · picker on your own message · compact',
      'On your own message the footer line drops the author’s name.')
f.add('Who reacted · everyone · your own message · compact', 'Who reacted · everyone · your own message · compact',
      'On your own message the subtitle says “Your message”. You come first in a group as “Alex (you)”; in the '
      'popover you come last.')
f.newline()
f.add('Who reacted · singular forms', 'Who reacted · singular forms',
      'One reaction or one other name. The full list uses the same “1 reaction” in a group that could not load.')
f.add('Reactions · everyone · a group loading', 'Who reacted · everyone · a group loading',
      'Each group reads its names on its own; this one is still loading. The line is Muted in the list and '
      'Secondary in the popover.')
f.add('Reactions · everyone · names couldn’t load', 'Who reacted · everyone · names couldn’t load',
      'This group’s names could not load; the others show.')
f.add('Who reacted · and 14 others · underline on hover only (approved, built)',
      'Who reacted · more than 10 names · compact',
      '“and 14 others” is Mint and underlined only while the pointer is over it; Tab from the counter reaches it.')
f.newline()
f.add('Reactions · removed custom emoji, not a button · compact',
      'Reactions · another member’s removed custom emoji · compact',
      'Another member’s :old_logo: counter is not a button: no hover fill, and a click does nothing. Your own stays a '
      'button, to take it back. Screen readers hear “:old_logo:, 2 reactions, removed emoji”.')
f.add('Reactions · full row · compact', 'Reactions · full row · compact', 'Eleven counters fill the row.')
f.add('Reactions · full row, hovered, add chip on a new line · compact',
      'Reactions · full row, add chip on a new line · compact',
      'On hover or focus the 36 px add chip follows the counters. With no room left it wraps to a new line, so the '
      'message grows by 34 px and Jules’s message moves down.')
f.newline()
f.add('Add reaction · picker 380 px tall · compact', 'Add reaction · picker 380 px tall · compact',
      'In a compact window (narrower than 900 px or lower than 700 px) the picker is 380 px tall, 6 px under the '
      'toolbar and right-aligned with it.')
short = DRAFT_FRAMES['Add reaction · picker shrunk to fit · 760 × 440']
ph = next(NODES[str(c)]['name'] for c in kids(short) if NODES[str(c)]['name'].startswith('Emoji picker · add reaction'))
f.add('Add reaction · picker shrunk to fit · 760 × 440', 'Add reaction · picker shrunk to fit · 760 × 440',
      f'When neither below nor above the toolbar has room for 380 px, the picker shrinks to the larger side (here '
      f'{ph.rsplit(" · ", 1)[1]} px, 200 px at least), so it stays beside its message and never covers the button '
      f'that opened it; it may cover the composer.')

# the toast board's own heading and introduction
board = MOVED['Reaction not added · more toast messages']
d.rc('text.set', {'id': child(board, chars='Reaction not added · toast messages as built'),
                  'characters': 'Reaction not added · more toast messages'})
intro = next(c for c in kids(board) if (NODES[str(c)].get('characters') or '').startswith('Each refusal'))
d.rc('text.set', {'id': intro, 'characters': 'The refusals beside the three in “Reaction not added · toast messages”. '
                                             'The counter goes back and the toast in the bottom-right corner says why.'})

# 6 · Server administration → Custom emoji · #78
sec = SEC['admin_custom']
f = Flow(sec, 3340, ADDED)
for draft_name, cap in [
        ('Emoji · loading · compact', 'Before the set arrives.'),
        ('Emoji · could not load · compact', 'No set from the server within 10 seconds. Retry asks again; the app '
         'keeps asking on its own too. A failed read shows the server’s message instead, and while disconnected the '
         'line is “Reconnect to manage this server.”'),
        ('Emoji · no custom emoji yet · compact', 'No custom emoji on the server.'),
        ('Emoji · more emoji than the limit · compact', 'After the emoji limit was lowered below the number of emoji.'),
        ('Emoji · creator no longer a member · compact', 'The member who added :tapeloop: is not in the member list. '
         'The remove dialog says “Unknown member added it on 2 Dec. …”.'),
        ('Emoji · image size not a whole KiB · compact', 'An image size limit of 100,000 bytes shows exactly, in the '
         'Limits row and in Emoji limits.'),
        ('Emoji limits · image size not a whole KiB · compact', 'A typed fraction of a KiB is accepted only when it '
         'is a whole number of bytes.'),
        ('Emoji limits · saved · compact', 'After a save that sent changes, the note beside Save limits says so.'),
        ('Discard the emoji limit changes? · compact', 'Leaving Emoji limits with unsaved edits (Back, Escape or '
         'another section) asks first, through the shared Settings leave guard, over the dimmed sheet. Focus starts '
         'on Keep editing.')]:
    f.add(draft_name, draft_name, cap)

# 7 · Server administration → Reactions · #79: a section of the Server settings dialog
sec = SEC['admin_react']
d.delete([37018, 37085, 37152])
for old, new in [('Server settings · reaction limits · compact', 'Server settings · Reactions · edited · compact'),
                 ('Server settings · reaction limit above the maximum · compact',
                  'Server settings · Reactions · value above the maximum · compact'),
                 ('Server settings · reaction limits · wide', 'the same dialog, which has one size')]:
    REPLACED.append((old + ' (a nested Server settings page)', new + ' (the Reactions section of the Server '
                     'settings dialog)', 'Server administration', 'Reactions · #79'))
x, y = 40, 120
caps = [
    ('nothing changed', 'Opened, nothing edited: Save reaction limits is dimmed and unavailable.'),
    ('edited', 'A value edited: Save reaction limits is available.'),
    ('saving', 'While saving, the button reads “Saving…” and narrows to its 130 px minimum. It is marked unavailable '
               'for screen readers but keeps its full colour.'),
    ('saved', 'After a save the note beside the button says so, and the button is dimmed again.'),
    ('save failed', 'A refused or failed save shows the shell’s message beside the button, in Alert.'),
    ('value above the maximum', 'Above the maximum the field and its range turn Alert.'),
    ('loading', 'Before the limits arrive: the heading and one line.'),
    ('could not load', 'If they cannot be read: the shell’s message, in Secondary.')]
row_bottom = y
for i, (state, cap) in enumerate(caps):
    name = f'Server settings · Reactions · {state} · compact'
    nid = DRAFT_FRAMES[name]
    place(name, nid, sec, x, y)
    _, _, th = d.text(sec, cap, x, y + 600 + 16, 'Detail', 'On coral', w=760)
    row_bottom = max(row_bottom, y + 616 + th)
    x += 840
    if i == 3:
        x, y = 40, row_bottom + 100
d.set(37217, x=40, y=row_bottom + 100)
d.rc('text.set', {'id': 37219, 'characters':
                  'Server settings needs Manage server, as today. Reaction limits are a Reactions section of the '
                  'existing Server settings dialog, drawn scrolled to it, with their own Save reaction limits; '
                  'unsaved limits join the dialog’s own discard question. Add reactions is assigned in the role '
                  'editor (see Custom emoji · #78 on this page) and in channel overrides.'})

# 8 · Interaction plan → Emoji and reactions · #78 #99 #79
TITLE = 'Focus, limits and retries'
pb = DRAFT_FRAMES['Interaction · Emoji and reactions · as built']
d.rc('text.set', {'id': child(pb, chars='Emoji and reactions · as built'), 'characters': TITLE})
place(None, pb, SEC['plan'], 2440, 120, name='Interaction · ' + TITLE + ' · #78 #99 #79')

# the approved boards' lines that the built list and button name change
for nid, old, new in [
        (37227, '1 of 5”.', '1 of 8”.'),
        (37279, 'Save settings moves', 'Save reaction limits moves'),
        (37255, 'A standard emoji reads its name, for example “thumbs up, medium skin tone”.',
         'A standard emoji reads its shortcode name, for example “thumbsup, medium skin tone”.'),
        (37267, 'Escape hides it without moving focus.',
         'Escape hides it; focus stays where it is, except that from the link it returns to the counter.'),
        (30772, 'Add emoji stays available until the server answers, except for errors the app can check first.',
         'Add emoji is unavailable while an error the app can check first shows and while an upload is under way; '
         'after an error from the server it is available again.')]:
    text = NODES[str(nid)]['characters']
    assert old in text, (nid, old)
    d.rc('text.set', {'id': nid, 'characters': text.replace(old, new)})
    # a line that grows pushes the rest of its board down, and the board grows with it
    grew = d.get(nid, ['height'])['height'] - NODES[str(nid)]['height']
    if grew > 0:
        parent = NODES[str(nid)]['parent']
        y0 = NODES[str(nid)]['transform'][5]
        for c in kids(parent):
            if NODES[str(c)]['transform'][5] > y0:
                d.set(c, y=d.get(c, ['y'])['y'] + grew)
        d.set(parent, height=d.get(parent, ['height'])['height'] + grew)
# the components board: the : suggestions use the 22 px wrappers, as the frames and the app do
for nid, old, new in [(29314, '22 px · Inline in a message', '22 px · Messages and : suggestions'),
                      (29364, '28 px · Picker and : suggestions', '28 px · Picker')]:
    assert NODES[str(nid)]['characters'] == old, nid
    d.rc('text.set', {'id': nid, 'characters': new})
    d.set(nid, width=210)
MOVED['Emoji and reactions · components'] = 29202
MOVED['Interaction · Custom emoji · #78'] = 37222
MOVED['Interaction · Emoji picker · #99'] = 37240
MOVED['Interaction · Reactions · #79'] = 37260

# 9 · approval notes
NOTE = ('Approved 2026-12-07 as drawn; the states added below approved 2026-12-11 as built. Decisions, copy and what '
        'is not drawn: docs/design/emoji-and-reactions.md')
for nid in (29632, 34101, 36392):
    d.rc('text.set', {'id': nid, 'characters': NOTE})
d.rc('text.set', {'id': 31656, 'characters':
                  'Approved 2026-12-07 as drawn; the tab order corrected and Note · Tab order added 2026-12-11, as '
                  'built. Decisions, copy and what is not drawn: docs/design/emoji-and-reactions.md'})
d.rc('text.set', {'id': 37017, 'characters':
                  'Approved 2026-12-07; redrawn as the Reactions section of the Server settings dialog and approved '
                  '2026-12-11 as built. Decisions, copy and what is not drawn: docs/design/emoji-and-reactions.md'})
d.rc('text.set', {'id': 37221, 'characters':
                  'Approved 2026-12-07 as drawn; Focus, limits and retries approved 2026-12-11 as built. Decisions, '
                  'copy and what is not drawn: docs/design/emoji-and-reactions.md'})

# 10 · the draft page goes; sections fit and the pages restack
d.rc('page.delete', {'id': DRAFT})
for page in (CHAT, ADMIN, PLAN_PAGE):
    before = {}
    for c in kids(page):
        if NODES[str(c)]['type'] == 'section':
            before[c] = (NODES[str(c)]['transform'][5], NODES[str(c)]['height'])
    for s in SEC.values():
        if s in before:
            fit(d, s)
    offset = 0
    for s, (y0, h0) in sorted(before.items(), key=lambda kv: kv[1][0]):
        if offset:
            d.set(s, y=y0 + offset)
        offset += d.get(s, ['height'])['height'] - h0

# 11 · checks and save
pages = d.rc('page.list', {})
assert DRAFT_PAGE not in [p['name'] for p in pages]
top = {}
for p in pages:
    for s in d.children(p['id']):
        for c in d.children(s['id']):
            g = d.get(c['id'], ['name', 'type'])
            if g.get('type') == 'FRAME':
                top.setdefault(g['name'], []).append(c['id'])
dupes = {n: ids for n, ids in top.items() if len(ids) > 1 and n in MOVED}
assert not dupes, dupes
for n, nid in MOVED.items():
    assert d.get(nid, ['name'])['name'] == n, (n, nid)
d.rc('page.select', {'id': CHAT})
d.save(OUT)
print(f'Moved or changed {len(MOVED)} frames; wrote {OUT} ({d.calls} commands)')
for old, new, page, section in REPLACED:
    print(f'  replaced: {old} -> {new} ({page}, {section})')
os.makedirs(CHECKS, exist_ok=True)
for n, nid in MOVED.items():
    safe = ''.join(ch if ch.isalnum() or ch in ' -' else '_' for ch in n)
    d.export(nid, os.path.join(CHECKS, safe + '.png'))
shutil.rmtree(STAGE_DIR, ignore_errors=True)
print('Checks exported to', CHECKS)
