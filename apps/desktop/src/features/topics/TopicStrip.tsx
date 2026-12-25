import { useId, useState } from 'react'
import { Check } from 'lucide-react'
import type { BridgeTopic } from '../../lib/generated/BridgeTopic'
import { serverName } from '../../lib/serverName'
import { useAppStore } from '../../store/app-store'
import { usePreferences } from '../notifications/api'
import { silencedBy } from '../notifications/model'
import { openSettings } from '../settings/navigation'
import { setFollowed } from './follows'
import './topics.css'

/**
 * Follow, inside a card or in a box of its own below plain text. This row is
 * Sideband's: the sender only gives the topic its name.
 */
export function TopicStrip({
  server,
  own,
  channel,
  place,
  connected,
  topic,
  follows,
}: {
  server: string
  own: string
  channel: string
  /** The conversation in copy, such as “#general”. */
  place: string
  connected: boolean
  topic: BridgeTopic
  /** Undefined until it is known what this member follows. */
  follows: ReadonlySet<string> | undefined
}) {
  const says = useId()
  const [busy, setBusy] = useState(false)
  const [used, setUsed] = useState(false)
  // Holds only while nothing changed, here or on another device.
  const [failed, setFailed] = useState<{ following: boolean; words: string } | null>(null)
  const preferences = usePreferences()
  const label = useAppStore((s) => {
    const summary = s.servers.find(({ id }) => id === server)
    return summary ? serverName(summary) : 'This server'
  })
  const following = !!follows?.has(topic.id)
  const failure = failed && failed.following === following ? failed.words : ''
  const silence = following && preferences ? silencedBy(preferences, server, channel) : null
  const change = async () => {
    setUsed(true)
    setBusy(true)
    setFailed(null)
    try {
      await setFollowed(server, own, topic.id, !following)
    } catch (error) {
      const full = !following && (error as { code?: string } | null)?.code === 'server_6'
      setFailed({
        following,
        words: full
          ? 'You already follow 500 topics here.'
          : `Couldn’t ${following ? 'unfollow' : 'follow'}. Nothing changed.`,
      })
    } finally {
      setBusy(false)
    }
  }
  const words =
    failure ||
    (silence
      ? {
          dnd: 'Do not disturb is on, so you won’t be notified.',
          server: `${label} is muted, so you won’t be notified.`,
          channel: `${place} is set to None, so you won’t be notified.`,
        }[silence]
      : following
        ? `You’ll be notified about ${topic.name}`
        : `Get notified about ${topic.name}`)
  return (
    <div className="topic-strip" data-failed={!!failure || undefined}>
      <div>
        <p id={says} role={used ? 'status' : undefined} dir="auto">
          {words}
        </p>
        {silence && !failure && (
          <button
            type="button"
            className="card-more"
            onClick={() => openSettings('notifications', { atServer: silence !== 'dnd' })}
          >
            Change in Settings
          </button>
        )}
      </div>
      <button
        type="button"
        className="topic-follow"
        data-following={(following && !failure) || undefined}
        aria-describedby={says}
        title={following ? 'Unfollow' : undefined}
        disabled={!connected || busy}
        onClick={() => void change()}
      >
        {failure ? (
          'Try again'
        ) : following ? (
          <>
            <Check size={14} aria-hidden="true" />
            Following
          </>
        ) : (
          'Follow'
        )}
      </button>
    </div>
  )
}

/** The same row where there is nothing to follow yet. */
export function TopicPreview({ name }: { name: string }) {
  return (
    <div className="topic-strip">
      <div>
        <p dir="auto">Get notified about {name}</p>
      </div>
      <button type="button" className="topic-follow" aria-disabled="true">
        Follow
      </button>
    </div>
  )
}
