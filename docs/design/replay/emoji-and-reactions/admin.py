from common import *
from chatkit import cell, counter

COMPACT_SRC, WIDE_SRC = 8826, 27990


def sheet(d, parent, x, y, name, wide=False):
    """Settings sheet with Server administration selected. Returns (frame, content x, content width)."""
    if not wide:
        f, m = d.dup(COMPACT_SRC, parent, x, y, name=name)
        m = {int(k): v for k, v in m.items()}
        for c in d.children(f):
            if c['id'] not in (m[8827], m[8832]):
                d.delete(c['id'])
        d.strip_interactions(f)
        return f, 242, 454
    f, m = d.dup(WIDE_SRC, parent, x, y, name=name)
    m = {int(k): v for k, v in m.items()}
    for c in d.children(f):
        if c['id'] not in (m[27991], m[27996]):
            d.delete(c['id'])
    d.strip_interactions(f)
    # move the selection from Profile and devices to Server administration
    d.set(m[27998], fill=None)
    d.rc('node.reparent', {'ids': [m[27999]], 'parent': m[28017]})
    d.set(m[27999], x=0, y=10)
    d.set(m[28000], stroke={'$var': 'Secondary'})
    d.set(m[28001], fill={'$var': 'Secondary'})
    d.set(m[28017], fill={'$var': 'Hover'})
    d.set(m[28018], stroke={'$var': 'Ink'})
    d.set(m[28019], fill={'$var': 'Ink'})
    return f, 254, 574


def page_head(d, f, cx, cw, back, title, desc=None):
    d.text(f, f'‹   {back}', cx, 75, 'Control', 'Secondary', measure=False, name=f'Back to {back}')
    d.text(f, title, cx, 116, 'Room', 'Ink', measure=False)
    y = 161
    if desc:
        _, _, h = d.text(f, desc, cx, y, 'Detail', 'Secondary', w=cw)
        y += h
    return y + 16


def emoji_row(d, f, cx, cw, y, name, can_remove, focus_remove=False, you='Alex'):
    r = d.frame(f, f':{name}:', cx, y, cw, 56, fill='Panel', r=8)
    d.custom(r, name, 32, 14, 12)
    d.text(r, f':{name}:', 60, 8, 'Control', 'Ink', measure=False)
    who = 'you' if ADDED_BY[name] == you else ADDED_BY[name]
    sub = f'Added by {who} · {ADDED_ON[name]}' + (' · Animated' if name in ANIMATED else '')
    d.text(r, sub, 60, 28, 'Detail', 'Secondary', measure=False)
    if can_remove:
        d.button(r, 'Remove', cw - 16 - 96, 10, w=96, kind='secondary', h=36, name=f'Remove :{name}:')
        if focus_remove:
            d.focus_ring(r, cw - 16 - 96, 10, 96, 36)
    return y + 64


def action_row(d, f, cx, cw, y, title, sub, name=None):
    r = d.frame(f, name or title, cx, y, cw, 58, fill='Raised', r=8)
    d.text(r, title, 16, 7, 'Control', 'Ink', measure=False)
    d.text(r, sub, 16, 29, 'Detail', 'Secondary', w=cw - 70, measure=False)
    d.icon(r, 'back', cw - 26, 24, color='Secondary', size=10, name='chevron')
    v = d.children(r)[-1]['id']
    d.rc('object.flipH', {'ids': [v]})
    return y + 68


