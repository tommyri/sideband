// Reading and cropping an Add emoji image in the webview (#78): the type by
// its first bytes, an animated PNG by its `acTL` chunk, GIF frames by walking
// the blocks without decoding them, and a still crop scaled to fit 128 × 128
// on a canvas. No library: the formats need only these few checks.

export type ImageType = 'image/png' | 'image/jpeg' | 'image/gif'

export const MAX_SIDE = 128

/** PNG, JPEG or GIF by signature; null for anything else (WebP, SVG, …). */
export function sniff(bytes: Uint8Array): ImageType | null {
  const starts = (...signature: number[]) => signature.every((byte, i) => bytes[i] === byte)
  if (starts(0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a)) return 'image/png'
  if (starts(0xff, 0xd8, 0xff)) return 'image/jpeg'
  if (
    starts(0x47, 0x49, 0x46, 0x38) &&
    (bytes[4] === 0x37 || bytes[4] === 0x39) &&
    bytes[5] === 0x61
  )
    return 'image/gif'
  return null
}

/** Whether a PNG declares animation (`acTL` before its image data). */
export function isAnimatedPng(bytes: Uint8Array): boolean {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength)
  let at = 8
  while (at + 8 <= bytes.length) {
    const length = view.getUint32(at)
    const type = String.fromCharCode(...bytes.subarray(at + 4, at + 8))
    if (type === 'acTL') return true
    if (type === 'IDAT' || type === 'IEND') return false
    at += 12 + length
  }
  return false
}

/** Frames in a GIF, counted from its image descriptors; 0 if it is malformed. */
export function gifFrames(bytes: Uint8Array): number {
  let at = 13
  const flags = bytes[10] ?? 0
  if (flags & 0x80) at += 3 * (1 << ((flags & 0x07) + 1))
  const skipBlocks = () => {
    while (at < bytes.length) {
      const size = bytes[at]!
      at += 1
      if (size === 0) return true
      at += size
    }
    return false
  }
  let frames = 0
  while (at < bytes.length) {
    const block = bytes[at]
    if (block === 0x3b) return frames
    if (block === 0x21) {
      at += 2
      if (!skipBlocks()) return 0
    } else if (block === 0x2c) {
      frames += 1
      const local = bytes[at + 9] ?? 0
      at += 10
      if (local & 0x80) at += 3 * (1 << ((local & 0x07) + 1))
      at += 1 // LZW minimum code size
      if (!skipBlocks()) return 0
    } else return 0
  }
  return frames
}

export type Picked = {
  file: File
  bytes: Uint8Array
  type: ImageType
  width: number
  height: number
  /** 1 for a still image. */
  frames: number
  /** Object URL of the file, for the crop and an animated preview. */
  url: string
  image: HTMLImageElement
}

export type PickResult = { ok: true; picked: Picked } | { ok: false }

/** Reads a chosen file; `ok: false` when it is not a PNG, JPEG or GIF we accept. */
export async function pick(file: File): Promise<PickResult> {
  const bytes = new Uint8Array(await file.arrayBuffer())
  const type = sniff(bytes)
  if (!type || (type === 'image/png' && isAnimatedPng(bytes))) return { ok: false }
  const frames = type === 'image/gif' ? gifFrames(bytes) : 1
  if (frames < 1) return { ok: false }
  const url = URL.createObjectURL(new Blob([bytes], { type }))
  const image = new Image()
  image.src = url
  try {
    await image.decode()
  } catch {
    URL.revokeObjectURL(url)
    return { ok: false }
  }
  // The decoded size follows a JPEG's rotation tag, as the emoji will show.
  return {
    ok: true,
    picked: {
      file,
      bytes,
      type,
      width: image.naturalWidth,
      height: image.naturalHeight,
      frames,
      url,
      image,
    },
  }
}

export type Rect = { x: number; y: number; width: number; height: number }

/** `width` × `height` scaled down, never up, to fit 128 × 128. */
export function fitted(width: number, height: number) {
  const scale = Math.min(1, MAX_SIDE / Math.max(width, height))
  return {
    width: Math.max(1, Math.round(width * scale)),
    height: Math.max(1, Math.round(height * scale)),
  }
}

/** Whether `crop` is the whole image and the image already fits. */
export const uncropped = (picked: Picked, crop: Rect) =>
  crop.x === 0 &&
  crop.y === 0 &&
  crop.width === picked.width &&
  crop.height === picked.height &&
  Math.max(picked.width, picked.height) <= MAX_SIDE

export type Prepared = { bytes: Uint8Array; type: ImageType; width: number; height: number }

/**
 * The bytes to upload: the file as it is when it already fits and is not
 * cropped (#78), else the crop drawn at its fitted size (a JPEG stays JPEG,
 * anything else becomes PNG). An animated GIF is never redrawn.
 */
export async function prepare(picked: Picked, crop: Rect): Promise<Prepared> {
  if (picked.frames > 1 || uncropped(picked, crop))
    return { bytes: picked.bytes, type: picked.type, width: picked.width, height: picked.height }
  const size = fitted(crop.width, crop.height)
  const canvas = document.createElement('canvas')
  canvas.width = size.width
  canvas.height = size.height
  const context = canvas.getContext('2d')
  if (!context) throw new Error('canvas unavailable')
  context.imageSmoothingQuality = 'high'
  context.drawImage(
    picked.image,
    crop.x,
    crop.y,
    crop.width,
    crop.height,
    0,
    0,
    size.width,
    size.height,
  )
  const type: ImageType = picked.type === 'image/jpeg' ? 'image/jpeg' : 'image/png'
  const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, type, 0.92))
  if (!blob) throw new Error('could not encode the crop')
  return {
    bytes: new Uint8Array(await blob.arrayBuffer()),
    type,
    width: size.width,
    height: size.height,
  }
}

export function base64(bytes: Uint8Array): string {
  let text = ''
  for (let i = 0; i < bytes.length; i += 0x8000)
    text += String.fromCharCode(...bytes.subarray(i, i + 0x8000))
  return btoa(text)
}
