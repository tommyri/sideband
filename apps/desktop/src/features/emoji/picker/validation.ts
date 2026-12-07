// Add emoji validation (#78): what the app checks before upload and where
// each of the server's typed errors shows, with the copy from the approved
// “Add emoji · validation messages” board.
import { emoji as builtIn } from '../../chat/rich-model'
import type { EmojiError, EmojiErrorCode, EmojiLimitsView } from '../api'

export const NAME_HELP = 'Letters, numbers, _, + or -. Starts and ends with a letter or number.'

/** `ss-core`'s reserved names: JavaScript object property names. */
const reserved = new Set([
  '__definegetter__',
  '__definesetter__',
  '__lookupgetter__',
  '__lookupsetter__',
  '__proto__',
  'constructor',
  'hasownproperty',
  'isprototypeof',
  'propertyisenumerable',
  'tolocalestring',
  'tostring',
  'valueof',
])

/** “3 Dec”, as the remove confirmation dates an emoji. */
export const shortDate = (at: number) =>
  new Date(at).toLocaleDateString('en-GB', { day: 'numeric', month: 'short' })

export const kib = (bytes: number) => Math.ceil(bytes / 1024)
const count = (value: number) => value.toLocaleString('en-US')

export type Context = {
  serverName: string
  /** Names already on the server, lowercase. */
  taken: ReadonlySet<string>
  limits: EmojiLimitsView | null
}

/** Why `raw` can't be a custom emoji name, or null when the app finds no reason. */
export function nameProblem(raw: string, { serverName, taken }: Context): string | null {
  const name = raw.toLowerCase()
  if (name.length < 2 || name.length > 32 || !/^[a-z0-9_+-]+$/.test(name))
    return 'Use 2 to 32 letters, numbers, _, + or -.'
  if (!/^[a-z0-9].*[a-z0-9]$/.test(name) || !/[a-z]/.test(name))
    return 'Start and end with a letter or number, and include at least one letter.'
  if (reserved.has(name)) return `“${name}” can’t be used as an emoji name.`
  if (builtIn.has(name)) return `:${name}: is a standard emoji. Choose another name.`
  if (taken.has(name)) return `:${name}: is already an emoji on ${serverName}.`
  return null
}

export const typeProblem = 'Choose a PNG, JPEG or GIF. WebP, SVG and animated PNG aren’t supported.'
/** Not drawn: a file or image too large to open at all (see the task notes). */
export const fileTooLargeProblem = (bytes: number) =>
  `This file is ${Math.ceil(bytes / (1024 * 1024))} MiB, too large to open. Choose one under 25 MiB.`
export const imageTooLargeProblem = (width: number, height: number) =>
  `This image is ${count(width)} × ${count(height)} px, too large to open. Choose a smaller one.`
export const sizeProblem = (bytes: number, limit: number, serverName: string) =>
  `This image is ${kib(bytes)} KiB. ${serverName} allows up to ${kib(limit)} KiB.`
export const smallProblem = (width: number, height: number) =>
  `This image is ${width} × ${height} px. Use one at least 32 px on its longer side.`
export const animatedSizeProblem = (width: number, height: number) =>
  `Animated GIFs must be at most 128 × 128 px. This one is ${width} × ${height}.`
export const framesProblem = (frames: number, limit: number, serverName: string) =>
  `This GIF has ${frames} frames. ${serverName} allows up to ${limit}.`
export const limitProblem = (serverName: string, limit: number) =>
  `${serverName} has ${count(limit)} emoji, the most it allows. Ask someone with Manage emoji to make room.`

/** What the app knows about the image being added. */
export type ImageFacts = {
  bytes: number
  width: number
  height: number
  frames: number
  animated: boolean
}

/** Why the image (after cropping and scaling) can't be added, or null. */
export function imageProblem(image: ImageFacts, { serverName, limits }: Context): string | null {
  if (Math.max(image.width, image.height) < 32) return smallProblem(image.width, image.height)
  if (image.animated && (image.width > 128 || image.height > 128))
    return animatedSizeProblem(image.width, image.height)
  if (limits && image.animated && image.frames > limits.frames)
    return framesProblem(image.frames, limits.frames, serverName)
  if (limits && image.bytes > limits.imageBytes)
    return sizeProblem(image.bytes, limits.imageBytes, serverName)
  return null
}

