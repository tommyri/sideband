"""Add the emoji, picker and reactions designs (#78, #99, #79) to the Sideband FigCraft workspace.

Approved 2026-12-07. The sections go on Chat and voice and Server administration, the components board on
Design system and the interaction entries on Interaction plan.

Usage, from the repository root (needs figcraft-cli 0.18 on PATH):
    python3 docs/design/replay/emoji-and-reactions/run.py IN.figcraft OUT.figcraft [-filter]

IN is the workspace without these designs; OUT may be the same path. Every source node is checked by
name first. New sections go below each page's existing content. Running it on a file that already
holds them adds a second copy, so start from a workspace without it.
"""
import sys, time, os, json, zipfile
IN, OUT = sys.argv[1], sys.argv[2]
os.environ['EMOJI_IN'], os.environ['EMOJI_OUT'] = IN, OUT
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

SOURCES = {1: 'Chat and voice', 8798: 'Server administration', 2: 'Design system', 1849: 'Interaction plan',
           224: 'Conversation · desktop', 1061: 'Draft only · compact idle',
           8826: 'Chosen A · Individual admin tools', 27990: 'Devices · MacBook listed · wide',
           13329: 'Create role · Custom starting point', 174: 'Avatar / Jules', 178: 'Avatar / Mina',
           182: 'Avatar / Owen', 186: 'Avatar / Alex', 99: 'Send', 102: 'Send empty', 108: 'Find',
           191: 'Attach', 194: 'Format', 210: 'Message actions', 1943: 'Entry / empty',
           1946: 'Entry / filled', 7457: 'Settings action / secondary', 7459: 'Settings action / primary'}
doc = json.loads(zipfile.ZipFile(IN).read('document.json'))
for nid, name in SOURCES.items():
    got = doc['nodes'].get(str(nid), {}).get('name')
    assert got == name, f'node {nid} is {got!r}, expected {name!r}'
assert not any('#78' in (n.get('name') or '') for n in doc['nodes'].values() if n.get('type') == 'section'), \
    'IN already holds the emoji designs'

from common import *
import components
MODULES = ['customchat', 'pickerframes', 'reactions', 'admin', 'plan']
only = [p[1:] for p in sys.argv[3:] if p.startswith('-')]
d = D()
t = time.time()
components.build_components(d)
for p in MODULES:
    m = __import__(p); m.build(d)
d.rc('page.select', {'id': doc['current_page']})
d.save(OUT)
print('commands', d.calls, 'seconds', round(time.time() - t, 1))
os.makedirs(S + '/chk', exist_ok=True)
d.export(d.board, S + '/chk/ds.png')
for k, v in getattr(d, 'frames', {}).items():
    if not only or any(o in k for o in only):
        d.export(v, S + f'/chk/{k}.png')
