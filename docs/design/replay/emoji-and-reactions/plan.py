from common import *

CUSTOM = ('Custom emoji · #78', [
    ('In messages',
     'A custom emoji is an image the size of the text line, with :name: as its text alternative. Screen readers read '
     '“:soundcheck:”. Inline emoji are not tab stops. Hover shows the name and who added it after the usual tooltip '
     'delay. A removed custom emoji stays as the text :name:. Copying a message gives :name:.'),
    (': suggestions',
     'Typing : opens the existing completions list above the composer, with custom emoji first and the server name on '
     'the right. Up and Down move the active option while focus stays in the message field. Enter or Tab inserts '
     ':name: and a space. Escape closes the list and keeps the text. The field reports the active option, for example '
     '“:tapeloop:, Night Shift, 1 of 5”.'),
    ('Emoji page (Manage emoji only)',
     'Under Server administration, shown only to members with Manage emoji. Tab order: Back to Server administration, '
     'Limits, then Remove on each emoji in list order. Each row reads “:tapeloop:, added by Mina, 2 December”. Remove '
     'is named “Remove :tapeloop:”. There is no Add emoji here.'),
    ('Add emoji dialog',
     'Opens from Add emoji in the picker. Focus starts on Choose image. Then the crop, Keep square, Choose another '
     'image, Name, Cancel and Add emoji. Keep square is a checkbox, on at first; turning it off lets each edge move on '
     'its own. On the crop, arrow keys move it by 1 px and Shift plus an arrow by 10 px; + and − resize it. Enter in '
     'Name adds the emoji. Escape closes the dialog, discards the image and returns focus to Add emoji in the picker. '
     'After adding, the picker shows the new emoji under the keyboard position. An error appears under its field, the '
     'field is marked invalid and describes the message, and focus moves to the first field with an error. Errors only '
     'the server can report appear above the buttons and are announced.'),
    ('At the emoji limit',
     'Add emoji stays in the picker, and the footer says “Night Shift is at its limit of 1,000 emoji.” Add emoji opens a '
     'short dialog with the limit message and OK, which has focus. OK or Escape returns focus to Add emoji. The message '
     'is the dialog’s description, so it is read when the dialog opens.'),
    ('Remove dialog',
     'From the emoji page, or from Remove in the picker’s menu on an emoji you added (Create emoji only). Focus starts '
     'on Keep emoji. Escape keeps it. Remove emoji removes it and returns focus to the next Remove in the list, or to '
     'the picker grid. The removal is announced: “:tapeloop: removed”.'),
    ('Emoji limits',
     'Each field has its label, unit and allowed range as its description. A value above the operator maximum shows '
     '“Enter a number from 1 to 512.” under the field. Save limits moves focus to the first invalid field instead of '
     'saving.'),
    ('Role editor',
     'Create emoji and Manage emoji are checkboxes in the Server group, after Create channels. Add reactions is in Text '
     'and voice, after Stream. They follow the existing checkbox order and names.'),
])

PICKER = ('Emoji picker · #99', [
    ('Opening',
     'The Emoji button in the composer opens the picker above it. The button is named “Emoji” and reports expanded or '
     'collapsed. Format › Emoji keeps inserting : as it does today. Focus moves to Search when the picker opens.'),
    ('Tab order',
     'Search, Skin tone, category tabs as one tab stop, the grid as one tab stop, then Add emoji when you have Create '
     'emoji. Left and Right move between category tabs; choosing one scrolls the grid to that section and puts the '
     'keyboard position on its first emoji. Night Shift, the server’s own section, comes first.'),
    ('Custom emoji menu',
     'Right-click, Shift+F10 or the menu key on any custom emoji opens a menu. “Copy :soundcheck:” is on every custom '
     'emoji. “Remove :mic_drop:”, in Alert, follows it only on an emoji you added and only while you have Create emoji; '
     'it asks for confirmation. Focus starts on the first item; Up and Down move, Enter chooses, Escape closes the menu '
     'and returns focus to the cell. Copy puts :name: on the clipboard as text, closes the menu and returns focus to the '
     'cell. There is no toast; screen readers hear “Copied :soundcheck:”. Standard emoji have no menu: a right-click on '
     'one with skin tones opens the skin-tone choice, as before.'),
    ('In the grid',
     'Arrow keys move one emoji at a time and continue across section headings. Home and End go to the start and end of '
     'a row. Page Up and Page Down move one section. Enter or Space chooses. Shift+Enter, or a right-click, opens other '
     'skin tones for that emoji. Typing a letter moves focus to Search and types it. The footer shows the emoji under '
     'the keyboard position or the pointer.'),
    ('In Search',
     'Results update as you type. Down moves into the results. Enter chooses the first result. The result count is '
     'announced politely: “3 emoji” or “No emoji match bassline”.'),
    ('Choosing and Escape',
     'From the composer, choosing inserts the emoji at the caret, closes the picker and returns focus to the message '
     'field. Escape closes the skin tone menu first, then the picker, and returns focus to the Emoji button.'),
    ('Screen-reader names',
     'The grid is labelled “Emoji”. Section headings are row headers. A standard emoji reads its name, for example '
     '“thumbs up, medium skin tone”. A custom emoji reads “:tapeloop:, Night Shift”. A cell whose image is loading reads '
     '“:mic_drop:, loading”; a failed one reads “:lgtm:, image didn’t load”.'),
    ('Stored choices',
     'Recently used is remembered for each server, newest first. The default skin tone is kept on this device and '
     'applies in the picker and in the : suggestions.'),
    ('Reduced motion',
     'With reduced motion on, animated custom emoji show their first frame here, in the suggestions, in messages and in '
     'reaction counters.'),
])

