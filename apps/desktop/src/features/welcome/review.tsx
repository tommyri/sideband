import { useTime } from '../display/time'
import { comparison, type Choices, type Change } from '../admin/settingsMerge'
import { SettingsConflict } from '../admin/SettingsConflict'
import {
  chats,
  version,
  sectionName,
  summary,
  type Block,
  type Page,
  type Publication,
  type Draft,
} from './model'
import type { ServerView } from '../../lib/generated/ServerView'

// An order choice never discards a retained block. A section added on the
// other side keeps a position even if its id isn't in the selected order.
function merge(opening: Publication, draft: Draft, latest: Publication, choices?: Choices<string>) {
  const { field, finish } = comparison<string>(version(latest), latest.fieldChanges, choices)
  const from = opening.page,
    mine = draft.page,
    remote = latest.page
  function pick<T>(key: string, base: T, local: T, next: T): T {
    const result = field(key, JSON.stringify(base), JSON.stringify(local), JSON.stringify(next))
    return JSON.parse(result) as T
  }
  const greeting = pick('greeting', from.greeting, mine.greeting, remote.greeting)
  // Compare the reference and alt text without copying a multi-megabyte preview.
  const selected = field(
    'cover',
    JSON.stringify(from.cover),
    JSON.stringify(mine.cover),
    JSON.stringify(remote.cover),
    undefined,
    !mine.cover || mine.cover.id === remote.cover?.id || !!draft.coverImage,
  )
  const chosen = selected === JSON.stringify(remote.cover) ? latest : draft
  const announcement = pick(
    'announcement',
    from.announcement,
    mine.announcement,
    remote.announcement,
  )
  const shortcuts = pick('shortcuts', from.shortcuts, mine.shortcuts, remote.shortcuts)
  const accent = pick('accent', from.accent, mine.accent, remote.accent)
  const order = pick('order', from.order, mine.order, remote.order)
  const sections: Page['sections'] = {}
  for (const id of new Set([
    ...Object.keys(from.sections),
    ...Object.keys(mine.sections),
    ...Object.keys(remote.sections),
  ])) {
    const section = pick(
      'section.' + id,
      from.sections[id] ?? null,
      mine.sections[id] ?? null,
      remote.sections[id] ?? null,
    )
    if (section) sections[id] = section
  }
  const positions = [...new Set([...order, ...Object.keys(sections)])].filter(
    (id) => ['introduction', 'announcement', 'shortcuts'].includes(id) || sections[id],
  )
  // A retained, replaced cover must be re-staged with this editor's credentials.
  const cover = chosen.page.cover
  const image = cover && cover.id !== remote.cover?.id ? { ...cover, id: '' } : cover
  return finish({
    page: {
      ...latest.page,
      greeting,
      cover: image,
      announcement,
      shortcuts,
      accent,
      order: positions,
      sections,
    },
    coverImage: chosen.coverImage,
  })
}
export function WelcomeReview({
  opening,
  draft,
  latest,
  apply,
  view,
  paused,
}: {
  opening: Publication
  draft: Draft
  latest: Publication
  apply: (next: Draft) => void
  view: ServerView
  paused: boolean
}) {
  const time = useTime()
  const names: Record<string, string> = {
    greeting: 'Greeting',
    cover: 'Cover image',
    announcement: 'Announcement',
    shortcuts: 'Shortcuts',
    accent: 'Accent',
    order: 'Section order',
  }
  const block = (id: string) =>
    draft.page.sections[id] ?? latest.page.sections[id] ?? opening.page.sections[id]
  function fieldLabel(key: string) {
    const item = block(key.slice('section.'.length))
    return names[key] ?? (item ? sectionName('', item) + ' · ' + summary(item) : 'Section')
  }
  function show(key: string, item: Change<string>['mine']) {
    const value = JSON.parse(String(item))
    if (key === 'cover') {
      if (!value) return 'No cover'
      const image = [draft, latest, opening].find((d) => d.page.cover?.id === value.id)?.coverImage
      return (
        <>
          {image && <img src={image} alt="" />}
          {value.alt}
        </>
      )
    }
    if (!value) return 'Empty'
    if (key === 'order')
      return (value as string[])
        .map((id) => (block(id) ? summary(block(id)!) : sectionName(id)))
        .join(' → ')
    if (key === 'shortcuts')
      return (
        (value as string[])
          .flatMap((id) =>
            chats(view)
              .filter((c) => c.id === id)
              .map((c) => (c.roomChat ? c.name + ' chat' : '#' + c.name)),
          )
          .join(', ') || 'Empty'
      )
    if (key === 'announcement') return value.title + ' · ' + value.body
    if (key.startsWith('section.')) {
      const b = value as Block
      if (b.kind === 'event')
        return [b.title, time.eventLabel(b.startsAtMs), b.zone, b.description].join(' · ')
      if (b.kind === 'resources')
        return b.buttons.map((x) => x.label + ' (' + x.url + ')').join(', ')
      return b.body
    }
    return String(value)
  }
  return (
    <SettingsConflict
      resource="Welcome page"
      change={latest.change ?? undefined}
      fieldLabel={fieldLabel}
      renderValue={show}
      compare={(choices) => merge(opening, draft, latest, choices)}
      apply={apply}
      paused={paused}
    />
  )
}
