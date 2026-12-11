import { expect, it } from 'vitest'
import global from '../../styles.css?raw'
import chat from '../chat/chat.css?raw'
import admin from '../admin/emoji/emoji-admin.css?raw'
import picker from './picker/picker.css?raw'
import reactions from '../reactions/reactions.css?raw'
import limits from '../admin/reactions/reaction-limits.css?raw'
import toast from '../../components/toast.css?raw'

// Every stylesheet loads with the app, so a class one of these styles reaches
// whatever element of the others carries it: the picker's and the Manage
// emoji page's remove dialogs both used `emoji-remove-dialog`, and each got
// the other's columns, margins and background.
const classes = (css: string) =>
  new Set(
    [
      ...css
        .replace(/\/\*[\s\S]*?\*\//g, '')
        .replace(/(['"])(?:(?!\1).)*\1/g, '')
        .matchAll(/\.(-?[_a-zA-Z][\w-]*)/g),
    ].map((match) => match[1]!),
  )

// Shared on purpose: the app's own classes (`button`, `secondary`…), and the
// composer's Emoji tool, which the picker's stylesheet marks while it is open.
// The reaction row and its hidden Add reaction chip follow the chat's
// message (`chat-message`) by design.
const shared = new Set([...classes(global), 'chat-format-tools', 'compose-tool', 'chat-message'])

it('keeps the class names of the chat, picker, Manage emoji and reactions stylesheets apart', () => {
  const sheets = { chat, picker, admin, reactions, limits, toast }
  // Read as text, not left empty as tests leave stylesheets.
  for (const css of [chat, picker, admin, reactions]) expect(classes(css).size).toBeGreaterThan(20)
  for (const css of [limits, toast]) expect(classes(css).size).toBeGreaterThan(3)
  const owned = Object.entries(sheets).map(
    ([name, css]) => [name, [...classes(css)].filter((c) => !shared.has(c))] as const,
  )
  const overlaps = owned.flatMap(([name, mine], index) =>
    owned
      .slice(index + 1)
      .flatMap(([other, theirs]) =>
        mine.filter((c) => theirs.includes(c)).map((c) => `${name} and ${other}: .${c}`),
      ),
  )
  expect(overlaps).toEqual([])
})
