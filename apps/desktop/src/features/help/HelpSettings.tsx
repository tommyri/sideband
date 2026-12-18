import { ArrowUpRight } from 'lucide-react'
import type { GuidedTests } from '../testing/TestingPanel'
import { openChatLink } from '../chat/api'
import { openProblemReport } from '../diagnostics/api'
import { getLocalProfile } from '../onboarding/localProfile'
import { openSettings, useSettings } from '../settings/navigation'
import { useAppStore } from '../../store/app-store'
import { userGuideUrl } from './userGuide'

async function linkAnotherComputer() {
  const visit = useSettings.getState().visit
  let profile: string | null | undefined
  try {
    profile = await getLocalProfile()
  } catch {
    // Profile and devices explains what is unavailable.
  }
  if (useSettings.getState().visit !== visit || useSettings.getState().route?.section !== 'help')
    return
  if (profile === undefined) openSettings('profile')
  // A member with a profile links a new computer from this trusted one.
  else openSettings('profile', { profileSection: profile ? 'pair' : 'join' })
}

export function HelpSettings({ guidedTests }: { guidedTests: GuidedTests }) {
  const openConnect = useAppStore((state) => state.setConnectOpen)
  const actions = [
    { label: 'Join a server', onSelect: () => openConnect(true) },
    {
      label: 'Fix my microphone',
      onSelect: () => openSettings('audio', { audioFocus: 'microphone' }),
    },
    { label: 'Link another computer', onSelect: () => void linkAnotherComputer() },
    {
      label: 'User guide',
      onSelect: () =>
        void userGuideUrl()
          .then(openChatLink)
          .catch((e: unknown) => console.error('Could not open the user guide', e)),
    },
    { label: 'Report a problem', onSelect: openProblemReport },
    {
      label: guidedTests.running ? 'Guided voice tests · running' : 'Guided voice tests',
      onSelect: guidedTests.open,
    },
  ]
  return (
    <div className="help-actions" role="group" aria-label="Help">
      {actions.map(({ label, onSelect }) => (
        <button key={label} className="button secondary" onClick={onSelect}>
          <ArrowUpRight size={16} aria-hidden="true" /> {label}
        </button>
      ))}
    </div>
  )
}