def emoji_page(d, parent, x, y, name, create, manage, wide=False, full=False, own_only_note=None, focus_remove=None):
    f, cx, cw = sheet(d, parent, x, y, name, wide)
    yy = page_head(d, f, cx, cw, 'Server administration', 'Emoji',
                   'All custom emoji on Night Shift. Members with Create emoji add them from the emoji picker; only '
                   'members with Manage emoji see this page.')
    count = '1,000 of 1,000 emoji' if full else '7 of 1,000 emoji'
    if create:
        kind = 'disabled' if full else 'primary'
        b = d.button(f, 'Add emoji', cx + cw - 116, yy - 6, w=116, kind=kind)
        d.text(f, count, cx, yy + 3, 'Caption', 'Muted', measure=False)
        yy += 44
    else:
        d.text(f, count, cx, yy, 'Caption', 'Muted', measure=False)
        yy += 28
    if full:
        _, _, h = d.text(f, 'Night Shift has 1,000 emoji, the most it allows. Members can’t add more until you remove '
                            'some or raise the limit.', cx, yy - 4, 'Detail', 'Alert', w=cw, name='Server full')
        yy += h + 10
    if own_only_note:
        _, _, h = d.text(f, own_only_note, cx, yy - 4, 'Detail', 'Ink', w=cw, name='Permission note')
        yy += h + 10
    if manage:
        yy = action_row(d, f, cx, cw, yy, 'Limits', '128 KiB · 50 frames · 1,000 emoji · 30 adds per 10 min',
                        name='Emoji limits')
    for n in CUSTOM_ORDER:
        if yy + 56 > 540:
            break
        mine = ADDED_BY[n] == 'Alex'
        yy = emoji_row(d, f, cx, cw, yy, n, can_remove=(manage or mine), focus_remove=(focus_remove == n))
    return f


def limit_block(d, f, x, y, w, label, value, unit, helper, state='filled'):
    d.text(f, label, x, y, 'Control', 'Ink', measure=False)
    fld = d.field(f, x, y + 28, 110, value, state=state, name=label)
    if unit:
        d.text(f, unit, x + 122, y + 39, 'Detail', 'Secondary', measure=False)
    col = 'Alert' if state == 'invalid' else 'Secondary'
    _, _, h = d.text(f, helper, x, y + 78, 'Detail', col, w=w)
    return y + 78 + h


def limits_page(d, parent, x, y, name, wide=False, invalid=False):
    f, cx, cw = sheet(d, parent, x, y, name, wide)
    yy = page_head(d, f, cx, cw, 'Emoji', 'Emoji limits',
                   'Apply to new emoji. Lowering a limit keeps the emoji Night Shift already has. '
                   'The server operator sets each maximum.')
    colw = (cw - 24) / 2
    a = limit_block(d, f, cx, yy, colw, 'Image size', '600' if invalid else '128', 'KiB',
                    'Enter a number from 1 to 512.' if invalid else '1 to 512 KiB',
                    state='invalid' if invalid else 'filled')
    b = limit_block(d, f, cx + colw + 24, yy, colw, 'Animation frames', '50', 'frames', '1 to 100')
    yy = max(a, b) + 18
    a = limit_block(d, f, cx, yy, colw, 'Emoji on Night Shift', '1,000', 'emoji', '1 to 5,000')
    b = limit_block(d, f, cx + colw + 24, yy, colw, 'Adds per member', '30', 'per 10 min', '1 to 100')
    yy = max(a, b) + 22
    d.button(f, 'Save limits', cx, yy, w=120, kind='primary')
    d.text(f, 'Changes apply to the next upload and are recorded in the audit log.', cx + 136, yy + 8, 'Detail',
           'Secondary', w=cw - 136, measure=False)
    return f


def admin_list(d, parent, x, y, name, rows):
    f, cx, cw = sheet(d, parent, x, y, name)
    d.text(f, 'Server administration', cx, 76, 'Room', 'Ink', measure=False)
    d.text(f, 'Night Shift', cx, 130, 'Heading', 'Ink', measure=False)
    d.text(f, 'Manage this server with your current permissions.', cx, 164, 'Detail', 'Secondary', measure=False)
    yy = 214
    for t, s in rows:
        yy = action_row(d, f, cx, cw, yy, t, s)
    return f


# ---------------------------------------------------------------------------------------------
# dialogs

def dialog(d, parent, x, y, name, title, sub, h, w=520):
    f = d.frame(parent, name, x, y, w, h, fill='Panel', stroke='Edge', r=12)
    d.text(f, title, 21, 17, 'Heading', 'Ink', measure=False)
    if sub:
        d.text(f, sub, 21, 48, 'Detail', 'Secondary', measure=False)
    cl = d.frame(f, 'Close', w - 58, 16, 38, 38)
    d.icon(cl, 'close', 14, 14, size=10)
    d.rect(f, 'Divider', 0, 86, w, 1, fill='Edge')
    return f


