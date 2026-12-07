"""Chat shells, messages, reaction rows, the picker and the : suggestions."""
from common import *

DESK_SRC, COMPACT_SRC = 224, 1061
DESK_KEEP = {225, 236, 269, 319}
COMPACT_KEEP = {1062, 1100}

COLS = 8


def desktop_shell(d, parent, x, y, name, channel='general', composer_text=None, emoji_open=False):
    f, m = d.dup(DESK_SRC, parent, x, y, name=name)
    m = {int(k): v for k, v in m.items()}
    for c in d.children(f):
        orig = [k for k, v in m.items() if v == c['id']]
        if not orig or orig[0] not in DESK_KEEP:
            d.delete(c['id'])
    d.strip_interactions(f)
    comp = m[319]
    if composer_text:
        d.rc('instance.swap', {'ids': [m[326]], 'component': C['send']})
        d.set(m[326], name='Send')
    _tool_row(d, comp, m[324], m[325], 800, composer_text, emoji_open, channel)
    if channel != 'general':
        d.rc('text.set', {'id': m[271], 'characters': channel})
        # move channel selection: keep as drawn (general highlighted) unless announcements
    d.shell = dict(kind='desktop', frame=f, map=m, composer=comp, msg_x=364, msg_w=1016, text_w=959,
                   composer_y=806, emoji_x=364 + 88, body_top=100)
    return f


def compact_shell(d, parent, x, y, name, channel='general', composer_text=None, emoji_open=False):
    f, m = d.dup(COMPACT_SRC, parent, x, y, name=name)
    m = {int(k): v for k, v in m.items()}
    for c in d.children(f):
        orig = [k for k, v in m.items() if v == c['id']]
        if not orig or orig[0] not in COMPACT_KEEP:
            d.delete(c['id'])
    d.strip_interactions(f)
    comp = m[1102]
    # idle composer: placeholder + Send empty
    if not composer_text:
        d.delete(m[1109])
        d.inst(C['send_empty'], comp, 627, 12, name='Send empty')
    _tool_row(d, comp, m[1107], m[1108], 470, composer_text, emoji_open, channel)
    if channel != 'general':
        d.rc('text.set', {'id': m[1066], 'characters': '# ' + channel})
    d.shell = dict(kind='compact', frame=f, map=m, composer=comp, msg_x=24, msg_w=712, text_w=655,
                   composer_y=516, emoji_x=18 + 88, body_top=86)
    return f


def _tool_row(d, comp, divider, textnode, tw, composer_text, emoji_open, channel):
    e = d.inst(d.comp['Emoji'], comp, 88, 12, name='Emoji')
    if emoji_open:
        d.set(e, fill={'$var': 'Hover'})
    d.set(divider, x=134)
    d.set(textnode, x=150, width=tw)
    if composer_text:
        d.rc('text.set', {'id': textnode, 'characters': composer_text})
        d.set(textnode, fill={'$var': 'Ink'})
    else:
        d.rc('text.set', {'id': textnode, 'characters': f'Message #{channel}'})
        d.set(textnode, fill={'$var': 'Muted'})


def date_divider(d, parent, y, label):
    sh = d.shell
    x0, w = sh['msg_x'], sh['msg_w']
    d.rect(parent, 'Divider', x0, y + 9, 28, 1, fill='Edge')
    _, tw, _ = d.text(parent, label, x0 + 39, y, 'Caption', 'Muted')
    d.rect(parent, 'Divider', x0 + 139, y + 9, w - 139, 1, fill='Edge')
    return y + 36


def inline(d, parent, x, y, parts, maxw):
    """Lay out text and inline custom emoji on one or more lines. Returns (height, positions of emoji)."""
    cx, cy = x, y
    spots = {}
    for p in parts:
        if isinstance(p, tuple) and p[0] == 'c':
            if cx + 22 > x + maxw:
                cx, cy = x, cy + 24
            d.custom(parent, p[1], 22, cx + 1, cy + 1)
            spots[p[1]] = (cx + 1, cy + 1)
            cx += 24
        elif isinstance(p, tuple) and p[0] == 'code':
            fr = d.frame(parent, 'Code span', cx, cy + 1, 10, 22, fill='Raised', r=4)
            t, tw, _ = d.text(fr, p[1], 5, 1, 'Detail', 'Ink', extra={'fontFamily': 'Menlo'})
            d.set(fr, width=tw + 10)
            cx += tw + 14
        else:
            t, tw, th = d.text(parent, p, cx, cy, 'Body', 'Ink')
            if cx + tw > x + maxw:
                d.set(t, x=x, y=cy + 24)
                cx, cy = x, cy + 24
            cx += tw + (5 if p.endswith(' ') else 0)
    return cy - y + 24, spots


