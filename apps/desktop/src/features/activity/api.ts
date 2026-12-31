import { useEffect } from 'react'
import { listen } from '@tauri-apps/api/event'
import { create } from 'zustand'
import { invokeBridge, isTauri } from '../../lib/tauri'
import type { Clears } from './text'

/** A game that is open, and when it started. */
export interface Game {
  name: string
  since: number
}

/** A program for the member to pick as a game. */
export interface OpenProgram {
  program: string
  name: string
  file: string
}

/** What this computer shows about its member, and where. */
export interface OwnActivityView {
  custom: { text: string; clears: Clears; until: number | null } | null
  /** Connected servers where members see it. */
  servers: string[]
  /** Whether this computer can look for games. */
  findsGames: boolean
  shareGames: boolean
  game: Game | null
  hiddenGames: string[]
  /** Games that the member named, and the path of each program. */
  addedGames: { name: string; program: string }[]
  recent: { text: string; clears: Clears }[]
}

const useActivity = create<{ view: OwnActivityView | null }>(() => ({ view: null }))

let latest = 0
async function run(command: string, args?: Record<string, unknown>) {
  // A slow answer must not bring back what a later one replaced.
  const id = ++latest
  const view = await invokeBridge<OwnActivityView | null>(command, args)
  if (id === latest) useActivity.setState({ view })
}

const refresh = () => run('activity_snapshot')
export const setActivity = (
  text: string,
  clears: Clears,
  until: number | null,
  servers: string[],
) => run('set_activity', { text, clears, until, servers })
export const clearActivity = () => run('clear_activity')
export const showActivityOn = (server: string, show: boolean) =>
  run('show_activity_on', { server, show })
export const hideGame = (name: string, hide: boolean) => run('hide_game', { name, hide })
/** `game` is the one the member just saw, so it shows at once. */
export const shareGames = (share: boolean, game: Game | null = null) =>
  run('share_games', { share, game })
/** The game being played, without showing it to anyone. */
export const findGame = () => invokeBridge<Game | null>('find_game')

export const openPrograms = () => invokeBridge<OpenProgram[]>('open_programs')
export const addGame = (name: string, program: string) => run('add_game', { name, program })
export const removeGame = (program: string) => run('remove_game', { program })

/** Current for as long as something shows it. */
export function useOwnActivity() {
  const view = useActivity((s) => s.view)
  useEffect(() => {
    if (!isTauri()) return
    const read = () => void refresh().catch(() => {})
    read()
    const stop = listen('ss://activity', read)
    return () => void stop.then((unlisten) => unlisten())
  }, [])
  return view
}