def photo(d, parent, x, y, s=200, crop=True):
    ca = d.frame(parent, 'Crop area', x, y, s, s, fill='#3A4652', stroke='Edge', r=8)
    d.rect(ca, 'Backdrop', 0, 120, s, 80, fill='#2A3A3F')
    big = d.inst(d.art['tapeloop'], ca, 0, 0, name='Photo')
    d.rc('transform.scale', {'ids': [big], 'factor': 3.1})
    d.set(big, x=-15, y=-10)
    if crop:
        q, o = 150, 25
        for (rx, ry, rw, rh) in [(0, 0, s, o), (0, o + q, s, s - o - q), (0, o, o, q), (o + q, o, s - o - q, q)]:
            d.rect(ca, 'Outside crop', rx, ry, rw, rh, fill='#000000', extra={'opacity': 0.55})
        d.rect(ca, 'Crop square', o, o, q, q, stroke='Ink', sw=2)
        for hx, hy in [(o, o), (o + q, o), (o, o + q), (o + q, o + q)]:
            d.rect(ca, 'Handle', hx - 5, hy - 5, 10, 10, fill='Ink', r=2)
    return ca


def photo_free(d, parent, x, y, s=200):
    ca = d.frame(parent, 'Crop area', x, y, s, s, fill='#3A4652', stroke='Edge', r=8)
    d.rect(ca, 'Backdrop', 0, 130, s, 70, fill='#2A3A3F')
    big = d.inst(d.art['lgtm'], ca, 0, 0, name='Image')
    d.rc('transform.scale', {'ids': [big], 'factor': 2.5})
    d.set(big, x=20, y=60)
    o = (16, 52, 168, 84)   # x, y, w, h of the free crop
    cx, cy, cw, ch = o
    for (rx, ry, rw, rh) in [(0, 0, s, cy), (0, cy + ch, s, s - cy - ch), (0, cy, cx, ch), (cx + cw, cy, s - cx - cw, ch)]:
        d.rect(ca, 'Outside crop', rx, ry, rw, rh, fill='#000000', extra={'opacity': 0.55})
    d.rect(ca, 'Crop', cx, cy, cw, ch, stroke='Ink', sw=2)
    for hx, hy in [(cx, cy), (cx + cw, cy), (cx, cy + ch), (cx + cw, cy + ch), (cx + cw / 2, cy), (cx + cw / 2, cy + ch),
                   (cx, cy + ch / 2), (cx + cw, cy + ch / 2)]:
        d.rect(ca, 'Handle', hx - 5, hy - 5, 10, 10, fill='Ink', r=2)
    return ca


def preview(d, f, x, y, name, invalid=False):
    d.text(f, 'Preview', x, y, 'Control', 'Ink', measure=False)
    pv = d.frame(f, 'Preview', x, y + 28, 258, 128, fill='Canvas', stroke='Edge', r=8)
    t, tw, _ = d.text(pv, 'Soundcheck at 8', 14, 14, 'Body', 'Ink')
    d.custom(pv, name, 22, 14 + tw + 5, 15)
    cell(d, pv, 14, 56, ('c', name))
    d.custom(pv, name, 32, 70, 60)
    counter(d, pv, 118, 62, 'c', name, 1, yours=True, name='Reaction preview')
    d.text(pv, 'Message, picker, list and reaction sizes', 14, 104, 'Caption', 'Muted', measure=False)