def counter(d, parent, x, y, kind, val, count, yours=False, state=None, name=None):
    """kind: g (unicode), c (custom), t (removed custom emoji as text)."""
    key = {'g': 'Reaction / emoji', 'c': 'Reaction / custom emoji', 't': 'Reaction / removed custom emoji'}[kind]
    if yours and kind != 't':
        key += ' · yours'
    i = d.inst(d.comp[key], parent, x, y, name=name or f'Reaction {val} {count}')
    ch = d.children(i)
    if kind == 'g':
        d.rc('text.set', {'id': ch[0]['id'], 'characters': val})
    elif kind == 'c':
        if val != 'tapeloop':
            d.rc('instance.swap', {'ids': [ch[0]['id']], 'component': d.wrap[(18, val)]})
    else:
        d.rc('text.set', {'id': ch[0]['id'], 'characters': val})
    d.rc('text.set', {'id': ch[1]['id'], 'characters': str(count)})
    if state == 'hover':
        d.set(i, fill={'$var': 'Hover'})
    g = d.get(i, ['width', 'height'])
    return i, g['width']


def reaction_row(d, parent, x, y, maxw, items, add_chip=False, focus=None, hover=None):
    """items: list of (kind, val, count, yours). Returns (height, {index: (id, x, y, w)})."""
    cx, cy = x, y
    pos = {}
    for idx, (kind, val, count, yours) in enumerate(items):
        st = 'hover' if hover == idx else None
        i, w = counter(d, parent, cx, cy, kind, val, count, yours, state=st)
        if cx + w > x + maxw:
            cx, cy = x, cy + 34
            d.set(i, x=cx, y=cy)
        pos[idx] = (i, cx, cy, w)
        if focus == idx:
            d.focus_ring(parent, cx, cy, w, 28)
        cx += w + 6
    if add_chip:
        if cx + 36 > x + maxw:
            cx, cy = x, cy + 34
        a = d.inst(d.comp['Reaction / add'], parent, cx, cy, name='Add reaction')
        pos['add'] = (a, cx, cy, 36)
    return cy - y + 28, pos


def message(d, parent, y, author, time, parts, reactions=None, hover=False, add_chip=False, focus=None,
            hover_counter=None, toolbar='react', name=None, text_color='Ink'):
    """Draw a message in the current shell at y (frame coordinates). Returns dict with bottom and positions."""
    sh = d.shell
    x0, w, tw = sh['msg_x'], sh['msg_w'], sh['text_w']
    mf = d.frame(parent, name or f'Message from {author}', x0, y, w, 100, clip=False)
    if author in AV:
        d.inst(AV[author], mf, 0, 3, name=f'Avatar / {author}')
    _, nw, _ = d.text(mf, author, 50, 0, 'Control', 'Secondary')
    d.text(mf, time, 50 + nw + 9, 0, 'Caption', 'Muted', measure=False)
    if isinstance(parts, str):
        _, _, bh = d.text(mf, parts, 50, 25, 'Body', text_color, w=tw)
        spots = {}
    else:
        bh, spots = inline(d, mf, 50, 25, parts, tw)
    h = 25 + bh
    pos = {}
    if reactions:
        rh, pos = reaction_row(d, mf, 50, h + 8, tw, reactions, add_chip=add_chip, focus=focus, hover=hover_counter)
        h += 8 + rh
    tb = None
    if hover:
        if toolbar == 'react':
            tb = d.inst(d.comp['Message actions · add reaction'], mf, w - 155, -4, name='Message actions · add reaction')
        else:
            tb = d.inst(C['msg_actions'], mf, w - 119, -4, name='Message actions')
    d.set(mf, height=h)
    return dict(frame=mf, bottom=y + h, pos=pos, spots=spots, toolbar=tb, x=x0, y=y)


# ---------------------------------------------------------------------------------------------
# emoji picker

