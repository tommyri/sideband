import { createContext, useContext } from 'react'

/** Level of a profile task title: h2 in the Settings window, h3 below a dialog title. */
export const TaskHeadingLevel = createContext<2 | 3>(3)

export function useTaskHeadings() {
  const level = useContext(TaskHeadingLevel)
  return level === 2
    ? ({ Title: 'h2', Subtitle: 'h3' } as const)
    : ({ Title: 'h3', Subtitle: 'h4' } as const)
}
