import { useEffect } from 'react'
import { openSettings } from '../../settings/navigation'
import { backupReminderShown, clearBackupReminder, useBackupReminder } from './reminder'

export function BackupReminder({
  conversation,
  returnToDraft,
}: {
  conversation: string
  returnToDraft: () => void
}) {
  const visible = useBackupReminder((s) => s.conversation === conversation)
  useEffect(() => {
    if (visible) backupReminderShown(conversation)
  }, [visible, conversation])
  if (!visible) return null
  return (
    <aside className="backup-reminder" aria-label="Profile backup">
      <div role="status">
        <h3>Keep your profile safe</h3>
        <p>Save a backup so you can recover your profile if you lose this computer.</p>
      </div>
      <div className="backup-actions">
        <button
          type="button"
          className="button primary"
          onClick={() => {
            returnToDraft()
            openSettings('profile', { backupFromChat: true })
          }}
        >
          Save a backup
        </button>
        <button
          type="button"
          className="button secondary"
          onClick={() => {
            clearBackupReminder()
            returnToDraft()
          }}
        >
          Later
        </button>
      </div>
    </aside>
  )
}
