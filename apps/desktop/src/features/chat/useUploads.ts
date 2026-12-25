import { useEffect } from 'react'
import {
  addUploads,
  clearUploads,
  noUploads,
  removeUpload,
  retryUpload,
  sendUploads,
  showUploads,
  useBatches,
} from './uploads'

export function hasUploadDraft(identity: string) {
  return !!useBatches.getState()[identity]
}
/** The unsent files of a conversation, for the message box that shows it. */
export function useUploads(identity: string, server: string, channel: string) {
  const items = useBatches((all) => all[identity]?.items ?? noUploads)
  useEffect(() => showUploads(identity), [identity])
  return {
    items,
    add: (files: File[]) => addUploads(identity, server, channel, files),
    remove: (key: string) => removeUpload(identity, key),
    retry: (key: string) => retryUpload(identity, key),
    send: (post: (ids: string[]) => Promise<unknown>) => sendUploads(identity, post),
    clear: () => clearUploads(identity),
    ready: items.every((i) => i.status === 'ready'),
  }
}
