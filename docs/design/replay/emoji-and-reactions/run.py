import sys, time, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import *
import components
parts = [p for p in sys.argv[1:] if not p.startswith('-')]
only = [p[1:] for p in sys.argv[1:] if p.startswith('-')]
d = D()
t = time.time()
components.build_components(d)
for p in parts:
    m = __import__(p); m.build(d)
d.rc('page.select', {'id': PAGE_CHAT})
d.save(OUT)
print('commands', d.calls, 'seconds', round(time.time() - t, 1))
os.makedirs(S + '/chk', exist_ok=True)
d.export(d.board, S + '/chk/ds.png')
for k, v in getattr(d, 'frames', {}).items():
    if not only or any(o in k for o in only):
        d.export(v, S + f'/chk/{k}.png')
