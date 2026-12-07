import sys, json, base64, os
sys.path.insert(0, os.path.dirname(__file__))
from fc import FC

STY = {'Display':'S:1','Room':'S:2','Heading':'S:3','Body':'S:4','Control':'S:5','Detail':'S:6','Caption':'S:7'}

class B:
    def __init__(self, root, path):
        self.f = FC(root)
        self.f.tool('open_file', {'path': path})
        self.calls = 0
    def rc(self, c, p):
        self.calls += 1
        try:
            return self.f.tool('run_command', {'command': c, 'params': p})
        except RuntimeError as e:
            raise RuntimeError(f"{c} {json.dumps(p)[:400]} -> {e}")
    def batch(self, cmds):
        self.calls += 1
        return self.f.tool('batch', {'commands': cmds})
    def page(self, pid):
        self.rc('page.select', {'id': pid})
    @staticmethod
    def paint(v):
        if v is None: return None
        if isinstance(v, str) and v.startswith('#'): return v
        return {'$var': v}
    def frame(self, parent, name, x, y, w, h, fill=None, stroke=None, r=None, clip=True, sw=1, extra=None, typ='frame'):
        props = {}
        props['fill'] = self.paint(fill) if fill else None
        if stroke: props['stroke'] = self.paint(stroke); props['strokeWeight'] = sw; props['strokeAlign'] = 'inside'
        if r is not None: props['cornerRadius'] = r
        props['clip'] = clip
        if extra: props.update(extra)
        p = {'type': typ, 'x': x, 'y': y, 'width': w, 'height': h, 'name': name, 'props': props, 'select': False}
        if parent is not None: p['parent'] = parent
        return self.rc('node.create', p)['id']
    def rect(self, parent, name, x, y, w, h, fill=None, stroke=None, r=None, sw=1, extra=None):
        props = {'fill': self.paint(fill) if fill else None}
        if stroke: props['stroke'] = self.paint(stroke); props['strokeWeight'] = sw; props['strokeAlign'] = 'inside'
        if r is not None: props['cornerRadius'] = r
        if extra: props.update(extra)
        return self.rc('node.create', {'type': 'rectangle', 'parent': parent, 'x': x, 'y': y, 'width': w, 'height': h, 'name': name, 'props': props, 'select': False})['id']
    def ellipse(self, parent, name, x, y, w, h, fill=None, stroke=None, sw=1):
        props = {'fill': self.paint(fill) if fill else None}
        if stroke: props['stroke'] = self.paint(stroke); props['strokeWeight'] = sw
        return self.rc('node.create', {'type': 'ellipse', 'parent': parent, 'x': x, 'y': y, 'width': w, 'height': h, 'name': name, 'props': props, 'select': False})['id']
    def text(self, parent, s, x, y, style='Body', color='Ink', w=None, name=None, align=None, size=None, measure=True, extra=None):
        props = {'fill': self.paint(color)}
        if align: props['textAlign'] = align
        p = {'text': s, 'x': x, 'y': y, 'parent': parent, 'props': props, 'select': False}
        if name: p['name'] = name
        if w: p['width'] = w
        tid = self.rc('text.create', p)['id']
        if style: self.rc('style.apply', {'ids': [tid], 'style': STY[style]})
        if size or extra:
            q = {}
            if size: q['fontSize'] = size; q['lineHeight'] = 'auto'
            if extra: q.update(extra)
            self.set(tid, **q)
        if measure:
            g = self.rc('node.get', {'id': tid, 'fields': ['width', 'height']})
            return tid, g['width'], g['height']
        return tid, None, None
    def set(self, ids, **props):
        if not isinstance(ids, list): ids = [ids]
        return self.rc('node.set', {'ids': ids, **props})
    def get(self, nid, fields):
        return self.rc('node.get', {'id': nid, 'fields': fields})
    def vec(self, parent, name, path, x, y, w=None, h=None, stroke='Secondary', sw=1.6, fill=None):
        props = {'fill': self.paint(fill) if fill else None}
        if stroke: props.update({'stroke': self.paint(stroke), 'strokeWeight': sw, 'strokeCap': 'round', 'strokeJoin': 'round'})
        p = {'type': 'vector', 'parent': parent, 'path': path, 'x': x, 'y': y, 'name': name, 'props': props, 'select': False}
        if w: p['width'] = w
        if h: p['height'] = h
        return self.rc('node.create', p)['id']
    def inst(self, comp, parent, x, y, name=None):
        i = self.rc('instance.create', {'component': comp, 'parent': parent, 'x': x, 'y': y})['id']
        if name: self.set(i, name=name)
        return i
    def dup(self, nid, parent, x, y, name=None):
        r = self.rc('edit.duplicate', {'ids': [nid], 'map': True})
        new = r['ids'][0] if 'ids' in r else r['selection'][0]
        self.rc('node.reparent', {'ids': [new], 'parent': parent})
        self.set(new, x=x, y=y, **({'name': name} if name else {}))
        return new, r.get('map', {})
    def delete(self, ids):
        self.rc('edit.delete', {'ids': ids if isinstance(ids, list) else [ids]})
    def save(self, path):
        return self.f.tool('save_file', {'path': path})
    def export(self, nid, path, scale=1):
        return self.f.tool('export', {'ids': [nid], 'format': 'png', 'path': path, 'scale': scale})