REACT = ('Reactions · #79', [
    ('Counters',
     'Each counter is a toggle button. Enter or Space adds or removes your reaction. A counter you added reports pressed. '
     'The name gives the emoji, the count and whether it includes you: “fire, 4 reactions, including yours”. A removed '
     'custom emoji reads “:old_logo:, 2 reactions, removed emoji”.'),
    ('Focus order',
     'The reaction row is one tab stop after the message. Left and Right move between counters and Add reaction; Home '
     'and End go to the first and last. Wrapped rows keep the same order.'),
    ('Who reacted',
     'Shows on hover after the tooltip delay and at once on keyboard focus: up to 10 names, then “and 14 others”. '
     'Escape hides it without moving focus. Its text is the counter’s description, so screen readers read it after the '
     'name. With more than 10 names, “and 14 others” is a link: the pointer can move onto the popover, and Tab from '
     'the focused counter moves to the link before leaving the row. Enter opens the full list.'),
    ('Everyone who reacted',
     'A dialog listing everyone, grouped by emoji in counter order, with members who left marked. Focus starts on the '
     'first group heading; Tab and arrow keys move through groups. Escape or Close returns focus to the counter.'),
    ('Add reaction',
     'The hover toolbar button and the message menu item are both named “Add reaction” and open the same picker under '
     'the message, with focus in Search. Choosing adds the reaction, closes the picker and returns focus to where it '
     'opened. Escape does the same without adding. Choosing an emoji you already added leaves it as is.'),
    ('Announcements',
     'Your own change is announced politely: “Added fire” or “Removed fire”. Changes by others update the counters '
     'without an announcement.'),
    ('When adding fails',
     'The counter rolls back and a toast in the bottom-right corner of the window says why: 24 px from the right '
     'edge and 16 px above the composer’s top edge, so it never covers Send. It is announced as a status, does not take '
     'focus, and leaves after 8 seconds, longer while hovered or focused. Close or Escape (while it has focus) '
     'dismisses it.'),
    ('Without Add reactions',
     'Counters you did not add stay focusable so who reacted can still be read, but they are not toggle buttons and '
     'Enter does nothing. Their description adds “You can’t add reactions in #announcements.” Your own counters stay '
     'toggle buttons, because removing your own reaction is always allowed. The toolbar and message menu have no Add '
     'reaction.'),
    ('Reaction limits',
     'Two number fields with label, unit and range. Above the maximum, the field shows the range in Alert and Save '
     'settings moves focus to it.'),
])


def board(d, parent, x, y, title, items):
    f = d.frame(parent, 'Interaction · ' + title, x, y, 760, 100, fill='Panel', stroke='Edge', r=12)
    d.text(f, title, 32, 24, 'Room', 'Ink', measure=False)
    yy = 76
    for head, body in items:
        d.text(f, head, 32, yy, 'Heading', 'Ink', measure=False)
        _, _, h = d.text(f, body, 32, yy + 32, 'Detail', 'Secondary', w=694)
        yy += 32 + h + 28
    d.set(f, height=yy + 8)
    return f, yy + 8


def build(d):
    x0, y0, x1, y1 = page_extent(d, PAGE_PLAN)
    sec = d.section(PAGE_PLAN, 'Emoji and reactions · #78 #99 #79', -40, y1 + 160, 2480, 200)
    d.review_label(sec, 40, 40)
    hs = []
    F = d.frames = getattr(d, 'frames', {})
    for i, (title, items) in enumerate([CUSTOM, PICKER, REACT]):
        f, h = board(d, sec, 40 + i * 800, 120, title, items)
        hs.append(h)
        F['plan_' + str(i)] = f
    d.set(sec, height=120 + max(hs) + 40)