RECENT = ['👍', '🎉', ('c', 'tapeloop'), '😂', '🔥', '👀', '🙏', '💯']
CUSTOM = [('c', n) for n in CUSTOM_ORDER]
SMILEYS = '😀 😃 😄 😁 😆 😅 🤣 😂 🙂 🙃 😉 😊 😇 🥰 😍 🤩 😘 😗 😚 😙 😋 😛 😜 🤪'.split()
PEOPLE_TONED = ['👋🏽', '🤚🏽', '🖖🏽', '👌🏽', '🤌🏽', '🤞🏽', '🤟🏽', '🤘🏽', '👍🏽', '👎🏽', '👏🏽', '🙌🏽', '🙏🏽', '💪🏽', '🤙🏽', '👊🏽']
TABS = [('server', 'Night Shift'), ('recent', 'Recently used'), ('😀', 'Smileys and people'),
        ('🐻', 'Animals and nature'), ('🍔', 'Food and drink'), ('⚽', 'Activities'),
        ('🚗', 'Travel and places'), ('💡', 'Objects'), ('🔣', 'Symbols'), ('🏁', 'Flags')]
TONES = [('👋', 'No skin tone'), ('👋🏻', 'Light'), ('👋🏼', 'Medium-light'), ('👋🏽', 'Medium'),
         ('👋🏾', 'Medium-dark'), ('👋🏿', 'Dark')]


def cell(d, parent, x, y, item, active=False, hover=False):
    if isinstance(item, tuple) and item[0] == 'c':
        key = 'Emoji cell / custom' + (' · active' if active else '')
        i = d.inst(d.comp[key], parent, x, y, name=f':{item[1]}:')
        if item[1] != 'tapeloop':
            ch = d.children(i)
            d.rc('instance.swap', {'ids': [ch[0]['id']], 'component': d.wrap[(28, item[1])]})
    elif isinstance(item, tuple) and item[0] == 'loading':
        i = d.inst(d.comp['Emoji cell / loading'], parent, x, y, name=f':{item[1]}: · loading')
    elif isinstance(item, tuple) and item[0] == 'failed':
        i = d.inst(d.comp['Emoji cell / failed'], parent, x, y, name=f':{item[1]}: · image failed')
    else:
        key = 'Emoji cell / emoji' + (' · active' if active else (' · hover' if hover else ''))
        i = d.inst(d.comp[key], parent, x, y, name=item)
        ch = d.children(i)
        d.rc('text.set', {'id': ch[0]['id'], 'characters': item})
    if (hover or active) and isinstance(item, tuple) and item[0] != 'c':
        d.set(i, fill={'$var': 'Hover'})
    if active and isinstance(item, tuple) and item[0] != 'c':
        d.set(i, stroke={'$var': 'Focus'}, strokeWeight=2, strokeAlign='inside')
    return i


