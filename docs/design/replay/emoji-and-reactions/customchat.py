from common import *
from chatkit import *
import admin

SUGG = [(('c', 'tapeloop'), ':tapeloop:', 'Night Shift'), ('🎉', ':tada:', None), ('🌮', ':taco:', None),
        ('🚕', ':taxi:', None), ('🥡', ':takeout_box:', None)]


def build(d):
    x0, y0, x1, y1 = page_extent(d, PAGE_CHAT)
    SX, SY = -40, y1 + 300
    sec = d.section(PAGE_CHAT, 'Custom emoji · #78', SX, SY, 4700, 1900)
    d.review_label(sec, 40, 40)
    F = d.frames = getattr(d, 'frames', {})

    # C1 inline rendering, desktop
    f = desktop_shell(d, sec, 40, 120, 'Custom emoji in messages · desktop')
    y = date_divider(d, f, d.shell['body_top'] + 20, 'Yesterday')
    m = message(d, f, y, 'Mina', '19:42', ['Rough mix is up ', ('c', 'tapeloop'), ' and the room mics caught everything.'])
    m = message(d, f, m['bottom'] + 24, 'Owen', '19:48', ['Type ', ('code', ':tapeloop:'), ' or pick it in the emoji picker ',
                                                       ('c', 'tapeloop'), ('c', 'vinyl_spin'), ('c', 'nightshift')])
    y = date_divider(d, f, m['bottom'] + 24, 'Today')
    m = message(d, f, y, 'Jules', '18:04', ['Looks good to me ', ('c', 'lgtm')])
    m = message(d, f, m['bottom'] + 24, 'Alex', '18:05', 'Who remembers :old_logo:? Mina removed it last week.')
    m = message(d, f, m['bottom'] + 24, 'Mina', '18:07', ['Soundcheck moved to 20:00 ', ('c', 'soundcheck'),
                                                       ' see you in the Green Room ', ('c', 'green_room')])
    sx, sy = m['spots']['soundcheck']
    d.tooltip(f, m['x'] + sx - 20, m['y'] + sy + 30, [(':soundcheck:', 'Control', 'Ink'), ('Added by Owen', 'Caption', 'Secondary')],
              w=150, name='Custom emoji tooltip')
    F['c_desktop'] = f
    d.note(sec, 1520, 120, 420, 'What to look for',
           '22 px images sit on the Body line. :lgtm: is 2:1 and stays centred in its square box. '
           'In a code span :tapeloop: stays text. :old_logo: was removed, so Alex’s message shows the name as typed. '
           ':vinyl_spin: is animated, and shows its first frame when reduced motion is on. Hover shows the name and who '
           'added it; screen readers read “:soundcheck:”.')

    # C2 : suggestions compact
    f = compact_shell(d, sec, 2060, 120, 'Custom emoji · : suggestions · compact', composer_text='Rough mix sounds :ta')
    y = date_divider(d, f, d.shell['body_top'] + 6, 'Today')
    m = message(d, f, y, 'Jules', '18:04', ['Looks good to me ', ('c', 'lgtm')])
    hh = 32 + len(SUGG) * 36 + 6
    suggestions(d, f, 18, d.shell['composer_y'] - 8 - hh, 724, SUGG, query=':ta', name=': suggestions · compact')
    F['c_sugg_compact'] = f

    # C3 : suggestions desktop
    f = desktop_shell(d, sec, 2920, 120, 'Custom emoji · : suggestions · desktop', composer_text='Rough mix sounds :ta')
    y = date_divider(d, f, d.shell['body_top'] + 20, 'Today')
    m = message(d, f, y, 'Jules', '18:04', ['Looks good to me ', ('c', 'lgtm')])
    suggestions(d, f, 364, d.shell['composer_y'] - 8 - hh, 1016, SUGG, query=':ta', name=': suggestions · desktop')
    F['c_sugg_desktop'] = f

    # C4 plain-text places: reply preview
    f = d.frame(sec, 'Custom emoji as text · reply preview', 2060, 820, 760, 150, fill='Canvas')
    comp = d.frame(f, 'Message composer', 18, 24, 724, 106, fill='Panel', stroke='Edge', r=12)
    d.icon(comp, 'reply', 14, 14, color='Mint')
    d.text(comp, 'Replying to Mina', 42, 10, 'Caption', 'Mint', measure=False)
    d.text(comp, 'Rough mix is up :tapeloop: and the room mics caught everything.', 158, 10, 'Detail', 'Secondary',
           measure=False)
    d.rect(comp, 'Divider', 12, 40, 700, 1, fill='Edge')
    d.inst(C['attach'], comp, 8, 54)
    d.inst(C['format'], comp, 48, 54)
    d.inst(d.comp['Emoji'], comp, 88, 54)
    d.rect(comp, 'Toolbar divider', 134, 61, 1, 26, fill='Edge')
    d.text(comp, 'Message #general', 150, 63, 'Body', 'Muted', measure=False)
    d.inst(C['send_empty'], comp, 627, 54)
    d.note(sec, 2920, 1060, 420, 'Plain-text places',
           'Reply previews, notifications and search snippets show :name: as text, like the reply bar here. '
           'Copying a message or a selection gives :name: as well.')
    # C5 add flow, opened from Add emoji in the picker
    f = compact_shell(d, sec, 40, 1160, 'Add emoji · opened from the picker · compact')
    y = date_divider(d, f, d.shell['body_top'] + 6, 'Today')
    message(d, f, y, 'Jules', '18:04', ['Looks good to me ', ('c', 'lgtm')])
    scrim(d, f, 760, 600)
    admin.add_dialog(d, f, 120, 20, 'Add emoji', mode='crop', name_value='tapeloop', name_state='focused')
    F['c_add_context'] = f
    d.note(sec, 40, 1800, 760, 'Where Add emoji lives',
           'Add emoji is in the emoji picker only, for members with Create emoji. It opens this dialog over the '
           'conversation; adding returns to the picker with the new emoji under the keyboard position. The emoji page '
           'under Server administration is for Manage emoji and has no Add emoji.')
    F.update(admin.add_flow(d, sec, 900, 1160))

    # C6 the server is at its emoji limit: the picker still offers Add emoji, which explains the limit
    LIMIT_FOOT = (None, 'Night Shift is at its limit of 1,000 emoji.', None)
    f = compact_shell(d, sec, 40, 3400, 'Emoji picker · server at its emoji limit · compact',
                      composer_text='Soundcheck at 8 ', emoji_open=True)
    y = date_divider(d, f, d.shell['body_top'] + 6, 'Today')
    message(d, f, y, 'Jules', '18:04', 'Count me in.')
    picker(d, f, d.shell['emoji_x'] - 8, d.shell['composer_y'] - 8 - 420, 'Emoji picker · at the limit',
           sections=[('Night Shift', CUSTOM), ('Recently used', RECENT), ('Smileys and people', SMILEYS)],
           focus='none', footer=LIMIT_FOOT, add_focus=True)
    F['c_limit_picker'] = f
    f = compact_shell(d, sec, 900, 3400, 'Add emoji · server at its emoji limit · compact',
                      composer_text='Soundcheck at 8 ')
    y = date_divider(d, f, d.shell['body_top'] + 6, 'Today')
    message(d, f, y, 'Jules', '18:04', 'Count me in.')
    scrim(d, f, 760, 600)
    admin.limit_dialog(d, f, 120, 182, name='Add emoji · at the limit')
    F['c_limit_dialog'] = f
    f = desktop_shell(d, sec, 40, 4100, 'Emoji picker · server at its emoji limit · desktop',
                      composer_text='Soundcheck at 8 ', emoji_open=True)
    y = date_divider(d, f, d.shell['body_top'] + 20, 'Today')
    message(d, f, y, 'Jules', '18:04', 'Count me in.')
    picker(d, f, d.shell['emoji_x'] - 8, d.shell['composer_y'] - 8 - 420, 'Emoji picker · at the limit',
           sections=[('Night Shift', CUSTOM), ('Recently used', RECENT), ('Smileys and people', SMILEYS)],
           focus='none', footer=LIMIT_FOOT, add_focus=True)
    F['c_limit_picker_desktop'] = f
    f = desktop_shell(d, sec, 1580, 4100, 'Add emoji · server at its emoji limit · desktop',
                      composer_text='Soundcheck at 8 ')
    y = date_divider(d, f, d.shell['body_top'] + 20, 'Today')
    message(d, f, y, 'Jules', '18:04', 'Count me in.')
    scrim(d, f, 1440, 900)
    admin.limit_dialog(d, f, 460, 332, name='Add emoji · at the limit')
    F['c_limit_dialog_desktop'] = f
    d.note(sec, 1700, 3400, 600, 'At the emoji limit',
           'Add emoji stays in the picker so members learn why they can’t add one. It opens this short dialog instead '
           'of the add flow. The management page for Manage emoji shows the same limit with Remove and Limits.')
    d.sec_custom = sec
    fit(d, sec)
