// Pictures in a form (#246). Sideband reads the text in them on this computer and
// gives that to the app, which fills in what it can. Nobody else gets the pictures.
import { useEffect, useRef, useState } from 'react'
import type { PictureText } from '../../lib/generated/PictureText'
import { readPicture } from './api'
import type { Data } from './check'

export const MAX_PICTURES = 4

export interface Picture {
  id: number
  url: string
  /** What it says, once it's read. */
  lines: PictureText[] | null
}

const WHY: Record<string, string> = {
  picture_too_large: 'That picture is too large.',
  not_a_picture: 'That file isn’t a picture Sideband can read.',
}
const whyNot = (error: unknown): string =>
  WHY[error && typeof error === 'object' && 'code' in error ? String(error.code) : ''] ??
  'The picture couldn’t be read. You can type it in instead.'

let last = 0

/**
 * The pictures in a form. `hand` gets what they say each time that changes, and
 * whether there is something new to fill in.
 */
export function usePictures(
  start: Picture[],
  {
    hand,
    tell,
    keep,
  }: {
    hand: (pictures: Data, adds: boolean) => Promise<void>
    tell: (problem: string) => void
    keep: (pictures: Picture[]) => void
  },
) {
  const [pictures, setPictures] = useState(start)
  const [reading, setReading] = useState(false)
  const now = useRef(start)
  /** Something was read that the app hasn't heard about. */
  const fresh = useRef(false)
  const here = useRef(true)
  useEffect(() => {
    here.current = true
    return () => void (here.current = false)
  }, [])

  const set = (to: Picture[]) => {
    now.current = to
    keep(to)
    setPictures(to)
  }
  const drop = (id: number) => {
    const gone = now.current.find((picture) => picture.id === id)
    if (!gone) return
    URL.revokeObjectURL(gone.url)
    set(now.current.filter((picture) => picture !== gone))
  }
  const waits = () => now.current.some(({ lines }) => !lines)
  const handOver = (adds: boolean) =>
    hand(
      now.current.map(({ lines }) => (lines ?? []).map((line) => ({ ...line }))),
      adds,
    )

  const add = async (files: Blob[]) => {
    const room = MAX_PICTURES - now.current.length
    tell(files.length > room ? `There is room for ${MAX_PICTURES} pictures.` : '')
    const added = files
      .slice(0, room)
      .map((file) => ({ file, id: ++last, url: URL.createObjectURL(file) }))
    if (!added.length) return
    setReading(true)
    set([...now.current, ...added.map(({ id, url }) => ({ id, url, lines: null }))])
    for (const { file, id } of added) {
      try {
        const lines = await readPicture(file)
        fresh.current = true
        set(now.current.map((picture) => (picture.id === id ? { ...picture, lines } : picture)))
      } catch (error) {
        drop(id)
        if (here.current) tell(whyNot(error))
      }
    }
    // Closed before the app could use them.
    if (!here.current) return added.forEach(({ id }) => drop(id))
    if (waits()) return
    if (fresh.current) {
      fresh.current = false
      await handOver(true)
    }
    if (!waits()) setReading(false)
  }

  const remove = (id: number) => {
    drop(id)
    tell('')
    // Something is still being read, and that is handed over with the rest.
    if (waits()) return
    setReading(false)
    void handOver(false)
  }
  return { pictures, reading, add, remove }
}
