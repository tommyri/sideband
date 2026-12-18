export type RoomMessage = {
  server: string
  user: string
  channel: string
  author: string
  text: string
}
// No backlog. Messages received during a share or when another room is
// visible must never be replayed after capture ends or the user returns.
const listeners = new Set<(message: RoomMessage | null) => void>()
export function receiveRoomMessage(message: RoomMessage | null) {
  for (const listener of listeners) listener(message)
}
export function onRoomMessage(listener: (message: RoomMessage | null) => void) {
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}
