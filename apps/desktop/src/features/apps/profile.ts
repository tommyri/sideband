import { createContext } from 'react'

/** Opens someone's usual profile card, for apps wherever they show. */
export const OpenProfile = createContext<(user: string) => void>(() => {})
