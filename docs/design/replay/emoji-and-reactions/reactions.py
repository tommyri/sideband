from common import *
from chatkit import *

MANY = [('g', '🥇', 6, False), ('g', '🥈', 3, True), ('g', '🥉', 2, False), ('g', '🔥', 5, False),
        ('c', 'tapeloop', 4, False), ('g', '🎸', 2, False), ('g', '🥁', 2, False), ('g', '🎹', 1, False),
        ('g', '🎤', 3, False), ('g', '🙌', 2, False), ('g', '💯', 1, False), ('c', 'vinyl_spin', 2, False),
        ('g', '🚀', 1, False), ('g', '👀', 2, False), ('g', '🤘', 3, True), ('g', '🎷', 1, False),
        ('g', '🌙', 1, False), ('c', 'nightshift', 2, False), ('g', '😍', 1, False), ('g', '🍕', 1, False),
        ('g', '🙏', 2, False), ('g', '🎻', 1, False), ('g', '😎', 1, False), ('g', '🌟', 2, False),
        ('g', '🎧', 1, False), ('g', '🏁', 1, False)]


def conversation(d, f, hover_msg=None, focus=None, tooltip=None, chip=False, many=True, compact=False):
    sh = d.shell
    y = sh['body_top'] + (0 if compact else 20)
    out = {}
    if not compact:
        y = date_divider(d, f, y, 'Yesterday')
        m = message(d, f, y, 'Mina', '19:42', 'Uploaded the rough mix from last night. The room mics picked up the crowd beautifully.',
                    reactions=[('g', '🔥', 4, True), ('c', 'tapeloop', 3, False), ('g', '👏', 2, False)])
        out['mina'] = m
        y = m['bottom'] + 24
    m = message(d, f, y, 'Owen', '19:48', 'That last chorus still sounds huge. Can we keep it in the Friday set?',
                reactions=[('g', '👍', 5, True), ('t', ':old_logo:', 2, False), ('c', 'lgtm', 2, False)],
                hover=(hover_msg == 'owen'), add_chip=(hover_msg == 'owen' and chip),
                hover_counter=(1 if tooltip == 'owen-removed' else None))
    out['owen'] = m
    y = m['bottom'] + 24
    y = date_divider(d, f, y, 'Today')
    m = message(d, f, y, 'Mina', '18:07', 'Friday set list is up in #setlists. React with the opener you want.',
                reactions=MANY if many else None, hover=(hover_msg == 'mina2'),
                add_chip=(hover_msg == 'mina2' and chip), focus=focus)
    out['mina2'] = m
    return out



PICKER_SECTIONS = [('Night Shift', CUSTOM), ('Recently used', RECENT), ('Smileys and people', SMILEYS)]


def crop_shell(d, parent, x, y, name, h):
    f = d.frame(parent, name, x, y, 760, h, fill='Canvas')
    d.shell = dict(kind='crop', frame=f, msg_x=24, msg_w=712, text_w=655, body_top=24)
    return f


def menu(d, parent, x, y, name, items, focus=0):
    h = 42 + len(items) * 39 + 8
    m = d.frame(parent, name, x, y, 266, h, fill='Panel', stroke='Edge', r=12)
    d.set(m, effects=[{'type': 'dropShadow', 'color': '#00000066', 'offset': [0, 8], 'radius': 24, 'spread': 0}])
    d.text(m, 'MESSAGE ACTIONS', 16, 15, 'Caption', 'Muted', measure=False)
    for i, (icon, label) in enumerate(items):
        ry = 42 + i * 39
        row = d.frame(m, label, 8, ry, 250, 36, fill='Hover' if i == focus else None, r=8)
        d.icon(row, icon, 10, 10, color='Ink' if i == focus else 'Secondary')
        d.text(row, label, 42, 8, 'Control', 'Ink' if i == focus else 'Secondary', measure=False)
        if i == focus:
            d.focus_ring(m, 8, ry, 250, 36)
    return m


FAIL = [('50 different emoji', 'Couldn’t add 🎸. This message already has 50 different reactions, the most Night '
                                'Shift allows.'),
        ('23 from you', 'Couldn’t add 🎸. You’ve added 23 reactions to this message, the most one member can add.'),
        ('no permission', 'Couldn’t add 🎸. You can’t add reactions in #general any more.')]

