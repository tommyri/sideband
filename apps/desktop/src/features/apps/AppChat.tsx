// The chat beside an app (#246): sealed until this member has added theirs.
import { ArrowLeft, Lock, LockOpen, MessageSquare, X } from 'lucide-react'
import { useCallback, useMemo } from 'react'
import type { BridgeAbout } from '../../lib/generated/BridgeAbout'
import { ParticipantAvatar } from '../channels/ParticipantAvatar'
import { usePostingStatus } from '../channels/usePostingStatus'
import { Chat } from '../chat/Chat'
import { unreadBadge, unreadLabel } from '../dm/model'
import { useVoiceStore } from '../voice/store'
import { hasChat, quoteOf, roundOf, showChat, useChatShown, type ChatPlace } from './chats'
import type { Raw } from './check'
import type { Rules } from './file'
import type { InstalledApp } from './installed'
import { usePeople } from './people'
import './app-chat.css'

const COUNTS = 'no one two three four five six seven eight nine ten'.split(' ')
const spelled = (count: number) => COUNTS[count] ?? String(count)
const FACES = 4

/** What the server tells everyone about the list that the chat follows. */
function useRound(server: string, app: InstalledApp) {
  const { data } = roundOf(app)
  const rules = app.rules!
  const { name, follows } = rules.chat!
  const list = rules.data![follows]!
  const held = data[follows] as Raw
  const who = held.who as string[] | null
  const people = usePeople(
    server,
    useMemo(() => (who ?? []).map((user) => ({ key: user, user, known: '' })), [who]),
  )
  const { open } = data.round as { open: boolean }
  return {
    name,
    list,
    open,
    count: who?.length ?? (held.count as number | null) ?? 0,
    people: [...people].map(([user, person]) => ({ ...person, user })),
    added: (held.mine as unknown[]).length > 0,
    one: list.one ?? 'entry',
  }
}

const listed = (names: string[]) => new Intl.ListFormat('en-GB').format(names)
const a = (word: string) => `${/^[aeiou]/i.test(word) ? 'an' : 'a'} ${word}`

export function AppChat({
  server,
  app,
  where,
  wide,
  connected,
}: {
  server: string
  app: InstalledApp
  where: ChatPlace
  /** The app shows beside it. Without room for both, the chat covers the app. */
  wide: boolean
  connected: boolean
}) {
  const rules = app.rules!
  const { data, chat } = roundOf(app)
  const { name, follows } = rules.chat!
  const one = rules.data![follows]!.one ?? 'entry'
  const drawAbout = useCallback(
    (about: BridgeAbout) => <Quoted {...{ server, rules, data, about }} />,
    [server, rules, data],
  )
  const user = useVoiceStore((s) => s.views[server]?.ownUserId) ?? ''
  const posting = usePostingStatus(server, connected ? user : undefined)
  const close = () => showChat(server, app.id, where, false)
  return (
    <section className="app-chat" aria-label={name}>
      <header>
        {!wide && (
          <button type="button" aria-label={`Back to ${app.name}`} title="Back" onClick={close}>
            <ArrowLeft size={20} aria-hidden="true" />
          </button>
        )}
        {chat ? <LockOpen size={16} aria-hidden="true" /> : <Lock size={16} aria-hidden="true" />}
        <h2 dir="auto">{name}</h2>
        {wide && (
          <button type="button" aria-label={`Close ${name.toLowerCase()}`} onClick={close}>
            <X size={20} aria-hidden="true" />
          </button>
        )}
      </header>
      {chat ? (
        <>
          <WhoReads server={server} app={app} />
          <Chat
            key={`${server}:${user}:${chat}`}
            {...{ server, connected, drawAbout, posting }}
            channel={chat}
            name={name}
            write={`Say something about this ${one}…`}
          />
        </>
      ) : (
        <Sealed server={server} app={app} />
      )}
    </section>
  )
}

