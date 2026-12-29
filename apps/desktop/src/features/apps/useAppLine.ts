import { useMemo, type RefObject } from 'react'
import type { Data } from './check'
import type { InstalledApp } from './installed'
import type { RunningApp } from './runner'
import { useApp } from './running'
import { useVisible } from './useVisible'

const askLine = (app: RunningApp, data: Data) => app.line(data)

/** What an app says about itself in one line, while `place` can be seen. */
export function useAppLine(
  server: string,
  { id, code, data }: InstalledApp,
  place: RefObject<HTMLElement | null>,
) {
  const visible = useVisible(place)
  const { shown, stopped } = useApp(
    {
      id: JSON.stringify([server, id]),
      code,
      data: useMemo(() => ({ ...data, where: 'line' }), [data]),
    },
    visible,
    askLine,
  )
  // Its places say why it stopped. Here, what it said last may be wrong by now.
  return stopped ? null : shown
}
