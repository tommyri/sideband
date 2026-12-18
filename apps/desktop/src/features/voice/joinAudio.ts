import { create } from 'zustand'

// Local preparation only. Joining passes these gates to the native session before
// the capture and playback workers start, including when switching rooms.
export const useJoinAudio = create(() => ({ muted: false, deafened: false }))
