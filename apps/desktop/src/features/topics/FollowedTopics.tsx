import { useEffect, useState } from 'react'
import type { ChannelView } from '../../lib/generated/ChannelView'
import type { FollowedTopicView } from '../../lib/generated/FollowedTopicView'
import { loadFollows, setFollowed, useFollowed } from './follows'
import './topics.css'

/** Topics you follow, in notification settings. Every change is saved at once. */
export function FollowedTopics({
  server,
  label,
  own,
  channels,
  connected,
}: {
  server: string
  label: string
  own: string
  channels: ChannelView[]
  connected: boolean
}) {
  const follows = useFollowed(server, own, connected)
  // A row stays until the page closes, so a slip is easy to undo.
  const [rows, setRows] = useState<FollowedTopicView[]>()
  const [error, setError] = useState(false)
  const [busy, setBusy] = useState('')
  const [failed, setFailed] = useState('')
  const missing = !rows || [...(follows ?? [])].some((id) => !rows.some((row) => row.id === id))
  useEffect(() => {
    if (!connected || !missing || error) return
    let alive = true
    loadFollows(server, own).then(
      (now) => {
        if (!alive) return
        setRows((before = []) => [
          ...before.map((row) => now.find(({ id }) => id === row.id) ?? row),
          ...now.filter(({ id }) => !before.some((row) => row.id === id)),
        ])
      },
      () => alive && setError(true),
    )
    return () => {
      alive = false
    }
  }, [server, own, connected, missing, error])
  const change = async (topic: string, followed: boolean) => {
    setBusy(topic)
    setFailed('')
    try {
      await setFollowed(server, own, topic, followed)
    } catch {
      setFailed(topic)
    } finally {
      setBusy('')
    }
  }
  const where = ({ sender, channelId }: FollowedTopicView) => {
    const channel = channels.find(({ id }) => id === channelId)
    return channel ? `${sender} in ${channel.kind === 2 ? '#' : ''}${channel.name}` : sender
  }
  return (
    <section className="followed-topics" aria-labelledby="followed-topics-title">
      <h3 id="followed-topics-title">Topics you follow</h3>
      {error ? (
        <p role="alert">
          Couldn’t load the topics you follow.{' '}
          <button type="button" className="card-more" onClick={() => setError(false)}>
            Try again
          </button>
        </p>
      ) : !rows ? (
        <p role="status">
          {connected ? 'Loading topics…' : 'Connect to this server to see the topics you follow.'}
        </p>
      ) : !rows.length ? (
        <p>You don’t follow anything in {label} yet. Choose Follow on a card in chat.</p>
      ) : (
        <>
          <p>A new post counts as a mention, for you only. Nobody else can see this list.</p>
          <ul>
            {rows.map((row) => {
              const following = !!follows?.has(row.id)
              return (
                <li key={row.id} data-off={!following || undefined}>
                  <div>
                    <strong dir="auto">{row.name}</strong>
                    {failed === row.id ? (
                      <small role="alert">
                        Couldn’t {following ? 'unfollow' : 'follow'}. Nothing changed.
                      </small>
                    ) : (
                      <small dir="auto">{following ? where(row) : 'Not following'}</small>
                    )}
                  </div>
                  <button
                    type="button"
                    className="button secondary"
                    aria-label={`${following ? 'Unfollow' : 'Follow'} ${row.name}`}
                    disabled={!connected || !!busy}
                    onClick={() => void change(row.id, !following)}
                  >
                    {following ? 'Unfollow' : 'Follow'}
                  </button>
                </li>
              )
            })}
          </ul>
        </>
      )}
    </section>
  )
}
