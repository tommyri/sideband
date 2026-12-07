// Reading and cropping an Add emoji image in the webview (#78): the type by
// its first bytes, the pixel size from the header before anything is
// decoded, an animated PNG by its animation chunks, GIF frames by walking the
// blocks without decoding them, and a still crop scaled to fit 128 × 128 on a
// canvas. No library: the formats need only these few checks. The checks on
// a file uploaded as it is follow `ss-server`'s (`emoji/image.rs`), so the
// member hears about a problem before the upload.

export type ImageType = 'image/png' | 'image/jpeg' | 'image/gif'

export const MAX_SIDE = 128

/**
 * Largest file read: the attachment limit. A still image is scaled down, so
 * it may be far larger than the server's emoji limit, but nothing a person
 * would crop to 128 × 128 needs more.
 */
export const MAX_FILE_BYTES = 25 * 1024 * 1024
/**
 * Largest image decoded: 50 megapixels (about 200 MB once decoded), which
 * takes a 48-megapixel camera photo, and 16,384 px on a side, the largest
 * canvas side WebKit and Chromium draw. A header declaring more is refused
 * before decoding, so a tiny file cannot ask for gigabytes.
 */
export const MAX_PIXELS = 50_000_000
export const MAX_DECODE_SIDE = 16_384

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

const view = (bytes: Uint8Array) => new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength)
const chunkType = (bytes: Uint8Array, at: number) =>
  String.fromCharCode(...bytes.subarray(at + 4, at + 8))

/** Whether a PNG has an animation chunk (`acTL`, `fcTL` or `fdAT`) anywhere. */
export function isAnimatedPng(bytes: Uint8Array): boolean {
  const data = view(bytes)
  let at = 8
  while (at + 8 <= bytes.length) {
    const type = chunkType(bytes, at)
    if (type === 'acTL' || type === 'fcTL' || type === 'fdAT') return true
    if (type === 'IEND') return false
    at += 12 + data.getUint32(at)
  }
  return false
}

/**
 * Frames in a GIF, counted from its image descriptors; 0 if it is malformed,
 * including a missing trailer or bytes after it.
 */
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
    if (block === 0x3b) return at === bytes.length - 1 ? frames : 0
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
  return 0
}

/**
 * Whether the file ends exactly at its end marker (`IEND`, `EOI`, the GIF
 * trailer), as the server requires of a file uploaded as it is.
 */
export function endsCleanly(bytes: Uint8Array, type: ImageType): boolean {
  if (type === 'image/gif') return gifFrames(bytes) > 0
  if (type === 'image/jpeg')
    return bytes.length >= 4 && bytes[bytes.length - 2] === 0xff && bytes[bytes.length - 1] === 0xd9
  const data = view(bytes)
  let at = 8
  while (at + 12 <= bytes.length) {
    const next = at + 12 + data.getUint32(at)
    if (chunkType(bytes, at) === 'IEND') return next === bytes.length
    at = next
  }
  return false
}

/**
 * The pixel size the header declares (`IHDR`, the JPEG frame header, the GIF
 * screen), read without decoding; null when there is none before the image
 * data. A JPEG's size is before its rotation tag is applied.
 */
export function headerSize(
  bytes: Uint8Array,
  type: ImageType,
): { width: number; height: number } | null {
  const data = view(bytes)
  if (type === 'image/png') {
    if (bytes.length < 24 || chunkType(bytes, 8) !== 'IHDR') return null
    return { width: data.getUint32(16), height: data.getUint32(20) }
  }
  if (type === 'image/gif') {
    if (bytes.length < 10) return null
    return { width: data.getUint16(6, true), height: data.getUint16(8, true) }
  }
  let at = 2
  while (at + 4 <= bytes.length) {
    if (bytes[at] !== 0xff) return null
    const marker = bytes[at + 1]!
    if (marker === 0xff) {
      at += 1
      continue
    }
    if (marker === 0x01 || (marker >= 0xd0 && marker <= 0xd8)) {
      at += 2
      continue
    }
    // A scan or the end before any frame header.
    if (marker === 0xda || marker === 0xd9) return null
    const length = data.getUint16(at + 2)
    const frame = marker >= 0xc0 && marker <= 0xcf && ![0xc4, 0xc8, 0xcc].includes(marker)
    if (frame) {
      if (at + 9 > bytes.length) return null
      return { width: data.getUint16(at + 7), height: data.getUint16(at + 5) }
    }
    at += 2 + length
  }
  return null
}

export type Picked = {
  file: File
  bytes: Uint8Array
  type: ImageType
  /** As shown: after a JPEG's rotation tag. */
  width: number
  height: number
  /** 1 for a still image. */
  frames: number
  /** Whether the file could be uploaded as it is (it ends at its end marker). */
  clean: boolean
  /** Object URL of the file, for the crop and an animated preview. */
  url: string
  image: HTMLImageElement
}

export type PickResult =
  | { ok: true; picked: Picked }
  /** Not a PNG, JPEG or GIF we accept, or it could not be read. */
  | { ok: false; reason: 'type' }
  | { ok: false; reason: 'file-size'; bytes: number }
  | { ok: false; reason: 'dimensions'; width: number; height: number }

/** Reads a chosen file. Its size and header are checked before decoding. */
export async function pick(file: File): Promise<PickResult> {
  if (file.size > MAX_FILE_BYTES) return { ok: false, reason: 'file-size', bytes: file.size }
  let url: string | null = null
  try {
    const bytes = new Uint8Array(await file.arrayBuffer())
    const type = sniff(bytes)
    if (!type || (type === 'image/png' && isAnimatedPng(bytes)))
      return { ok: false, reason: 'type' }
    const frames = type === 'image/gif' ? gifFrames(bytes) : 1
    const size = headerSize(bytes, type)
    if (frames < 1 || !size || !size.width || !size.height) return { ok: false, reason: 'type' }
    if (
      size.width * size.height > MAX_PIXELS ||
      Math.max(size.width, size.height) > MAX_DECODE_SIDE
    )
      return { ok: false, reason: 'dimensions', ...size }
    url = URL.createObjectURL(new Blob([bytes], { type }))
    const image = new Image()
    image.src = url
    await image.decode()
    // WebKit shows a JPEG the way its rotation tag says, and reports and
    // draws that size; the server keeps the tag on a file uploaded as it is.
    return {
      ok: true,
      picked: {
        file,
        bytes,
        type,
        width: image.naturalWidth,
        height: image.naturalHeight,
        frames,
        clean: endsCleanly(bytes, type),
        url,
        image,
      },
    }
  } catch {
    if (url) URL.revokeObjectURL(url)
    return { ok: false, reason: 'type' }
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
 * The bytes to upload: the file as it is when it already fits, is not
 * cropped (#78) and ends at its end marker, else the crop drawn at its fitted size (a JPEG stays JPEG,
 * anything else becomes PNG). An animated GIF is never redrawn. A redrawn
 * image is in sRGB without its colour profile.
 */
export async function prepare(picked: Picked, crop: Rect): Promise<Prepared> {
  if (picked.frames > 1 || (picked.clean && uncropped(picked, crop)))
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