def add_dialog(d, parent, x, y, name, mode='crop', emoji='tapeloop', name_value=None, name_state='filled',
               name_msg=None, image_msg=None, footer_msg=None, can_add=True):
    H = 560
    f = dialog(d, parent, x, y, name, 'Add emoji', 'Night Shift · PNG, JPEG or GIF', H)
    if mode == 'empty':
        dz = d.frame(f, 'Choose an image', 21, 105, 200, 200, fill='Canvas', stroke='Edge', r=8)
        d.icon(dz, 'image', 84, 64, color='Muted', size=32)
        d.button(dz, 'Choose image', 36, 120, w=128)
        d.text(f, 'Square images work best. A larger image is scaled to fit 128 × 128. Location and camera details '
                  'are removed.', 21, 313, 'Caption', 'Secondary', w=200, measure=False)
    elif mode == 'crop':
        photo(d, f, 21, 105)
        d.checkbox(f, 21, 317, True, 'Keep square', name='Keep square')
        d.text(f, 'Drag the square to crop. The crop is scaled to fit 128 × 128.', 21, 343,
               'Caption', 'Secondary', w=200, measure=False)
    elif mode == 'crop_free':
        photo_free(d, f, 21, 105)
        d.checkbox(f, 21, 317, False, 'Keep square', name='Keep square')
        d.focus_ring(f, 21, 315, 112, 20, r=4)
        d.text(f, 'Drag any edge. The emoji keeps this shape, centred in a square.', 21, 343,
               'Caption', 'Secondary', w=200, measure=False)
    else:  # gif
        box = d.frame(f, 'Animated GIF', 21, 105, 200, 200, fill='Canvas', stroke='Alert' if image_msg else 'Edge', r=8)
        d.custom(box, emoji, 48, 76, 76)
        d.text(f, 'GIF · 96 × 96 · 72 frames · 88 KiB' if image_msg else 'GIF · 96 × 96 · 42 frames · 88 KiB',
               21, 313, 'Caption', 'Secondary', w=210, measure=False)
    if image_msg:
        d.text(f, image_msg, 21, 337, 'Caption', 'Alert', w=200, measure=False, name='Image error')
    if mode != 'empty':
        preview(d, f, 241, 105, emoji)
    else:
        d.text(f, 'Preview', 241, 105, 'Control', 'Ink', measure=False)
        pv = d.frame(f, 'Preview', 241, 133, 258, 128, fill='Canvas', stroke='Edge', r=8)
        d.text(pv, 'Choose an image to see it in a message, the picker and a reaction.', 14, 14, 'Detail', 'Muted',
               w=230, measure=False)
    if mode != 'empty':
        d.button(f, 'Choose another image', 241, 273, w=180, kind='secondary')
    ny = 392
    d.text(f, 'Name', 21, ny, 'Control', 'Ink', measure=False)
    fld = d.field(f, 21, ny + 27, 478, name_value or '', state=name_state, prefix=':', suffix=':', name='Name')
    if name_state == 'focused':
        d.rect(fld, 'Caret', 12 + 8 + len(name_value or '') * 7.9, 11, 1.5, 20, fill='Ink')
    msg = name_msg or 'Letters, numbers, _, + or -. Starts and ends with a letter or number.'
    _, _, mh = d.text(f, msg, 21, ny + 75, 'Detail', 'Alert' if name_state == 'invalid' else 'Secondary', w=478,
                      name='Name help')
    d.rect(f, 'Divider', 0, H - 62, 520, 1, fill='Edge')
    if footer_msg:
        d.text(f, footer_msg, 21, H - 50, 'Detail', 'Alert', w=270, measure=False, name='Add error')
    d.button(f, 'Cancel', 316, H - 50, w=84, kind='panel', h=38)
    d.button(f, 'Add emoji', 408, H - 50, w=92, kind='primary' if can_add else 'disabled', h=38)
    return f


def limit_dialog(d, parent, x, y, name='Add emoji · server at its emoji limit'):
    f = dialog(d, parent, x, y, name, 'Add emoji', 'Night Shift · 1,000 of 1,000 emoji', 236)
    d.icon(f, 'alert', 21, 110, color='Alert', size=18)
    d.text(f, 'Night Shift has 1,000 emoji, the most it allows. Ask someone with Manage emoji to make room.',
           51, 107, 'Detail', 'Ink', w=448, measure=False, name='Limit message')
    d.rect(f, 'Divider', 0, 236 - 62, 520, 1, fill='Edge')
    d.button(f, 'OK', 416, 236 - 50, w=84, kind='primary', h=38)
    d.focus_ring(f, 416, 236 - 50, 84, 38)
    return f


