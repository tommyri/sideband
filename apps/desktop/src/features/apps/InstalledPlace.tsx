// One place of an app that is on a server (#244).
import { useContext, useLayoutEffect, useMemo, useRef, type ReactNode } from 'react'
import { useAppStore } from '../../store/app-store'
import { openDm } from '../dm/api'
import { runVoice, useVoiceStore } from '../voice/store'
import { AppChat } from './AppChat'
import { AppIcon } from './AppIcon'
import { AppPlace } from './AppPlace'
import { fitChat, hasChat, talkAbout, useChatShown, type ChatPlace } from './chats'
import type { InstalledApp } from './installed'
import { OpenProfile } from './profile'

export function InstalledPlace({
  server,
  app,
  where,
}: {
  server: string
  app: InstalledApp
  where: 'card' | 'beside' | 'room'
}) {
  const openProfile = useContext(OpenProfile)
  const connected = useAppStore(
    (s) => s.servers.find(({ id }) => id === server)?.status.kind === 'connected',
  )
  // A card in chat always shows how things are now.
  const { data: here, save } = (where !== 'card' && app.earlier) || app
  const data = useMemo(() => ({ ...here, where }), [here, where])
  const adder = useVoiceStore((s) => {
    const view = app.addedBy === undefined ? undefined : s.views[server]
    return app.addedBy === view?.ownUserId
      ? undefined
      : view?.members.find((member) => member.id === app.addedBy && !member.deleted)
  })
  const name = adder?.displayName || adder?.username || ''
  const place = (
    <AppPlace
      {...{ server, data, where, openProfile }}
      id={JSON.stringify([server, app.id])}
      name={app.name}
      icon={<AppIcon app={app} />}
      code={app.code}
      save={save}
      rules={app.rules}
      goTo={where === 'card' ? undefined : app.goTo}
      offline={!connected}
      talk={hasChat(app) ? (about) => talkAbout(server, app, where, about) : undefined}
      addedBy={
        adder && {
          name,
          message: () =>
            void runVoice(
              () => openDm(server, adder.id),
              `Couldn’t open a direct message with ${name}`,
              { server },
            ),
        }
      }
    />
  )
  if (where === 'card') return place
  return (
    <WithChat server={server} app={app} where={where} connected={connected}>
      {place}
    </WithChat>
  )
}

/** The narrowest place where an app and its chat fit beside each other. */
const BOTH = 860

function WithChat({
  server,
  app,
  where,
  connected,
  children,
}: {
  server: string
  app: InstalledApp
  where: ChatPlace
  connected: boolean
  children: ReactNode
}) {
  const frame = useRef<HTMLDivElement>(null)
  const { open, wide } = useChatShown(server, app.id, where)
  const shows = hasChat(app) && open
  useLayoutEffect(() => {
    const { current } = frame
    const look = () => fitChat(server, app.id, where, current!.clientWidth >= BOTH)
    look()
    const observer = new ResizeObserver(look)
    observer.observe(current!)
    return () => observer.disconnect()
  }, [server, app.id, where])
  return (
    <div ref={frame} className="app-with-chat">
      {/* It keeps running while the chat covers it. */}
      <div hidden={shows && !wide}>{children}</div>
      {shows && <AppChat {...{ server, app, where, wide, connected }} />}
    </div>
  )
}
