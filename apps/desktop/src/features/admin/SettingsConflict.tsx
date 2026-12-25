import { useTime } from '../display/time'
import { type ReactNode, useId, useLayoutEffect, useRef, useState } from 'react'
import type { SettingsChangeView } from '../../lib/generated/SettingsChangeView'
import { reactionLimitFields, type ReactionLimitKey } from './reactions/model'
import type { LimitKey } from './emoji/model'
import type { Change, Choices, Comparison, SettingsKey } from './settingsMerge'
import './settings-conflict.css'

type Key = SettingsKey | ReactionLimitKey | LimitKey
type Review<K extends string, T> = {
  resource: 'server settings' | 'reaction limits' | 'emoji limits' | 'Welcome page'
  fieldLabel?: (key: K) => string
  renderValue?: (key: K, item: Change<K>['mine']) => ReactNode
  compare: (choices?: Choices<K>) => Comparison<K, T>
  apply: (draft: T) => void
  /** Offline: nothing can be combined until the server has been read again. */
  paused?: boolean
}

const labels: Record<string, string> = {
  name: 'Server name',
  description: 'Description',
  iconId: 'Server icon',
  publicIcon: 'Show logo before people join',
  profileSync: 'Offer profile sync to members',
  registrationMode: 'Registration',
  serverPasswordRequired: 'Require a server password',
  emojiPerMessage: reactionLimitFields[0].label,
  perMember: reactionLimitFields[1].label,
}
const changedBy = {
  mine: 'You changed',
  server: 'Server changed',
  conflict: 'Both changed',
  combined: 'Both changed',
  unavailable: 'Unavailable',
}

function useWhen() {
  const { clock, mediumDate } = useTime()
  return (ms: number) => {
    const time = clock.format(ms)
    return new Date(ms).toDateString() === new Date().toDateString()
      ? 'at ' + time
      : 'on ' + mediumDate.format(ms) + ' at ' + time
  }
}

function value(key: string, item: Change<Key>['mine']) {
  if (typeof item === 'boolean') return item ? 'On' : 'Off'
  if (typeof item === 'object') {
    if (item.preview) return <img src={item.preview} alt="Server icon preview" />
    return item.id ? 'Saved icon' : 'No icon'
  }
  if (key === 'registrationMode' && item === 'invite') return 'Invite only'
  if (key === 'registrationMode' && item === 'open') return 'Open'
  if (key === 'registrationMode' && item === 'protected') return 'Open with a server password'
  if (key === 'registrationMode' && item === 'closed') return 'Closed'
  return item || 'Empty'
}

export function SettingsConflict<K extends string, T>({
  change,
  ...review
}: Review<K, T> & { change?: SettingsChangeView }) {
  const when = useWhen()
  const [open, setOpen] = useState(false)
  const welcome = review.resource === 'Welcome page'
  const subject = welcome
    ? 'the Welcome page'
    : review.resource === 'server settings'
      ? 'these settings'
      : review.resource
  return (
    <>
      <div className="settings-conflict">
        <div role="status">
          <strong>
            {change?.actorName
              ? `${change.actorName} changed ${subject} ${when(change.changedAtMs)}.`
              : `${review.resource.charAt(0).toUpperCase() + review.resource.slice(1)} changed. Editor unknown.`}
          </strong>
          <span>
            Your edits are still here. Compare them before {welcome ? 'publishing' : 'saving'}.
          </span>
        </div>
        <button
          type="button"
          className="button secondary"
          disabled={review.paused}
          onClick={() => setOpen(true)}
        >
          Review changes
        </button>
      </div>
      {open && <ReviewDialog {...review} cancel={() => setOpen(false)} />}
    </>
  )
}

function ReviewDialog<K extends string, T>({
  fieldLabel,
  renderValue,
  resource,
  compare,
  apply,
  paused,
  cancel,
}: Review<K, T> & { cancel: () => void }) {
  const when = useWhen()
  const dialog = useRef<HTMLDialogElement>(null)
  const title = useId()
  const show = (key: K, v: Change<K>['mine']) => (renderValue ? renderValue(key, v) : value(key, v))
  const welcome = resource === 'Welcome page'
  const [choices, setChoices] = useState<Choices<K>>()
  const { changes, choose, merged } = compare(choices)
  useLayoutEffect(() => {
    const element = dialog.current!
    element.showModal()
    return () => element.close()
  }, [])
  return (
    <dialog
      ref={dialog}
      className="settings-review"
      aria-labelledby={title}
      onCancel={(event) => {
        event.preventDefault()
        event.stopPropagation()
        cancel()
      }}
    >
      <h3 id={title}>Review {welcome ? 'Welcome changes' : resource}</h3>
      <p>
        Choose what to keep. You can{' '}
        {welcome ? 'publish after reviewing the combined draft' : 'save after reviewing your draft'}
        .
      </p>
      {changes.map(({ key, opening, mine, server, source, selected, editor, remote }) => (
        <fieldset key={key}>
          <legend>{fieldLabel ? fieldLabel(key) : labels[key]}</legend>
          <div className="settings-review-details">
            <span>
              {changedBy[source]} · Was {show(key, opening)}
            </span>
            {remote && (
              <span className="settings-field-editor">
                {editor?.actorUsername
                  ? `${editor.actorName} (@${editor.actorUsername}) ${when(editor.changedAtMs)}`
                  : 'Editor unknown'}
              </span>
            )}
          </div>
          <div className="settings-review-options">
            {source === 'combined' || source === 'unavailable' ? (
              <span>Server · {show(key, server)}</span>
            ) : (
              (['mine', 'server'] as const).map((side) => (
                <label key={side}>
                  <input
                    type="radio"
                    name={`${title}-${key}`}
                    checked={selected === side}
                    onChange={() => setChoices(choose(key, side))}
                  />
                  <span>
                    {side === 'mine' ? 'Mine' : 'Server'} ·{' '}
                    {show(key, side === 'mine' ? mine : server)}
                  </span>
                </label>
              ))
            )}
          </div>
        </fieldset>
      ))}
      <div className="settings-review-actions">
        <button type="button" className="button secondary" onClick={cancel}>
          Cancel
        </button>
        <button
          type="button"
          className="button primary"
          disabled={!merged || paused}
          onClick={() => {
            if (!merged) return
            dialog.current?.close()
            apply(merged)
          }}
        >
          Apply choices
        </button>
      </div>
    </dialog>
  )
}
