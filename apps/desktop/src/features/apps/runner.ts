// Runs apps, away from everything else and within limits (#239). Data goes in,
// a view comes out, and what someone presses goes back by name.
//
// The code runs on a hidden page of its own. src-tauri/src/apps/ decides which
// apps work and stops those that take too much. An app keeps nothing between
// questions that it can rely on: Sideband may start it afresh at any time.
import type { AppFailure } from '../../lib/bindings'
import { invokeBridge } from '../../lib/tauri'
import type { Data } from './check'
import { checkLine, checkView, type AppPart, type Line } from './view'

export type Question =
  | { kind: 'view'; data: Data }
  | { kind: 'act' | 'read'; name: string; data: Data; value: Data }
  | { kind: 'check'; name: string; data: Data; value: Data; kept: Data }
  | { kind: 'form'; name: string }

export interface RunningApp {
  /** Settles when the app's code has run. */
  ready: Promise<void>
  /** Draws the app with this data. */
  view(data: Data): Promise<AppPart[]>
  /** What the app says in the channel list. */
  line(data: Data): Promise<Line | null>
  /** Tells the app that someone pressed an action. It answers with the changes it wants. */
  act(name: string, data: Data, value?: Data): Promise<Data>
  /** What a form asks for, as the app wrote it. */
  form(name: string): Promise<Data>
  /** What the app says about what is typed in a form. `kept` is from its pictures. */
  check(name: string, data: Data, value: Data, kept: Data): Promise<Data>
  /** What the app makes of the text in pictures. */
  read(name: string, data: Data, pictures: Data): Promise<Data>
  stop(): void
}

/** Why everything fails that is asked of an app after Sideband stopped it. */
export class AppStopped extends Error {
  constructor(
    readonly why: 'time' | 'memory',
    message: string,
  ) {
    super(message)
  }
}

/** Why nothing can be asked of any app: none can run on this computer. */
export class AppUnavailable extends Error {}

async function call<T>(command: string, args: Record<string, unknown>): Promise<T> {
  try {
    return await invokeBridge<T>(command, args)
  } catch (error) {
    const { why, message } = error as AppFailure
    if (why === 'time' || why === 'memory') throw new AppStopped(why, message)
    throw why === 'unavailable' ? new AppUnavailable(message) : new Error(message)
  }
}

export function startApp(code: string): RunningApp {
  const app = crypto.randomUUID()
  const ready = call<void>('start_app', { app, code })
  const ask = async (question: Question) => {
    // Everything asked of an app that couldn't start fails for the same reason.
    await ready
    return JSON.parse(await call<string>('ask_app', { app, question })) as Data
  }
  const stop = () => call<void>('stop_app', { app })
  return {
    ready,
    view: async (data) => checkView(await ask({ kind: 'view', data })),
    line: async (data) => checkLine(await ask({ kind: 'view', data })),
    act: (name, data, value = null) => ask({ kind: 'act', name, data, value }),
    form: (name) => ask({ kind: 'form', name }),
    check: (name, data, value, kept) => ask({ kind: 'check', name, data, value, kept }),
    read: (name, data, value) => ask({ kind: 'read', name, data, value }),
    // Sideband has to know the app before it can stop it.
    stop: () => void ready.then(stop, stop),
  }
}
