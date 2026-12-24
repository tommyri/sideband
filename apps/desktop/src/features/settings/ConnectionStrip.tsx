import { useRef, useState, type ReactNode } from 'react'
import { Check, TriangleAlert } from 'lucide-react'
import type { ApiError } from '../../lib/bindings'
import type { ServerSummary } from '../../lib/generated/ServerSummary'
import { serverName } from '../../lib/serverName'
import { refreshServers, useAppStore } from '../../store/app-store'
import { recoveryIntent } from '../onboarding/joinFlow'
import { reconnect } from '../onboarding/reconnect'
import { passwordProblem } from '../onboarding/serverPassword'

type Needs = 'password' | 'profile'

function needs(server: ServerSummary, code?: string): Needs | null {
  const { status, connectedProfileId, profileSelection } = server
  if (
    passwordProblem(code) ||
    (status.kind === 'failed' && passwordProblem('server_' + status.passwordError))
  )
    return 'password'
  if (
    recoveryIntent(code) ||
    (profileSelection && !connectedProfileId && !profileSelection.defaultId)
  )
    return 'profile'
  return null
}

/** What the connection means for the section below it. */
export function ConnectionStrip({
  summary,
  dirty,
  publish,
  restored,
  retrying,
  setRetrying,
}: {
  summary: ServerSummary
  dirty: boolean
  publish: boolean
  restored: boolean
  retrying: boolean
  setRetrying: (retrying: boolean) => void
}) {
  const [code, setCode] = useState<string>()
  const pending = useRef(false)
  const failed = summary.status.kind === 'failed' || retrying
  const blocked = failed && !retrying ? needs(summary, code) : null

  async function retry() {
    if (pending.current) return
    pending.current = true
    setRetrying(true)
    try {
      // The same profile again, so the edits can't reach another account.
      const result = await reconnect(summary, undefined, undefined, summary.connectedProfileId)
      useAppStore.getState().applyReconnectResult(result)
      setCode(undefined)
      await refreshServers().catch(() => undefined)
    } catch (error) {
      setCode((error as Partial<ApiError> | null)?.code)
    } finally {
      pending.current = false
      setRetrying(false)
    }
  }

  let text: ReactNode
  if (restored) text = `Connected again. You can ${publish ? 'publish' : 'save'} your changes.`
  else if (blocked)
    text = `Couldn’t reconnect. Close this window to ${
      blocked === 'password' ? 'enter the server password' : 'choose a profile'
    }.${dirty ? ' Your changes stay here until then.' : ''}`
  else if (failed) text = `Couldn’t reconnect.${dirty ? ' Your changes stay here.' : ''}`
  else
    text = dirty
      ? 'Connection lost · Your changes stay here.'
      : `Connection lost · Reconnecting to ${serverName(summary)}.`
  const Icon = restored ? Check : TriangleAlert
  return (
    <div className={`admin-connection recovery-banner ${restored ? 'restored' : 'lost'}`}>
      <Icon aria-hidden="true" size={18} />
      <strong role="status">{text}</strong>
      {failed && !blocked && !restored && (
        <button className="button secondary" aria-disabled={retrying} onClick={() => void retry()}>
          {retrying ? 'Connecting…' : 'Try again'}
        </button>
      )}
    </div>
  )
}
