import { useEffect, useState, type ReactNode } from 'react'
import { loadMemberPhoto } from './details'
import { useVoiceStore } from '../voice/store'

type Source = { serverId: string; memberId: string; avatarId: string }
type Entry = { requests: number; image: Promise<string> }

// A visible picture may appear in several places. Share one transfer only
// while mounted and never reuse it across accounts, servers or avatar ids.
const images = new Map<string, Entry>()
const waiting: (() => void)[] = []
let active = 0

async function load(key: string, source: Source) {
  if (active >= 4) await new Promise<void>((resolve) => waiting.push(resolve))
  else active++
  try {
    if (!images.has(key)) return ''
    return await loadMemberPhoto(source)
  } catch {
    return ''
  } finally {
    const next = waiting.shift()
    if (next) next()
    else active--
  }
}

/** The member's current photo as a data URL, or '' while there is none to show. */
// eslint-disable-next-line react-refresh/only-export-components
export function useMemberPhoto(server: string, user: string, avatar?: string | null) {
  const account = useVoiceStore((s) => s.views[server]?.ownUserId)
  // A viewer slate can be mounted before the corresponding member arrives.
  const source = useVoiceStore((s) =>
    avatar === undefined
      ? s.views[server]?.members.find((m) => m.id === user && !m.deleted)?.avatarId
      : avatar,
  )
  const id = account && source ? JSON.stringify([server, account, user, source]) : ''
  const [loaded, setLoaded] = useState({ id: '', url: '' })
  useEffect(() => {
    if (!id || !source) return
    let current = true
    let entry = images.get(id)
    if (!entry) {
      entry = {
        requests: 0,
        image: Promise.resolve().then(() =>
          load(id, { serverId: server, memberId: user, avatarId: source }),
        ),
      }
      images.set(id, entry)
    }
    entry.requests++
    void entry.image.then((url) => {
      if (current) setLoaded({ id, url })
    })
    return () => {
      current = false
      if (--entry.requests === 0) images.delete(id)
    }
  }, [id, server, user, source])
  // Never show the previous member, account or photo while the next one loads.
  return {
    url: id && loaded.id === id ? loaded.url : '',
    discard: () => setLoaded({ id, url: '' }),
  }
}

export function MemberPhoto({
  server,
  user,
  avatar,
  children,
}: {
  server: string
  user: string
  avatar?: string | null
  children: ReactNode
}) {
  const { url, discard } = useMemberPhoto(server, user, avatar)
  return url ? (
    <img className="member-photo" src={url} alt="" draggable={false} onError={discard} />
  ) : (
    children
  )
}
