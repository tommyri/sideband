import { useMemo, useState } from 'react'
import type { AdminRole } from '../../lib/generated/AdminRole'
import type { ChannelView } from '../../lib/generated/ChannelView'
import { MemberAvatar, RoleSearch } from './RoleControls'
import { channelName, channelType, has, memberName, modMask, roleCount, type Editor } from './roles'

export type Tab = 'Members' | 'Roles' | 'Channels'
export type Mode =
  | { kind: 'member'; id: string }
  | { kind: 'edit'; id: string }
  | { kind: 'delete'; id: string; name: string }
  | { kind: 'channel'; id: string; role: string }
  | { kind: 'mod'; id: '' }

export function RoleList({
  server,
  channels,
  editor,
  tab,
  mode,
  avatars,
  namedMod,
  canCreateMod,
  select,
}: {
  server: string
  channels: ChannelView[]
  editor: Editor
  tab: Tab
  mode: Mode | null
  avatars: Map<string, string | undefined>
  namedMod?: AdminRole
  canCreateMod: boolean
  select: (mode: Mode, button: HTMLElement) => void
}) {
  const [query, setQuery] = useState('')
  const [dragged, setDragged] = useState('')
  const { data, dirty, failed, notice, lost, held, save } = editor
  const busy = editor.busy || held
  const counts = useMemo(() => {
    const result = new Map<string, number>()
    if (tab === 'Roles')
      for (const m of data.members)
        for (const id of m.roleIds) result.set(id, (result.get(id) ?? 0) + 1)
    return result
  }, [data, tab])
  const defaultRole = namedMod?.editable
    ? namedMod
    : (data.roles.find((r) => r.editable && !r.isDefault && !has(r.permissions, 0)) ??
      data.roles.find((r) => r.isDefault))
  const dragAllowed = (r: AdminRole) =>
    data.manageRoles && data.supportsV2 && r.editable && !busy && !dirty
  const search = 'Search ' + tab.toLowerCase()
  const match = (text: string) => text.toLowerCase().includes(query.trim().toLowerCase())
  const list =
    tab === 'Members'
      ? data.members
          .filter((m) => match(m.name))
          .map((m) => (
            <button
              className="role-row"
              key={m.id}
              aria-label={'Assign roles to ' + memberName(m.name)}
              title={m.name}
              aria-description={m.name}
              aria-pressed={mode?.id === m.id}
              disabled={busy}
              onClick={(e) => select({ kind: 'member', id: m.id }, e.currentTarget)}
            >
              <MemberAvatar server={server} member={m} avatar={avatars.get(m.id)} />
              <span>
                <strong>{memberName(m.name)}</strong>
                <small>
                  {data.roles
                    .filter((r) => r.isDefault || m.roleIds.includes(r.id))
                    .map((r) => r.name)
                    .join(' · ')}
                </small>
              </span>
            </button>
          ))
      : tab === 'Roles'
        ? data.roles
            .filter((r) => match(r.name))
            .map((r) => (
              <button
                className="role-row"
                key={r.id}
                aria-label={'Edit ' + r.name}
                aria-pressed={mode?.id === r.id}
                disabled={busy}
                onClick={(e) => select({ kind: 'edit', id: r.id }, e.currentTarget)}
                draggable={dragAllowed(r)}
                onDragStart={(e) => {
                  e.dataTransfer.setData('text/plain', r.id)
                  setDragged(r.id)
                }}
                onDragEnd={() => setDragged('')}
                onDragOver={(e) => {
                  if (dragged && dragged !== r.id && dragAllowed(r)) e.preventDefault()
                }}
                onDrop={(e) => {
                  e.preventDefault()
                  const source = data.roles.find((s) => s.id === dragged)
                  if (source && dragAllowed(source) && dragged !== r.id && dragAllowed(r))
                    void save({ kind: 'move', role: dragged, before: r.id })
                  setDragged('')
                }}
              >
                <span>
                  <strong>
                    {r.color !== null && (
                      <i style={{ backgroundColor: '#' + r.color.toString(16).padStart(6, '0') }} />
                    )}
                    {r.name}
                  </strong>
                  <small>
                    {r.isDefault
                      ? 'Everyone'
                      : !r.editable
                        ? 'Protected'
                        : roleCount(counts.get(r.id) ?? 0)}
                  </small>
                </span>
              </button>
            ))
        : channels
            .filter((c) => match(channelName(c)))
            .map((c) => (
              <button
                className="role-row"
                key={c.id}
                aria-label={channelName(c)}
                aria-pressed={mode?.id === c.id}
                disabled={busy}
                onClick={(e) =>
                  select(
                    {
                      kind: 'channel',
                      id: c.id,
                      role: defaultRole?.id ?? '',
                    },
                    e.currentTarget,
                  )
                }
              >
                <span>
                  <strong>{channelName(c)}</strong>
                  <small>{channelType(c)}</small>
                </span>
              </button>
            ))
  return (
    <div className="role-browser-list">
      <RoleSearch label={search} query={query} change={setQuery} disabled={editor.paused || held} />
      {tab === 'Roles' && <small>Highest role first</small>}
      <div className="role-rows">
        {list?.length ? list : <p>No matching {tab.toLowerCase()}.</p>}
      </div>
      {tab === 'Roles' && (
        <>
          {namedMod && namedMod.permissions !== modMask && (
            <small>A role named Mod already exists. Review it before editing.</small>
          )}
          {mode?.kind !== 'mod' && canCreateMod && (
            <button
              className="button primary"
              disabled={busy}
              onClick={(e) => select({ kind: 'mod', id: '' }, e.currentTarget)}
            >
              Create Mod
            </button>
          )}
          <button
            className="button secondary"
            disabled={busy || data.createPosition === null}
            onClick={(e) => select({ kind: 'edit', id: '' }, e.currentTarget)}
          >
            Create role
          </button>
        </>
      )}
      {!mode && notice && <small role="status">{notice}</small>}
      {!mode && (lost || failed !== null) && (
        <small role="alert">{lost || failed || 'Couldn’t save.'}</small>
      )}
    </div>
  )
}
