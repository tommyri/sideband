import { useEffect, useRef, useState } from 'react'
import { useAppStore } from '../../store/app-store'
import { localProfiles } from '../profile/managementApi'
import { openSettings, useSettings } from '../settings/navigation'
import { statsNotice, statsSettings } from './api'
import './stats.css'

type Notice = { profileId: string; name?: string }

/** The first profile that still has to hear about recording. */
async function next(profileIds: string[]): Promise<Notice | null> {
  for (const profileId of profileIds) {
    const settings = await statsSettings(profileId).catch(() => null)
    if (!settings?.notice) continue
    const profiles = await localProfiles().then(
      (data) => data.profiles,
      () => [],
    )
    return {
      profileId,
      name: profiles.length > 1 ? profiles.find((p) => p.id === profileId)?.name : undefined,
    }
  }
  return null
}

/** Says once for each profile that Sideband records its stats. */
export function StatsNotice() {
  // Only after joining a server. Setup has enough to read.
  const connected = useAppStore((s) =>
    [
      ...new Set(
        s.servers.flatMap((v) =>
          v.status.kind === 'connected' && v.connectedProfileId ? [v.connectedProfileId] : [],
        ),
      ),
    ].join('\n'),
  )
  const opened = useSettings((s) => s.route?.section === 'privacy')
  const [notice, setNotice] = useState<Notice | null>(null)
  const [answered, setAnswered] = useState(0)
  const bar = useRef<HTMLElement>(null)
  useEffect(() => {
    let live = true
    if (connected)
      void next(connected.split('\n')).then((found) => {
        if (live) setNotice(found)
      })
    return () => {
      live = false
    }
  }, [connected, answered])
  const profileId = notice?.profileId
  const visible = !!profileId && !opened
  useEffect(() => {
    if (!visible || !bar.current) return
    // Another message can cover this one, and the window can start hidden.
    const observer = new IntersectionObserver((entries) => {
      if (!entries.some((entry) => entry.isIntersecting)) return
      observer.disconnect()
      void statsNotice(profileId, false).catch(() => undefined)
    })
    observer.observe(bar.current)
    return () => observer.disconnect()
  }, [visible, profileId])
  // The page has the same text and the switch.
  useEffect(() => {
    if (profileId && opened) answer(profileId)
  }, [profileId, opened])
  function answer(profile: string) {
    setNotice(null)
    void statsNotice(profile, true)
      .then(() => setAnswered((count) => count + 1))
      .catch(() => undefined)
  }
  if (!visible) return null
  return (
    <section ref={bar} className="update-return stats-notice" aria-label="Your stats">
      <div role="status">
        <strong>
          {notice.name
            ? `Sideband now records stats for ${notice.name}.`
            : 'Sideband now records your stats.'}
        </strong>
        <span>
          Voice time and who with, messages and reactions. Private to you. You can turn it off.
        </span>
      </div>
      <button
        className="button primary"
        onClick={() => openSettings('privacy', { focusStats: true })}
      >
        Open Privacy
      </button>
      <button className="button secondary" onClick={() => answer(notice.profileId)}>
        Dismiss
      </button>
    </section>
  )
}
