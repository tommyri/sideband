import { createStore } from 'zustand/vanilla'
import { getLocalProfile } from '../../onboarding/localProfile'
import type { Sound, SoundPack } from '../model'
import { createPlayer } from '../player'
import {
  clearSound,
  cutSound,
  discardDraft,
  nameDraft,
  playDraftSound,
  playFile,
  readFile,
  saveDraft,
  shareDraft,
  soundDraft,
} from './api'
import { LONGEST, PEAKS, Waveform, firstPart, matchSound, type Draft, type Part } from './model'

/** Sideband opens files itself as administrator, up to this size, and cuts off the rest. */
const CUT_OFF = 25 * 1024 * 1024 + 1

/** A file that was chosen here. */
export type Source = {
  id: number
  file: File
  /** The event it is for. Without one, it waits to be placed. */
  cue?: Sound
  /** It grows while the file is read, and `length` or `done` changes with it. */
  wave: Waveform
  /** How many seconds are read. */
  read: number
  /** In seconds. The file's own claim until it is read. */
  length: number
  done: boolean
  part?: Part
  error?: string
}

type Work = {
  reading: AbortController
  cutting?: AbortController
  /** The last cut, which can still be under way. */
  cut: Promise<void>
}

type State = {
  draft?: Draft
  name: string
  author: string
  sources: Source[]
  /** The sound that is open to change. */
  editing?: Sound
  /** What is heard now: an event, or the number of a file. */
  playing?: Sound | number
  /** Changes on their way to the draft. */
  saving: number
  busy: boolean
  error: string
  status: string
}

const message = (e: unknown) =>
  e && typeof e === 'object' && 'message' in e ? String(e.message) : String(e)
const wasStopped = (e: unknown) =>
  !!e &&
  typeof e === 'object' &&
  (('code' in e && e.code === 'sound_stopped') || ('name' in e && e.name === 'AbortError'))

