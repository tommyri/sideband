/* PROOF OF CONCEPT, never merged. */
/* eslint-disable @typescript-eslint/no-explicit-any */
import { change, keepPersonal, readPersonal, useApps, type Look } from './api'
import { borrow } from './worker'

/** Runs `/name words`. False when it isn't one of these commands. */
export async function runCommand(o: {
  scope: string
  hash: string
  look: Look
  text: string
  ahead?: number
  known: string[]
  act: (changes: any[]) => Promise<unknown>
}) {
  const [, name, words] = /^\/([a-z0-9-]+)(?:\s+([\s\S]*))?$/.exec(o.text.trim()) ?? []
  if (!name || !o.known.includes(name)) return false
  const held = borrow(o.scope, o.hash)
  try {
    const personal = readPersonal(o.scope)
    const r = await held.worker.call({
      kind: 'command', name, words: words ?? '', look: o.look, personal, ahead: o.ahead ?? 0,
    })
    keepPersonal(o.scope, r.personal ?? {})
    if (r.changes?.length) await o.act(r.changes)
    return true
  } finally {
    held.give()
  }
}
export function commandsHere(server: string) {
  return (useApps.getState().installed[server] ?? []).flatMap((app) =>
    Object.entries(app.manifest.commands).map(([name, c]) => ({ name, ...c, app })),
  )
}
/** From the message box. Its answer goes in the same channel. */
export async function commandInChannel(server: string, channel: string, text: string) {
  const name = /^\/([a-z0-9-]+)(\s|$)/.exec(text.trim())?.[1]
  const found = commandsHere(server).find((c) => c.name === name)
  if (!found) return false
  const { app } = found
  return runCommand({
    scope: `${server}/${app.id}`,
    hash: app.hash,
    look: app.look,
    text,
    known: Object.keys(app.manifest.commands),
    act: (changes) => change(server, app.id, changes, undefined, channel),
  })
}
/** Suggestions while a command's name is being typed. */
export function suggestCommands(server: string, draft: string) {
  const typed = /^\/([a-z0-9-]*)$/.exec(draft)?.[1]
  if (typed === undefined) return []
  return commandsHere(server)
    .filter((c) => c.name.startsWith(typed) && c.name !== typed)
    .slice(0, 8)
    .map((c) => ({
      value: `/${c.name} `,
      label: `/${c.name}${c.takes ? ` ${c.takes}` : ''} · ${c.about} · ${c.app.manifest.name}`,
      custom: undefined,
    }))
}
