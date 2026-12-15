import { describe, expect, it } from 'vitest'
import type { EmojiError } from '../api'
import {
  asEmojiError,
  fileTooLargeProblem,
  imageProblem,
  imageTooLargeProblem,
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

  it('names a file too large to open', () => {
    expect(fileTooLargeProblem(30 * 1024 * 1024 + 1)).toBe(
      'This file is 31 MiB, too large to open. Choose one under 25 MiB.',
    )
    expect(imageTooLargeProblem(20000, 20000)).toBe(
      'This image is 20,000 × 20,000 px, too large to open. Choose a smaller one.',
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
      /^You’ve reached the limit for emoji added in the last 10 minutes\.$/,
    )
    const start = Date.now()
    const result = refusal(
      error('emoji_rate_limited', { retryAfterMs: 60_000 }),
      'x',
      image,
      context,
    )
    expect(result.retryAt).toBeGreaterThanOrEqual(start + 60_000)
    expect(result.retryAt).toBeLessThanOrEqual(Date.now() + 60_000)
    // No number: the member may have added more than a lowered limit, and
    // without limits the sentence still holds.
    expect(
      refusal(error('emoji_rate_limited'), 'x', image, { ...context, limits: null }).text,
    ).toBe('You’ve reached the limit for emoji added in the last 10 minutes.')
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