def picker(d, parent, x, y, name, query=None, focus='search', sections=None, active=None, hover=None,
           tab='server', footer=None, height=420, tabs_without_server=False, empty=None, tone='👋🏽',
           tone_open=False, title=None, add_emoji=True, add_focus=False):
    W = 352
    p = d.frame(parent, name, x, y, W, height, fill='Panel', stroke='Edge', r=12, clip=False)
    d.set(p, effects=[{'type': 'dropShadow', 'color': '#00000066', 'offset': [0, 8], 'radius': 24, 'spread': 0}])
    top = 12
    if title:
        d.text(p, title, 16, 14, 'Control', 'Ink', measure=False)
        top = 44
    # search field
    fs = 'Focus' if focus == 'search' else 'Edge'
    sf = d.frame(p, 'Search emoji', 12, top, 284, 36, fill='Canvas', stroke=fs, r=8)
    d.icon(sf, 'search', 11, 10, color='Muted', size=16)
    if query:
        _, qw, _ = d.text(sf, query, 36, 8, 'Control', 'Ink')
        if focus == 'search':
            d.rect(sf, 'Caret', 36 + qw + 1, 9, 1.5, 18, fill='Ink')
        d.icon(sf, 'close', 262, 13, color='Muted', size=10, name='Clear search')
    else:
        d.text(sf, 'Search emoji', 36, 8, 'Control', 'Muted', measure=False)
        if focus == 'search':
            d.rect(sf, 'Caret', 34, 9, 1.5, 18, fill='Ink')
    tb = d.frame(p, 'Default skin tone', 304, top, 36, 36, fill='Raised', stroke='Focus' if tone_open else 'Edge', r=8,
                 sw=2 if tone_open else 1)
    d.glyph(tb, tone, 0, 7, size=18, w=36)
    # tabs
    tabs = [t for t in TABS if not (tabs_without_server and t[0] == 'server')]
    ty = top + 44
    step = (W - 24) / len(tabs)
    for i, (key, label) in enumerate(tabs):
        tx = 12 + i * step + (step - 32) / 2
        tf = d.frame(p, label, tx, ty, 32, 32, fill='Hover' if key == tab else None, r=8)
        if key == 'recent':
            d.icon(tf, 'clock', 8, 8, color='Ink' if key == tab else 'Muted')
        elif key == 'server':
            sq = d.frame(tf, 'Night Shift', 6, 6, 20, 20, fill='Coral', r=6)
            d.text(sq, 'N', 0, 1, 'Caption', 'On coral', w=20, align='center', measure=False)
        else:
            g = d.glyph(tf, key, 0, 6, size=16, w=32)
            if key != tab:
                d.set(g, opacity=0.7)
        if key == tab:
            d.rect(tf, 'Current category', 8, 30, 16, 2, fill='Mint', r=1)
    dv = ty + 40
    d.rect(p, 'Divider', 0, dv, W, 1, fill='Edge')
    fh = 56 if footer is not False else 0
    lh = height - dv - 1 - fh
    lst = d.frame(p, 'Emoji list', 0, dv + 1, W, lh, clip=True)
    yy = 8
    for si, sec in enumerate(sections or []):
        heading, items = sec[0], sec[1]
        if heading:
            d.text(lst, heading.upper(), 16, yy, 'Caption', 'Muted', measure=False)
            yy += 26
        if not items and empty:
            _, _, eh = d.text(lst, empty[0], 16, yy, 'Detail', 'Secondary', w=W - 32)
            yy += eh + 6
            if empty[1]:
                lt, _, _ = d.text(lst, empty[1], 16, yy, 'Detail', 'Mint', extra={'textDecoration': 'underline'})
                yy += 28
            yy += 8
            continue
        for k, it in enumerate(items):
            r, c = divmod(k, COLS)
            is_active = active == (si, k)
            is_hover = hover == (si, k)
            cell(d, lst, 16 + c * 40, yy + r * 40, it, active=is_active, hover=is_hover)
        rows = (len(items) + COLS - 1) // COLS
        yy += rows * 40 + 10
    if footer is not False:
        fy = height - fh
        d.rect(p, 'Divider', 0, fy, W, 1, fill='Edge')
        ff = d.frame(p, 'Preview', 0, fy + 1, W, fh - 1, clip=True)
        rw = 0
        if add_emoji and not tabs_without_server:
            bx = W - 16 - 96
            d.button(ff, 'Add emoji', bx, (fh - 1 - 32) / 2, w=96, h=32, kind='secondary', name='Add emoji')
            if add_focus:
                d.focus_ring(ff, bx, (fh - 1 - 32) / 2, 96, 32)
            rw = 108
        if footer:
            item, line1, line2 = footer
            tx = 16
            if item is None:
                pass
            elif isinstance(item, tuple) and item[0] == 'c':
                d.custom(ff, item[1], 32, 16, 11)
                tx = 60
            elif isinstance(item, tuple) and item[0] == 'failed':
                fr = d.frame(ff, 'Image failed', 16, 11, 32, 32, fill='Raised', stroke='Edge', r=6)
                d.icon(fr, 'image', 8, 8, color='Muted')
                tx = 60
            else:
                d.glyph(ff, item, 16, 9, size=28)
                tx = 60
            tw = W - tx - 16 - rw
            if line2:
                t1, _, h1 = d.text(ff, line1, tx, 0, 'Control', 'Ink', w=tw)
                t2, _, h2 = d.text(ff, line2, tx, 0, 'Caption', 'Secondary', w=tw)
                top = max(2, (fh - 1 - h1 - h2) / 2)
                d.set(t1, y=top)
                d.set(t2, y=top + h1)
            else:
                t1, _, h1 = d.text(ff, line1, tx, 0, 'Detail', 'Secondary', w=tw)
                d.set(t1, y=max(2, (fh - 1 - h1) / 2))
    return p


