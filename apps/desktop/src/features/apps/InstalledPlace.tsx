// One place of an app that is on a server (#244).
import { useContext, useMemo } from 'react'
import { useAppStore } from '../../store/app-store'
import { openDm } from '../dm/api'
import { runVoice, useVoiceStore } from '../voice/store'
import { AppIcon } from './AppIcon'
import { AppPlace } from './AppPlace'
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
  return (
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
}
