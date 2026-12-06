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



PICKER_SECTIONS = [('Recently used', RECENT), ('Night Shift', CUSTOM), ('Smileys and people', SMILEYS)]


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


def failure(d, sec, x, y, name, text):
    f = crop_shell(d, sec, x, y, name, 210)
    m = message(d, f, 24, 'Mina', '18:07', 'Friday set list is up in #setlists. React with the opener you want.',
                reactions=[('g', '🥇', 6, False), ('g', '🥈', 3, True), ('g', '🥉', 2, False), ('g', '🔥', 5, False),
                           ('c', 'tapeloop', 4, False), ('g', '🤘', 3, True)])
    _, _, th = d.text(m['frame'], text, 50, m['bottom'] - 24 + 10, 'Detail', 'Alert', w=640, name='Reaction error')
    d.set(m['frame'], height=m['bottom'] - 24 + 10 + th)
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

    # R6-R8 failures
    F['r_fail_50'] = failure(d, sec, 1580, 1120, 'Reaction not added · 50 different emoji',
            'Couldn’t add 🎸. This message already has 50 different reactions, the most Night Shift allows. '
            'You can still add one of the reactions already here.')
    failure(d, sec, 1580, 1370, 'Reaction not added · 23 from you',
            'Couldn’t add 🎸. You’ve added 23 reactions to this message, the most one member can add.')
    failure(d, sec, 1580, 1620, 'Reaction not added · no permission',
            'Couldn’t add 🎸. You can’t add reactions in #general any more.')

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
        d.tooltip(w, 170, yy, lines, w=566 if 'others' in lines[0][0] else 360, name='Who reacted · ' + label)
        yy += 52
    F['r_who'] = w
    fit(d, sec)
