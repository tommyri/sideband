import { create } from 'zustand'
import type { ServerView } from '../../lib/generated/ServerView'
import type { AdminTool } from './adminPermissions'

type Open = {
  server: string
  /** The server shown in the window behind; choosing another one closes this. */
  selected: string | null
  view: ServerView
  initial: AdminTool
}

/** The one administration window. It lives outside the server's own page so
 * that unsaved edits outlast a lost connection, which removes that page. */
export const useAdmin = create<{ open: Open | null }>(() => ({ open: null }))
export const openAdmin = (open: Open) => useAdmin.setState({ open })
export const closeAdmin = () => useAdmin.setState({ open: null })
