// An app with pretend friends, before anyone installs it. Nothing of it has run
// until now.
import { useCallback, useId, useMemo, useState } from 'react'
import { AppIcon } from '../../apps/AppIcon'
import { AppPlace } from '../../apps/AppPlace'
import type { Data } from '../../apps/check'
import type { AppFile } from '../../apps/file'
import { PretendMembers } from '../../apps/people'
import { FRIENDS_HERE, ME, pretend } from '../../apps/pretend'

const HERE = { me: ME, members: FRIENDS_HERE }
const nobody = () => {}

export function TryApp({ app }: { app: AppFile }) {
  const id = useId()
  const [world] = useState(() => pretend(app))
  const [shared, setShared] = useState(world.data)
  const where = app.places.includes('room') ? 'room' : 'beside'
  const data = useMemo(() => ({ ...shared, where }), [shared, where])
  const save = useCallback(
    async (changes: Data) => {
      world.change(changes)
      setShared(world.data)
    },
    [world],
  )
  return (
    <PretendMembers value={HERE}>
      <AppPlace
        server="pretend"
        id={`try${id}`}
        name={app.name}
        icon={<AppIcon app={app} />}
        code={app.code}
        rules={app.rules}
        openProfile={nobody}
        {...{ data, where, save }}
      />
    </PretendMembers>
  )
}
