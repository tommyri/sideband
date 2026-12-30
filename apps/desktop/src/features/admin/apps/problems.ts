// Why a file can't be used, in words. docs/plan/notes/app-file.md has the codes.
import { errorText } from '../../chat/api'

/** The server takes no larger file. */
export const MAX_FILE = 4 * 1024 * 1024

export const codeOf = (error: unknown) =>
  error && typeof error === 'object' && 'code' in error ? String(error.code) : ''

/** The app here that the server's answer is about. */
export const appOf = (error: unknown) =>
  error && typeof error === 'object' && 'detail' in error ? String(error.detail) : ''

const WORDS: Record<string, string> = {
  app_not_an_app: 'This isn’t an app. The file of an app ends in .sideband.',
  app_changed: 'This file was changed after its author signed it. Ask for a new copy.',
  app_newer: 'It was made for a newer version of Sideband. Update the server first.',
  app_too_large: 'It’s larger than 4 MB, and no app can be.',
  app_installed: 'It’s here already. Open Manage to update it.',
  app_removed: 'It was removed not long ago. Bring it back, or delete it first.',
  app_full: 'This server has 50 apps, and that’s the most it can have. Removed ones count too.',
  app_other_app: 'That file is for another app.',
  app_other_author: 'Someone else signed that file, so it can’t replace this app.',
  forbidden: 'You can’t manage apps here any more.',
  conflict: 'Someone changed this app just now. Look at it again first.',
}

export function whyNot(error: unknown): string {
  const code = codeOf(error)
  // The rest of these is for the author, who can do something about it.
  if (code === 'app_mistake')
    return `There’s a mistake in the app. Tell its author: ${errorText(error)}`
  if (code === 'app_cant_update')
    return `It changes something members rely on. Tell its author: ${errorText(error)}`
  return WORDS[code] ?? errorText(error)
}

/** What a file calls itself. Nobody has checked it. */
export function nameIn(text: string, file: string): string {
  try {
    const { rules } = JSON.parse(JSON.parse(text).app)
    if (typeof rules.name === 'string' && rules.name.length <= 50) return rules.name
  } catch {
    // Then it isn't much of an app.
  }
  return file
}