const hhmm = (at: number) =>
  new Date(at).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit', hour12: false })

type Place = 'name' | 'file' | 'footer'
type Copy = { place: Place; text: (error: EmojiError) => string }

/**
 * Where each refusal shows and what it says. Typed over every code, so a
 * new one fails the build until it has copy. `name_held` gets no dates: the
 * error does not carry the removal date.
 */
export function refusal(
  error: EmojiError,
  name: string,
  image: ImageFacts | null,
  context: Context,
) {
  const { serverName, limits } = context
  const failed = `Couldn’t add :${name}:. Check the connection and try again.`
  const general: Copy = { place: 'footer', text: () => failed }
  const asName: Copy = { place: 'name', text: () => nameProblem(name, context) ?? failed }
  const asType: Copy = { place: 'file', text: () => typeProblem }
  const copy: Record<EmojiErrorCode, Copy> = {
    name_missing: asName,
    name_length: asName,
    name_invalid: asName,
    name_reserved: { place: 'name', text: () => `“${name}” can’t be used as an emoji name.` },
    name_built_in: {
      place: 'name',
      text: () => `:${name}: is a standard emoji. Choose another name.`,
    },
    name_taken: { place: 'name', text: () => `:${name}: is already an emoji on ${serverName}.` },
    name_held: {
      place: 'name',
      text: () =>
        `:${name}: was removed less than 30 days ago. Only members with Manage emoji can use this name.`,
    },
    image_type: asType,
    image_animated_png: asType,
    image_unreadable: asType,
    file_missing: asType,
    image_too_large: {
      place: 'file',
      text: () =>
        image && limits ? sizeProblem(image.bytes, limits.imageBytes, serverName) : error.message,
    },
    image_dimensions: {
      place: 'file',
      text: () =>
        image
          ? image.animated
            ? animatedSizeProblem(image.width, image.height)
            : smallProblem(image.width, image.height)
          : error.message,
    },
    image_frames: {
      place: 'file',
      text: () =>
        image && limits ? framesProblem(image.frames, limits.frames, serverName) : error.message,
    },
    emoji_limit_reached: {
      place: 'footer',
      text: () => limitProblem(serverName, limits?.emoji ?? 1000),
    },
    emoji_rate_limited: {
      place: 'footer',
      text: (e) =>
        `You’ve added ${limits?.addsPer10Minutes ?? 30} emoji in the last 10 minutes.` +
        (e.retryAfterMs !== null ? ` Try again at ${hhmm(Date.now() + e.retryAfterMs)}.` : ''),
    },
    upload_quota: {
      place: 'footer',
      text: () => `You’ve reached today’s upload limit on ${serverName}. Try again tomorrow.`,
    },
    forbidden: { place: 'footer', text: () => `You can no longer add emoji on ${serverName}.` },
    unauthorized: { place: 'footer', text: () => `You can no longer add emoji on ${serverName}.` },
    upload_invalid: general,
    field_order: general,
    field_unexpected: general,
    upload_rate_limited: general,
    too_many_transfers: general,
    rate_limited: general,
    internal: general,
    not_found: general,
    invalid: general,
    conflict: general,
    timeout: general,
    unsupported: general,
    disconnected: general,
    invalid_server: general,
    failed: general,
  }
  const entry = copy[error.code] ?? general
  return { place: entry.place, text: entry.text(error) }
}

/** An `EmojiError` from a rejected command, or a generic failure. */
export function asEmojiError(error: unknown): EmojiError {
  if (error && typeof error === 'object' && 'code' in error && typeof error.code === 'string')
    return {
      code: error.code as EmojiErrorCode,
      message: 'message' in error && typeof error.message === 'string' ? error.message : '',
      field: 'field' in error ? (error.field as EmojiError['field']) : null,
      retryAfterMs:
        'retryAfterMs' in error && typeof error.retryAfterMs === 'number'
          ? error.retryAfterMs
          : null,
    }
  return { code: 'failed', message: String(error), field: null, retryAfterMs: null }
}
