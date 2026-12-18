import { CircleQuestionMark } from 'lucide-react'
import { ActionMenu } from '../../components/ActionMenu'
import { openChatLink } from '../chat/api'
import { openProblemReport } from '../diagnostics/api'
import { getLocalProfile } from '../onboarding/localProfile'
import { openSettings } from '../settings/navigation'
import { useAppStore } from '../../store/app-store'
import { userGuideUrl } from './userGuide'

async function linkAnotherComputer() {
  let profile: string | null | undefined
  try {
    profile = await getLocalProfile()
  } catch {
    // Profile and devices explains what is unavailable.
  }
  if (profile === undefined) openSettings('profile')
  // A member with a profile links a new computer from this trusted one.
  else openSettings('profile', { profileSection: profile ? 'pair' : 'join' })
}

export function HelpMenu({ guidedTests }: { guidedTests: { running: boolean; open: () => void } }) {
  const openConnect = useAppStore((state) => state.setConnectOpen)
  return (
    <ActionMenu
      className="server-button"
      label="Help"
      actions={[
        { group: 'Get help', label: 'Join a server', onSelect: () => openConnect(true) },
        {
          group: 'Get help',
          label: 'Fix my microphone',
          onSelect: () => openSettings('audio', { audioFocus: 'microphone' }),
        },
        {
          group: 'Get help',
          label: 'Link another computer',
          onSelect: () => void linkAnotherComputer(),
        },
        {
          group: 'Get help',
          label: 'User guide',
          onSelect: () =>
            void userGuideUrl()
              .then(openChatLink)
              .catch((e: unknown) => console.error('Could not open the user guide', e)),
        },
        { group: 'Get help', label: 'Report a problem', onSelect: openProblemReport },
        {
          group: 'Testing',
          label: guidedTests.running ? 'Guided voice tests · running' : 'Guided voice tests',
          onSelect: guidedTests.open,
        },
      ]}
    >
      <CircleQuestionMark size={20} />
    </ActionMenu>
  )
}
