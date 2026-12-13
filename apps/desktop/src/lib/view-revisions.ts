import type { AppSnapshot } from './generated/AppSnapshot'
import type { ViewKey } from './generated/ViewKey'
import type { ViewStamp } from './generated/ViewStamp'

function name(key: ViewKey) {
  return 'channel' in key ? 'conversation/' + key.channel : key.kind
}

function session(stamp: ViewStamp) {
  return {
    generation: stamp.generation,
    account: stamp.accountId,
    sequence: stamp.sequence,
    floor: stamp.sequence,
    changed: new Map<string, number>(),
  }
}

// Only the event stream advances sequence. A snapshot of one conversation
// cannot acknowledge a concurrent update to a different conversation.
export class ViewRevisions {
  private directory = -1
  private readonly sessions = new Map<string, ReturnType<typeof session>>()

  scoped(server: string) {
    return this.sessions.has(server)
  }

  directoryChanged(revision: number) {
    if (revision <= this.directory) return false
    this.directory = revision
    return true
  }

  install(snapshot: AppSnapshot) {
    if (snapshot.directoryRevision !== undefined && snapshot.directoryRevision < this.directory)
      return false
    for (const { id, stamp } of snapshot.servers) {
      const current = this.sessions.get(id)
      if (!stamp || !current) continue
      if (stamp.generation < current.generation) return false
      if (stamp.generation === current.generation && !this.fresh(id, stamp)) return false
    }
    this.directory = snapshot.directoryRevision ?? -1
    const remaining = new Set(this.sessions.keys())
    for (const { id, stamp } of snapshot.servers) {
      if (!stamp) continue
      remaining.delete(id)
      if (this.sessions.get(id)?.generation !== stamp.generation)
        this.sessions.set(id, session(stamp))
      this.record(stamp)
    }
    for (const id of remaining) this.sessions.delete(id)
    return true
  }

  private record(stamp: ViewStamp) {
    const current = this.sessions.get(stamp.serverId)!
    for (const { key, revision } of stamp.views) {
      const id = name(key)
      current.changed.set(id, Math.max(current.changed.get(id) ?? 0, revision))
    }
  }

  fresh(server: string, stamp?: ViewStamp) {
    const current = this.sessions.get(server)
    if (!stamp || !current) return !stamp && !current
    return (
      stamp.serverId === server &&
      stamp.generation === current.generation &&
      stamp.accountId === current.account &&
      stamp.sequence >= current.floor &&
      stamp.views.every(({ key, revision }) => revision >= (current.changed.get(name(key)) ?? 0))
    )
  }

  accept(server: string, stamp?: ViewStamp) {
    if (!this.fresh(server, stamp)) return false
    if (stamp) this.record(stamp)
    return true
  }

  event(stamp: ViewStamp): 'ignore' | 'recover' | 'update' {
    const current = this.sessions.get(stamp.serverId)
    if (!current || stamp.generation > current.generation) {
      this.sessions.set(stamp.serverId, session(stamp))
      return 'recover'
    }
    if (
      stamp.generation < current.generation ||
      stamp.accountId !== current.account ||
      stamp.sequence <= current.sequence
    )
      return 'ignore'
    const gap =
      stamp.sequence !== current.sequence + 1 || stamp.views.some(({ key }) => key.kind === 'reset')
    current.sequence = stamp.sequence
    if (gap) current.floor = stamp.sequence
    this.record(stamp)
    return gap ? 'recover' : 'update'
  }
}

export const revisions = new ViewRevisions()

type ChatListener = (server: string, channel?: string, revoked?: boolean) => void
const listeners = new Set<ChatListener>()
export function onConversationChange(listener: ChatListener) {
  listeners.add(listener)
  return () => listeners.delete(listener)
}
export function conversationChanged(server: string, channel?: string, revoked = false) {
  for (const listener of listeners) listener(server, channel, revoked)
}
