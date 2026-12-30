// Runs before Sideband's own code, which looks for native code when it loads.
import { APPS, madeUpNative, members } from './app-fixture'
import { connectRoom } from './connected-room.mjs'

const asked = new URLSearchParams(location.search)
export const world = { asked: 0, refuses: false }

connectRoom({
  roomName: 'Green Room',
  startInVoice: asked.has('voice'),
  members: members.map(({ id, name }) => ({
    id,
    username: id,
    displayName: name,
    roleName: 'Members',
    roleColor: null,
    rolePosition: 0,
    presence: 'online',
    activity: '',
  })),
  extraRooms: [
    { id: 'games', kind: 1, name: 'Game night' },
    { id: 'maps', kind: 2, parentId: 'games', name: 'maps' },
    { id: 'backstage', parentId: 'games', name: 'Backstage' },
    { id: 'shared', kind: 1, name: 'Shared' },
    { id: 'music', kind: 2, parentId: 'shared', name: 'music' },
  ],
})

type Invoke = (command: string, args: Record<string, string>, options?: unknown) => Promise<unknown>
const bridge = (window as unknown as { __TAURI_INTERNALS__: { invoke: Invoke } })
  .__TAURI_INTERNALS__
const { invoke } = bridge
const apps = madeUpNative(world)
const clock = (hour: number, minute: number) => new Date().setHours(hour, minute, 0, 0)
/** What was said in #general. Two of the messages show an app. */
const said = (row: object) => {
  const by = (id: string, who: keyof typeof APPS | string, at: number, content: string) => {
    const [app] = Object.entries(APPS).find(([, { name }]) => name === who) ?? []
    return {
      ...row,
      id,
      content,
      createdAt: at,
      app: !!app,
      ...(app && { appPost: { app, round: '2026-12-30' } }),
      authorId: app ? null : who.toLowerCase(),
      username: app ? null : who.toLowerCase(),
      authorName: who,
    }
  }
  return [
    by('post1', 'Power', clock(13, 5), 'Tomorrow’s power prices'),
    by('m1', 'Owen', clock(13, 20), 'Dishwasher at two, then.'),
    by('post2', 'Pip', clock(18, 30), 'Pip is hungry'),
    by('m2', 'Mina', clock(18, 52), 'Someone feed the owl, please.'),
  ]
}
bridge.invoke = async (command, args, options) => {
  if (apps[command]) return apps[command](args)
  const result = await invoke(command, args, options)
  if (command === 'chat_snapshot' && args.channelId === 'general') {
    const snapshot = result as { messages: object[] }
    return { ...snapshot, messages: said(snapshot.messages[0]!) }
  }
  return result
}
