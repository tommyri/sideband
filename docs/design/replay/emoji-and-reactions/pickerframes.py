from common import *
from chatkit import *
import reactions
import admin

SECS = [('Night Shift', CUSTOM), ('Recently used', RECENT), ('Smileys and people', SMILEYS)]


def light_conversation(d, f, compact=False):
    y = date_divider(d, f, d.shell['body_top'] + (6 if compact else 20), 'Today')
    m = message(d, f, y, 'Jules', '18:04', 'Count me in.')
    m = message(d, f, m['bottom'] + 24, 'Mina', '18:07', [
        'Soundcheck moved to 20:00 ', ('c', 'soundcheck'), ' see you in the Green Room.'])
    return m


def build(d):
    x0, y0, x1, y1 = page_extent(d, PAGE_CHAT)
    SX, SY = -40, y1 + 300
    sec = d.section(PAGE_CHAT, 'Emoji picker · #99', SX, SY, 4700, 3100)
    d.review_label(sec, 40, 40)
    F = d.frames = getattr(d, 'frames', {})

    # P1 desktop from composer
    f = desktop_shell(d, sec, 40, 120, 'Emoji picker · from the composer · desktop', composer_text='Soundcheck at 8 ',
                      emoji_open=True)
    light_conversation(d, f)
    picker(d, f, d.shell['emoji_x'] - 8, d.shell['composer_y'] - 8 - 420, 'Emoji picker · composer · desktop',
           sections=SECS, focus='search', footer=(None, 'Type to search. Arrow keys move through the grid.', None))
    F['p_desktop'] = f

    # P2 compact from composer
    f = compact_shell(d, sec, 1580, 120, 'Emoji picker · from the composer · compact', composer_text='Soundcheck at 8 ',
                      emoji_open=True)
    light_conversation(d, f, compact=True)
    picker(d, f, d.shell['emoji_x'] - 8, d.shell['composer_y'] - 8 - 420, 'Emoji picker · composer · compact',
           sections=SECS, focus='search', footer=(None, 'Type to search. Arrow keys move through the grid.', None))
    F['p_compact'] = f

    # picker states row
    X, Y, G = 2440, 120, 400
    p = picker(d, sec, X, Y, 'Emoji picker · keyboard in the grid', sections=SECS, focus='grid', active=(0, 0),
               tab='server', footer=(('c', 'tapeloop'), ':tapeloop:', 'Night Shift · Added by Mina'))
    F['p_grid'] = p
    p = picker(d, sec, X + G, Y, 'Emoji picker · search results', query='mic', focus='search',
               sections=[('Night Shift', [('c', 'mic_drop')]), ('Standard emoji', ['🎤', '🎧'])],
               active=(0, 0), tab=None,
               footer=(('c', 'mic_drop'), ':mic_drop:', 'Night Shift · Added by Alex · Enter to choose'))
    F['p_search'] = p
    p = picker(d, sec, X + 2 * G, Y, 'Emoji picker · no results', query='bassline', focus='search',
               sections=[(None, [])], empty=('No emoji match “bassline”. Try a shorter word, such as “bass”.', None),
               tab=None, footer=False)
    F['p_none'] = p
    p = picker(d, sec, X + 3 * G, Y, 'Emoji picker · images loading and failed', sections=[
        ('Night Shift', [('c', 'tapeloop'), ('c', 'nightshift'), ('loading', 'mic_drop'), ('loading', 'vinyl_spin'),
                         ('failed', 'lgtm'), ('loading', 'green_room'), ('loading', 'soundcheck')]),
        ('Smileys and people', SMILEYS)], focus='grid', active=(0, 4), tab='server',
        footer=(('failed', 'lgtm'), ':lgtm:', 'Image didn’t load. Choosing it still inserts :lgtm:.'))
    # mark the failed cell as the keyboard position
    F['p_loading'] = p

    Y2 = 640
    p = picker(d, sec, X, Y2, 'Emoji picker · default skin tone', sections=[('Smileys and people', SMILEYS),
               ('People and body', PEOPLE_TONED)], focus='none', tab='😀', tone_open=True,
               footer=(None, 'Applies to every emoji that has skin tones.', None))
    tone_menu(d, p, 128, 56)
    F['p_tone'] = p
    p = picker(d, sec, X + G, Y2, 'Emoji picker · skin tone for one emoji', sections=[
        ('People and body', PEOPLE_TONED), ('Smileys and people', SMILEYS)], focus='grid', active=(0, 8), tab='😀',
        footer=('👍🏽', ':thumbsup:', 'Shift+Enter or right-click for other skin tones'))
    tone_popover(d, p, 12, 111)
    F['p_tone_one'] = p
    p = picker(d, sec, X + 2 * G, Y2, 'Emoji picker · no custom emoji yet', sections=[
        ('Night Shift', []), ('Recently used', ['👍', '🎉', '😂', '🔥', '👀', '🙏', '💯', '🙌']),
        ('Smileys and people', SMILEYS)], focus='search', tab='server',
        empty=('Night Shift has no custom emoji yet. Add the first one with Add emoji.', None),
        footer=(None, 'Type to search. Arrow keys move through the grid.', None))
    F['p_empty'] = p
    p = picker(d, sec, X + 3 * G, Y2, 'Emoji picker · server without custom emoji', sections=[
        ('Recently used', ['👍', '🎉', '😂', '🔥', '👀', '🙏', '💯', '🙌']), ('Smileys and people', SMILEYS)],
        focus='search', tab='recent', tabs_without_server=True, add_emoji=False,
        footer=(None, 'Type to search. Arrow keys move through the grid.', None))
    F['p_nofeature'] = p

    # labels under the states
    labels = [(X, Y + 430, 'Night Shift comes first. The footer names the emoji and who added it.'),
              (X + G, Y + 430, 'Search matches names and keywords. Custom emoji rank first.'),
              (X + 2 * G, Y + 430, 'No match. The grid is replaced by one line of help.'),
              (X + 3 * G, Y + 430, 'Images load as they scroll into view. A failed image keeps its cell.'),
              (X, Y2 + 430, 'Default skin tone, chosen once. Stored on this device.'),
              (X + G, Y2 + 430, 'Another tone for one emoji, this time only.'),
              (X + 2 * G, Y2 + 430, 'Server has the feature but no emoji yet. Add emoji is in the footer.'),
              (X + 3 * G, Y2 + 430, 'Server without the custom-emoji feature: no Night Shift tab or section.')]
    for x, y, t in labels:
        d.text(sec, t, x, y, 'Detail', 'Ink', w=352, measure=False)

    # row 3: permissions for adding and removing custom emoji
    Y3 = 1160
    p = picker(d, sec, X, Y3, 'Emoji picker · without Create emoji', sections=SECS, focus='grid', active=(0, 2),
               tab='server', add_emoji=False,
               footer=(('c', 'mic_drop'), ':mic_drop:', 'Night Shift · Added by you'))
    F['p_nocreate'] = p
    p = picker(d, sec, X + G, Y3, 'Emoji picker · right-click your own emoji', sections=SECS, focus='grid',
               active=(0, 2), tab='server',
               footer=(('c', 'mic_drop'), ':mic_drop:', 'Night Shift · Added by you'))
    lx, ly = 16 + 2 * 40 + 20, 97 + 34 + 36
    picker_menu(d, p, lx, ly, 'mic_drop', remove=True, name='Emoji menu · your own emoji')
    F['p_rightclick'] = p
    F['p_remove'] = admin.remove_dialog(d, sec, X + 2 * G, Y3, name='Remove :mic_drop:? · from the picker',
                                        emoji='mic_drop', who='You added it on 3 Dec.')
    XA = X + 3 * G + 80   # clear of the 440 px Remove dialog
    F['p_added'] = picker(d, sec, XA, Y3, 'Emoji picker · after adding :tapeloop:', sections=SECS, focus='grid',
                          active=(0, 0), tab='server',
                          footer=(('c', 'tapeloop'), ':tapeloop:', 'Night Shift · Added by you'))
    d.text(sec, 'After Add emoji the dialog closes and the picker returns with the keyboard position on the new emoji. '
                'Enter inserts it.', XA, Y3 + 430, 'Detail', 'Ink', w=352, measure=False)
    XO = XA + G
    p = picker(d, sec, XO, Y3, 'Emoji picker · right-click someone else’s emoji', sections=SECS, focus='grid',
               active=(0, 6), tab='server',
               footer=(('c', 'soundcheck'), ':soundcheck:', 'Night Shift · Added by Owen'))
    picker_menu(d, p, 352 - 8 - 220, ly, 'soundcheck', name='Emoji menu · someone else’s emoji')
    F['p_rightclick_other'] = p
    d.text(sec, 'Someone else’s custom emoji, or your own without Create emoji: Copy only. Copy puts :soundcheck: on the '
                'clipboard, closes the menu and returns focus to the cell, with no toast.', XO, Y3 + 430, 'Detail',
           'Ink', w=352, measure=False)
    for x, t in [(X, 'Without Create emoji: no Add emoji. Right-click on any custom emoji, yours included, shows only '
                     'Copy.'),
                 (X + G, 'Right-click, Shift+F10 or the menu key on a custom emoji you added, with Create emoji: Copy, '
                         'then Remove. Standard emoji have no menu.'),
                 (X + 2 * G, 'Keep emoji is focused first. Removing returns focus to the picker grid.')]:
        d.text(sec, t, x, Y3 + 430, 'Detail', 'Ink', w=352 if x != X + 2 * G else 440, measure=False)

    # P3 reduced motion / notes
    d.note(sec, 40, 1120, 700, 'Reduced motion',
           'With the operating system’s reduced-motion setting on, animated emoji such as :vinyl_spin: show their first '
           'frame in the picker, the : suggestions, messages and reaction counters. A still frame cannot show the '
           'difference, so this is a note rather than a drawing.')
    d.sec_picker = sec
    fit(d, sec)
