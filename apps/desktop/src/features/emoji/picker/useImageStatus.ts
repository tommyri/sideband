import { useCallback, useState } from 'react'

/** Whether each custom emoji image (by emoji id) loaded or failed. */
export type ImageStatus = 'loaded' | 'failed'

export function useImageStatus() {
  const [statuses, setStatuses] = useState<ReadonlyMap<string, ImageStatus>>(new Map())
  const set = useCallback(
    (id: string, status: ImageStatus) =>
      setStatuses((old) => (old.get(id) === status ? old : new Map(old).set(id, status))),
    [],
  )
  return { status: (id: string) => statuses.get(id), set }
}