def remove_dialog(d, parent, x, y, name='Remove :tapeloop:? · compact', emoji='tapeloop',
                  who='Mina added it on 2 Dec.'):
    f = d.frame(parent, name, x, y, 440, 316, fill='Canvas', stroke='Edge', r=12)
    d.text(f, f'Remove :{emoji}:?', 24, 22, 'Heading', 'Ink', measure=False)
    d.text(f, f'Messages that use it will show :{emoji}: as text. Reactions with it stay and show as text too.',
           24, 62, 'Detail', 'Secondary', w=392, measure=False)
    d.text(f, f'For 30 days only members with Manage emoji can add a new emoji named :{emoji}:.', 24, 114,
           'Detail', 'Ink', w=392, measure=False)
    d.text(f, f'{who} The image stops loading for everyone straight away.', 24, 166, 'Detail',
           'Secondary', w=392, measure=False)
    d.focus_ring(f, 24, 252, 192, 36)
    d.button(f, 'Keep emoji', 24, 252, w=192, kind='secondary')
    d.button(f, 'Remove emoji', 224, 252, w=192, kind='danger')
    return f


def validation_board(d, parent, x, y):
    rows = [
        ('Name', 'Fewer than 2 or more than 32 characters, or other characters', 'Use 2 to 32 letters, numbers, _, + or -.'),
        ('Name', 'Starts or ends with _, + or -, or has no letter', 'Start and end with a letter or number, and include at least one letter.'),
        ('Name', 'Already on this server', ':tapeloop: is already an emoji on Night Shift.'),
        ('Name', 'A standard emoji name', ':tada: is a standard emoji. Choose another name.'),
        ('Name', 'A reserved word', '“constructor” can’t be used as an emoji name.'),
        ('Name', 'Removed less than 30 days ago, without Manage emoji', ':old_logo: was removed on 1 Dec. Until 31 Dec only members with Manage emoji can use this name.'),
        ('Name', 'Removed less than 30 days ago, with Manage emoji (help, not an error)', 'Past messages and reactions that use :old_logo: will show this image.'),
        ('Image', 'WebP, SVG, animated PNG or not an image', 'Choose a PNG, JPEG or GIF. WebP, SVG and animated PNG aren’t supported.'),
        ('Image', 'Larger than the image size limit after scaling', 'This image is 214 KiB. Night Shift allows up to 128 KiB.'),
        ('Image', 'Under 32 px on its longer side', 'This image is 24 × 20 px. Use one at least 32 px on its longer side.'),
        ('Image', 'Animated GIF over 128 px on a side', 'Animated GIFs must be at most 128 × 128 px. This one is 240 × 240.'),
        ('Image', 'More frames than the limit', 'This GIF has 72 frames. Night Shift allows up to 50.'),
        ('Add emoji', 'The server reached its emoji limit while the dialog was open', 'Night Shift has 1,000 emoji, the most it allows. Ask someone with Manage emoji to make room.'),
        ('Add emoji', 'Add rate limit reached', 'You’ve added 30 emoji in the last 10 minutes. Try again at 18:52.'),
        ('Add emoji', 'Daily upload quota reached', 'You’ve reached today’s upload limit on Night Shift. Try again tomorrow.'),
        ('Add emoji', 'Permission removed while the dialog was open', 'You can no longer add emoji on Night Shift.'),
        ('Add emoji', 'Network or server failure', 'Couldn’t add :tapeloop:. Check the connection and try again.'),
    ]
    W = 1100
    f = d.frame(parent, 'Add emoji · validation messages', x, y, W, 100, fill='Canvas', stroke='Edge', r=12)
    d.text(f, 'Add emoji · validation messages', 24, 22, 'Heading', 'Ink', measure=False)
    _, _, dh = d.text(f, 'Shown under the field they concern in Alert, and announced. The dialog opens from Add emoji in '
                      'the emoji picker. Add emoji stays available until the server answers, except for errors the app '
                      'can check first.', 24, 54, 'Detail', 'Secondary', w=W - 48)
    yy = 54 + dh + 22
    for hdr, xx in [('WHERE', 24), ('WHEN', 140), ('MESSAGE', 520)]:
        d.text(f, hdr, xx, yy, 'Caption', 'Muted', measure=False)
    yy += 26
    for where, when, msg in rows:
        d.rect(f, 'Divider', 24, yy - 6, W - 48, 1, fill='Edge')
        d.text(f, where, 24, yy, 'Control', 'Ink', measure=False)
        _, _, h1 = d.text(f, when, 140, yy, 'Detail', 'Secondary', w=360)
        _, _, h2 = d.text(f, msg, 520, yy, 'Detail', 'Alert' if 'help' not in when else 'Secondary', w=W - 544)
        yy += max(h1, h2, 20) + 14
    d.set(f, height=yy + 10)
    return f


