"""Shared helpers for the emoji, picker and reactions draft (#78, #99, #79).

Run through run.py, which adds the draft to the Sideband FigCraft workspace:
    python3 docs/design/replay/emoji-and-reactions/run.py IN.figcraft OUT.figcraft

Node ids such as 224 or 13329 are existing workspace nodes; run.py checks their names before it builds.
Check exports go to $EMOJI_DRAFT_CHECKS (default: a folder in the system temp directory).
"""
import sys, os, json, base64, tempfile
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from b import B

BASE = os.path.abspath(os.environ['EMOJI_DRAFT_IN'])
OUT = os.path.abspath(os.environ['EMOJI_DRAFT_OUT'])
S = os.environ.get('EMOJI_DRAFT_CHECKS', os.path.join(tempfile.gettempdir(), 'emoji-draft-checks'))
os.makedirs(S, exist_ok=True)

PAGE_CHAT, PAGE_ADMIN, PAGE_DS, PAGE_PLAN = 1, 8798, 2, 1849
# Everything is drawn on one temporary page, last in the page list. Each section is named for the themed page it
# moves to once approved, so the move is mechanical. The themed pages themselves are not touched.
DRAFT_PAGE = 'Drafts · Emoji and reactions (#78, #79, #99)'
PAGE_NAMES = {PAGE_CHAT: 'Chat and voice', PAGE_ADMIN: 'Server administration', PAGE_DS: 'Design system',
              PAGE_PLAN: 'Interaction plan'}

# existing components
C = dict(send=99, send_empty=102, members=105, find=108, account=111, attach=191, format=194,
         navigation=197, close=200, more=203, msg_actions=210, entry_empty=1943, entry_filled=1946,
         entry_focused=1949, entry_invalid=1952, act_primary=1955, act_secondary=1958,
         set_secondary=7457, set_primary=7459,
         av_jules=174, av_mina=178, av_owen=182, av_alex=186)

AV = {'Mina': 178, 'Owen': 182, 'Jules': 174, 'Alex': 186}

# icon paths, 16 x 16 boxes
ICON = {
    'smile': 'M15 8A7 7 0 1 1 1 8A7 7 0 1 1 15 8Z M5.2 9.6Q8 12.6 10.8 9.6 M5.8 6.1h0.01 M10.2 6.1h0.01',
    'react': 'M12.5 9.5A5.5 5.5 0 1 1 1.5 9.5A5.5 5.5 0 1 1 12.5 9.5Z M4.6 10.8Q7 13 9.4 10.8 M5.1 8h0.01 M8.9 8h0.01 M13.5 0.8v5 M11 3.3h5',
    'search': 'M12 7A5 5 0 1 1 2 7A5 5 0 1 1 12 7Z M10.6 10.6L14.5 14.5',
    'clock': 'M15 8A7 7 0 1 1 1 8A7 7 0 1 1 15 8Z M8 4.2V8L10.6 9.6',
    'hash': 'M5.5 1.5L4 14.5 M11.5 1.5L10 14.5 M1.5 5.5H14.5 M1 10.5H14',
    'more': 'M2 8h0.01 M8 8h0.01 M14 8h0.01',
    'reply': 'M6 3L1.5 7.2L6 11.4 M1.8 7.2H9.5Q14.5 7.2 14.5 12.5',
    'close': 'M1 1L9 9 M9 1L1 9',
    'check': 'M1 5L5 9L13 1',
    'image': 'M1.5 2.5H14.5V13.5H1.5Z M1.5 11L5.5 7L9 10.5L11 8.5L14.5 12 M10.5 5.5h0.01',
    'back': 'M5 1L1 5L5 9',
    'trash': 'M2 4H14 M6 4V2.2H10V4 M3.5 4L4.4 14H11.6L12.5 4',
    'copy': 'M5.5 5.5H14.5V14.5H5.5Z M10.5 5.5V1.5H1.5V10.5H5.5',
    'alert': 'M15 8A7 7 0 1 1 1 8A7 7 0 1 1 15 8Z M8 4.3V8.8 M8 11.6h0.01',
}

