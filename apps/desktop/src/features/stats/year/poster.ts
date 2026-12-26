import type { LocalProfile } from '../../../lib/generated/LocalProfile'
import { HOUR, round, traits, worth } from '../review/story'
import { duration, nameOf, number } from '../words'
import type { YearReview } from './story'
import { circle, outline, rect, train } from './train'

/** The picture is this wide and high. */
export const SIDE = 1080
const GROUND = 930

export type Show = { me: boolean; friends: boolean; rooms: boolean }
/** Names of others are off until the member turns them on. */
export const start: Show = { me: true, friends: false, rooms: false }

export type Poster = {
  /** The member's own name with the year, or only the year. */
  title: string
  loud: string
  under: string
  facts: [name: string, value: string][]
}

/** What the picture says. What isn't there is left out. Direct messages and
 * groups are never on it. */
export function posterOf(review: YearReview, name: string, show: Show): Poster {
  const { summary } = review
  const enough = worth(review)
  const [friend] = summary.people
  const facts: Poster['facts'] = []
  if (friend && enough.people)
    facts.push(
      show.friends
        ? ['Most with', nameOf(friend.member)]
        : ['Friends', number(summary.people.length)],
    )
  if (show.rooms && enough.room && summary.home) facts.push(['Home room', summary.home.name])
  else if (summary.night && enough.night)
    facts.push(['Longest night', duration(summary.night.amount)])
  const [first] = review.traits
  if (first) facts.push(['I am', traits[first.kind].name])
  const voice = summary.friends >= 3 * HOUR
  return {
    title: show.me ? `${name}’s ${review.period}` : review.period,
    loud: voice ? round(summary.friends) : number(summary.messages),
    under: voice ? 'with friends' : 'messages',
    facts,
  }
}

/** The same words for someone who doesn't see the picture. */
export const describe = ({ title, loud, under, facts }: Poster) =>
  [title, `${loud} ${under}`, ...facts.map((fact) => fact.join(': ')), 'Sideband'].join('. ')

const load = (source: string) =>
  new Promise<HTMLImageElement>((resolve, reject) => {
    const image = new Image()
    image.onload = () => resolve(image)
    image.onerror = reject
    image.src = source
  })

/** Text is drawn small and scaled up. A large font size would give Inter's
 * other cut, which the app does not use. */
const DRAWN = 16
function write(
  context: CanvasRenderingContext2D,
  text: string,
  { x, y, size, most }: { x: number; y: number; size: number; most: number },
) {
  context.font = `700 ${DRAWN}px Inter, ui-sans-serif, -apple-system, 'Segoe UI', sans-serif`
  const wide = (value: string) => (context.measureText(value).width * size) / DRAWN
  // A long name gets smaller letters, and then an end.
  const fit = size * Math.max(0.65, Math.min(1, most / wide(text)))
  let shown = text
  const letters = [...text]
  while (letters.length > 1 && (wide(shown) * fit) / size > most) {
    letters.pop()
    shown = letters.join('').trimEnd() + '…'
  }
  context.save()
  // Text of every size stands on the same line.
  context.translate(x, y + size * 0.92)
  context.scale(fit / DRAWN, fit / DRAWN)
  context.fillText(shown, 0, 0)
  context.restore()
}

function land(context: CanvasRenderingContext2D) {
  const sky = context.createLinearGradient(0, 0, 0, SIDE)
  sky.addColorStop(0, '#131a40')
  sky.addColorStop(0.5, '#44457c')
  sky.addColorStop(0.8, '#d08fa3')
  sky.addColorStop(1, '#d08fa3')
  context.fillStyle = sky
  context.fillRect(0, 0, SIDE, SIDE)
  const fill = (d: string, color: string, opacity = 1) => {
    context.globalAlpha = opacity
    context.fillStyle = color
    context.fill(new Path2D(d))
    context.globalAlpha = 1
  }
  const ridge = (points: [number, number][], color: string) =>
    fill(outline([[-20, GROUND], ...points, [1100, GROUND]]), color)
  ridge(
    [
      [0, 760],
      [130, 610],
      [260, 740],
      [420, 560],
      [590, 750],
      [740, 640],
      [880, 740],
      [1000, 590],
      [1100, 720],
    ],
    '#4b5089',
  )
  ridge(
    [
      [-20, 830],
      [180, 790],
      [420, 840],
      [700, 780],
      [900, 820],
      [1100, 790],
    ],
    '#8794c6',
  )
  for (let i = 0; i < 40; i++)
    fill(circle((i * 211 + 37) % SIDE, 560 + ((i * 127) % 360), (5 + (i % 4)) / 2), '#ffffff', 0.6)
  fill(rect(0, GROUND, SIDE, SIDE - GROUND), '#0a0d1c')
  for (const { d, fill: color } of train(800, GROUND, 88, {
    count: 5,
    wide: 180,
    gap: 6,
    windows: 5,
    axles: 2,
  }))
    fill(d, color)
}

const columns = [64, 384, 714]

/** Draw it. Nothing leaves this computer. */
export async function draw(
  canvas: HTMLCanvasElement,
  poster: Poster,
  profile: Pick<LocalProfile, 'name' | 'photo'> | null,
  live: () => boolean,
) {
  const photo = profile?.photo ? await load(profile.photo).catch(() => null) : null
  await document.fonts?.load(`700 ${DRAWN}px Inter`).catch(() => {})
  const context = canvas.getContext('2d')
  // A later choice is being drawn.
  if (!context || !live()) return
  context.textBaseline = 'alphabetic'
  land(context)
  let left = 64
  if (profile) {
    context.save()
    context.beginPath()
    context.arc(106, 106, 42, 0, 2 * Math.PI)
    context.clip()
    if (photo) {
      const { naturalWidth: wide, naturalHeight: high } = photo
      const side = Math.min(wide, high) || 1
      context.drawImage(photo, (wide - side) / 2, (high - side) / 2, side, side, 64, 64, 84, 84)
    } else {
      context.fillStyle = '#afcec4'
      context.fillRect(64, 64, 84, 84)
    }
    context.restore()
    if (!photo) {
      const letter = [...new Intl.Segmenter().segment(profile.name.trim())][0]?.segment ?? ''
      context.fillStyle = '#17191e'
      context.textAlign = 'center'
      write(context, letter.toLocaleUpperCase(), { x: 106, y: 86, size: 40, most: 80 })
      context.textAlign = 'left'
    }
    left = 172
  }
  context.fillStyle = '#f2f5f6'
  write(context, poster.title, { x: left, y: 80, size: 46, most: SIDE - left - 64 })
  write(context, poster.loud, { x: 64, y: 184, size: 150, most: SIDE - 128 })
  write(context, poster.under, { x: 64, y: 346, size: 46, most: SIDE - 128 })
  for (const [i, [name, value]] of poster.facts.entries()) {
    const x = columns[i]!
    const most = (columns[i + 1] ?? SIDE - 34) - x - 30
    write(context, name, { x, y: 444, size: 26, most })
    write(context, value, { x, y: 480, size: 44, most })
  }
  write(context, 'Sideband', { x: 64, y: 982, size: 34, most: SIDE - 128 })
}

export const pngOf = (canvas: HTMLCanvasElement) =>
  new Promise<Blob>((resolve, reject) =>
    canvas.toBlob((blob) => (blob ? resolve(blob) : reject(new Error('No picture'))), 'image/png'),
  )