def role_editor(d, parent, x, y):
    f, m = d.dup(13329, parent, x, y, name='Create role · emoji and reaction permissions')
    m = {int(k): v for k, v in m.items()}
    d.strip_interactions(f)
    # shift everything from Moderation down by one row
    for c in d.children(f):
        g = d.get(c['id'], ['y'])
        if g['y'] >= 790:
            d.set(c['id'], y=g['y'] + 65)
    d.set(f, height=1417 + 65)

    def perm(px, py, title, desc, new=True):
        d.rect(f, 'Unchecked', px + 8, py + 2, 16, 16, fill='Canvas', stroke='Edge', r=3)
        d.text(f, title, px + 34, py, 'Control', 'Ink', measure=False)
        d.text(f, desc, px + 34, py + 21, 'Detail', 'Secondary', w=286, measure=False)
        if new:
            d.rect(f, 'New permission', px - 4, py - 6, 318, 70, stroke='Coral', r=8, sw=1)
    perm(24, 782, 'Create emoji', 'Add custom emoji and remove the ones you added.')
    perm(360, 782, 'Manage emoji', 'Remove any custom emoji and change emoji limits.')
    perm(360, 1276 + 65, 'Add reactions', 'React to messages; also requires View channel.')
    return f


def server_settings(d, parent, x, y, name, wide=False, invalid=False):
    f, cx, cw = sheet(d, parent, x, y, name, wide)
    yy = page_head(d, f, cx, cw, 'Server administration', 'Server settings')
    d.text(f, 'Reactions', cx, yy, 'Heading', 'Ink', measure=False)
    _, _, h = d.text(f, 'Limits for each message. Any number of members can add the same emoji. Lowering a limit keeps '
                        'reactions already on messages.', cx, yy + 34, 'Detail', 'Secondary', w=cw)
    yy += 34 + h + 18
    colw = (cw - 24) / 2
    a = limit_block(d, f, cx, yy, colw, 'Different emoji per message', '120' if invalid else '50', 'emoji',
                    'Enter a number from 1 to 100.' if invalid else '1 to 100', state='invalid' if invalid else 'filled')
    b = limit_block(d, f, cx + colw + 24, yy, colw, 'Reactions per member', '23', 'per message', '1 to 50')
    yy = max(a, b) + 22
    d.button(f, 'Save settings', cx, yy, w=130, kind='primary')
    d.text(f, 'The server operator sets each maximum.', cx + 146, yy + 8, 'Detail', 'Secondary', measure=False)
    return f


