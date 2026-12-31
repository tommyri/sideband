import { Channel, invoke } from '@tauri-apps/api/core'
import { invokeBridge } from '../../../lib/tauri'
import type { Sound, SoundPack } from '../model'
import type { Draft, Part } from './model'

/** The installed pack that is changed, or null for a new one. */
type Pack = string | null

export const soundDraft = (pack: Pack) => invokeBridge<Draft>('sound_draft', { pack })
export const nameDraft = (pack: Pack, name: string, author: string) =>
  invokeBridge<void>('name_sound_draft', { pack, name, author })
export const clearSound = (pack: Pack, cue: Sound) =>
  invokeBridge<void>('clear_sound', { pack, cue })
export const playDraftSound = (pack: Pack, cue: Sound) =>
  invokeBridge<void>('play_draft_sound', { pack, cue })
export const discardDraft = (pack: Pack) => invokeBridge<void>('discard_sound_draft', { pack })
/** Installs the draft and uses it. */
export const saveDraft = (pack: Pack) => invokeBridge<SoundPack>('save_sound_draft', { pack })
/** Asks where to save it. False when nothing was chosen. */
export const shareDraft = (pack: Pack) => invokeBridge<boolean>('share_sound_draft', { pack })

/**
 * Runs a command that reads `file`. It asks for one piece at a time, so a file
 * of hours is never in memory as a whole.
 */
async function reading<T>(
  file: File,
  signal: AbortSignal | undefined,
  run: (job: string, want: Channel<{ at: number; length: number }>) => Promise<T>,
) {
  const job = crypto.randomUUID()
  const want = new Channel<{ at: number; length: number }>()
  want.onmessage = ({ at, length }) => {
    void file
      .slice(at, at + length)
      .arrayBuffer()
      // An empty answer ends the reading, for a file that is gone.
      .catch(() => new ArrayBuffer(0))
      .then((piece) =>
        invoke('sound_file_piece', new Uint8Array(piece), { headers: { 'x-sound-job': job } }),
      )
  }
  const stop = () => void invokeBridge('stop_sound_file', { job })
  signal?.throwIfAborted()
  signal?.addEventListener('abort', stop)
  try {
    return await run(job, want)
  } finally {
    signal?.removeEventListener('abort', stop)
  }
}

const partOf = (job: string, file: File, part: Part) => ({
  job,
  name: file.name,
  size: file.size,
  ...part,
})

/** Reads the waveform. Returns the length in seconds. */
export const readFile = (
  file: File,
  signal: AbortSignal,
  onProgress: (progress: { length: number | null; peaks: number[] }) => void,
) =>
  reading(file, signal, (job, want) => {
    const progress = new Channel<{ length: number | null; peaks: number[] }>()
    progress.onmessage = onProgress
    return invokeBridge<number>('read_sound_file', {
      job,
      name: file.name,
      size: file.size,
      want,
      progress,
    })
  })

/** Saves a part of the file as the sound of an event. Returns its length in seconds. */
export const cutSound = (pack: Pack, cue: Sound, file: File, part: Part, signal: AbortSignal) =>
  reading(file, signal, (job, want) =>
    invokeBridge<number>('cut_sound', { pack, cue, part: partOf(job, file, part), want }),
  )

export const playFile = (file: File, part: Part, signal: AbortSignal) =>
  reading(file, signal, (job, want) =>
    invokeBridge<void>('play_sound_file', { part: partOf(job, file, part), want }),
  )
