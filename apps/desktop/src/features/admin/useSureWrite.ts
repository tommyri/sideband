import { useEffect, useEffectEvent, useState } from 'react'
import { errorText } from '../chat/api'
import { useRetry, useWrite } from './useWrite'

const refused = 'The connection dropped before this was done. Try again.'
const unconfirmed =
  'Sideband can’t tell whether this was done. Check the list before you try again.'

/** One confirmed action. When its answer is lost it is never sent again:
 * `made` asks the server whether it happened, as soon as that is possible. */
export function useSureWrite(
  connected: boolean,
  {
    act,
    made,
    done,
  }: {
    act: () => Promise<unknown>
    /** Null when the server can't say. */
    made: () => Promise<boolean | null>
    done: () => void
  },
) {
  const { send, saving, lost, settle } = useWrite<true>(connected)
  const [error, setError] = useState('')
  const [failures, setFailures] = useState(0)
  const [attempt, setAttempt] = useState(0)
  useRetry(failures, () => setAttempt((n) => n + 1))
  const ask = useEffectEvent(made)
  const finish = useEffectEvent(done)
  useEffect(() => {
    if (!lost || !connected) return
    let active = true
    ask().then(
      (yes) => {
        if (!active) return
        settle()
        setFailures(0)
        if (yes) finish()
        else setError(yes === false ? refused : unconfirmed)
      },
      () => active && setFailures((n) => n + 1),
    )
    return () => {
      active = false
    }
  }, [lost, connected, attempt, settle])
  return {
    submit: async () => {
      setError('')
      try {
        if (await send(true, act)) done()
      } catch (e) {
        setError(errorText(e))
      }
    },
    saving,
    blocked: !connected || saving || !!lost,
    error,
    /** What to tell while the answer is missing. */
    lost: !lost
      ? ''
      : connected
        ? 'Checking whether this was done…'
        : 'The connection dropped, so this may have been done. Sideband checks when you’re back online.',
  }
}
