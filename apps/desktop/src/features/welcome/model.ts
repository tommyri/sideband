import type { ServerView } from '../../lib/generated/ServerView'
import type { SettingsChangeView } from '../../lib/generated/SettingsChangeView'
import type { SettingsFieldChangeView } from '../../lib/generated/SettingsFieldChangeView'
import { invokeBridge } from '../../lib/tauri'
import { safeLink } from '../chat/rich-model'

export const accents = ['mint', 'lilac', 'sky', 'sand'] as const
export type Block =
  | { kind: 'text'; body: string }
  | { kind: 'resources'; buttons: { label: string; url: string }[] }
  | { kind: 'event'; title: string; description: string; startsAtMs: number; zone: string }
export type Page = {
  accent: (typeof accents)[number]
  greeting: string
  cover: { id: string; alt: string } | null
  announcement: { title: string; body: string } | null
  shortcuts: string[]
  sections: Record<string, Block>
  order: string[]
}
export type Publication = {
  revision: string
  page: Page
  author: string | null
  coverImage: string | null
  change: SettingsChangeView | null
  fieldChanges: SettingsFieldChangeView[]
}
export type Draft = Pick<Publication, 'page' | 'coverImage'>
type Update =
  { action: 'publish'; revision: string; page: Page } | { action: 'reset'; revision: string }
export const welcomePage = (serverId: string, update?: Update) =>
  invokeBridge<Publication>('welcome_page', { serverId, update: update ?? null })

// The revision alone cannot identify the reader's current shortcut projection.
export const version = (s: Publication) => s.revision + ':' + s.page.shortcuts.join(',')

export function chats(view: ServerView) {
  return view.channels.filter((c) => c.kind === 2 || c.roomChat)
}
export function generalChannel(channels: ServerView['channels']) {
  return channels.find((c) => c.kind === 2 && c.name.toLowerCase() === 'general')
}
export function username(view: ServerView) {
  return (
    view.ownIdentity?.username ?? view.members.find((m) => m.id === view.ownUserId)?.username ?? ''
  )
}
export function webLink(value: string) {
  const url = safeLink(value)
  return url && /^https?:\/\//i.test(value) && value.length <= 2048 && !/[\r\n\t]/.test(value)
    ? url
    : ''
}
export function hasContent(page: Page) {
  return !!(
    page.cover ||
    page.greeting.trim() ||
    page.announcement ||
    page.shortcuts.length ||
    Object.keys(page.sections).length
  )
}
export function sectionName(id: string, block?: Block) {
  if (block) return block.kind.charAt(0).toUpperCase() + block.kind.slice(1)
  return id.charAt(0).toUpperCase() + id.slice(1)
}
export function summary(block: Block) {
  switch (block.kind) {
    case 'text':
      return block.body.split('\n')[0]!.replace(/^#+\s*/, '')
    case 'resources':
      return block.buttons.length === 1 ? '1 button' : block.buttons.length + ' buttons'
    case 'event':
      return block.title
  }
}
export function same<T>(a: T, b: T) {
  return JSON.stringify(a) === JSON.stringify(b)
}
export function move<T>(list: T[], index: number, delta: number) {
  const copy = [...list]
  copy.splice(index + delta, 0, ...copy.splice(index, 1))
  return copy
}
