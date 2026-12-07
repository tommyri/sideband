import { describe, expect, it } from 'vitest'
import type { EmojiError } from '../api'
import { gifFrames, isAnimatedPng, sniff } from './image'
import {
  asEmojiError,
  imageProblem,
  limitProblem,
  nameProblem,
  refusal,
  type Context,
  type ImageFacts,
} from './validation'

const limits = { imageBytes: 256 * 1024, frames: 50, emoji: 1000, addsPer10Minutes: 30 }
const context: Context = { serverName: 'Night Shift', taken: new Set(['tapeloop']), limits }
const still = (extra: Partial<ImageFacts> = {}): ImageFacts => ({
  bytes: 4000,
  width: 128,
  height: 128,
  frames: 1,
  animated: false,
  ...extra,
})
const error = (code: EmojiError['code'], extra: Partial<EmojiError> = {}): EmojiError => ({
  code,
  message: 'server text',
  field: null,
  retryAfterMs: null,
  ...extra,
})

describe('name messages', () => {
  it('accepts a good name in any case', () => {
    expect(nameProblem('mic_drop', context)).toBeNull()
    expect(nameProblem('Night-Shift+1', context)).toBeNull()
  })

  it('explains each rule the board lists', () => {
    expect(nameProblem('a', context)).toBe('Use 2 to 32 letters, numbers, _, + or -.')
    expect(nameProblem('x'.repeat(33), context)).toBe('Use 2 to 32 letters, numbers, _, + or -.')
    expect(nameProblem('mic drop', context)).toBe('Use 2 to 32 letters, numbers, _, + or -.')
    expect(nameProblem('_mic', context)).toBe(
      'Start and end with a letter or number, and include at least one letter.',
    )
    expect(nameProblem('1234', context)).toBe(
      'Start and end with a letter or number, and include at least one letter.',
    )
    expect(nameProblem('toString', context)).toBe('“tostring” can’t be used as an emoji name.')
    expect(nameProblem('fire', context)).toBe(':fire: is a standard emoji. Choose another name.')
    expect(nameProblem('TapeLoop', context)).toBe(':tapeloop: is already an emoji on Night Shift.')
  })
})

describe('image messages', () => {
  it('passes an image that fits', () => {
    expect(imageProblem(still(), context)).toBeNull()
    expect(imageProblem(still({ width: 32, height: 8 }), context)).toBeNull()
  })

  it('names the size, dimensions and frames', () => {
    expect(imageProblem(still({ width: 24, height: 20 }), context)).toBe(
      'This image is 24 × 20 px. Use one at least 32 px on its longer side.',
    )
    expect(imageProblem(still({ bytes: 300 * 1024 + 1 }), context)).toBe(
      'This image is 301 KiB. Night Shift allows up to 256 KiB.',
    )
    expect(
      imageProblem(still({ animated: true, frames: 12, width: 200, height: 120 }), context),
    ).toBe('Animated GIFs must be at most 128 × 128 px. This one is 200 × 120.')
    expect(imageProblem(still({ animated: true, frames: 64 }), context)).toBe(
      'This GIF has 64 frames. Night Shift allows up to 50.',
    )
  })

  it('states the emoji limit', () => {
    expect(limitProblem('Night Shift', 1000)).toBe(
      'Night Shift has 1,000 emoji, the most it allows. Ask someone with Manage emoji to make room.',
    )
  })
})

describe('server refusals', () => {
  const image = still({ bytes: 400 * 1024 })

  it('shows name refusals under the name', () => {
    expect(refusal(error('name_taken'), 'tapeloop', image, context)).toEqual({
      place: 'name',
      text: ':tapeloop: is already an emoji on Night Shift.',
    })
    expect(refusal(error('name_held'), 'bassline', image, context)).toEqual({
      place: 'name',
      text: ':bassline: was removed less than 30 days ago. Only members with Manage emoji can use this name.',
    })
  })

  it('shows image refusals under the image', () => {
    expect(refusal(error('image_too_large'), 'big', image, context)).toEqual({
      place: 'file',
      text: 'This image is 400 KiB. Night Shift allows up to 256 KiB.',
    })
    expect(refusal(error('image_animated_png'), 'big', image, context).place).toBe('file')
  })

  it('shows the rest in the footer', () => {
    expect(refusal(error('emoji_limit_reached'), 'x', image, context)).toEqual({
      place: 'footer',
      text: limitProblem('Night Shift', 1000),
    })
    expect(refusal(error('emoji_rate_limited'), 'x', image, context).text).toMatch(
      /^You’ve added 30 emoji in the last 10 minutes\.$/,
    )
    expect(
      refusal(error('emoji_rate_limited', { retryAfterMs: 60_000 }), 'x', image, context).text,
    ).toMatch(/^You’ve added 30 emoji in the last 10 minutes\. Try again at \d\d:\d\d\.$/)
    expect(refusal(error('upload_quota'), 'x', image, context).text).toBe(
      'You’ve reached today’s upload limit on Night Shift. Try again tomorrow.',
    )
    expect(refusal(error('forbidden'), 'x', image, context).text).toBe(
      'You can no longer add emoji on Night Shift.',
    )
    expect(refusal(asEmojiError(new Error('offline')), 'mic', image, context)).toEqual({
      place: 'footer',
      text: 'Couldn’t add :mic:. Check the connection and try again.',
    })
  })
})

describe('reading the image file', () => {
  const png = (...chunks: string[]) => {
    const bytes = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]
    for (const type of chunks)
      bytes.push(0, 0, 0, 0, ...[...type].map((c) => c.charCodeAt(0)), 0, 0, 0, 0)
    return new Uint8Array(bytes)
  }
  // GIF89a, 1 × 1, no global colour table, then the given blocks and a trailer.
  const gif = (frames: number) => {
    const bytes = [0x47, 0x49, 0x46, 0x38, 0x39, 0x61, 1, 0, 1, 0, 0, 0, 0]
    for (let i = 0; i < frames; i++) {
      bytes.push(0x21, 0xf9, 4, 0, 10, 0, 0, 0) // graphic control extension
      bytes.push(0x2c, 0, 0, 0, 0, 1, 0, 1, 0, 0, 2, 2, 0x4c, 0x01, 0)
    }
    bytes.push(0x3b)
    return new Uint8Array(bytes)
  }

  it('knows PNG, JPEG and GIF by their first bytes', () => {
    expect(sniff(png('IHDR'))).toBe('image/png')
    expect(sniff(new Uint8Array([0xff, 0xd8, 0xff, 0xe0]))).toBe('image/jpeg')
    expect(sniff(gif(1))).toBe('image/gif')
    expect(sniff(new TextEncoder().encode('RIFF....WEBP'))).toBeNull()
    expect(sniff(new TextEncoder().encode('<svg xmlns='))).toBeNull()
  })

  it('finds an animated PNG', () => {
    expect(isAnimatedPng(png('IHDR', 'acTL', 'IDAT'))).toBe(true)
    expect(isAnimatedPng(png('IHDR', 'IDAT', 'acTL'))).toBe(false)
  })

  it('counts GIF frames', () => {
    expect(gifFrames(gif(1))).toBe(1)
    expect(gifFrames(gif(3))).toBe(3)
    expect(gifFrames(gif(2).subarray(0, 30))).toBe(0)
  })
})
