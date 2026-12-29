import { Channel } from '@tauri-apps/api/core'
import { createContext } from 'react'
import type { BridgeAttachment } from '../../lib/generated/BridgeAttachment'
import { invokeBridge } from '../../lib/tauri'
export const MAX_FILE_BYTES = 25 * 1024 * 1024
export const DownloadScope = createContext('')
export const previewLimits = { image: 5, video: 10 } as const
export type AutoPreview = keyof typeof previewLimits
// How much room a picture has, in the pixels of the screen. The first three are
// for cards, and `viewer` for a picture the reader opened.
export type ThumbnailSize = 'icon' | 'small' | 'medium' | 'large' | 'viewer'
// Chosen among the pictures the server knows the message has.
export type PreviewImage =
  | { message: string; url: string; slot?: number; alone?: boolean; size: ThumbnailSize }
  | { message: string; picture: number }
  // A post its author is still writing, which has no message yet.
  | { webhook: string; post: string; picture: number }
export type FileRequest = {
  transfer: string
  server: string
  channel?: string
  /** Whose upload it is. The shell refuses it while another account is signed in. */
  account?: string
  attachment?: string
  filename: string
  data?: string
  preview?: PreviewImage
  autoPreview?: AutoPreview
  save: false
}
export const transferFile = (request: FileRequest) =>
  invokeBridge<string>('attachment_transfer', { request })
export type Receipt = { id: string; filename: string; canOpen: boolean }
export const saveFile = (
  transfer: string,
  server: string,
  file: BridgeAttachment,
  progress: (bytes: number) => void,
) =>
  invokeBridge<Receipt>('attachment_transfer', {
    request: {
      transfer,
      server,
      attachment: file.id,
      filename: file.filename,
      save: true,
      progress: new Channel<number>(progress),
    },
  })
export const savedFile = (id: string, action: 'open' | 'reveal') =>
  invokeBridge<void>('saved_attachment', { id, action })
export const cancelFile = (transfer: string) =>
  invokeBridge<void>('cancel_attachment', { transfer }).catch(() => {})
export async function previewImage(signal: AbortSignal, server: string, preview: PreviewImage) {
  const transfer = crypto.randomUUID()
  signal.addEventListener('abort', () => void cancelFile(transfer), { once: true })
  const response = await transferFile({
    transfer,
    server,
    filename: 'thumbnail',
    save: false,
    preview,
  })
  const image: { data: string; mime: string } = JSON.parse(response)
  if (!['image/png', 'image/jpeg', 'image/webp'].includes(image.mime))
    throw new Error('Unsupported thumbnail')
  return image
}
export async function fileData(file: Blob) {
  const bytes = new Uint8Array(await file.arrayBuffer())
  let binary = ''
  for (let start = 0; start < bytes.length; start += 8192)
    binary += String.fromCharCode(...bytes.subarray(start, start + 8192))
  return btoa(binary)
}
export function mediaKind(mime: string) {
  if (['image/png', 'image/jpeg', 'image/gif', 'image/webp'].includes(mime)) return 'image'
  if (['video/mp4', 'video/webm'].includes(mime)) return 'video'
  if (['audio/ogg', 'audio/mpeg', 'audio/wav', 'audio/webm', 'audio/mp4'].includes(mime))
    return 'audio'
  return null
}
export function autoKind(file: BridgeAttachment) {
  const kind = mediaKind(file.mime)
  if (!kind || kind === 'audio' || file.size <= 0) return null
  return file.size <= previewLimits[kind] * 1024 * 1024 ? kind : null
}
export function errorCode(error: unknown) {
  return typeof error === 'object' && error && 'code' in error ? error.code : null
}
export function fileSize(size: number) {
  return size < 1024
    ? `${size} B`
    : size < 1024 * 1024
      ? `${(size / 1024).toFixed(1)} KiB`
      : `${(size / 1024 / 1024).toFixed(1)} MiB`
}
export function mediaBlob(data: string, mime: string) {
  if (!mediaKind(mime)) throw new Error('This file type cannot be previewed.')
  // Decode directly into the byte buffer. Uint8Array.from(string, callback)
  // first materializes a potentially multi-million-element list of characters.
  const binary = atob(data)
  const bytes = new Uint8Array(binary.length)
  for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i)
  return URL.createObjectURL(new Blob([bytes], { type: mime }))
}