# sample custom emoji art (64 px masters). lgtm is 64 x 32 (non-square)
ART = {
 'tapeloop': ('<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64">'
   '<rect x="3" y="11" width="58" height="42" rx="7" fill="#FF766D"/>'
   '<rect x="11" y="17" width="42" height="12" rx="3" fill="#F2F5F6"/>'
   '<rect x="16" y="31" width="32" height="14" rx="7" fill="#17191E"/>'
   '<circle cx="23" cy="38" r="4" fill="#F2F5F6"/><circle cx="41" cy="38" r="4" fill="#F2F5F6"/>'
   '<rect x="20" y="47" width="24" height="6" rx="1" fill="#C9564F"/></svg>'),
 'nightshift': ('<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64">'
   '<rect x="2" y="2" width="60" height="60" rx="14" fill="#202A34"/>'
   '<circle cx="29" cy="34" r="17" fill="#DDC89C"/><circle cx="38" cy="27" r="15" fill="#202A34"/>'
   '<circle cx="46" cy="44" r="2.5" fill="#86DAC3"/><circle cx="50" cy="16" r="2" fill="#86DAC3"/>'
   '<circle cx="16" cy="14" r="1.8" fill="#86DAC3"/></svg>'),
 'mic_drop': ('<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64">'
   '<g transform="rotate(-28 32 32)"><rect x="22" y="4" width="20" height="30" rx="10" fill="#B7C2CA"/>'
   '<rect x="22" y="15" width="20" height="3" fill="#6E7E8B"/><rect x="22" y="22" width="20" height="3" fill="#6E7E8B"/>'
   '<rect x="28" y="34" width="8" height="24" rx="3" fill="#34414E"/></g>'
   '<path d="M50 40 L60 36 M48 50 L60 52 M44 58 L52 62" stroke="#FF766D" stroke-width="4" stroke-linecap="round"/></svg>'),
 'vinyl_spin': ('<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64">'
   '<circle cx="32" cy="32" r="29" fill="#3A4450"/>'
   '<circle cx="32" cy="32" r="23" fill="none" stroke="#5B6773" stroke-width="1.5"/>'
   '<circle cx="32" cy="32" r="17" fill="none" stroke="#5B6773" stroke-width="1.5"/>'
   '<circle cx="32" cy="32" r="10" fill="#FF766D"/><circle cx="32" cy="32" r="2.5" fill="#F2F5F6"/>'
   '<path d="M13 18 A23 23 0 0 1 24 10" stroke="#86DAC3" stroke-width="3" fill="none" stroke-linecap="round"/></svg>'),
 'green_room': ('<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64">'
   '<rect x="2" y="2" width="60" height="60" rx="14" fill="#86DAC3"/>'
   '<path d="M14 26 H22 L32 17 V47 L22 38 H14 Z" fill="#11161C"/>'
   '<path d="M39 25 Q44 32 39 39 M44 20 Q52 32 44 44" stroke="#11161C" stroke-width="3.5" fill="none" stroke-linecap="round"/></svg>'),
 'soundcheck': ('<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64">'
   '<rect x="2" y="2" width="60" height="60" rx="14" fill="#C6BBDC"/>'
   '<rect x="13" y="27" width="5" height="10" rx="2.5" fill="#17191E"/><rect x="22" y="18" width="5" height="28" rx="2.5" fill="#17191E"/>'
   '<rect x="31" y="12" width="5" height="40" rx="2.5" fill="#17191E"/><rect x="40" y="21" width="5" height="22" rx="2.5" fill="#17191E"/>'
   '<rect x="49" y="28" width="5" height="8" rx="2.5" fill="#17191E"/></svg>'),
 'lgtm': ('<svg xmlns="http://www.w3.org/2000/svg" width="64" height="32">'
   '<rect x="0" y="0" width="64" height="32" rx="7" fill="#86DAC3"/>'
   '<path d="M8 9 V23 H15 M28 12 Q26 9 23 9 Q18 9 18 16 Q18 23 23 23 Q28 23 28 17 H23 M31 9 H40 M35.5 9 V23 M43 23 V9 L49 18 L55 9 V23" '
   'stroke="#11161C" stroke-width="3" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>'),
}
ART_SIZE = {'lgtm': (64, 32)}
CUSTOM_ORDER = ['tapeloop', 'nightshift', 'mic_drop', 'vinyl_spin', 'lgtm', 'green_room', 'soundcheck']
ADDED_BY = {'tapeloop': 'Mina', 'nightshift': 'Owen', 'mic_drop': 'Alex', 'vinyl_spin': 'Jules',
            'lgtm': 'Alex', 'green_room': 'Mina', 'soundcheck': 'Owen'}
