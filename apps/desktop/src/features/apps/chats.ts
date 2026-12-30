// The chat beside an app (#246). It's behind the same seal as a list in the app:
// the server gives it to those who may read it, and to nobody else.
// docs/plan/notes/app-data.md#a-chat-behind-the-seal
import { create } from 'zustand'
import type { BridgeAbout } from '../../lib/generated/BridgeAbout'
import { useVoiceStore } from '../voice/store'
import { appPage } from '../channels/workspace'
import { draftKey, focusComposer, updateDraft } from '../chat/navigation'
import { isRaw, type Data, type Raw } from './check'
import type { Field, Rules } from './file'
import { roundIn, useApps, type InstalledApp } from './installed'

/** Where an app shows with its chat. */
export type ChatPlace = 'beside' | 'room'

interface Shown {
  /** What the member chose. Until then, it's open where there is room for both. */
  open?: boolean
  /** The app and the chat fit beside each other. */
  wide?: boolean
}
const useShown = create<Record<string, Shown>>(() => ({}))
const keyOf = (server: string, app: string, where: ChatPlace) =>
  JSON.stringify([server, app, where])
const set = (key: string, patch: Shown) =>
  useShown.setState((all) => ({ ...all, [key]: { ...all[key], ...patch } }))

export function useChatShown(server: string, app: string, where: ChatPlace) {
  const { open, wide = false } = useShown((s) => s[keyOf(server, app, where)]) ?? {}
  return { open: open ?? wide, wide }
}
export const showChat = (server: string, app: string, where: ChatPlace, open: boolean) =>
  set(keyOf(server, app, where), { open })
export const fitChat = (server: string, app: string, where: ChatPlace, wide: boolean) => {
  const key = keyOf(server, app, where)
  if (!!useShown.getState()[key]?.wide !== wide) set(key, { wide })
}

/** What the member looks at: the open round, or an earlier one. */
export const roundOf = (app: InstalledApp) => app.earlier ?? app

/** Goes to the app's own room, with the round that a card shows. */
export function openRoom(server: string, app: InstalledApp, day?: string) {
  if (!app.places.includes('room')) throw new Error('This app has no room of its own.')
  // The open one, if that is the day.
  if (day !== undefined) app.goTo?.(day)
  useVoiceStore.getState().select(server, appPage(app.id))
}

/** Starts a message about something in the app, where the member can see both. */
export function talkAbout(
  server: string,
  app: InstalledApp,
  where: 'card' | ChatPlace,
  about: BridgeAbout,
  day?: string,
) {
  const { chat } =
    (where !== 'card' ? roundOf(app) : day === undefined ? app : roundIn(app, day)) ?? app
  const user = useVoiceStore.getState().views[server]?.ownUserId
  if (!chat || !user) throw new Error('The chat isn’t open to this member.')
  updateDraft(draftKey(server, user, chat), { about })
  if (where === 'card') openRoom(server, app, day)
  showChat(server, app.id, where === 'card' ? 'room' : where, true)
  // When it was open already. A chat that opens takes the keyboard by itself.
  requestAnimationFrame(() => focusComposer(document.querySelector('.app-chat')))
}

/** Opens the app that `channel` is the chat of. `false` when it's another channel. */
export function openAppChat(server: string, channel: string): boolean {
  const app = useApps
    .getState()
    .apps[server]?.find((app) => app.chat === channel || app.earlier?.chat === channel)
  if (!app?.places.includes('room')) return false
  if (app.earlier && app.earlier.chat !== channel) app.goTo?.(null)
  showChat(server, app.id, 'room', true)
  useVoiceStore.getState().select(server, appPage(app.id))
  return true
}

/** What a message is about, in the words of the app. */
export interface Quote {
  /** Whose it is. */
  by: string
  what: string
  says: string
  value: string
}

/** Nothing when it isn't there any more, or this version of the app has no such list. */
export function quoteOf(rules: Rules, data: Raw, { list, id, row }: BridgeAbout): Quote | null {
  const about = rules.data?.[list]
  const held = data[list]
  const all = held && isRaw(held) ? held.all : null
  const entry = Array.isArray(all)
    ? all.find((one): one is Raw => isRaw(one) && one.id === id)
    : undefined
  if (!about || typeof entry?.by !== 'string') return null
  const { by } = entry
  if (row === null) return { by, what: upper(about.one ?? 'entry'), ...said(about.list, entry) }
  const [name, field] = Object.entries(about.list).find(([, field]) => field.rows) ?? []
  const rows = name ? entry[name] : null
  const chosen = Array.isArray(rows) ? rows[row] : null
  if (!field?.of || !chosen || !isRaw(chosen)) return null
  return { by, what: `${upper(field.one ?? 'row')} ${row + 1}`, ...said(field.of, chosen) }
}

const upper = (word: string) => word.charAt(0).toUpperCase() + word.slice(1)

/** The first words in it, and the first number. */
function said(fields: Record<string, Field>, values: Raw) {
  const first = (wanted: (field: Field, value: Data) => boolean) => {
    const name = Object.keys(fields).find((name) => wanted(fields[name]!, values[name] ?? null))
    return name === undefined ? '' : String(values[name])
  }
  return {
    says: first((field, value) => !!(field.text || field.pick) && !!value),
    value: first((field, value) => !!field.number && value !== null),
  }
}

/** The server has checked the rules, but not what this version of Sideband knows. */
export function hasChat({ rules, data }: InstalledApp) {
  const follows = rules?.chat?.follows
  const held = follows ? data[follows] : null
  return !!held && isRaw(held) && !!data.round && !!rules?.data?.[follows!]
}
