import { useState, type ReactNode } from 'react'
import { Check, FileText, KeyRound, type LucideIcon } from 'lucide-react'
import { useTaskHeadings } from '../headingLevel'

type BackupProps = { filename: string; fromChat?: boolean }

export function Instruction({
  icon: Icon,
  title,
  children,
}: {
  icon: LucideIcon
  title: string
  children: ReactNode
}) {
  return (
    <div className="backup-instruction">
      <Icon aria-hidden="true" />
      <div>
        <strong>{title}</strong>
        <p>{children}</p>
      </div>
    </div>
  )
}

export function RecoveryWords({
  fromChat,
  filename,
  recoveryWords,
  confirm,
}: BackupProps & { recoveryWords: string; confirm: () => void }) {
  const [copyStatus, setCopyStatus] = useState<'copied' | 'failed' | null>(null)
  const keyWords = recoveryWords.split(/\s+/)
  const copy = (
    <button
      type="button"
      className="button secondary"
      onClick={async () => {
        try {
          await navigator.clipboard.writeText(recoveryWords)
          setCopyStatus('copied')
        } catch {
          setCopyStatus('failed')
        }
      }}
    >
      {!fromChat ? (
        'Copy words'
      ) : copyStatus === 'copied' ? (
        <>
          <Check size={16} /> Copied
        </>
      ) : (
        'Copy key'
      )}
    </button>
  )

  return (
    <>
      {fromChat ? (
        <>
          <p>You’ve saved your backup file. On a new computer, these words will open it.</p>
          <Instruction icon={FileText} title={filename}>
            Backup file saved to your chosen folder.
          </Instruction>
        </>
      ) : (
        <p>
          You saved {filename}. These 12 words open that file. Keep them somewhere you can reach if
          you lose this computer.
        </p>
      )}
      <div className="backup-words">
        <span>{fromChat ? 'Recovery key' : 'Recovery words'}</span>
        <p aria-label="Recovery words">
          {keyWords.slice(0, 6).join(' ')}
          {'\n'}
          {keyWords.slice(6).join(' ')}
        </p>
        {fromChat && copy}
      </div>
      <p>
        {fromChat
          ? 'Keep the words on paper, or in your password manager if the file is in your cloud drive. Anyone with both the words and the file can open your backup.'
          : 'Use your password manager or write the words on paper. Keep them separate from the backup file.'}
      </p>
      <div className="backup-actions">
        {!fromChat && copy}
        <button type="button" className="button primary" onClick={confirm}>
          I saved my key
        </button>
      </div>
      {copyStatus && (
        <p role="status">
          {copyStatus === 'failed'
            ? 'Select the words above to copy them, or write them on paper.'
            : fromChat
              ? 'Paste the words somewhere safe and separate from the file.'
              : 'Words copied. Paste them somewhere safe before you leave.'}
        </p>
      )}
    </>
  )
}

export function BackupReady({ filename, fromChat }: BackupProps) {
  const { Subtitle } = useTaskHeadings()
  if (fromChat)
    return (
      <>
        <p>
          If you lose this computer, open Sideband on your new computer and choose Restore from
          backup.
        </p>
        <Instruction icon={FileText} title="Choose your backup file">
          Look for {filename} where you saved it.
        </Instruction>
        <Instruction icon={KeyRound} title="Enter your recovery key">
          Type or paste the words you kept separately. They open the file and bring your profile
          back.
        </Instruction>
      </>
    )
  return (
    <>
      <p>
        Keep your backup file and its 12 words in separate places you can reach from another
        computer.
      </p>
      <div className="backup-next-device">
        <Subtitle>On your new computer</Subtitle>
        <p>Choose Restore from backup, select {filename}, and enter the words you kept.</p>
      </div>
    </>
  )
}
