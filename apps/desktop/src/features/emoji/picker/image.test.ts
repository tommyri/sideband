import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import {
  MAX_FILE_BYTES,
  endsCleanly,
  fitted,
  gifFrames,
  headerSize,
  isAnimatedPng,
  pick,
  prepare,
  sniff,
  uncropped,
  type Picked,
} from './image'
import { clampRect, cropKey, resize, squareIn } from './crop-model'

// ---- Fixtures: just enough structure for the parsers ----

const u32 = (n: number) => [(n >>> 24) & 255, (n >>> 16) & 255, (n >>> 8) & 255, n & 255]
const chunk = (type: string, data: number[] = []) => [
  ...u32(data.length),
  ...[...type].map((c) => c.charCodeAt(0)),
  ...data,
  0,
  0,
  0,
  0,
]
const png = (width: number, height: number, ...chunks: string[]) =>
  new Uint8Array([
    0x89,
    0x50,
    0x4e,
    0x47,
    0x0d,
    0x0a,
    0x1a,
    0x0a,
    ...chunk('IHDR', [...u32(width), ...u32(height), 8, 6, 0, 0, 0]),
    ...chunks.flatMap((type) => chunk(type, type === 'IDAT' ? [1, 2, 3] : [])),
    ...chunk('IEND'),
  ])
// GIF89a, 2 × 3, no global colour table, the frames, then the trailer.
const gif = (frames: number, after: number[] = [0x3b]) => {
  const bytes = [0x47, 0x49, 0x46, 0x38, 0x39, 0x61, 2, 0, 3, 0, 0, 0, 0]
  for (let i = 0; i < frames; i++) {
    bytes.push(0x21, 0xf9, 4, 0, 10, 0, 0, 0) // graphic control extension
    bytes.push(0x2c, 0, 0, 0, 0, 2, 0, 3, 0, 0, 2, 2, 0x4c, 0x01, 0)
  }
  bytes.push(...after)
  return new Uint8Array(bytes)
}
// SOI, a JFIF APP0, a baseline frame header, a scan and EOI.
const jpeg = (width: number, height: number, end = [0xff, 0xd9]) =>
  new Uint8Array([
    0xff,
    0xd8,
    0xff,
    0xe0,
    0,
    16,
    ...[0x4a, 0x46, 0x49, 0x46, 0, 1, 1, 0, 0, 1, 0, 1, 0, 0],
    0xff,
    0xc0,
    0,
    11,
    8,
    height >> 8,
    height & 255,
    width >> 8,
    width & 255,
    1,
    1,
    0x11,
    0,
    0xff,
    0xda,
    0,
    8,
    1,
    1,
    0,
    0,
    63,
    0,
    0x12,
    0x34,
    ...end,
  ])

const file = (bytes: Uint8Array, size = bytes.length) => {
  const value = new File([bytes as BlobPart], 'emoji')
  Object.defineProperty(value, 'size', { value: size })
  Object.defineProperty(value, 'arrayBuffer', {
    configurable: true,
    writable: true,
    value: async () => bytes.slice().buffer,
  })
  return value
}

describe('the file’s structure', () => {
  it('knows PNG, JPEG and GIF by their first bytes', () => {
    expect(sniff(png(1, 1))).toBe('image/png')
    expect(sniff(jpeg(1, 1))).toBe('image/jpeg')
    expect(sniff(gif(1))).toBe('image/gif')
    expect(sniff(new TextEncoder().encode('RIFF....WEBP'))).toBeNull()
    expect(sniff(new TextEncoder().encode('<svg xmlns='))).toBeNull()
  })

  it('finds an animated PNG by any animation chunk, before or after the image data', () => {
    expect(isAnimatedPng(png(64, 64, 'IDAT'))).toBe(false)
    expect(isAnimatedPng(png(64, 64, 'acTL', 'IDAT'))).toBe(true)
    expect(isAnimatedPng(png(64, 64, 'IDAT', 'acTL'))).toBe(true)
    expect(isAnimatedPng(png(64, 64, 'IDAT', 'fcTL'))).toBe(true)
    expect(isAnimatedPng(png(64, 64, 'IDAT', 'fdAT'))).toBe(true)
  })

  it('counts GIF frames and refuses a GIF that does not end at its trailer', () => {
    expect(gifFrames(gif(1))).toBe(1)
    expect(gifFrames(gif(3))).toBe(3)
    expect(gifFrames(gif(2, []))).toBe(0)
    expect(gifFrames(gif(2, [0x3b, 0x00]))).toBe(0)
    expect(gifFrames(gif(2, [0x3b, ...new TextEncoder().encode('hidden')]))).toBe(0)
    expect(gifFrames(gif(2).subarray(0, 30))).toBe(0)
  })

  it('knows whether a file ends at its end marker', () => {
    expect(endsCleanly(png(64, 64, 'IDAT'), 'image/png')).toBe(true)
    expect(endsCleanly(new Uint8Array([...png(64, 64, 'IDAT'), 0]), 'image/png')).toBe(false)
    expect(endsCleanly(jpeg(64, 64), 'image/jpeg')).toBe(true)
    expect(endsCleanly(jpeg(64, 64, [0xff, 0xd9, 1, 2]), 'image/jpeg')).toBe(false)
    expect(endsCleanly(gif(1, [0x3b, 1]), 'image/gif')).toBe(false)
  })

  it('reads the size from the header', () => {
    expect(headerSize(png(300, 200), 'image/png')).toEqual({ width: 300, height: 200 })
    expect(headerSize(gif(1), 'image/gif')).toEqual({ width: 2, height: 3 })
    expect(headerSize(jpeg(640, 480), 'image/jpeg')).toEqual({ width: 640, height: 480 })
    // A JPEG whose scan comes before any frame header has no size.
    expect(headerSize(new Uint8Array([0xff, 0xd8, 0xff, 0xda, 0, 2]), 'image/jpeg')).toBeNull()
  })
})