def tone_menu(d, parent, x, y, selected=3, name='Default skin tone menu'):
    m = d.frame(parent, name, x, y, 212, 12 + 18 + 10 + 6 * 36 + 8, fill='Panel', stroke='Edge', r=12)
    d.set(m, effects=[{'type': 'dropShadow', 'color': '#00000066', 'offset': [0, 8], 'radius': 24, 'spread': 0}])
    d.text(m, 'DEFAULT SKIN TONE', 16, 12, 'Caption', 'Muted', measure=False)
    for i, (g, label) in enumerate(TONES):
        ry = 40 + i * 36
        row = d.frame(m, label, 8, ry, 196, 36, fill='Hover' if i == selected else None, r=8)
        d.glyph(row, g, 10, 7, size=18)
        d.text(row, label, 42, 8, 'Control', 'Ink' if i == selected else 'Secondary', measure=False)
        if i == selected:
            d.icon(row, 'check', 168, 13, color='Mint', size=14)
            d.focus_ring(m, 8, ry, 196, 36)
    return m


def tone_popover(d, parent, x, y, base='👍', selected=3, name='Skin tone for one emoji'):
    mods = ['', '🏻', '🏼', '🏽', '🏾', '🏿']
    m = d.frame(parent, name, x, y, 8 + 6 * 40 + 8, 56, fill='Panel', stroke='Edge', r=12)
    d.set(m, effects=[{'type': 'dropShadow', 'color': '#00000066', 'offset': [0, 8], 'radius': 24, 'spread': 0}])
    for i, mod in enumerate(mods):
        cell(d, m, 8 + i * 40, 8, base + mod, active=(i == selected))
    return m


# ---------------------------------------------------------------------------------------------
# : suggestions

def suggestions(d, parent, x, y, w, rows, active=0, query=':ta', name=': suggestions'):
    h = 6 + len(rows) * 36 + 6 + 26
    f = d.frame(parent, name, x, y, w, h, fill='Panel', stroke='Edge', r=8)
    d.set(f, effects=[{'type': 'dropShadow', 'color': '#00000066', 'offset': [0, 8], 'radius': 24, 'spread': 0}])
    d.text(f, f'EMOJI MATCHING {query.upper()}', 14, 8, 'Caption', 'Muted', measure=False)
    for i, (item, label, source) in enumerate(rows):
        ry = 32 + i * 36
        row = d.frame(f, label, 6, ry, w - 12, 36, fill='Hover' if i == active else None, r=6)
        if isinstance(item, tuple):
            d.custom(row, item[1], 22, 10, 7)
        else:
            d.glyph(row, item, 9, 6, size=19)
        d.text(row, label, 44, 8, 'Control', 'Ink', measure=False)
        if source:
            t, tw, _ = d.text(row, source, 0, 9, 'Caption', 'Muted')
            d.set(t, x=w - 12 - 12 - tw)
    return f


def picker_menu(d, parent, x, y, emoji, remove=False, name='Emoji menu'):
    """Right-click menu on a custom emoji: Copy always, Remove (Alert) only on your own with Create emoji.
    Opened from the keyboard, focus is on the first item."""
    items = [('copy', f'Copy :{emoji}:', 'Ink')] + ([('trash', f'Remove :{emoji}:', 'Alert')] if remove else [])
    m = d.frame(parent, name, x, y, 220, 16 + 36 * len(items) + 4 * (len(items) - 1), fill='Panel', stroke='Edge', r=12)
    d.set(m, effects=[{'type': 'dropShadow', 'color': '#00000066', 'offset': [0, 8], 'radius': 24, 'spread': 0}])
    for i, (icon, label, color) in enumerate(items):
        row = d.frame(m, label, 8, 8 + i * 40, 204, 36, fill='Hover' if i == 0 else None, r=8)
        d.icon(row, icon, 10, 10, color=color)
        d.text(row, label, 38, 8, 'Control', color, measure=False)
    d.focus_ring(m, 8, 8, 204, 36)
    return m


def toast(d, parent, x, y, text, name='Toast'):
    i = d.inst(d.comp['Toast'], parent, x, y, name=name)
    ch = d.children(i)
    d.rc('text.set', {'id': ch[1]['id'], 'characters': text})
    return i


def corner_toast(d, f, W, text, name='Toast · reaction not added'):
    """Toast in the window's bottom-right corner: 24 px from the right edge, 16 px above the composer."""
    t = toast(d, f, W - 24 - 440, 0, text, name=name)
    th = d.get(t, ['height'])['height']
    d.set(t, y=d.shell['composer_y'] - 16 - th)
    return t


def scrim(d, f, w, h):
    return d.rect(f, 'Scrim', 0, 0, w, h, fill='#000000', extra={'opacity': 0.55})