/** Makes a pack, or changes the installed one with the id `pack`. */
export function createMaker(pack: string | null) {
  const store = createStore<State>(() => ({
    name: '',
    author: '',
    sources: [],
    saving: 0,
    busy: false,
    error: '',
    status: '',
  }))
  const { getState: get, setState: set } = store
  const works = new Map<number, Work>()
  let queue = Promise.resolve()
  let ids = 0
  let named = { name: '', author: '' }

  const source = (id: number) => get().sources.find((s) => s.id === id)
  const forCue = (cue: Sound) => get().sources.find((s) => s.cue === cue && !s.error)
  const patch = (id: number, change: Partial<Source>) =>
    set((s) => ({ sources: s.sources.map((v) => (v.id === id ? { ...v, ...change } : v)) }))
  const change = (work: (draft: Draft) => Partial<Draft>) =>
    set((s) => ({ draft: s.draft && { ...s.draft, started: true, ...work(s.draft) } }))

  async function open() {
    try {
      const draft = await soundDraft(pack)
      // A new pack starts with the member's own name.
      const profile = draft.started || pack ? null : await getLocalProfile().catch(() => null)
      named = { name: draft.name, author: draft.author }
      set({
        draft,
        name: draft.name || 'My sounds',
        author: draft.author || (profile ?? ''),
      })
    } catch (e) {
      set({ error: message(e) })
    }
  }

  /** Saves a change to the draft, and shows that. */
  async function keep(work: () => Promise<void>) {
    set((s) => ({ saving: s.saving + 1, error: '', status: '' }))
    try {
      await work()
    } catch (e) {
      if (!wasStopped(e)) set({ error: message(e) })
    } finally {
      set((s) => ({ saving: s.saving - 1 }))
    }
  }

  function drop(id: number) {
    const work = works.get(id)
    work?.reading.abort()
    work?.cutting?.abort()
    works.delete(id)
    set((s) => ({ sources: s.sources.filter((v) => v.id !== id) }))
    return work?.cut ?? Promise.resolve()
  }

  /** Makes the chosen part the sound of its event. */
  function commit(id: number) {
    const work = works.get(id)
    const { cue, part, file } = source(id) ?? {}
    if (!work || !cue || !part || !file) return
    work.cutting?.abort()
    const { signal } = (work.cutting = new AbortController())
    const before = work.cut
    work.cut = keep(async () => {
      await before
      if (signal.aborted) return
      const length = await cutSound(pack, cue, file, part, signal)
      if (!signal.aborted)
        change((d) => ({ sounds: { ...d.sounds, [cue]: { file: file.name, length } } }))
    })
  }

  async function read(id: number) {
    const signal = works.get(id)?.reading.signal
    const { file, wave } = source(id) ?? {}
    if (!signal || !file || !wave) return
    const begin = (length: number) => {
      patch(id, { part: firstPart(wave, length) })
      commit(id)
    }
    try {
      if (file.size === CUT_OFF)
        throw new Error('Sideband runs as administrator, and can then only open files up to 25 MB.')
      const length = await readFile(file, signal, (progress) => {
        if (signal.aborted) return
        wave.add(progress.peaks)
        const read = wave.count / PEAKS
        const length = Math.max(progress.length ?? 0, read)
        patch(id, { read, length })
        const start = wave.firstSound()
        // Enough to begin with. The rest of a long file can take a while.
        if (!source(id)?.part && start !== undefined && read >= start + LONGEST) begin(length)
        const { cue } = source(id)!
        if (length > LONGEST && cue) set((s) => ({ editing: s.editing ?? cue }))
      })
      if (signal.aborted) return
      patch(id, { length, read: length, done: true })
      const { part } = source(id)!
      if (!part || part.end > length) begin(length)
    } catch (e) {
      if (wasStopped(e) || signal.aborted) return
      const cue = source(id)?.cue
      works.get(id)?.cutting?.abort()
      patch(id, { error: message(e) })
      set((s) => ({ editing: s.editing === cue ? undefined : s.editing }))
    }
  }

  /** Files for the pack. The first is for `cue`, others go by their names. */
  function add(files: File[], cue?: Sound) {
    const { draft, sources } = get()
    if (!draft) return
    const taken = new Set(Object.keys(draft.sounds) as Sound[])
    for (const s of sources) if (s.cue && !s.error) taken.add(s.cue)
    for (const [index, file] of files.entries()) {
      let place = index === 0 ? cue : undefined
      const match = matchSound(file.name)
      if (!place && match && !taken.has(match) && match !== cue) place = match
      const old = place && forCue(place)
      const cut = old ? drop(old.id) : Promise.resolve()
      if (place) taken.add(place)
      const id = ids++
      works.set(id, { reading: new AbortController(), cut })
      const added: Source = {
        id,
        file,
        cue: place,
        wave: new Waveform(),
        read: 0,
        length: 0,
        done: false,
      }
      set((s) => ({ sources: [...s.sources, added] }))
      // One at a time, so that many files don't fight over the computer.
      queue = queue.then(() => read(id))
    }
  }

  function place(id: number, cue: Sound) {
    patch(id, { cue })
    commit(id)
    if (source(id)!.length > LONGEST) set({ editing: cue })
  }

  function remove(cue: Sound) {
    const old = forCue(cue)
    const cut = old && drop(old.id)
    set({ editing: undefined })
    change((d) => {
      const sounds = { ...d.sounds }
      delete sounds[cue]
      return { sounds }
    })
    void keep(async () => {
      await cut
      await clearSound(pack, cue)
    })
  }

  const player = createPlayer<Sound | number>(
    (playing) => set(playing === undefined ? { playing } : { playing, error: '' }),
    (e) => set({ error: message(e) }),
  )
  const listen = (cue: Sound) =>
    player.play(cue, async (signal) => {
      const chosen = forCue(cue)
      // Cutting a long file can take a while, and stopping shouldn't.
      const stopped = new Promise((resolve) => signal.addEventListener('abort', resolve))
      await Promise.race([chosen && works.get(chosen.id)?.cut, stopped])
      if (!signal.aborted) await playDraftSound(pack, cue)
    })
  const listenTo = ({ id, file, part }: Source) =>
    player.play(id, (signal) => playFile(file, part!, signal))

  async function rename() {
    const { name, author } = get()
    if (name === named.name && author === named.author) return
    await nameDraft(pack, name, author)
    named = { name, author }
    change(() => ({}))
  }

  /** What needs the draft as it is on the page. */
  async function finish(work: () => Promise<void>) {
    set({ busy: true, error: '', status: '' })
    try {
      await rename()
      await Promise.all([...works.values()].map((w) => w.cut))
      // A sound that couldn't be saved says why.
      if (!get().error) await work()
    } catch (e) {
      set({ error: message(e) })
    } finally {
      set({ busy: false })
    }
  }

  return {
    store,
    open,
    add,
    place,
    drop,
    remove,
    commit,
    listen,
    listenTo,
    stop: player.stop,
    /** The part of a file, while it is dragged. */
    choose: (id: number, part: Part) => patch(id, { part }),
    edit: (editing?: Sound) => set({ editing }),
    type: (names: { name?: string; author?: string }) => set(names),
    keepNames: () => {
      const { draft, name, author } = get()
      const same = name === named.name && author === named.author
      if (draft && !same) void keep(rename)
    },
    share: () =>
      finish(async () => {
        if (await shareDraft(pack)) set({ status: 'Saved. Send the file to anyone.' })
      }),
    save: (onSaved: (pack: SoundPack) => void) =>
      finish(async () => onSaved(await saveDraft(pack))),
    async discard(onDone: () => void) {
      set({ busy: true, error: '' })
      try {
        await Promise.all(get().sources.map((s) => drop(s.id)))
        await discardDraft(pack)
        onDone()
      } catch (e) {
        set({ error: message(e) })
      } finally {
        set({ busy: false })
      }
    },
    /** The page is closed. Sounds that are being saved still are. */
    close() {
      player.stop()
      for (const work of works.values()) work.reading.abort()
    },
  }
}

export type Maker = ReturnType<typeof createMaker>
