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

function Picture({
  id,
  serverId,
  memberId,
  avatarId,
  children,
}: Source & { id: string; children: ReactNode }) {
  const [url, setUrl] = useState('')
  useEffect(() => {
    let current = true
    let entry = images.get(id)
    if (!entry) {
      entry = {
        requests: 0,
        image: Promise.resolve().then(() => load(id, { serverId, memberId, avatarId })),
      }
      images.set(id, entry)
    }
    entry.requests++
    void entry.image.then((image) => {
      if (current) setUrl(image)
    })
    return () => {
      current = false
      if (--entry.requests === 0) images.delete(id)
    }
  }, [id, serverId, memberId, avatarId])
  return url ? (
    <img className="member-photo" src={url} alt="" draggable={false} onError={() => setUrl('')} />
  ) : (
    children
  )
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
  const account = useVoiceStore((s) => s.views[server]?.ownUserId)
  // A viewer slate can be mounted before the corresponding member arrives.
  const source = useVoiceStore((s) =>
    avatar === undefined
      ? s.views[server]?.members.find((m) => m.id === user && !m.deleted)?.avatarId
      : avatar,
  )
  if (!account || !source) return children
  const id = JSON.stringify([server, account, user, source])
  return (
    <Picture key={id} id={id} serverId={server} memberId={user} avatarId={source}>
      {children}
    </Picture>
  )
}