def build(d):
    x0, y0, x1, y1 = page_extent(d, PAGE_ADMIN)
    SX, SY = -40, y1 + 300
    sec = d.section(PAGE_ADMIN, 'Custom emoji · #78', SX, SY, 4000, 3600)
    d.review_label(sec, 40, 40)
    F = d.frames = getattr(d, 'frames', {})
    X = [40, 840, 1640, 2440, 3240]
    # row 1: entry point and the management page (Manage emoji only)
    F['a_list'] = admin_list(d, sec, X[0], 120, 'Server administration · Emoji entry · compact',
                             [('Invites', 'Create invitations for new members.'),
                              ('Members', 'Review members and take moderation actions.'),
                              ('Roles and permissions', 'Choose which tools each role can use.'),
                              ('Emoji', 'Remove custom emoji and change emoji limits.'),
                              ('Audit log', 'Review changes made on this server.')])
    F['a_manage'] = emoji_page(d, sec, X[1], 120, 'Emoji · Manage emoji · compact', False, True)
    F['a_wide'] = emoji_page(d, sec, X[2], 120, 'Emoji · Manage emoji · wide', False, True, wide=True,
                             focus_remove='tapeloop')
    F['a_full'] = emoji_page(d, sec, X[3] + 160, 120, 'Emoji · server at its limit · compact', False, True, full=True)
    labels = [(X[0], 'The Emoji row shows only with Manage emoji. Members add emoji from the picker.'),
              (X[1], 'Manage emoji: the whole set, Limits, and Remove on every emoji. No Add emoji here.'),
              (X[2], 'Wide sheet with keyboard focus on Remove :tapeloop:.'),
              (X[3] + 160, 'At the limit, Add emoji in the picker still opens the dialog, which shows the limit message.')]
    for xx, t in labels:
        d.text(sec, t, xx, 690, 'Detail', 'Ink', w=720, measure=False)
    # row 2: limits and removal
    F['a_limits'] = limits_page(d, sec, X[0], 780, 'Emoji limits · compact')
    F['a_limits_bad'] = limits_page(d, sec, X[1], 780, 'Emoji limits · value above the maximum · compact', invalid=True)
    F['a_remove'] = remove_dialog(d, sec, X[2], 780)
    # row 3: role editor
    Y4 = 1440
    F['a_roles'] = role_editor(d, sec, X[0], Y4)
    d.note(sec, X[1], Y4, 440, 'Role editor',
           'Create emoji and Manage emoji join the Server group as a fifth row. Add reactions fills the free place '
           'after Stream in Text and voice. The coral outlines mark the new rows for review only. A member who loses '
           'Create emoji can no longer remove the emoji they added.')
    d.sec_admin_emoji = sec
    fit(d, sec)

    # reactions section on the admin page
    x0, y0, x1, y1 = page_extent(d, PAGE_ADMIN)
    sec2 = d.section(PAGE_ADMIN, 'Reactions · #79', SX, y1 + 200, 2600, 900)
    d.review_label(sec2, 40, 40)
    F['a_react_compact'] = server_settings(d, sec2, 40, 120, 'Server settings · reaction limits · compact')
    F['a_react_bad'] = server_settings(d, sec2, 840, 120, 'Server settings · reaction limit above the maximum · compact',
                                       invalid=True)
    F['a_react_wide'] = server_settings(d, sec2, 1640, 120, 'Server settings · reaction limits · wide', wide=True)
    d.note(sec2, 40, 720, 720, 'Who sees this',
           'Server settings needs Manage server, as today; the page does not exist yet in the design file, so only its '
           'Reactions part is drawn. Add reactions is assigned in the role editor (see Custom emoji · #78 on this page) '
           'and in channel overrides.')
    d.sec_admin_react = sec2
    fit(d, sec2)


def add_flow(d, sec, X0, Y):
    """The Add emoji dialog, opened from the picker. Returns frames by key."""
    F = {}
    G = 600
    F['a_add_empty'] = add_dialog(d, sec, X0, Y, 'Add emoji · choose an image', mode='empty', name_state='empty',
                                  name_value='name', can_add=False)
    F['a_add_crop'] = add_dialog(d, sec, X0 + G, Y, 'Add emoji · crop kept square', mode='crop',
                                 name_value='tapeloop', name_state='focused')
    F['a_add_free'] = add_dialog(d, sec, X0 + 2 * G, Y, 'Add emoji · crop unlocked, image keeps its shape',
                                 mode='crop_free', emoji='lgtm', name_value='ship_it')
    F['a_add_gif'] = add_dialog(d, sec, X0 + 3 * G, Y, 'Add emoji · animated GIF', mode='gif', emoji='vinyl_spin',
                                name_value='vinyl_spin')
    Y2 = Y + 640
    F['a_add_held'] = add_dialog(d, sec, X0, Y2, 'Add emoji · name held after removal', mode='crop',
                                 emoji='tapeloop', name_value='old_logo', name_state='invalid',
                                 name_msg=':old_logo: was removed on 1 Dec. Until 31 Dec only members with Manage emoji '
                                          'can use this name.', can_add=False)
    F['a_add_frames'] = add_dialog(d, sec, X0 + G, Y2, 'Add emoji · too many frames', mode='gif',
                                   emoji='vinyl_spin', name_value='vinyl_spin',
                                   image_msg='This GIF has 72 frames. Night Shift allows up to 50.', can_add=False)
    F['a_add_rate'] = add_dialog(d, sec, X0 + 2 * G, Y2, 'Add emoji · added too many recently', mode='crop',
                                 name_value='mixtape',
                                 footer_msg='You’ve added 30 emoji in the last 10 minutes. Try again at 18:52.',
                                 can_add=False)
    F['a_valid'] = validation_board(d, sec, X0, Y2 + 640)
    return F