describe('choosing a file', () => {
  const decode = vi.fn<() => Promise<void>>()
  let natural = { width: 0, height: 0 }
  beforeEach(() => {
    URL.createObjectURL = vi.fn(() => 'blob:emoji')
    URL.revokeObjectURL = vi.fn()
    HTMLImageElement.prototype.decode = decode
    decode.mockReset().mockResolvedValue(undefined)
    Object.defineProperty(HTMLImageElement.prototype, 'naturalWidth', {
      configurable: true,
      get: () => natural.width,
    })
    Object.defineProperty(HTMLImageElement.prototype, 'naturalHeight', {
      configurable: true,
      get: () => natural.height,
    })
  })

  it('reads a still image at its shown size', async () => {
    natural = { width: 480, height: 640 } // a JPEG turned a quarter by its tag
    const result = await pick(file(jpeg(640, 480)))
    expect(result).toMatchObject({
      ok: true,
      picked: { type: 'image/jpeg', width: 480, height: 640, frames: 1, clean: true },
    })
  })

  it('refuses a large file before reading it', async () => {
    const big = file(png(64, 64), MAX_FILE_BYTES + 1)
    const read = vi.spyOn(big, 'arrayBuffer')
    expect(await pick(big)).toEqual({ ok: false, reason: 'file-size', bytes: MAX_FILE_BYTES + 1 })
    expect(read).not.toHaveBeenCalled()
  })

  it('refuses a header asking for a huge bitmap before decoding', async () => {
    expect(await pick(file(png(100_000, 100_000)))).toEqual({
      ok: false,
      reason: 'dimensions',
      width: 100_000,
      height: 100_000,
    })
    expect(await pick(file(jpeg(20_000, 100)))).toMatchObject({ reason: 'dimensions' })
    expect(await pick(file(png(8000, 7000)))).toMatchObject({ reason: 'dimensions' })
    expect(decode).not.toHaveBeenCalled()
  })

  it('refuses other formats, animated PNGs and broken files', async () => {
    expect(await pick(file(new TextEncoder().encode('<svg/>')))).toEqual({
      ok: false,
      reason: 'type',
    })
    expect(await pick(file(png(64, 64, 'IDAT', 'acTL')))).toEqual({ ok: false, reason: 'type' })
    expect(await pick(file(gif(2, [0x3b, 9])))).toEqual({ ok: false, reason: 'type' })
    expect(await pick(file(png(0, 64)))).toEqual({ ok: false, reason: 'type' })
  })

  it('turns a failed read or decode into a message, and frees the image', async () => {
    decode.mockRejectedValue(new Error('EncodingError'))
    expect(await pick(file(png(64, 64, 'IDAT')))).toEqual({ ok: false, reason: 'type' })
    expect(URL.revokeObjectURL).toHaveBeenCalledWith('blob:emoji')
    const unreadable = file(png(64, 64))
    Object.defineProperty(unreadable, 'arrayBuffer', {
      value: () => Promise.reject(new Error('NotReadableError')),
    })
    expect(await pick(unreadable)).toEqual({ ok: false, reason: 'type' })
  })
})

