import { useLayoutEffect, useRef, useState } from 'react'
import type { ActiveVoiceView } from '../../lib/generated/ActiveVoiceView'
import type { MemberView } from '../../lib/generated/MemberView'
import { useAppStore } from '../../store/app-store'
import { memberAction } from './api'
import { showVoiceError, useVoiceStore } from './store'

const keyboardPause = 350
type Change = { action: 'previewVolume' | 'volume'; volume: number }
type Level = { value: number; error?: string; status?: 'adjusting' | 'saved' }

// One bridge request at a time per speaker. Input replaces any preview still
// waiting for the mixer. Only the final level needs a disk write.
const pending = new Map<string, ReturnType<typeof adjustment>>()

function adjustment(key: string, call: ActiveVoiceView, member: MemberView) {
  const { serverId, playbackSession } = call
  const { id: userId, displayName, username } = member
  let saved = member.volume
  let draft: number | undefined
  let next: Change | undefined
  let running: Promise<void> | undefined
  let timer: ReturnType<typeof setTimeout> | undefined
  const listeners = new Set<(level: Level) => void>()
  let last: Level = { value: saved }
  function display(level: Level) {
    last = level
    for (const listener of listeners) listener(level)
  }

  function current() {
    const active = useVoiceStore.getState().active
    return (
      active?.ready &&
      active.serverId === serverId &&
      active.playbackSession === playbackSession &&
      useAppStore.getState().servers.some((s) => s.id === serverId && s.status.kind === 'connected')
    )
  }

  async function drain() {
    while (next && current()) {
      const change = next
      next = undefined
      try {
        await memberAction({
          serverId,
          playbackSession,
          userId,
          ...change,
          channelId: null,
          enabled: null,
          reason: null,
        })
        if (change.action === 'volume') {
          saved = change.volume
          if (!next && draft === undefined && current()) display({ value: saved, status: 'saved' })
        }
      } catch {
        if (next || !current()) continue
        draft = undefined
        const error = `Couldn’t save. Restored ${displayName || username}’s volume to ${saved}%.`
        display({ value: saved, error })
        if (!listeners.size) showVoiceError(error)
      }
    }
    running = undefined
    if (!listeners.size) pending.delete(key)
  }

  function queue(change: Change) {
    if (!current()) return
    next = change
    running ??= drain()
    return running
  }
  function save() {
    clearTimeout(timer)
    if (draft === undefined) return running
    const volume = draft
    draft = undefined
    return queue({ action: 'volume', volume })
  }
  const writer = {
    open(update: (level: Level) => void) {
      pending.set(key, writer)
      listeners.add(update)
      update(last)
      return () => {
        listeners.delete(update)
        if (!save() && !listeners.size) pending.delete(key)
      }
    },
    sync(volume: number) {
      if (!running && draft === undefined && saved !== volume) {
        saved = volume
        display({ value: saved })
      }
    },
    change(volume: number, dragging: boolean) {
      clearTimeout(timer)
      draft = volume
      display({ value: volume, status: 'adjusting' })
      void queue({ action: 'previewVolume', volume })
      if (!dragging) timer = setTimeout(save, keyboardPause)
    },
    save,
  }
  return writer
}

// A bulk reset from Audio settings must run after a slider's last write.
export async function flushMemberVolumes() {
  await Promise.all(Array.from(pending.values(), (writer) => writer.save()))
}

// Callers key the control by voice session and speaker. The old writer can
// finish on close, but the native session check also guards a call switch.
export function useMemberVolume(call: ActiveVoiceView | null, member: MemberView) {
  const [level, setLevel] = useState<Level>({ value: member.volume })
  const [writer] = useState(() => {
    if (!call) return null
    const key = JSON.stringify([call.serverId, call.playbackSession, member.id])
    return pending.get(key) ?? adjustment(key, call, member)
  })
  const dragging = useRef(false)
  useLayoutEffect(() => writer?.open(setLevel), [writer])
  useLayoutEffect(() => writer?.sync(member.volume), [writer, member.volume])
  function finish() {
    dragging.current = false
    void writer?.save()
  }
  return {
    ...level,
    reset() {
      writer?.change(100, true)
      finish()
    },
    save: () => writer?.save(),
    slider: {
      type: 'range',
      min: 0,
      max: 200,
      step: 5,
      value: level.value,
      'aria-valuetext': `${level.value}%`,
      onPointerDown(event: React.PointerEvent<HTMLInputElement>) {
        if (event.button > 0) return
        dragging.current = true
        event.currentTarget.setPointerCapture?.(event.pointerId)
      },
      onChange(event: React.ChangeEvent<HTMLInputElement>) {
        writer?.change(event.currentTarget.valueAsNumber, dragging.current)
      },
      onPointerUp: finish,
      onLostPointerCapture: finish,
      onPointerCancel: finish,
      onBlur: finish,
    },
  }
}
