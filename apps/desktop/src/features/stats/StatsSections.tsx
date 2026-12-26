import { useState, type ReactNode } from 'react'
import { AtSign, Hash } from 'lucide-react'
import type { StatsEmoji } from '../../lib/generated/StatsEmoji'
import type { StatsMember } from '../../lib/generated/StatsMember'
import type { StatsSummary } from '../../lib/generated/StatsSummary'
import type { StatsWith } from '../../lib/generated/StatsWith'
import { ParticipantAvatar } from '../channels/ParticipantAvatar'
import '../channels/participant-avatar.css'
import { navigateMessage } from '../chat/navigation'
import { messageLink } from '../chat/rich-model'
import { useEmojiSet } from '../emoji/useEmojiSet'
import { ReactionEmoji } from '../reactions/ReactionEmoji'
import { useOpenable } from './openable'
import {
  busiest,
  days,
  duration,
  least,
  nameOf,
  number,
  pages,
  reactions,
  replies,
  shortDuration,
  times,
  useDateWords,
} from './words'

const FEW = 5
const weekdays = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun']

export const Avatar = ({ member }: { member: StatsMember }) => (
  <ParticipantAvatar server={member.server} user={member.id} name={nameOf(member)} />
)

export function People({ people }: { people: StatsSummary['people'] }) {
  const [all, setAll] = useState(false)
  const most = people[0]?.together
  if (!most) return null
  return (
    <section className="stats-people">
      <h2>Your people</h2>
      <ul>
        {(all ? people : people.slice(0, FEW)).map(({ member, together, pair }) => (
          <li key={member.server + member.id}>
            <Avatar member={member} />
            <div>
              <strong>{nameOf(member)}</strong>
              <span>
                {pair >= least ? `${duration(pair)} just the two of you` : 'Always with others'}
              </span>
            </div>
            <i style={{ width: `max(8px, ${(together / most) * 100}%)` }} />
            <b>{duration(together)}</b>
          </li>
        ))}
      </ul>
      {people.length > FEW && (
        <button className="home-link" onClick={() => setAll(!all)}>
          {all ? 'Show fewer people' : `Show all ${people.length} people`}
        </button>
      )}
    </section>
  )
}

export function Week({ week, voice }: { week: number[][]; voice: boolean }) {
  const words = useDateWords()
  const most = Math.max(...week.flat())
  const caption = busiest(week, words)
  if (!caption) return null
  return (
    <section className="stats-week">
      <h2>Your week</h2>
      <p>{caption}</p>
      <div aria-hidden="true">
        {week.map((hours, day) => [
          <small key={day}>{weekdays[day]}</small>,
          ...hours.map((amount, hour) => (
            <i
              key={`${day}-${hour}`}
              title={
                amount >= (voice ? least : 1)
                  ? `${weekdays[day]} ${words.hour(hour + 6)}: ` +
                    (voice ? duration(amount) : `${number(amount)} messages`)
                  : undefined
              }
              data-step={amount ? Math.ceil((amount / most) * 4) : undefined}
            />
          )),
        ])}
        <small />
        {[6, 12, 18, 24].map((hour) => (
          <small key={hour}>{words.time((hour % 24) * 60)}</small>
        ))}
      </div>
    </section>
  )
}

export function Talking({ talked, heard }: Pick<StatsSummary, 'talked' | 'heard'>) {
  const total = talked + heard
  if (total < least) return null
  const share = Math.round((talked / total) * 100)
  return (
    <section className="stats-talking">
      <h2>Talking</h2>
      <div aria-hidden="true">
        {talked > 0 && <i style={{ flexGrow: talked / total }} />}
        {heard > 0 && <i style={{ flexGrow: heard / total }} />}
      </div>
      <p>
        <strong>You {share}%</strong>
        <span>{talked ? duration(talked) : '0 min'}</span>
      </p>
      <p>
        <strong>Everyone you heard {100 - share}%</strong>
        <span>{heard ? duration(heard) : '0 min'}</span>
      </p>
    </section>
  )
}

type Figure = { name: string; value: string; note?: string | null } | null | false
/** Name, value and detail. Ones without a value are left out. */
function Figures({ items }: { items: Figure[] }) {
  return (
    <dl className="stats-figures">
      {items.map(
        (item) =>
          item && (
            <div key={item.name}>
              <dt>{item.name}</dt>
              <dd>{item.value}</dd>
              {item.note && <dd>{item.note}</dd>}
            </div>
          ),
      )}
    </dl>
  )
}

export function Moments({ summary }: { summary: StatsSummary }) {
  const words = useDateWords()
  const { night, fullest, streak, home, speech, lastOut, firstIn } = summary
  const items: Figure[] = [
    night && {
      name: 'Longest night',
      value: duration(night.amount),
      note:
        words.weekday(night.day) +
        (night.until === null ? '' : `, until ${words.time(night.until)}`),
    },
    fullest && {
      name: 'Fullest room',
      value: `${number(fullest.amount)} people`,
      note: [fullest.room, words.weekday(fullest.day)].filter(Boolean).join(', '),
    },
    streak && {
      name: 'Best streak',
      value: `${days(streak.amount)} in a row`,
      note: words.range(streak.day, streak.lastDay ?? streak.day),
    },
    home && {
      name: 'Home room',
      value: home.name,
      note: duration(home.time) + (home.server && ` in ${home.server}`),
    },
    speech && {
      name: 'Longest speech',
      value: shortDuration(speech.amount),
      note: words.weekday(speech.day) + (speech.room ? `, in ${speech.room}` : ''),
    },
    lastOut
      ? {
          name: 'Last one out',
          value: times(lastOut),
          note: firstIn ? `And first to arrive ${times(firstIn)}` : null,
        }
      : !!firstIn && { name: 'First to arrive', value: times(firstIn) },
  ]
  if (!items.some(Boolean)) return null
  return (
    <section className="stats-part stats-moments">
      <h2>Moments</h2>
      <Figures items={items} />
    </section>
  )
}

