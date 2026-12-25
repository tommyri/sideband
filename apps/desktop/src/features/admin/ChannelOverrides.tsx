import { useEffect, useState } from 'react'
import type { AdminRole } from '../../lib/generated/AdminRole'
import type { RoleSnapshot } from '../../lib/generated/RoleSnapshot'
import type { ChannelView } from '../../lib/generated/ChannelView'
import type { RoleMember } from '../../lib/generated/RoleMember'
import { errorText } from '../chat/api'
import {
  channelBits,
  channelName,
  channelType,
  memberName,
  permissions,
  roleOverrides,
  overrideValue,
  setOverride,
  type Editor,
  type Override,
  type Proposal,
} from './roles'
import { RoleAccess } from './RoleAccess'
import { useRoleAccess } from './useRoleAccess'
import { Back, MemberAvatar, RoleFooter, RoleHeading, RoleSearch } from './RoleControls'

type Read = { snapshot: RoleSnapshot; rows?: Override[]; error?: string }
type Draft = { original: Override; value: Proposal; role: AdminRole }
const same = (a: Override, b: Override) => a.allow === b.allow && a.deny === b.deny

export function ChannelOverrides({
  server,
  channel,
  editor,
  roleId,
  select,
  avatars,
}: {
  server: string
  channel: ChannelView
  editor: Editor
  roleId: string
  select: (id: string) => void
  avatars: Map<string, string | undefined>
}) {
  const { data, snapshot, busy, online, dirty, updateDirty, save } = editor
  const [read, setRead] = useState<Read>()
  const [draft, setDraft] = useState<Draft>()
  const [checking, setChecking] = useState<boolean>()
  const role = data.roles.find((r) => r.id === roleId)
  const name = channelName(channel)
  useEffect(() => {
    if (!online) return
    let active = true
    roleOverrides(server, channel.id)
      .then((rows) => {
        if (active) setRead({ snapshot, rows })
      })
      .catch((e) => {
        if (active) setRead({ snapshot, error: errorText(e) })
      })
    return () => {
      active = false
    }
  }, [server, channel.id, snapshot, online])
  const current =
    read?.rows && (read.rows.find((r) => r.roleId === roleId) ?? { roleId, allow: '0', deny: '0' })
  const stale =
    !!draft &&
    (!role?.editable ||
      !data.manageChannels ||
      role.permissions !== draft.role.permissions ||
      role.position !== draft.role.position ||
      role.name !== draft.role.name ||
      (!!current && !same(current, draft.original)))
  const loading = read?.snapshot !== snapshot
  const disabled =
    busy ||
    loading ||
    !current ||
    stale ||
    editor.conflict ||
    !role?.editable ||
    !data.manageChannels
  const value = draft?.value ?? current
  function change(next: Override) {
    if (!current || !role || disabled) return
    const changed = !same(next, current)
    setDraft(
      changed ? { role, original: current, value: { ...next, channel: channel.id } } : undefined,
    )
    updateDirty(changed)
  }
  if (checking && draft && role && !stale && !editor.conflict) {
    return (
      <CheckMember
        data={data}
        snapshot={snapshot}
        channel={channel}
        server={server}
        proposed={draft.value}
        avatars={avatars}
        online={online}
        back={() => setChecking(false)}
      />
    )
  }
  const changes =
    value &&
    current &&
    channelBits
      .filter((bit) => overrideValue(value, bit) !== overrideValue(current, bit))
      .map((bit) => {
        const mode = overrideValue(value, bit)
        return (
          (mode === 'inherit' ? 'Remove exception for' : mode === 'allow' ? 'Allow' : 'Deny') +
          ' “' +
          permissions[bit][0] +
          '”'
        )
      })
  const bits = channelBits
    .filter((bit) => channel.kind !== 2 || bit < 13)
    .sort((a, b) => Number(a === 4) - Number(b === 4))
  const summary = !role?.editable
    ? 'Protected by your role level.'
    : changes?.length
      ? role.name + ' · ' + changes.join(', ') + ' in ' + name + '.'
      : value && overrideValue(value, 9) === 'allow' && overrideValue(value, 10) === 'deny'
        ? role.name + ' can see this channel but can’t post here.'
        : 'Inherit leaves the permission unchanged for this role.'
  return (
    <form
      className="role-detail"
      onSubmit={(e) => {
        e.preventDefault()
        if (disabled || !draft || !role) return
        const { allow, deny } = draft.original
        void save(
          {
            kind: 'override',
            channel: channel.id,
            role: role.id,
            allow: draft.value.allow,
            deny: draft.value.deny,
            expected: { allow, deny },
          },
          'Saved. ' + summary,
        )
      }}
    >
      <div className="role-scroll">
        <RoleHeading title={name} detail={'Channel exceptions · ' + channelType(channel)} />
        <select
          aria-label="Role"
          disabled={busy}
          value={roleId}
          onChange={(e) => select(e.target.value)}
        >
          {!role && (
            <option value={roleId} disabled>
              Choose a role
            </option>
          )}
          {data.roles.map((r) => (
            <option key={r.id} value={r.id}>
              {r.name}
              {!r.editable ? ' (protected)' : ''}
            </option>
          ))}
        </select>
        {loading ? (
          <p role="status">Loading saved exceptions…</p>
        ) : (
          read?.error && (
            <>
              <p role="alert">{read.error}</p>
              <button type="button" className="button secondary" onClick={editor.reload}>
                Reload exceptions
              </button>
            </>
          )
        )}
        {value && role && (
          <>
            {bits.map((bit) => (
              <fieldset key={bit} className="role-exception" disabled={disabled}>
                <legend>{permissions[bit][0]}</legend>
                <div className="role-options">
                  {['Inherit', 'Allow', 'Deny'].map((option) => (
                    <label key={option}>
                      <input
                        type="radio"
                        checked={overrideValue(value, bit) === option.toLowerCase()}
                        name={'exception-' + bit}
                        onChange={() => change(setOverride(value, bit, option.toLowerCase()))}
                      />
                      <span>{option}</span>
                    </label>
                  ))}
                </div>
              </fieldset>
            ))}
            <p>
              Higher roles take priority. Administrators bypass exceptions. Category exceptions
              don’t apply to child channels.
            </p>
            <button
              type="button"
              className="button secondary"
              disabled={disabled}
              onClick={() => change(bits.reduce((v, bit) => setOverride(v, bit, 'inherit'), value))}
            >
              Reset shown permissions to inherit
            </button>
          </>
        )}
      </div>
      <RoleFooter
        editor={editor}
        disabled={disabled}
        stale={stale ? 'Another admin changed ' + name + '. Reload before saving.' : ''}
        exceptions
        reading={loading}
        returnFocus={checking === false}
        check={
          dirty && current && !disabled && channel.kind !== 1 ? () => setChecking(true) : undefined
        }
        summary={value && summary}
      />
    </form>
  )
}

