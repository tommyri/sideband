import { useEffect } from 'react'
import type { SettingsReset } from '../../lib/generated/SettingsReset'
import { AdminNotice } from './AdminNotice'
import { openSettings, useSettings } from './navigation'
import { acceptReset, dismissResetBar, loadSettingsReset, useSettingsReset } from './settingsReset'

/** Says at startup that damaged settings were replaced by the defaults. */
export function ResetBar() {
  const { audio, shortcuts, bar } = useSettingsReset()
  const page = audio ? 'audio' : 'shortcuts'
  const opened = useSettings((s) => s.route?.section === page)
  useEffect(() => {
    void loadSettingsReset().catch(() => undefined)
  }, [])
  useEffect(() => {
    if (bar && opened) dismissResetBar()
  }, [bar, opened])
  if (!bar || opened || !(audio || shortcuts)) return null
  return (
    <section className="update-return settings-reset" aria-label="Settings were reset">
      <div role="status">
        <strong>
          {audio && shortcuts
            ? 'Audio settings and shortcuts were reset.'
            : audio
              ? 'Audio settings were reset.'
              : 'Shortcuts were reset.'}
        </strong>
        <span>The file was damaged. Sideband is using the defaults.</span>
      </div>
      <button className="button primary" onClick={() => openSettings(page)}>
        {audio ? 'Open Audio' : 'Set shortcuts'}
      </button>
      <button className="button secondary" onClick={dismissResetBar}>
        Dismiss
      </button>
    </section>
  )
}

/** The same on the page whose settings were replaced. */
export function ResetNotice({ page }: { page: keyof SettingsReset }) {
  const reset = useSettingsReset((s) => s[page])
  if (!reset) return null
  return (
    <AdminNotice
      title={page === 'audio' ? 'Audio settings were reset.' : 'Shortcuts were reset.'}
      action="Got it"
      dismiss={() => acceptReset(page)}
    >
      The file was damaged. These are the defaults.
    </AdminNotice>
  )
}
