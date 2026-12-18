import { useEffect, useRef, useState } from 'react'
import { buildIdentity } from '../testing/api'
import { explanation, safeBuild, steps, type Reason, type Step } from './connectionFailure'
import './connection-help.css'

type Props = {
  step: Step
  reason: Reason
  disabled?: boolean
  retry?: () => void
  back: () => void
  cancel?: () => void
  turnOff?: () => void
}

type Preview = {
  build: ReturnType<typeof safeBuild>
  feedback: 'preview' | 'copied' | 'blocked'
}

export function ConnectionHelp({ step, reason, disabled, retry, back, cancel, turnOff }: Props) {
  const [build, setBuild] = useState(() => safeBuild())
  const [preview, setPreview] = useState<Preview>()
  const region = useRef<HTMLDivElement>(null)
  const text = useRef<HTMLDivElement>(null)
  const retryButton = useRef<HTMLButtonElement>(null)
  const trigger = useRef<HTMLButtonElement>(null)
  const info = explanation(step, reason, build.revision)
  const mismatch = reason === 'server_9'
  const saved = step === 'startup' || step === 'saved'
  const reviewing = !!preview
  const wasReviewing = useRef(false)

  useEffect(() => {
    let active = true
    void buildIdentity().then(
      (identity) => {
        if (active) setBuild(safeBuild(identity))
      },
      () => {}, // A missing local build identity never prevents getting help.
    )
    return () => {
      active = false
    }
  }, [])

  useEffect(() => {
    if (reviewing) region.current?.querySelector('h2')?.focus()
    else if (wasReviewing.current) trigger.current?.focus()
    else retryButton.current?.focus()
    wasReviewing.current = reviewing
  }, [reviewing])

  useEffect(() => {
    const dialog = region.current?.closest('dialog')
    function onEscape(event: Event) {
      // A replacement invitation or another dialog can be above the preview.
      if (event.defaultPrevented || (dialog && event.target !== dialog)) return
      if (!dialog && document.querySelector('dialog[open], [role="menu"]')) return
      event.preventDefault()
      if (reviewing) setPreview(undefined)
      else back()
    }
    function key(event: KeyboardEvent) {
      if (event.key === 'Escape') onEscape(event)
    }
    if (dialog) dialog.addEventListener('cancel', onEscape, true)
    else window.addEventListener('keydown', key)
    return () => {
      dialog?.removeEventListener('cancel', onEscape, true)
      window.removeEventListener('keydown', key)
    }
  }, [reviewing, back])

  const primary = saved ? 'button primary' : 'join-primary'
  const secondary = saved ? 'button secondary' : 'join-secondary'
  const label = 'Step    '
  async function copy() {
    const box = text.current
    if (!box || !preview) return
    try {
      await navigator.clipboard.writeText(
        [preview.build.line, label + steps[step], info.summary].join('\n'),
      )
      if (box === text.current) setPreview({ ...preview, feedback: 'copied' })
    } catch {
      if (box !== text.current) return
      setPreview({ ...preview, feedback: 'blocked' })
      box.focus()
      window.getSelection()?.selectAllChildren(box)
    }
  }

  return (
    <div className="connection-help" data-step={step} ref={region}>
      {preview ? (
        <div className="host-summary">
          <h2 tabIndex={-1}>Summary for your host</h2>
          <p>Only the text in this box will be copied.</p>
          <div
            className="host-summary-text"
            role="group"
            aria-label="Host summary"
            tabIndex={-1}
            ref={text}
          >
            <span>{preview.build.line}</span>
            {'\n'}
            <span>{label}</span>
            {steps[step]}
            {'\n'}
            <strong>{info.summary}</strong>
          </div>
          <p>No invitation, address, names, fingerprints or logs.</p>
          <p role="status" data-feedback={preview.feedback}>
            {preview.feedback === 'blocked'
              ? 'Clipboard blocked. Select the text above and press ' + preview.build.shortcut + '.'
              : preview.feedback === 'copied'
                ? 'Copied. Paste the summary in a message to your host.'
                : 'You choose where to share it. Nothing has been sent.'}
          </p>
          <div className="connection-help-actions">
            <button className={primary} type="button" onClick={() => void copy()}>
              Copy summary
            </button>
            <button className={secondary} type="button" onClick={() => setPreview(undefined)}>
              Back
            </button>
          </div>
        </div>
      ) : (
        <>
          <div role="alert">
            <h3>{info.title}</h3>
            <p>{info.hint}</p>
          </div>
          <div className="connection-help-actions">
            <button
              ref={retryButton}
              className={primary}
              disabled={!mismatch && disabled}
              type={mismatch || retry ? 'button' : 'submit'}
              onClick={mismatch ? back : retry}
            >
              {mismatch ? 'Back' : 'Try again'}
            </button>
            <button
              ref={trigger}
              className={secondary}
              type="button"
              onClick={() => setPreview({ build, feedback: 'preview' })}
            >
              Summary for host
            </button>
            {turnOff ? (
              <button className={secondary} type="button" onClick={turnOff}>
                Turn off auto-connect
              </button>
            ) : mismatch ? (
              cancel && (
                <button className={secondary} type="button" onClick={cancel}>
                  Cancel
                </button>
              )
            ) : (
              <button className={secondary} type="button" onClick={back}>
                Back
              </button>
            )}
          </div>
        </>
      )}
    </div>
  )
}
