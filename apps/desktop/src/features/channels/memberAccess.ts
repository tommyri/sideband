import { createContext } from 'react'

// Shared by all member menus so a single server timeout check gates new DMs.
export const MemberAccess = createContext<'all' | 'existing' | 'offline'>('offline')