function CustomEmoji({ emoji, server }: { emoji: StatsEmoji; server: string }) {
  const set = useEmojiSet(server)
  return (
    <ReactionEmoji
      text={`:${emoji.text}:`}
      emoji={set.byName.get(emoji.text.toLowerCase())}
      size={20}
    />
  )
}
export const Emoji = ({ emoji }: { emoji: StatsEmoji }) =>
  emoji.server ? (
    <CustomEmoji emoji={emoji} server={emoji.server} />
  ) : (
    <ReactionEmoji text={emoji.text} emoji={undefined} />
  )

function Reactions({ emoji }: { emoji: StatsEmoji[] }) {
  if (!emoji.length) return null
  return (
    <div className="stats-reactions">
      <h3>Your reactions</h3>
      <ul>
        {emoji.map((item) => (
          <li key={`${item.server} ${item.text}`} aria-label={`${item.text}, ${times(item.count)}`}>
            <Emoji emoji={item} />
            <b>{number(item.count)}</b>
          </li>
        ))}
      </ul>
    </div>
  )
}

/** What others did with the member's messages, and the other way round. */
function Loved({ summary, profileId }: { summary: StatsSummary; profileId: string }) {
  const words = useDateWords()
  const loved = useOpenable(summary.loved, profileId)
  const { fan, cheered, replyBuddy } = summary
  const rows: [string, StatsWith | null, (count: number) => string][] = [
    ['Biggest fan', fan, (count) => `${reactions(count)} to you`],
    ['You cheer most for', cheered, reactions],
    ['Reply buddy', replyBuddy, (count) => `${replies(count)} between you`],
  ]
  return (
    <div className="stats-loved">
      {loved && (
        <div>
          <h3>Most loved message</h3>
          <p>
            {loved.direct ? <AtSign size={16} /> : <Hash size={16} />}
            <strong>
              {loved.name} · {words.day(loved.at)} · {reactions(loved.reactions)}
            </strong>
          </p>
          <button
            className="button"
            aria-label="Open the most loved message"
            onClick={() => navigateMessage(messageLink(loved.server, loved.channel, loved.id))}
          >
            Open
          </button>
        </div>
      )}
      <dl>
        {rows.map(
          ([title, pair, note]) =>
            pair && (
              <div key={title}>
                <dt>{title}</dt>
                <dd>
                  <Avatar member={pair.member} />
                  <strong>{nameOf(pair.member)}</strong>
                </dd>
                <dd>{note(pair.amount)}</dd>
              </div>
            ),
        )}
      </dl>
    </div>
  )
}

function writing({ words, replies: replied, replyBuddy }: StatsSummary): Figure[] {
  return [
    !!words && { name: 'Words', value: number(words), note: pages(words) },
    !!replied && {
      name: 'Replies',
      value: number(replied),
      // Includes the replies they got, which can be more than all of these.
      note:
        replyBuddy && replyBuddy.amount <= replied
          ? `${number(replyBuddy.amount)} with ${nameOf(replyBuddy.member)}`
          : null,
    },
  ]
}

export function Chat({ summary, profileId }: { summary: StatsSummary; profileId: string }) {
  if (!summary.messages && !summary.emoji.length && !summary.fan && !summary.cheered) return null
  return (
    <section className="stats-part stats-chat">
      <div>
        <h2>Chat</h2>
        <Figures
          items={[
            !!summary.messages && {
              name: 'Messages',
              value: number(summary.messages),
              note: `On ${days(summary.messageDays)}`,
            },
            ...writing(summary),
          ]}
        />
        <Reactions emoji={summary.emoji} />
      </div>
      <Loved summary={summary} profileId={profileId} />
    </section>
  )
}

/** Chat in a period without time in voice, where it is all there is. */
export function ChatOnly({ summary, profileId }: { summary: StatsSummary; profileId: string }) {
  const { files, links, gifs } = summary
  const total = files + links + gifs
  const kinds: [string, number][] = [
    ['links', links],
    ['files', files],
    ['GIFs', gifs],
  ]
  const main = kinds.find(([, count]) => count * 2 > total)
  const figures: ReactNode = (
    <Figures
      items={[
        ...writing(summary),
        !!total && {
          name: 'Links, files and GIFs',
          value: number(total),
          note: main && `Mostly ${main[0]}`,
        },
      ]}
    />
  )
  return (
    <>
      <section className="stats-chat-only">
        <h2>Chat</h2>
        <Loved summary={summary} profileId={profileId} />
      </section>
      <div className="stats-part">{figures}</div>
    </>
  )
}

export function Streams({ summary }: { summary: StatsSummary }) {
  const { shared, mostViewers, watched, watchedDays, favourite } = summary
  if (shared < least && watched < least) return null
  return (
    <section className="stats-part">
      <h2>Screen sharing</h2>
      <Figures
        items={[
          shared >= least && {
            name: 'Shared',
            value: duration(shared),
            note: mostViewers ? `Up to ${number(mostViewers)} watching` : null,
          },
          watched >= least && {
            name: 'Watched',
            value: duration(watched),
            note: `On ${days(Math.max(1, watchedDays))}`,
          },
          favourite && {
            name: 'Favourite channel',
            value: nameOf(favourite.member),
            note: `${duration(favourite.amount)} watched`,
          },
        ]}
      />
    </section>
  )
}