function CheckMember({
  data,
  snapshot,
  server,
  proposed,
  channel,
  avatars,
  online,
  back,
}: {
  data: RoleSnapshot
  snapshot: RoleSnapshot
  server: string
  proposed: Proposal
  channel: ChannelView
  avatars: Map<string, string | undefined>
  online: boolean
  back: () => void
}) {
  const [query, setQuery] = useState('')
  const [id, setId] = useState('')
  const role = data.roles.find((r) => r.id === proposed.roleId)!
  const affected = (member: RoleMember) => role.isDefault || member.roleIds.includes(role.id)
  const member = data.members.find((m) => m.id === id && affected(m))
  const preview = useRoleAccess(server, snapshot, member, member?.roleIds, proposed, online)
  const selected = (m: RoleMember) =>
    data.roles.filter((r) => r.isDefault || m.roleIds.includes(r.id))
  if (member)
    return (
      <RoleAccess
        {...preview}
        server={server}
        member={member}
        avatar={avatars.get(member.id)}
        selected={selected(member)}
        channels={[channel]}
        fixed={channel}
        dirty
        back={back}
      />
    )
  const filtered = data.members.filter(
    (m) => affected(m) && m.name.toLowerCase().includes(query.trim().toLowerCase()),
  )
  return (
    <div className="role-detail">
      <div className="role-scroll">
        <RoleHeading
          title={'Check access in ' + channelName(channel)}
          detail={'Preview your changes for a member with ' + role.name + '.'}
        />
        <RoleSearch autoFocus label="Search members" query={query} change={setQuery} />
        {filtered.map((m) => (
          <button
            className="role-row"
            key={m.id}
            aria-label={'Check ' + memberName(m.name)}
            onClick={() => setId(m.id)}
          >
            <MemberAvatar member={m} avatar={avatars.get(m.id)} server={server} />
            <span>
              {m.name}
              <small>
                {selected(m)
                  .map((r) => r.name)
                  .join(' and ')}
              </small>
            </span>
          </button>
        ))}
        {!filtered.length && <p>No matching members with {role.name}.</p>}
      </div>
      <Back onClick={back}>Back to {channelName(channel)}</Back>
    </div>
  )
}