PARTY = ['Mina', 'Owen', 'Jules', 'Sam', 'Riley', 'Kai', 'Noor', 'Lee', 'Ada', 'Theo', 'Iris', 'Milo', 'Zoe', 'Finn',
         'Nia', 'Ravi', 'Elin', 'Hugo', 'Lena', 'Omar', 'Pia', 'Ruth', 'Sven', 'Tove']
EVERYONE = [(('g', '🎉'), PARTY), (('g', '👍'), ['Alex (you)', 'Mina', 'Jules', 'Kai', 'Noor', 'Theo']),
            (('c', 'green_room'), ['Owen', 'Riley (left Night Shift)', 'Ada']), (('t', ':old_logo:'), ['Mina', 'Jules'])]
DOORS = 'Doors open at 19:00 on Friday. Load-in starts at 17:30, so bring the van keys.'
DOORS_R = [('g', '🎉', 24, False), ('g', '👍', 6, True), ('c', 'green_room', 3, False), ('t', ':old_logo:', 2, False)]


def everyone_dialog(d, parent, x, y, h=520, name='Reactions · everyone who reacted'):
    W = 520
    f = d.frame(parent, name, x, y, W, h, fill='Panel', stroke='Edge', r=12, clip=True)
    d.text(f, 'Reactions', 21, 17, 'Heading', 'Ink', measure=False)
    d.text(f, 'Owen’s message in #general · 35 reactions', 21, 48, 'Detail', 'Secondary', measure=False)
    cl = d.frame(f, 'Close', W - 58, 16, 38, 38)
    d.icon(cl, 'close', 14, 14, size=10)
    d.rect(f, 'Divider', 0, 86, W, 1, fill='Edge')
    lst = d.frame(f, 'Everyone who reacted', 0, 87, W, h - 87, clip=True)
    yy = 16
    for gi, ((kind, val), names) in enumerate(EVERYONE):
        g = d.frame(lst, f'Group {val}', 21, yy, W - 42, 28)
        if kind == 'g':
            d.glyph(g, val, 0, 2, size=20)
        elif kind == 'c':
            d.custom(g, val, 22, 0, 3)
        else:
            d.text(g, val, 0, 4, 'Control', 'Secondary', measure=False)
        d.text(g, f'{len(names)}', 34 if kind != 't' else 92, 4, 'Control', 'Ink', measure=False)
        if gi == 0:
            d.focus_ring(lst, 21, yy, 60, 28, r=6)
        yy += 36
        cols = 3
        for k, n in enumerate(names):
            r, c = divmod(k, cols)
            col = 'Muted' if 'left' in n else 'Ink'
            d.text(lst, n, 21 + c * 160, yy + r * 26, 'Detail', col, w=156, measure=False)
        yy += ((len(names) + cols - 1) // cols) * 26 + 14
        d.rect(lst, 'Divider', 21, yy - 6, W - 42, 1, fill='Edge')
        yy += 10
    d.rect(f, 'Scroll bar', W - 8, 96, 4, 150, fill='Edge', r=2)
    return f


def build(d):
    x0, y0, x1, y1 = page_extent(d, PAGE_CHAT)
    SX, SY = -40, y1 + 300
    sec = d.section(PAGE_CHAT, 'Reactions · #79', SX, SY, 4700, 3900)
    d.sec_reactions = sec
    d.review_label(sec, 40, 40)
    F = d.frames = getattr(d, 'frames', {})

    # R1 desktop: counters, hover toolbar, add chip and who-reacted tooltip
    f = desktop_shell(d, sec, 40, 120, 'Reactions · counters and hover · desktop')
    out = conversation(d, f, hover_msg='owen', chip=True, tooltip='owen-removed')
    m = out['owen']
    i, cx, cy, w = m['pos'][1]
    d.tooltip(f, m['x'] + cx, m['y'] + cy + 34, [('Mina and Jules reacted with :old_logo:', 'Detail', 'Ink'),
                                                ('This custom emoji was removed from Night Shift.', 'Caption', 'Secondary')],
              w=310, name='Who reacted · removed custom emoji')
    F['r_desktop'] = f

    # R2 compact: wrapping and keyboard focus with who reacted
    f = compact_shell(d, sec, 1580, 120, 'Reactions · wrapping and keyboard focus · compact')
    y = date_divider(d, f, d.shell['body_top'] + 6, 'Yesterday')
    m = message(d, f, y, 'Owen', '19:48', 'That last chorus still sounds huge. Can we keep it in the Friday set?',
                reactions=[('g', '👍', 5, True), ('t', ':old_logo:', 2, False), ('c', 'lgtm', 2, False)])
    y = date_divider(d, f, m['bottom'] + 16, 'Today')
    m = message(d, f, y, 'Mina', '18:07', 'Friday set list is up in #setlists. React with the opener you want.',
                reactions=MANY, focus=4)
    i, cx, cy, w = m['pos'][4]
    d.tooltip(f, m['x'] + cx, m['y'] + cy + 36, [('Mina, Owen, Jules and Sam reacted with :tapeloop:', 'Detail', 'Ink')],
              w=380, name='Who reacted · keyboard focus')
    F['r_compact'] = f

    # R3 desktop: add reaction from the hover toolbar opens the picker
    f = desktop_shell(d, sec, 2440, 120, 'Add reaction · picker from the message · desktop')
    out = conversation(d, f, hover_msg='owen', chip=True)
    m = out['owen']
    tb = m['toolbar']
    d.rect(m['frame'], 'Add reaction · open', d.shell['msg_w'] - 155 + 3, -1, 31, 28, fill='Hover', r=6)
    d.icon(m['frame'], 'react', d.shell['msg_w'] - 155 + 11, 5, color='Ink', name='add reaction')
    picker(d, f, d.shell['msg_x'] + d.shell['msg_w'] - 352, m['y'] + 36, 'Emoji picker · add reaction',
           sections=PICKER_SECTIONS, focus='search', footer=(None, 'Choose an emoji to react to Owen’s message.', None))
    F['r_picker_desktop'] = f

    # R4 compact: picker from the message
    f = compact_shell(d, sec, 40, 1120, 'Add reaction · picker from the message · compact')
    y = date_divider(d, f, d.shell['body_top'] + 6, 'Today')
    m = message(d, f, y, 'Owen', '19:48', 'That last chorus still sounds huge. Can we keep it in the Friday set?',
                reactions=[('g', '👍', 5, True), ('t', ':old_logo:', 2, False), ('c', 'lgtm', 2, False)], hover=True,
                add_chip=True)
    d.rect(m['frame'], 'Add reaction · open', d.shell['msg_w'] - 155 + 3, -1, 31, 28, fill='Hover', r=6)
    d.icon(m['frame'], 'react', d.shell['msg_w'] - 155 + 11, 5, color='Ink', name='add reaction')
    m2 = message(d, f, m['bottom'] + 24, 'Jules', '18:04', 'Count me in.')
    picker(d, f, d.shell['msg_x'] + d.shell['msg_w'] - 352, m['y'] + 36, 'Emoji picker · add reaction · compact',
           sections=PICKER_SECTIONS, focus='search', height=380,
           footer=(None, 'Choose an emoji to react to Owen’s message.', None))
    F['r_picker_compact'] = f

    # R5 message menu
    menu(d, sec, 900, 1120, 'Message menu · Add reaction',
         [('react', 'Add reaction'), ('hash', 'Copy message link'), ('more', 'Copy text')])
    menu(d, sec, 900, 1300, 'Message menu · no Add reaction',
         [('hash', 'Copy message link'), ('more', 'Copy text')], focus=-1)

    # R6-R8 failures: a toast above the composer, counter rolled back
    f = compact_shell(d, sec, 1580, 820, 'Reaction not added · toast · compact')
    y = date_divider(d, f, d.shell['body_top'] + 6, 'Today')
    m = message(d, f, y, 'Mina', '18:07', 'Friday set list is up in #setlists. React with the opener you want.',
                reactions=MANY[:12])
    corner_toast(d, f, 760, FAIL[0][1])
    F['r_fail_toast'] = f
    f = desktop_shell(d, sec, 2440, 2000, 'Reaction not added · toast · desktop')
    y = date_divider(d, f, d.shell['body_top'] + 20, 'Today')
    m = message(d, f, y, 'Mina', '18:07', 'Friday set list is up in #setlists. React with the opener you want.',
                reactions=MANY[:12])
    corner_toast(d, f, 1440, FAIL[0][1])
    F['r_fail_toast_desktop'] = f
    b = d.frame(sec, 'Reaction not added · toast messages', 1580, 1460, 760, 100, fill='Canvas')
    d.text(b, 'Reaction not added · toast messages', 24, 20, 'Heading', 'Ink', measure=False)
    _, _, dh = d.text(b, 'The counter goes back to how it was and a toast in the bottom-right corner says why. It is announced as a status '
                      'and leaves after 8 seconds, or at once with Close or Escape while it has focus.',
                      24, 52, 'Detail', 'Secondary', w=712)
    yy = 52 + dh + 20
    for label, text in FAIL:
        d.text(b, label.capitalize(), 24, yy, 'Caption', 'Muted', measure=False)
        t = toast(d, b, 24, yy + 22, text, name='Toast · ' + label)
        yy += 22 + d.get(t, ['height'])['height'] + 20
    d.set(b, height=yy + 4)
    F['r_fail_list'] = b

    # R9 channel without Add reactions
    f = compact_shell(d, sec, 2440, 1120, 'Reactions · channel without Add reactions · compact', channel='announcements')
    y = date_divider(d, f, d.shell['body_top'] + 6, 'Today')
    m = message(d, f, y, 'Owen', '12:30', 'Doors open at 19:00 on Friday. Load-in starts at 17:30, so bring the van keys.',
                reactions=[('g', '🎉', 12, False), ('g', '👍', 6, True), ('c', 'green_room', 3, False)], hover=True,
                toolbar='plain')
    i, cx, cy, w = m['pos'][0]
    d.tooltip(f, m['x'] + cx, m['y'] + cy + 34, [('Mina, Jules, Sam and 9 others reacted with 🎉', 'Detail', 'Ink'),
                                                ('You can’t add reactions in #announcements.', 'Caption', 'Secondary')],
              w=320, name='Who reacted · cannot add')
    F['r_noperm'] = f

    # R10 who reacted variants
    w = d.frame(sec, 'Who reacted · variants', 3340, 1120, 760, 330, fill='Canvas')
    d.text(w, 'Who reacted · tooltip variants', 24, 20, 'Heading', 'Ink', measure=False)
    yy = 64
    for label, lines in [
        ('Up to 10 names', [('Mina, Owen and you reacted with :tapeloop:', 'Detail', 'Ink')]),
        ('More than 10', [('Mina, Owen, Jules, Sam, Riley, Kai, Noor, Lee, Ada, Theo and 14 others reacted with 🎉', 'Detail', 'Ink')]),
        ('Someone who left', [('Mina and Riley (left Night Shift) reacted with 🔥', 'Detail', 'Ink')]),
        ('Loading names', [('Loading who reacted with 🎉…', 'Detail', 'Secondary')]),
        ('Names unavailable', [('24 reactions with 🎉. Names couldn’t load.', 'Detail', 'Secondary')])]:
        d.text(w, label, 24, yy + 5, 'Caption', 'Muted', measure=False)
        d.tooltip(w, 170, yy, lines, w=566 if 'others' in lines[0][0] else 360, name='Who reacted · ' + label,
                  link='and 14 others')
        yy += 52
    F['r_who'] = w

    # R11 more than 10: popover with a link to everyone, desktop
    f = desktop_shell(d, sec, 40, 2000, 'Who reacted · more than 10 names · desktop')
    y = date_divider(d, f, d.shell['body_top'] + 20, 'Today')
    m = message(d, f, y, 'Owen', '12:30', DOORS, reactions=DOORS_R, focus=0)
    i, cx, cy, w0 = m['pos'][0]
    d.tooltip(f, m['x'] + cx, m['y'] + cy + 38,
              [('Mina, Owen, Jules, Sam, Riley, Kai, Noor, Lee, Ada, Theo and 14 others reacted with 🎉', 'Detail', 'Ink')],
              w=560, name='Who reacted · popover with link', link='and 14 others')
    F['r_more'] = f

    # R12 everyone who reacted, compact
    f = compact_shell(d, sec, 1580, 2000, 'Who reacted · everyone, grouped by emoji · compact')
    y = date_divider(d, f, d.shell['body_top'] + 6, 'Today')
    message(d, f, y, 'Owen', '12:30', DOORS, reactions=DOORS_R)
    scrim(d, f, 760, 600)
    everyone_dialog(d, f, 120, 20, h=560)
    F['r_everyone'] = f

    # R13 everyone who reacted, desktop
    f = desktop_shell(d, sec, 40, 3000, 'Who reacted · everyone, grouped by emoji · desktop')
    y = date_divider(d, f, d.shell['body_top'] + 20, 'Today')
    message(d, f, y, 'Owen', '12:30', DOORS, reactions=DOORS_R)
    scrim(d, f, 1440, 900)
    everyone_dialog(d, f, 460, 130, h=640)
    F['r_everyone_desktop'] = f
    fit(d, sec)
