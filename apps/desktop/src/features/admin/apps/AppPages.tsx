// The pages about one app: before it's installed, its settings, and before an
// update.
import type { ReactNode } from 'react'
import type { AppRole } from '../../../lib/generated/AppRole'
import type { ServerApp } from '../../../lib/generated/ServerApp'
import type { Roles } from '../../apps/api'
import type { AppFile } from '../../apps/file'
import { useTime } from '../../display/time'
import { AppFooter, AppHeading, Powers, WhoCanUseIt } from './AppParts'
import { asksAnew } from './powers'
import { TryApp } from './TryApp'
import { rolesOf, sameRoles, takesAway } from './words'

interface Shared {
  known: AppRole[]
  /** Something is being saved. */
  busy: boolean
  /** Nothing can be saved now. */
  paused: boolean
  notice: ReactNode
  back: () => void
}

export function ReviewPage({
  app,
  trying,
  setTrying,
  roles,
  choose,
  install,
  known,
  busy,
  paused,
  notice,
  back,
}: Shared & {
  app: AppFile
  trying: boolean
  setTrying: (trying: boolean) => void
  roles: Roles
  choose: (roles: Roles) => void
  install: () => void
}) {
  const nobody = roles?.length === 0
  const go = (
    <button
      type="button"
      className="button primary"
      disabled={busy || paused || nobody}
      onClick={install}
    >
      {busy ? 'Installing…' : `Install ${app.name}`}
    </button>
  )
  if (trying)
    return (
      <>
        <AppHeading
          key="try"
          back={`Install ${app.name}`}
          goBack={() => setTrying(false)}
          title={`Trying ${app.name}`}
          about={['These friends are pretend. Nothing is saved, and only you see it.']}
        >
          {go}
        </AppHeading>
        {notice}
        <div className="app-try">
          <TryApp app={app} />
        </div>
      </>
    )
  const tryIt = (
    <button type="button" className="button secondary" onClick={() => setTrying(true)}>
      Try it first
    </button>
  )
  return (
    <>
      <div className="app-page">
        <AppHeading
          key="review"
          back="Apps"
          goBack={back}
          icon={app}
          title={`Install ${app.name}`}
          about={[`Version ${app.version}`, `By ${app.author}`]}
        >
          <div className="app-try-small" data-only={!app.picture}>
            {tryIt}
          </div>
        </AppHeading>
        {notice}
        <div className="app-review" data-picture={!!app.picture}>
          {app.picture && (
            <figure>
              <img src={app.picture} alt={`What ${app.name} looks like`} draggable={false} />
              {tryIt}
            </figure>
          )}
          <Powers rules={app.rules} />
        </div>
        <WhoCanUseIt {...{ roles, choose, known }} disabled={busy} />
      </div>
      <AppFooter
        says={nobody ? 'Choose at least one role.' : 'Only install apps from people you trust.'}
      >
        <button type="button" className="button secondary" disabled={busy} onClick={back}>
          Cancel
        </button>
        {go}
      </AppFooter>
    </>
  )
}

export function ManagePage({
  app,
  file,
  addedBy,
  roles,
  edited,
  choose,
  reset,
  save,
  open,
  update,
  remove,
  checking,
  known,
  busy,
  paused,
  notice,
  back,
}: Shared & {
  app: ServerApp
  file?: AppFile
  addedBy: string
  /** As chosen here, saved or not. */
  roles: Roles
  edited: boolean
  choose: (roles: Roles) => void
  reset: () => void
  save: () => void
  open: () => void
  update: () => void
  remove: () => void
  checking: boolean
}) {
  const { addedOn } = useTime()
  const settings = app.settings!
  const nobody = roles?.length === 0 && !sameRoles(roles, rolesOf(settings))
  return (
    <>
      <div className="app-page">
        <AppHeading
          back="Apps"
          goBack={back}
          icon={{ name: app.name, icon: file?.icon }}
          title={app.name}
          about={[
            `Version ${app.version} by ${app.author}`,
            `Added by ${addedBy} on ${addedOn(settings.installedAt, true)}`,
          ]}
        >
          {app.canUse && (
            <button type="button" className="button secondary" onClick={open}>
              Open {app.name}
            </button>
          )}
        </AppHeading>
        {notice}
        <WhoCanUseIt {...{ roles, choose, known }} disabled={busy}>
          {edited && !nobody && takesAway(rolesOf(settings), roles) && (
            <p>{app.name} disappears for everyone else. What they’ve added stays.</p>
          )}
        </WhoCanUseIt>
        {file && <Powers rules={file.rules} />}
      </div>
      {edited ? (
        <AppFooter says={nobody ? 'Choose at least one role.' : 'Not saved yet'}>
          <button type="button" className="button secondary" disabled={busy} onClick={reset}>
            Cancel
          </button>
          <button
            type="button"
            className="button primary"
            disabled={busy || paused || nobody}
            onClick={save}
          >
            {busy ? 'Saving…' : 'Save changes'}
          </button>
        </AppFooter>
      ) : (
        <AppFooter says="An update keeps everything members have added.">
          <button
            type="button"
            className="button secondary"
            disabled={busy || paused || checking}
            onClick={update}
          >
            {checking ? 'Checking…' : 'Update from a file'}
          </button>
          <button
            type="button"
            className="button secondary"
            disabled={busy || paused}
            onClick={remove}
          >
            Remove
          </button>
        </AppFooter>
      )}
    </>
  )
}

export function UpdatePage({
  app,
  old,
  file,
  update,
  busy,
  paused,
  notice,
  back,
}: Omit<Shared, 'known'> & {
  app: ServerApp
  /** The version that is here. */
  old?: AppFile
  file: AppFile
  update: () => void
}) {
  const fresh = old && asksAnew(old.rules, file.rules)
  return (
    <>
      <div className="app-page">
        <AppHeading
          back={app.name}
          goBack={back}
          icon={file}
          title={`Update ${app.name}`}
          about={[
            `From version ${app.version} to ${file.version}`,
            // The server only takes a file with the same signature. The name can change.
            file.author === app.author
              ? `By ${file.author}, as before`
              : `By ${file.author}, who was ${app.author} before`,
          ]}
        />
        {notice}
        {fresh && (
          <div className="app-notice" data-good={fresh.length ? 'new' : 'true'}>
            <div>
              <strong>
                {fresh.length ? 'It asks for something new' : 'It asks for nothing new'}
              </strong>
              <p>Everything members have added stays, and so do your choices here.</p>
            </div>
          </div>
        )}
        <Powers rules={file.rules} fresh={fresh} />
      </div>
      <AppFooter says="Open rooms change to the new version.">
        <button type="button" className="button secondary" disabled={busy} onClick={back}>
          Cancel
        </button>
        <button
          type="button"
          className="button primary"
          disabled={busy || paused || !old}
          onClick={update}
        >
          {busy ? 'Updating…' : `Update ${app.name}`}
        </button>
      </AppFooter>
    </>
  )
}
