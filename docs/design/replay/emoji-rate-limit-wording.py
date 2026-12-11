"""Give the Add emoji rate-limit line the wording T-129 changed and the maintainer approved on 2026-12-11.

Usage, from the repository root (needs figcraft-cli 0.18 on PATH):
    python3 -I docs/design/replay/emoji-rate-limit-wording.py IN.figcraft OUT.figcraft

This is the record of the change. IN is the workspace before it (main before this change); OUT may be the same
path. The footer line for the emoji rate limit named the limit as if it were a count (“You’ve added 30 emoji in the
last 10 minutes. …”); the server sends no count, so the app now says “You’ve reached the limit for emoji added in
the last 10 minutes.”, with “ Try again at 18:52.” when the retry time is known. Every text node with the old line
is checked by id, frame and exact text first, so the script refuses a workspace it has already changed. They are,
all on Chat and voice → Custom emoji · #78:

- Add emoji · added too many recently: the footer line, retry time known;
- Add emoji · validation messages: the Add rate limit reached row, and its layer name;
- Add emoji · footer errors: Footer · Add rate limit, retry time known and · retry time unknown.

Widths stay as they were. A line that wraps differently keeps its vertical centre in its footer; the row of the
validation board must stay one line. Nothing else changes, and the file is saved with Chat and voice open.
Check exports of the three frames go to $EMOJI_CHECKS (default: a folder in the system temp directory).
"""
import json
import os
import sys
import tempfile
import zipfile

IN, OUT = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
HERE = os.path.dirname(os.path.abspath(__file__))
CHECKS = os.environ.get('EMOJI_CHECKS', os.path.join(tempfile.gettempdir(), 'emoji-rate-limit-wording-checks'))
CHAT = 1

OLD_KNOWN = 'You’ve added 30 emoji in the last 10 minutes. Try again at 18:52.'
OLD_UNKNOWN = 'You’ve added 30 emoji in the last 10 minutes.'
NEW_KNOWN = 'You’ve reached the limit for emoji added in the last 10 minutes. Try again at 18:52.'
NEW_UNKNOWN = 'You’ve reached the limit for emoji added in the last 10 minutes.'
OLD_MARK, NEW_MARK = 'added 30 emoji in the last', 'reached the limit for emoji added'

# text node -> (its frame, the frame's name, old text, new text)
LINES = {
    30765: (30689, 'Add emoji · added too many recently', OLD_KNOWN, NEW_KNOWN),
    30831: (30770, 'Add emoji · validation messages', OLD_KNOWN, NEW_KNOWN),
    38167: (38166, 'Footer · Add rate limit, retry time known', OLD_KNOWN, NEW_KNOWN),
    38174: (38173, 'Footer · Add rate limit, retry time unknown', OLD_UNKNOWN, NEW_UNKNOWN),
}
# the frames to look at afterwards: the dialog, the validation board and the footer board
CHECK_FRAMES = {30689: 'Add emoji · added too many recently', 30770: 'Add emoji · validation messages',
                38141: 'Add emoji · footer errors'}
SECTION = (29631, 'Custom emoji · #78')


def load(path):
    return json.loads(zipfile.ZipFile(path).read('document.json'))['nodes']


def holding(nodes, mark):
    return sorted(int(k) for k, n in nodes.items() if mark in (n.get('characters') or ''))


nodes = load(IN)
assert holding(nodes, NEW_MARK) == [], 'IN already has the new rate-limit line: is this the workspace after the change?'
assert holding(nodes, OLD_MARK) == sorted(LINES), f'the old line is on {holding(nodes, OLD_MARK)}, expected {sorted(LINES)}'
for nid, (frame, fname, old, _) in LINES.items():
    n = nodes[str(nid)]
    assert n['type'] == 'text' and n['parent'] == frame, (nid, n['type'], n['parent'])
    assert nodes[str(frame)]['name'] == fname, (frame, nodes[str(frame)]['name'])
    assert n['characters'] == old, (nid, n['characters'])
for frame, fname in CHECK_FRAMES.items():
    assert nodes[str(frame)]['name'] == fname, (frame, nodes[str(frame)]['name'])
    top = frame
    while nodes[str(top)]['type'] != 'section':
        top = nodes[str(top)]['parent']
    assert (top, nodes[str(top)]['name']) == SECTION and nodes[str(top)]['parent'] == CHAT, (frame, top)
assert nodes['30831']['name'] == OLD_KNOWN.rstrip('.'), nodes['30831']['name']

sys.path.insert(0, os.path.join(HERE, 'emoji-and-reactions'))
from b import B  # noqa: E402

os.makedirs(CHECKS, exist_ok=True)
d = B(sorted({CHECKS, os.path.dirname(IN), os.path.dirname(OUT)}), IN)
for nid, (frame, _, _, new) in LINES.items():
    n = nodes[str(nid)]
    y0, h0 = n['transform'][5], n['height']
    d.rc('text.set', {'id': nid, 'characters': new})
    h = d.get(nid, ['height'])['height']
    if nid == 30831:
        assert h == h0, f'the validation board row now wraps ({h0} -> {h} px)'
        d.set(nid, name=new.rstrip('.'))
    elif h != h0:
        # keep the line's vertical centre in its footer
        d.set(nid, y=y0 + (h0 - h) / 2)
    g = d.get(nid, ['y', 'height'])
    assert g['y'] >= 0 and g['y'] + g['height'] <= nodes[str(frame)]['height'], (nid, g, nodes[str(frame)]['height'])
    print(f'{nid} in {nodes[str(frame)]["name"]}: {h0:g} -> {h:g} px tall, y {y0:g} -> {g["y"]:g}')

d.rc('page.select', {'id': CHAT})
d.save(OUT)
for frame, fname in CHECK_FRAMES.items():
    d.export(frame, os.path.join(CHECKS, fname + '.png'))

after = load(OUT)
assert holding(after, OLD_MARK) == [], holding(after, OLD_MARK)
assert holding(after, NEW_MARK) == sorted(LINES), holding(after, NEW_MARK)
print(f'Changed {len(LINES)} lines in {len(CHECK_FRAMES)} frames; wrote {OUT}')
print('Checks exported to', CHECKS)
