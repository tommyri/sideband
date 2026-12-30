// What the pages about an app share.
import { Check, X } from 'lucide-react'
import { useId, useLayoutEffect, useRef, type ReactNode } from 'react'
import type { AppRole } from '../../../lib/generated/AppRole'
import type { Roles } from '../../apps/api'
import { AppIcon } from '../../apps/AppIcon'
import type { Rules } from '../../apps/file'
import { can, CANT, type Power } from './powers'

export function AppHeading({
  back,
  goBack,
  icon,
  title,
  about,
  children,
}: {
  back: string
  goBack: () => void
  icon?: { name: string; icon?: string }
  title: string
  about: ReactNode[]
  /** A button at the end. */
  children?: ReactNode
}) {
  const heading = useRef<HTMLHeadingElement>(null)
  // The button that led here is gone, so the keyboard goes on from the title.
  useLayoutEffect(() => heading.current?.focus({ preventScroll: true }), [])
  return (
    <header className="app-heading">
      <button type="button" className="app-back" aria-label={`Back to ${back}`} onClick={goBack}>
        <span aria-hidden="true">‹</span> {back}
      </button>
      <div>
        {icon && <AppIcon app={icon} />}
        <div>
          <h3 ref={heading} tabIndex={-1} dir="auto">
            {title}
          </h3>
          <p>
            <Dotted>{about}</Dotted>
          </p>
        </div>
        {children}
      </div>
    </header>
  )
}

/** Parts with a dot between them. */
export function Dotted({ children }: { children: ReactNode[] }) {
  return children.map((part, at) => (
    <span key={at} className="app-dotted">
      {part}
    </span>
  ))
}

export function Powers({ rules, fresh = [] }: { rules: Rules; fresh?: Power[] }) {
  const isNew = (power: Power) => fresh.some(({ title }) => title === power.title)
  const list = [...can(rules)].sort((a, b) => Number(isNew(b)) - Number(isNew(a)))
  return (
    <div className="app-powers">
      <PowerList title="It can" powers={list} isNew={isNew} />
      <PowerList title="It can’t" powers={CANT} />
    </div>
  )
}

function PowerList({
  title,
  powers,
  isNew,
}: {
  title: string
  powers: Power[]
  isNew?: (power: Power) => boolean
}) {
  const id = useId()
  const Mark = powers === CANT ? X : Check
  return (
    <section>
      <h4 id={id}>{title}</h4>
      <ul aria-labelledby={id} data-can={powers !== CANT}>
        {powers.map((power) => (
          <li key={power.title}>
            <Mark size={18} aria-hidden="true" />
            <div>
              <strong>
                {power.title}
                {isNew?.(power) && (
                  <>
                    {' '}
                    <span className="app-new">New</span>
                  </>
                )}
              </strong>
              <p>{power.text}</p>
            </div>
          </li>
        ))}
      </ul>
    </section>
  )
}

/** Everyone, or some roles. Without any role it can't be saved. */
export function WhoCanUseIt({
  roles,
  choose,
  known,
  disabled,
  children,
}: {
  roles: Roles
  choose: (roles: Roles) => void
  known: AppRole[]
  disabled: boolean
  children?: ReactNode
}) {
  const id = useId()
  return (
    <fieldset className="app-access" disabled={disabled}>
      <legend>Who can use it</legend>
      <div className="app-segments">
        {[true, false].map((everyone) => (
          <label key={String(everyone)}>
            <input
              type="radio"
              name={id}
              checked={(roles === null) === everyone}
              onChange={() => choose(everyone ? null : [])}
            />
            <span>{everyone ? 'Everyone' : 'Certain roles'}</span>
          </label>
        ))}
      </div>
      {roles && (
        <div className="app-roles">
          {known.map((role) => (
            <label key={role.id}>
              <input
                type="checkbox"
                checked={roles.includes(role.id)}
                onChange={({ target }) =>
                  choose(
                    target.checked ? [...roles, role.id] : roles.filter((id) => id !== role.id),
                  )
                }
              />
              <span dir="auto">{role.name}</span>
            </label>
          ))}
        </div>
      )}
      {children}
    </fieldset>
  )
}

/** A text channel for its posts, or none. */
export function WhereItPosts({
  channel,
  choose,
  channels,
  disabled,
}: {
  channel: string | null
  choose: (channel: string | null) => void
  channels: { id: string; name: string }[]
  disabled: boolean
}) {
  return (
    <label className="app-posts">
      Where it posts
      <select
        value={channel ?? ''}
        disabled={disabled}
        onChange={({ target }) => choose(target.value || null)}
      >
        {channels.map(({ id, name }) => (
          <option key={id} value={id}>
            #{name}
          </option>
        ))}
        {channel !== null && !channels.some(({ id }) => id === channel) && (
          <option value={channel}>A channel you can’t see</option>
        )}
        <option value="">Nowhere</option>
      </select>
    </label>
  )
}

export function AppFooter({ says, children }: { says: string; children: ReactNode }) {
  return (
    <footer className="app-footer">
      <p>{says}</p>
      {children}
    </footer>
  )
}