describe('the bytes uploaded', () => {
  const drawImage = vi.fn()
  const encoded = new Uint8Array([9, 9, 9])
  let encodedType = ''
  beforeEach(() => {
    drawImage.mockReset()
    HTMLCanvasElement.prototype.getContext = vi.fn(() => ({
      drawImage,
      imageSmoothingQuality: 'low',
    })) as never
    HTMLCanvasElement.prototype.toBlob = function (callback, type) {
      encodedType = type ?? ''
      callback({ arrayBuffer: async () => encoded.buffer } as Blob)
    }
  })
  afterEach(() => vi.restoreAllMocks())

  const picked = (extra: Partial<Picked> = {}): Picked => ({
    file: new File([], 'x'),
    bytes: new Uint8Array([1, 2, 3]),
    type: 'image/png',
    width: 100,
    height: 60,
    frames: 1,
    clean: true,
    url: 'blob:x',
    image: new Image(),
    ...extra,
  })
  const whole = { x: 0, y: 0, width: 100, height: 60 }

  it('scales down to fit 128 × 128 and never up', () => {
    expect(fitted(512, 256)).toEqual({ width: 128, height: 64 })
    expect(fitted(100, 400)).toEqual({ width: 32, height: 128 })
    expect(fitted(64, 40)).toEqual({ width: 64, height: 40 })
    expect(fitted(1000, 3)).toEqual({ width: 128, height: 1 })
  })

  it('knows an uncropped image that already fits', () => {
    expect(uncropped(picked(), whole)).toBe(true)
    expect(uncropped(picked(), { ...whole, width: 99 })).toBe(false)
    expect(uncropped(picked({ width: 200, height: 60 }), { ...whole, width: 200 })).toBe(false)
  })

  it('uploads an image that fits, uncropped, as it is', async () => {
    const bytes = picked().bytes
    const result = await prepare(picked({ bytes }), whole)
    expect(result.bytes).toBe(bytes)
    expect(result).toMatchObject({ type: 'image/png', width: 100, height: 60 })
    expect(drawImage).not.toHaveBeenCalled()
  })

  it('uploads an animated GIF as it is, even when the crop changed', async () => {
    const gifPicked = picked({ type: 'image/gif', frames: 4 })
    expect((await prepare(gifPicked, { ...whole, width: 50 })).bytes).toBe(gifPicked.bytes)
  })

  it('redraws a crop at its fitted size, a JPEG as JPEG', async () => {
    const big = picked({ type: 'image/jpeg', width: 1000, height: 800 })
    const result = await prepare(big, { x: 100, y: 50, width: 512, height: 256 })
    expect(drawImage).toHaveBeenCalledWith(big.image, 100, 50, 512, 256, 0, 0, 128, 64)
    expect(result).toEqual({ bytes: encoded, type: 'image/jpeg', width: 128, height: 64 })
    expect(encodedType).toBe('image/jpeg')
  })

  it('redraws a file with bytes after its end, which the server would refuse', async () => {
    const result = await prepare(picked({ clean: false, type: 'image/gif' }), whole)
    expect(drawImage).toHaveBeenCalledOnce()
    expect(result.type).toBe('image/png')
  })
})

describe('the crop', () => {
  it('starts as the largest centred square', () => {
    expect(squareIn(300, 200)).toEqual({ x: 50, y: 0, width: 200, height: 200 })
    expect(squareIn(300, 200, { x: 0, y: 0, width: 120, height: 80 })).toEqual({
      x: 20,
      y: 0,
      width: 80,
      height: 80,
    })
  })

  it('keeps a square from the opposite corner and inside the image', () => {
    const rect = { x: 50, y: 0, width: 200, height: 200 }
    // Dragging the south-east corner in keeps the north-west one.
    expect(resize(rect, 'se', 150, 90, 300, 200, true)).toEqual({
      x: 50,
      y: 0,
      width: 100,
      height: 100,
    })
    // Dragging the north-west corner out stops at the edges.
    expect(
      resize({ x: 100, y: 100, width: 50, height: 50 }, 'nw', -500, -500, 300, 200, true),
    ).toEqual({ x: 0, y: 0, width: 150, height: 150 })
    // Never smaller than 32 px.
    expect(resize(rect, 'se', 51, 1, 300, 200, true)).toMatchObject({ width: 32, height: 32 })
  })

  it('moves each edge on its own without Keep square', () => {
    const rect = { x: 50, y: 0, width: 200, height: 200 }
    expect(resize(rect, 'e', 280, 0, 300, 200, false)).toEqual({
      x: 50,
      y: 0,
      width: 230,
      height: 200,
    })
    expect(resize(rect, 'n', 0, 150, 300, 200, false)).toEqual({
      x: 50,
      y: 150,
      width: 200,
      height: 50,
    })
    expect(resize(rect, 'w', 240, 0, 300, 200, false)).toMatchObject({ x: 218, width: 32 })
  })

  it('moves by 1 px, or 10 with Shift, and resizes with + and −', () => {
    const rect = { x: 50, y: 0, width: 100, height: 100 }
    expect(cropKey(rect, 'ArrowRight', false, 300, 200, true)).toMatchObject({ x: 51, y: 0 })
    expect(cropKey(rect, 'ArrowDown', true, 300, 200, true)).toMatchObject({ x: 50, y: 10 })
    expect(cropKey(rect, 'ArrowUp', false, 300, 200, true)).toMatchObject({ y: 0 })
    expect(cropKey(rect, '+', false, 300, 200, true)).toEqual({
      x: 49,
      y: 0,
      width: 102,
      height: 102,
    })
    expect(cropKey(rect, '−', true, 300, 200, true)).toEqual({
      x: 60,
      y: 10,
      width: 80,
      height: 80,
    })
    expect(cropKey(rect, '-', false, 300, 200, false)).toMatchObject({ width: 98, height: 98 })
    expect(cropKey(rect, 'a', false, 300, 200, true)).toBeNull()
  })

  it('stays inside the image', () => {
    expect(clampRect({ x: 290, y: -5, width: 100, height: 500 }, 300, 200)).toEqual({
      x: 200,
      y: 0,
      width: 100,
      height: 200,
    })
  })
})