ADDED_ON = {'tapeloop': '2 Dec', 'nightshift': '28 Nov', 'mic_drop': '3 Dec', 'vinyl_spin': '4 Dec',
            'lgtm': '4 Dec', 'green_room': '29 Nov', 'soundcheck': '1 Dec'}
ANIMATED = {'vinyl_spin'}


class D(B):
    """Design helpers on top of the raw builder."""
    def __init__(self):
        super().__init__(sorted({S, os.path.dirname(BASE), os.path.dirname(OUT)}), BASE)
        self.art = {}
        self.wrap = {}   # (size, name) -> component id
        self.comp = {}

    def icon(self, parent, key, x, y, color='Secondary', size=16, name=None):
        v = self.vec(parent, name or key, ICON[key], x, y, stroke=color)
        if size != 16:
            self.rc('transform.scale', {'ids': [v], 'factor': size / 16})
        return v

    def glyph(self, parent, ch, x, y, size=24, w=None, name=None, color='Ink'):
        """Unicode emoji drawn with the system emoji font."""
        p = {'text': ch, 'x': x, 'y': y, 'parent': parent, 'props': {'fill': self.paint(color)}, 'select': False,
             'name': name or ch}
        if w:
            p['width'] = w
            p['props']['textAlign'] = 'center'
        tid = self.rc('text.create', p)['id']
        self.rc('style.apply', {'ids': [tid], 'style': 'S:4'})
        self.set(tid, fontSize=size, lineHeight=round(size * 1.25))
        return tid

    def custom(self, parent, name, size, x, y, label=None):
        return self.inst(self.wrap[(size, name)], parent, x, y, name=label or f':{name}:')

    def focus_ring(self, parent, x, y, w, h, r=8, name='Keyboard focus'):
        return self.rect(parent, name, x - 4, y - 4, w + 8, h + 8, stroke='Focus', r=r + 3, sw=2)

    def button(self, parent, label, x, y, w=None, kind='secondary', h=36, name=None):
        fills = {'secondary': ('Raised', 'Edge', 'Ink'), 'primary': ('Coral', None, 'On coral'),
                 'danger': ('Rose tint', None, 'Alert'), 'quiet': (None, None, 'Secondary'),
                 'disabled': ('Raised', None, 'Muted'), 'panel': ('Panel', 'Edge', 'Secondary')}[kind]
        if w is None:
            w = max(84, int(len(label) * 7.6) + 32)
        f = self.frame(parent, name or label, x, y, w, h, fill=fills[0], stroke=fills[1], r=8)
        self.text(f, label, 0, (h - 20) / 2, 'Control', fills[2], w=w, align='center', measure=False)
        return f

    def tooltip(self, parent, x, y, lines, w=None, name='Tooltip', link=None):
        """lines: list of (text, style, color). link: a substring of a line drawn in Mint as a link."""
        if w is None:
            w = max(len(t) for t, _, _ in lines) * 6.6 + 24
        f = self.frame(parent, name, x, y, w, 40, fill='Raised', stroke='Edge', r=8)
        yy = 9
        for t, st, col in lines:
            tid, _, th = self.text(f, t, 12, yy, st, col, w=w - 24)
            if link and link in t:
                self.link_range(tid, t, link)
            yy += th + 2
        self.set(f, height=yy + 7)
        return f

    def link_range(self, tid, text, part):
        a = len(text[:text.index(part)].encode('utf-16-le')) // 2
        n = len(part.encode('utf-16-le')) // 2
        self.rc('selection.setPaint', {'targets': [{'id': tid, 'fills': True, 'index': 0, 'range': [a, a + n]}],
                                       'paint': '#86DAC3'})

    def checkbox(self, parent, x, y, checked, label=None, name=None):
        if checked:
            b = self.rect(parent, name or 'Checkbox · checked', x, y, 16, 16, fill='Mint', r=3)
            self.icon(parent, 'check', x + 2, y + 4, color='Canvas', size=12, name='check')
        else:
            b = self.rect(parent, name or 'Checkbox', x, y, 16, 16, fill='Canvas', stroke='Edge', r=3)
        if label:
            self.text(parent, label, x + 26, y - 2, 'Control', 'Ink', measure=False)
        return b

    def field(self, parent, x, y, w, value, state='filled', prefix=None, suffix=None, name='Field', h=42):
        stroke = {'filled': 'Edge', 'focused': 'Focus', 'invalid': 'Alert', 'empty': 'Edge'}[state]
        f = self.frame(parent, name, x, y, w, h, fill='Canvas', stroke=stroke, r=8)
        xx = 12
        ty = (h - 20) / 2
        if prefix:
            _, pw, _ = self.text(f, prefix, xx, ty, 'Control', 'Muted')
            xx += pw + 2
        col = 'Muted' if state == 'empty' else 'Ink'
        _, vw, _ = self.text(f, value, xx, ty, 'Control', col)
        if suffix:
            self.text(f, suffix, xx + vw + 2, ty, 'Control', 'Muted', measure=False)
        return f

    def make_draft_page(self):
        """Add the drafts page last in the page list. A new page already has the themed pages' background."""
        listed = lambda: (lambda r: r['pages'] if isinstance(r, dict) else r)(self.rc('page.list', {}))
        before = {p['id'] for p in listed()}
        self.rc('page.add', {'name': DRAFT_PAGE})
        pages = listed()
        self.draft = [p['id'] for p in pages if p['id'] not in before][0]
        self.rc('page.move', {'id': self.draft, 'index': len(pages) - 1})
        return self.draft

    def page(self, pid):
        """Themed pages are only read from; drawing on them goes to the drafts page."""
        super().page(self.draft if pid in PAGE_NAMES and getattr(self, 'draft', None) else pid)

    def section(self, page, name, x, y, w, h):
        self.page(page)
        return self.rc('node.create', {'type': 'section', 'x': x, 'y': y, 'width': w, 'height': h,
                                       'name': f'→ {PAGE_NAMES[page]} · {name}', 'select': False})['id']

    def review_label(self, parent, x, y, text='Draft · pending maintainer review. See docs/design/emoji-and-reactions-draft.md'):
        f = self.frame(parent, 'Pending review', x, y, 10, 10, fill='Panel', stroke='Coral', r=8)
        self.text(f, text, 16, 10, 'Control', 'Ink', measure=False)
        self.set(f, layout='horizontal', padding=[10, 16, 10, 16], sizingH='hug', sizingV='hug')
        return f

    def note(self, parent, x, y, w, title, body, name=None):
        """Annotation card beside a frame (Panel, Detail text)."""
        f = self.frame(parent, name or ('Note · ' + title), x, y, w, 10, fill='Panel', stroke='Edge', r=12)
        _, _, th = self.text(f, title, 20, 18, 'Control', 'Ink', w=w - 40)
        _, _, bh = self.text(f, body, 20, 18 + th + 6, 'Detail', 'Secondary', w=w - 40)
        self.set(f, height=18 + th + 6 + bh + 18)
        return f

    def strip_interactions(self, root):
        """Remove prototype links copied from the source frames."""
        def walk(nid):
            n = self.rc('node.get', {'id': nid, 'fields': ['interactions', 'children', 'type']})
            if n.get('interactions'):
                try:
                    self.set(nid, interactions=[])
                except RuntimeError:
                    pass
            if n.get('type') == 'INSTANCE':
                return
            for c in n.get('children', []) or []:
                walk(c['id'])
        walk(root)

    def children(self, nid):
        return self.rc('node.get', {'id': nid, 'fields': ['children']}).get('children', []) or []


def page_extent(d, page):
    """Bounding box of the top-level layers on the page that drawing for `page` goes to (the drafts page)."""
    d.page(page)
    pid = d.draft if page in PAGE_NAMES and getattr(d, 'draft', None) else page
    xs = []
    for k in d.children(pid):
        g = d.get(k['id'], ['x', 'y', 'width', 'height'])
        xs.append((g['x'], g['y'], g['x'] + g['width'], g['y'] + g['height']))
    return (min(a for a, _, _, _ in xs), min(b for _, b, _, _ in xs),
            max(c for _, _, c, _ in xs), max(e for _, _, _, e in xs)) if xs else (0, 0, 0, 0)


def fit(d, sec, pad=40):
    n = d.f.tool('get_node', {'id': sec, 'depth': 1})
    kids = n.get('children') or []
    mx = max(c['x'] + c['width'] for c in kids)
    my = max(c['y'] + c['height'] for c in kids)
    d.set(sec, width=mx + pad, height=my + pad)
