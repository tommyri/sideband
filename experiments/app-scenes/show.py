"""Prints the answers from scene_speed as tables. usage: scene_speed | python3 show.py"""
import json, sys, urllib.parse
for line in sys.stdin:
    try: r = json.loads(urllib.parse.unquote(line.strip()))
    except ValueError: print(line.rstrip()); continue
    name = ' '.join(str(r[k]) for k in ('what', 'way', 'count') if k in r) + {True: ' all move', False: ' some move'}.get(r.get('every'), '') + (' +screen' if r.get('on') else '')
    if 'took' in r: print(f"{name:40} typical {r['took']['mid']:6.1f} ms   slowest {r['took']['max']:6.1f} ms")
    elif 'fps' in r:
        v = r['video']
        print(f"{name:40} {r['fps']:5.1f} fps  longest {r['longest']:6.1f} ms  late {r['late']:5.1f}%  work p95 {r['work']:5.1f} ms" + (f"  ready {r['ready']:.0f} ms" if 'ready' in r else '') + (f"   screen {v['fps']:.1f} fps, pause {v['pause']:.0f} ms, took {v['took']:.1f} ms, {v['how']}" if 'fps' in v else f"   {v}" if v else ''))
    else: print(r)