/** Who can read what they write, so that nobody spoils it by mistake. */
function WhoReads({ server, app }: { server: string; app: InstalledApp }) {
  const { list, open, count, people, one } = useRound(server, app)
  if (list.see === 'everyone') return null
  const round = list.each === 1 ? one : 'round'
  return (
    <p className="app-chat-who">
      {open && (
        <span aria-hidden="true">
          {people.slice(0, FACES).map((person) => (
            <ParticipantAvatar
              key={person.user}
              server={server}
              user={person.user}
              name={person.name}
              avatar={person.member?.avatar ?? null}
            />
          ))}
        </span>
      )}
      {!open
        ? `This ${round} has closed. Everyone can read it.`
        : count > 1
          ? `Only the ${spelled(count)} who have added ${a(one)}`
          : `Only you have added ${a(one)} so far`}
    </p>
  )
}

function Sealed({ server, app }: { server: string; app: InstalledApp }) {
  const { name, list, open, count, people, added, one } = useRound(server, app)
  const chat = name.toLowerCase()
  const some = people.slice(0, people.length > FACES ? FACES - 1 : FACES).map(({ name }) => name)
  const rest = count - some.length
  const others = `${spelled(rest)} ${some.length ? 'more' : rest === 1 ? 'person' : 'people'}`
  const names = listed(rest > 0 ? [...some, others] : some)
  const words = !open
    ? [`No ${chat}`, `Nobody added ${a(one)}, so nobody could talk about it.`]
    : list.see === 'closed'
      ? [`${name} are sealed`, 'They open for everyone when the round closes.']
      : added
        ? [`No ${chat} yet`, `They start with the next ${one}.`]
        : !list.shows
          ? [`${name} are sealed`, `Add your ${one} to read along.`]
          : !count
            ? [`No ${chat} yet`, `Nobody has added ${a(one)}. Add yours to start.`]
            : [
                `${name} are sealed`,
                count === 1
                  ? `${upperFirst(names)} is already in. Add your ${one} to read along.`
                  : `${upperFirst(names)} are comparing ${chat}. Add your ${one} to read along.`,
              ]
  return (
    <div className="app-chat-sealed">
      {open && (
        <div className="app-chat-shapes" aria-hidden="true">
          {[0, 1, 2].map((at) => (
            <span key={at} />
          ))}
        </div>
      )}
      <span className="app-chat-lock" aria-hidden="true">
        <Lock size={26} />
      </span>
      <strong dir="auto">{words[0]}</strong>
      <p dir="auto">{words[1]}</p>
    </div>
  )
}
const upperFirst = (text: string) => text.charAt(0).toUpperCase() + text.slice(1)

/** What a message is about, above its words. */
function Quoted({
  server,
  rules,
  data,
  about,
}: {
  server: string
  rules: Rules
  data: Raw
  about: BridgeAbout
}) {
  const quote = useMemo(() => quoteOf(rules, data, about), [rules, data, about])
  const by = quote?.by ?? ''
  const person = usePeople(
    server,
    useMemo(() => [{ key: by, user: by, known: '' }], [by]),
  ).get(by)!
  if (!quote) return null
  return (
    <span className="app-quote">
      <ParticipantAvatar
        server={server}
        user={by}
        name={person.name}
        avatar={person.member?.avatar ?? null}
      />
      <span>
        <small dir="auto">
          {person.you ? 'You' : person.name} · {quote.what}
        </small>
        {quote.says && <span dir="auto">{quote.says}</span>}
      </span>
      {quote.value && <strong>{quote.value}</strong>}
    </span>
  )
}

/** Opens and closes the chat of an app that has one. */
export function AppChatButton({
  server,
  app,
  where,
}: {
  server: string
  app: InstalledApp
  where: ChatPlace
}) {
  const { open } = useChatShown(server, app.id, where)
  const { chat } = roundOf(app)
  const unread =
    useVoiceStore((s) => s.views[server]?.appChats?.find(({ id }) => id === chat)?.unreadCount) ?? 0
  const name = hasChat(app) ? app.rules!.chat!.name : undefined
  if (!name) return null
  const count = open ? 0 : unread
  return (
    <button
      type="button"
      className="workspace-panel-toggle"
      aria-label={name}
      title={name}
      aria-expanded={open}
      aria-description={count ? unreadLabel(count) : undefined}
      onClick={() => showChat(server, app.id, where, !open)}
    >
      <MessageSquare size={20} aria-hidden="true" />
      {count > 0 && (
        <span className="workspace-unread" aria-hidden="true">
          {unreadBadge(count)}
        </span>
      )}
    </button>
  )
}
