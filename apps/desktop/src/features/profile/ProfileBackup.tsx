import { useEffect, useId, useRef, useState } from 'react'
import type { LocalProfile } from '../../lib/generated/LocalProfile'
import { FileText, KeyRound } from 'lucide-react'
import { BackupReady, Instruction, RecoveryWords } from './backup/BackupHandoff'
import { SettingsLeaveGuard } from '../settings/SettingsLeaveGuard'
import { openSettings } from '../settings/navigation'
import { saveBackup, selectBackup, restoreBackup, type SelectedBackup } from './backup/api'
import { clearBackupReminder } from './backup/reminder'
import { useTaskHeadings } from './headingLevel'
import './profile-backup.css'

type Props = {
  transfer?: LocalProfile
  onDuplicate?: () => void
  profileId?: string
  manage?: boolean
  initialMode?: 'backup' | 'restore'
  onDone?: (name: string) => void
  onCancel?: () => void
  fromChat?: boolean
  onInstalled?: (name: string) => void
  onInstalling?: (busy: boolean) => void
  destination?: { name: string; hasInvite: boolean; caption: string }
}

export function ProfileBackup({
  profileId,
  transfer,
  onDuplicate,
  manage,
  initialMode = 'backup',
  onDone,
  onCancel,
  fromChat,
  onInstalled,
  onInstalling,
  destination,
}: Props) {
  const [step, setStep] = useState<'backup' | 'key' | 'saved' | 'restore' | 'restored'>(initialMode)
  const [filename, setFilename] = useState('')
  const [recoveryWords, setRecoveryWords] = useState('')
  const [selected, setSelected] = useState<SelectedBackup | null>(null)
  const [words, setWords] = useState('')
  const [name, setName] = useState('')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const heading = useRef<HTMLHeadingElement>(null)
  const { Title } = useTaskHeadings()
  const input = useRef<HTMLInputElement>(null)
  const id = useId()
  const active = useRef(true)
  useEffect(() => {
    active.current = true
    return () => {
      active.current = false
    }
  }, [])
  useEffect(() => {
    if (step !== initialMode) heading.current?.focus()
  }, [step, initialMode])

  async function run(action: () => Promise<void>) {
    if (busy) return
    setBusy(true)
    setError('')
    try {
      await action()
    } catch (failure) {
      if (active.current) {
        if (onDuplicate && (failure as { code?: string })?.code === 'profile_exists') {
          onDuplicate()
          return
        }
        setError(
          (failure as { message?: string })?.message ??
            'Sideband couldn’t finish. Please try again.',
        )
      }
    } finally {
      if (active.current) setBusy(false)
    }
  }

  function save() {
    void run(async () => {
      const backup = await saveBackup(profileId)
      if (!backup || !active.current) return
      setFilename(backup.filename)
      setRecoveryWords(backup.words)
      setStep('key')
    })
  }

  function choose() {
    void run(async () => {
      const file = await selectBackup()
      if (!file || !active.current) return
      setSelected(file)
      setWords('')
    })
  }
  useEffect(() => {
    if (selected) input.current?.focus()
  }, [selected, busy])

  function restore() {
    if (!selected || !words.trim()) return
    void run(async () => {
      onInstalling?.(true)
      const restoredName = await restoreBackup(selected.id, words).finally(() =>
        onInstalling?.(false),
      )
      if (!manage) clearBackupReminder()
      onInstalled?.(restoredName)
      if (!active.current) return
      setWords('')
      setSelected(null)
      setName(restoredName)
      if (manage) onDone?.(restoredName)
      else setStep('restored')
    })
  }

  function savedKey() {
    if (!profileId || profileId === 'primary') clearBackupReminder()
    setRecoveryWords('')
    setStep('saved')
  }

  const title = {
    backup: transfer ? 'Back up ' + transfer.name + '’s profile' : 'Back up your profile',
    key: transfer
      ? 'Save your 12 recovery words'
      : fromChat
        ? 'Save your recovery key'
        : 'Keep your recovery words',
    saved: transfer ? 'Take the backup to your new computer' : 'Your backup is ready',
    restore: manage ? 'Restore from backup' : 'Recover your profile',
    restored: destination ? `Welcome back, ${name}` : 'Profile restored',
  }[step]
  return (
    <section
      className={`profile-backup${step === 'key' || step === 'saved' ? ' backup-handoff' : ''}`}
      data-step={step}
      aria-labelledby={id}
      aria-busy={busy}
    >
      {(fromChat || destination) && (
        <header>
          <img src="/brand/sideband-mark.svg" width="28" height="28" alt="" />
          Sideband
          <span>
            {step === 'restored'
              ? 'Profile recovery'
              : (destination?.caption ??
                (step === 'key' ? 'Profile backup' : 'Settings / Devices'))}
          </span>
        </header>
      )}
      <Title ref={heading} id={id} className="profile-task-title" tabIndex={-1}>
        {title}
      </Title>
      {step === 'backup' && transfer && (
        <>
          <p>
            Save the file on a private drive. Keep the 12 recovery words separate. You’ll need both
            to restore your profile.
          </p>
          <Instruction icon={FileText} title="Backup file">
            This copy includes {transfer.memberships.length} server{' '}
            {transfer.memberships.length === 1 ? 'account' : 'accounts'}.
          </Instruction>
          <div className="backup-actions">
            <button className="button primary" disabled={busy} onClick={save}>
              Save backup file
            </button>
            <button className="button secondary" disabled={busy} onClick={onCancel}>
              Cancel
            </button>
          </div>
        </>
      )}
      {step === 'backup' && !transfer && (
        <>
          <p>If you lose your devices, you’ll need two things to get your profile back.</p>
          <Instruction icon={FileText} title="1. Save the backup file">
            Save this encrypted file in a private folder in iCloud Drive or Google Drive. Choose an
            account you can open even if you lose this computer.
          </Instruction>
          <Instruction icon={KeyRound} title="2. Keep the recovery key">
            These words unlock the file.{' '}
            {fromChat
              ? 'If the file is in your cloud drive, keep the words in your password manager or on paper in a safe place.'
              : 'Keep them in your password manager or on paper in a safe place.'}
          </Instruction>
          <div className="backup-actions">
            <button type="button" className="button primary" disabled={busy} onClick={save}>
              Save backup file
            </button>
            {fromChat && (
              <button type="button" className="button secondary" disabled={busy} onClick={onCancel}>
                Back
              </button>
            )}
          </div>
          <details open={fromChat}>
            <summary>Other places to keep the file</summary>
            <p>
              A USB drive works too. If your password manager lets you attach files, you can keep
              the file there and store the words on paper.
            </p>
          </details>
        </>
      )}
      {step === 'key' &&
        (transfer ? (
          <>
            <p>
              Keep these words separate from the file. Anyone with both can access your profile.
            </p>
            <ol className="pair-words" aria-label="Recovery words">
              {recoveryWords
                .trim()
                .split(/\s+/)
                .map((word, index) => (
                  <li key={index}>{word}</li>
                ))}
            </ol>
            <button className="button primary" onClick={savedKey}>
              I saved my key
            </button>
          </>
        ) : (
          <RecoveryWords
            fromChat={fromChat}
            filename={filename}
            recoveryWords={recoveryWords}
            confirm={savedKey}
          />
        ))}
      {step === 'saved' && (
        <>
          {transfer ? (
            <>
              <p>
                On the other computer, choose Restore from backup. Select the file and enter the 12
                words you saved.
              </p>
              <Instruction icon={FileText} title={filename}>
                This copy includes {transfer.memberships.length} server{' '}
                {transfer.memberships.length === 1 ? 'account' : 'accounts'}.
              </Instruction>
            </>
          ) : (
            <BackupReady fromChat={fromChat} filename={filename} />
          )}
          <button
            type="button"
            className={transfer ? 'button secondary' : 'button primary'}
            onClick={onCancel ?? (() => setStep('backup'))}
          >
            Done
          </button>
        </>
      )}
      {step === 'restore' && (
        <>
          <p>
            {manage
              ? 'Choose the backup file you saved in Sideband and enter its 12 recovery words. Other profiles on this computer stay in place.'
              : 'Choose your backup file. Then type or paste the words you kept when you saved it. Those words are your recovery key.'}
          </p>
          {manage ? (
            <div className="pair-file">
              <strong>Backup file</strong>
              <button type="button" className="button secondary" disabled={busy} onClick={choose}>
                {selected?.filename ?? 'Choose a backup file…'}
              </button>
            </div>
          ) : (
            <div className="backup-file">
              <strong>Backup file</strong>
              <div className={destination ? 'recovery-file' : 'backup-actions'}>
                {destination && <FileText size={18} aria-hidden="true" />}
                {selected && (
                  <span className="backup-filename">
                    {selected.filename}
                    {destination && <small>Selected backup file</small>}
                  </span>
                )}
                <button type="button" className="button secondary" disabled={busy} onClick={choose}>
                  {selected
                    ? 'Change file'
                    : destination
                      ? 'Choose a backup file…'
                      : 'Choose backup file'}
                </button>
              </div>
            </div>
          )}
          {(!destination || selected) && (
            <label>
              {manage ? 'Recovery words' : 'Recovery key'}
              <input
                placeholder={manage ? 'Enter the 12 words in order' : undefined}
                type="password"
                ref={input}
                value={words}
                onChange={(e) => {
                  setWords(e.target.value)
                  setError('')
                }}
                autoComplete="off"
                autoCapitalize="none"
                spellCheck={false}
                disabled={busy}
                onKeyDown={(e) => {
                  if (e.key === 'Enter') {
                    e.preventDefault()
                    restore()
                  }
                }}
              />
            </label>
          )}
          <div className={manage ? 'pair-actions' : 'profile-confirm-actions'}>
            <button
              type="button"
              className="button primary"
              disabled={busy || !selected || !words.trim()}
              onClick={restore}
            >
              Restore profile
            </button>
            {onCancel && (
              <button type="button" className="button secondary" disabled={busy} onClick={onCancel}>
                {manage ? 'Cancel' : 'Back'}
              </button>
            )}
          </div>
          <details>
            <summary>
              {destination && <KeyRound size={16} aria-hidden="true" />}Missing your file or key?
            </summary>
            <p>
              <strong>Missing the file?</strong> Check your private cloud folder, USB drive and
              password manager attachments. You can use another copy of the same file.
            </p>
            <p>
              <strong>Missing the words?</strong> Look in your password manager or where you keep
              important papers. If you still have a trusted computer, save a new backup and its
              words there.
            </p>
            <p>
              If you’ve lost both access to your devices and one of these two items, Sideband can’t
              open this backup. Your server host can help with options for that community.
            </p>
          </details>
        </>
      )}
      {step === 'restored' && destination && (
        <p>
          Your profile is ready. Continue to {destination.name}
          {destination.hasInvite && ' with the invitation you pasted'}.
        </p>
      )}
      {step === 'restored' && !destination && (
        <p>
          <strong>{name}</strong> is ready on this computer. Reconnect to your servers to confirm
          access.
        </p>
      )}
      {step === 'restored' && onDone && (
        <>
          {!destination && (
            <p>Lost your other computer? Remove its access from your linked devices.</p>
          )}
          <div className="backup-restored-actions">
            <button type="button" className="button primary" onClick={() => onDone(name)}>
              Continue
            </button>
            {!destination && (
              <button
                type="button"
                className="button secondary"
                onClick={() => {
                  onDone(name)
                  openSettings('profile', { profileSection: 'devices' })
                }}
              >
                Review devices
              </button>
            )}
          </div>
        </>
      )}
      {error && (
        <p role="alert" className="backup-error">
          {error}
        </p>
      )}
      {(step === 'key' || (step === 'backup' && busy)) && (
        <SettingsLeaveGuard
          kind="backup"
          filename={filename}
          locked={busy}
          onReturn={() => heading.current?.focus()}
          onDiscard={() => {
            setRecoveryWords('')
            setStep('backup')
          }}
        />
      )}
    </section>
  )
}
