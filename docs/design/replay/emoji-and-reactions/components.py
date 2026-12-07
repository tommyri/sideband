from common import *

SIZES = [18, 22, 28, 32, 48]
SIZE_USE = {18: 'Reaction counter', 22: 'Inline in a message', 28: 'Picker and : suggestions',
            32: 'Settings list and tooltip', 48: 'Add emoji preview'}


def build_components(d: D):
    d.page(PAGE_DS)
    BX, BY = 4820, 0   # after Settings controls, 130 px apart like the other boards
    board = d.frame(None, 'Emoji and reactions · components', BX, BY, 1200, 1500, fill='Canvas', clip=False)
    d.board = board
    for i, (x, y, h) in enumerate([(40, 44.5, 9), (45, 40, 18), (50, 37, 24), (55, 42.5, 13)]):
        d.rect(board, 'Signal', x, y, 3, h, fill='Mint', r=1.5)
    d.text(board, 'Sideband', 70, 36, 'Control', 'Ink', measure=False)
    d.text(board, 'DESIGN SYSTEM', 173, 36, 'Caption', 'Muted', measure=False)
    d.text(board, 'Emoji and reactions', 40, 86, 'Display', 'Ink', measure=False)
    d.text(board, 'Masters for custom emoji (#78), the emoji picker (#99) and reactions (#79), built from the Sideband colours, radii and text styles.',
           40, 144, 'Detail', 'Secondary', w=1100, measure=False)
    d.text(board, 'Approved 2026-12-07 as drawn. Decisions, copy and what is not drawn: docs/design/emoji-and-reactions.md',
           40, 188, 'Detail', 'Secondary', w=1100, measure=False)
    d.rect(board, 'Divider', 40, 236, 1120, 1, fill='Edge')

    # ---- custom emoji samples --------------------------------------------------
    y = 264
    d.text(board, 'Custom emoji samples', 40, y, 'Heading', 'Ink', measure=False)
    _, _, dh = d.text(board, 'Sample server images for the walkthroughs, drawn as vectors. A non-square image (:lgtm:, 2:1) '
                  'sits centred in its square box without stretching. :vinyl_spin: stands for an animated GIF.',
           40, y + 34, 'Detail', 'Secondary', w=1100)
    y += 34 + dh + 26
    for i, name in enumerate(CUSTOM_ORDER):
        x = 40 + i * 150
        r = d.rc('file.import', {'data': base64.b64encode(ART[name].encode()).decode(), 'name': name + '.svg',
                                 'x': BX + x, 'y': BY + y})
        aid = r['id']
        d.rc('node.reparent', {'ids': [aid], 'parent': board})
        d.set(aid, x=x, y=y)
        d.rc('component.create', {'ids': [aid]})
        d.set(aid, name=f'Custom emoji / {name}')
        d.art[name] = aid
        d.text(board, f':{name}:', x, y + 74, 'Caption', 'Secondary', measure=False)
    y += 110
    # wrappers: square boxes per size
    for row, s in enumerate(SIZES):
        ry = y + row * 64
        d.text(board, f'{s} px · {SIZE_USE[s]}', 40, ry + (s - 18) / 2, 'Caption', 'Muted', measure=False)
        for i, name in enumerate(CUSTOM_ORDER):
            x = 280 + i * 120
            w = d.frame(board, f'Custom emoji {s} / {name}', x, ry, s, s, clip=True)
            inst = d.inst(d.art[name], w, 0, 0, name=f':{name}:')
            aw, ah = ART_SIZE.get(name, (64, 64))
            d.rc('transform.scale', {'ids': [inst], 'factor': s / aw})
            d.set(inst, x=0, y=(s - ah * s / aw) / 2)
            d.rc('component.create', {'ids': [w]})
            d.wrap[(s, name)] = w
    y += len(SIZES) * 64 + 20
    d.rect(board, 'Divider', 40, y, 1120, 1, fill='Edge')

    # ---- emoji cell -----------------------------------------------------------------
    y += 28
    d.text(board, 'Emoji cell', 40, y, 'Heading', 'Ink', measure=False)
    _, _, dh = d.text(board, '40 × 40 grid cell in the picker. Standard emoji use the system emoji font at 24 px; custom emoji '
                  'use the 28 px box. The active cell is the keyboard position in the grid (aria-activedescendant).',
           40, y + 34, 'Detail', 'Secondary', w=1100)
    y += 34 + dh + 30
    cells = [('Emoji cell / emoji', 'Default', None, None, '🎉'),
             ('Emoji cell / emoji · hover', 'Pointer hover', 'Hover', None, '🎉'),
             ('Emoji cell / emoji · active', 'Keyboard position', 'Hover', 'Focus', '🎉'),
             ('Emoji cell / custom', 'Custom emoji', None, None, 'tapeloop'),
             ('Emoji cell / custom · active', 'Custom · keyboard', 'Hover', 'Focus', 'tapeloop'),
             ('Emoji cell / loading', 'Image loading', None, None, 'loading'),
             ('Emoji cell / failed', 'Image failed', None, None, 'failed')]
    for i, (nm, label, fill, stroke, content) in enumerate(cells):
        x = 40 + i * 150
        c = d.frame(board, nm, x, y, 40, 40, fill=fill, stroke=stroke, r=8, sw=2)
        if content == 'loading':
            d.rect(c, 'Placeholder', 7, 7, 26, 26, fill='Raised', r=6)
        elif content == 'failed':
            d.rect(c, 'Placeholder', 7, 7, 26, 26, fill='Raised', stroke='Edge', r=6)
            d.icon(c, 'image', 12, 12, color='Muted', size=16)
        elif content in ART:
            d.custom(c, content, 28, 6, 6)
        else:
            d.glyph(c, content, 0, 5, size=24, w=40)
        d.rc('component.create', {'ids': [c]})
        d.comp[nm] = c
        d.text(board, label, x, y + 52, 'Caption', 'Secondary', w=140, measure=False)
    y += 100
    d.rect(board, 'Divider', 40, y, 1120, 1, fill='Edge')

    # ---- reaction counter -----------------------------------------------------------
    y += 28
    d.text(board, 'Reaction counter', 40, y, 'Heading', 'Ink', measure=False)
    _, _, dh = d.text(board, '28 px high, control radius, Caption count. Your own reaction uses Voice tint with a Mint edge and '
                  'count, the toggled-on treatment Unmute uses. A removed custom emoji shows '
                  'its :name: as text. Add reaction appears at the end of the row while the message is hovered or focused.',
           40, y + 34, 'Detail', 'Secondary', w=1100)
    y += 34 + dh + 30
    specs = [('Reaction / emoji', 'Default', 'Panel', 'Edge', 'Secondary', ('g', '👍'), '3'),
             ('Reaction / emoji · yours', 'Includes you', 'Voice tint', 'Mint', 'Mint', ('g', '👍'), '4'),
             ('Reaction / custom emoji', 'Custom emoji', 'Panel', 'Edge', 'Secondary', ('c', 'tapeloop'), '2'),
             ('Reaction / custom emoji · yours', 'Custom · includes you', 'Voice tint', 'Mint', 'Mint', ('c', 'tapeloop'), '3'),
             ('Reaction / removed custom emoji', 'Removed custom emoji', 'Panel', 'Edge', 'Secondary', ('t', ':old_logo:'), '2')]
    for i, (nm, label, fill, stroke, col, content, count) in enumerate(specs):
        x = 40 + i * 190
        c = d.frame(board, nm, x, y, 10, 28, fill=fill, stroke=stroke, r=8)
        kind, val = content
        if kind == 'g':
            g = d.glyph(c, val, 0, 0, size=16, name='Emoji')
            d.set(g, lineHeight=18)
        elif kind == 'c':
            d.custom(c, val, 18, 0, 0)
        else:
            d.text(c, val, 0, 0, 'Caption', 'Secondary', name='Emoji name', measure=False)
        d.text(c, count, 0, 0, 'Caption', col, name='Count', measure=False)
        d.set(c, layout='horizontal', gap=6, padding=[4, 9, 4, 9], sizingH='hug', sizingV='hug', crossAlign='center')
        d.rc('component.create', {'ids': [c]})
        d.comp[nm] = c
        d.text(board, label, x, y + 40, 'Caption', 'Secondary', w=170, measure=False)
    # add chip
    x = 40 + 5 * 190
    c = d.frame(board, 'Reaction / add', x, y, 36, 28, fill='Panel', stroke='Edge', r=8)
    d.icon(c, 'react', 10, 6, color='Secondary', size=16, name='add reaction')
    d.rc('component.create', {'ids': [c]})
    d.comp['Reaction / add'] = c
    d.text(board, 'Add reaction', x, y + 40, 'Caption', 'Secondary', w=150, measure=False)
    y += 84
    # states as instances
    i1 = d.inst(d.comp['Reaction / emoji'], board, 40, y, name='Reaction · pointer hover')
    d.set(i1, fill={'$var': 'Hover'})
    d.text(board, 'Pointer hover', 40, y + 40, 'Caption', 'Secondary', measure=False)
    i2 = d.inst(d.comp['Reaction / emoji · yours'], board, 230, y, name='Reaction · keyboard focus')
    g = d.get(i2, ['width', 'height'])
    d.focus_ring(board, 230, y, g['width'], g['height'])
    d.text(board, 'Keyboard focus', 230, y + 40, 'Caption', 'Secondary', measure=False)
    i3 = d.inst(d.comp['Reaction / emoji'], board, 420, y, name='Reaction · cannot add')
    d.text(board, 'No Add reactions: others’ counters\nare not buttons, so no hover', 420, y + 40, 'Caption', 'Secondary', measure=False)
    y += 100
    d.rect(board, 'Divider', 40, y, 1120, 1, fill='Edge')

    # ---- message and composer actions ---------------------------------------------
    y += 28
    d.text(board, 'Message and composer actions', 40, y, 'Heading', 'Ink', measure=False)
    _, _, dh = d.text(board, 'Add reaction joins Reply in the hover and focus toolbar. The composer gains an Emoji tool beside '
                  'Format; both open the shared emoji picker. Existing Message actions is unchanged.',
           40, y + 34, 'Detail', 'Secondary', w=1100)
    y += 34 + dh + 30
    ma = d.frame(board, 'Message actions · add reaction', 40, y, 154, 34, fill='Panel', stroke='Edge', r=8)
    d.icon(ma, 'react', 11, 9, name='add reaction')
    d.rect(ma, 'Divider', 36, 7, 1, 20, fill='Edge')
    d.icon(ma, 'reply', 47, 11, name='reply')
    d.set(d.children(ma)[-1]['id'], width=14, height=11)
    d.text(ma, 'Reply', 68, 7, 'Caption', 'Secondary', measure=False)
    d.icon(ma, 'more', 121, 9, name='more')
    d.rc('component.create', {'ids': [ma]})
    d.comp['Message actions · add reaction'] = ma
    d.text(board, 'Message actions · add reaction', 40, y + 46, 'Caption', 'Secondary', measure=False)
    em = d.frame(board, 'Emoji', 300, y - 3, 40, 40, r=8)
    d.icon(em, 'smile', 12, 12, name='smile')
    d.rc('component.create', {'ids': [em]})
    d.comp['Emoji'] = em
    d.text(board, 'Emoji (composer tool)', 300, y + 46, 'Caption', 'Secondary', measure=False)
    em2 = d.inst(em, board, 480, y - 3, name='Emoji · picker open')
    d.set(em2, fill={'$var': 'Hover'})
    d.text(board, 'Picker open', 480, y + 46, 'Caption', 'Secondary', measure=False)
    y += 100

    # ---- toast ------------------------------------------------------------------------
    d.rect(board, 'Divider', 40, y, 1120, 1, fill='Edge')
    y += 28
    d.text(board, 'Toast', 40, y, 'Heading', 'Ink', measure=False)
    _, _, dh = d.text(board, 'New: the workspace and the app have no toast yet. Raised, Edge stroke, 10 px radius and the '
                      'popover shadow, 440 px wide, with the Alert icon, a Detail message and Close. It sits in the bottom-right '
                      'corner of the window: 24 px from the right edge and 16 px above the composer’s top edge, so it '
                      'never covers Send. It stays 8 seconds (longer while hovered or focused) and is announced as a status.',
                      40, y + 34, 'Detail', 'Secondary', w=1100)
    y += 34 + dh + 24
    t = d.frame(board, 'Toast', 40, y, 440, 48, fill='Raised', stroke='Edge', r=10)
    d.set(t, effects=[{'type': 'dropShadow', 'color': '#00000066', 'offset': [0, 8], 'radius': 24, 'spread': 0}])
    d.icon(t, 'alert', 0, 0, color='Alert', name='Alert')
    d.text(t, 'Couldn’t add 🎸. This message already has 50 different reactions, the most Night Shift allows.',
           0, 0, 'Detail', 'Ink', w=350, name='Message')
    cl = d.frame(t, 'Close', 0, 0, 24, 24, r=6)
    d.icon(cl, 'close', 7, 7, size=10, color='Secondary')
    d.set(t, layout='horizontal', gap=12, padding=[12, 10, 12, 14], sizingH='fixed', sizingV='hug', crossAlign='center')
    d.rc('component.create', {'ids': [t]})
    d.comp['Toast'] = t
    th = d.get(t, ['height'])['height']
    d.text(board, 'Toast · reaction not added', 40, y + th + 12, 'Caption', 'Secondary', measure=False)
    y += th + 60
    d.set(board, height=y + 20)
    return board
