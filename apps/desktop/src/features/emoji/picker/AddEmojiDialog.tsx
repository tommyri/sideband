// Add emoji (#78), opened from the picker: choose a PNG, JPEG or GIF, crop a
// still image (square at first), see it at message, picker, list and
// reaction sizes, and name it. The app checks what it can before upload and
// shows the server's refusals next to the field they concern.
import { useTime } from '../../display/time'
import { AlertCircle, ImageIcon, X } from 'lucide-react'
import { useEffect, useId, useMemo, useRef, useState } from 'react'
import { addEmoji, type EmojiSetView, type EmojiView } from '../api'
import { base64, pick, prepare, type Picked, type PickResult, type Rect } from './image'
import { Crop, CropPreview } from './Crop'
import { squareIn } from './crop-model'
import { Modal } from './Modal'
import {
  NAME_HELP,
  asEmojiError,
  fileTooLargeProblem,
  imageProblem,
  imageTooLargeProblem,
  kib,
  limitProblem,
  nameProblem,
  refusal,
  typeProblem,
  type Context,
  type ImageFacts,
} from './validation'

const EMPTY_HELP =
  'Square images work best. A larger image is scaled to fit 128 × 128. Location and camera details are removed.'
const SQUARE_HELP = 'Drag the square to crop. The crop is scaled to fit 128 × 128.'
const FREE_HELP = 'Drag any edge. The emoji keeps this shape, centred in a square.'

const pickProblem = (result: Exclude<PickResult, { ok: true }>) =>
  result.reason === 'file-size'
    ? fileTooLargeProblem(result.bytes)
    : result.reason === 'dimensions'
      ? imageTooLargeProblem(result.width, result.height)
      : typeProblem

export function AddEmojiDialog({
  server,
  serverName,
  set,
  canCreate,
  onClose,
}: {
  server: string
  serverName: string
  set: EmojiSetView
  /** Whether the member still has Create emoji. */
  canCreate: boolean
  /** With the new emoji after adding, or nothing after Cancel, Close or Escape. */
  onClose: (added?: EmojiView) => void
}) {
  const id = useId()
  const chooseButton = useRef<HTMLButtonElement>(null)
  const fileInput = useRef<HTMLInputElement>(null)
  const nameInput = useRef<HTMLInputElement>(null)
  const cropArea = useRef<HTMLDivElement>(null)
  const [picked, setPicked] = useState<Picked | null>(null)
  const [crop, setCrop] = useState<Rect>({ x: 0, y: 0, width: 0, height: 0 })
  const [square, setSquare] = useState(true)
  const [fileError, setFileError] = useState('')
  const [name, setName] = useState('')
  const [nameTouched, setNameTouched] = useState(false)
  const [serverNameError, setServerNameError] = useState('')
  const { clock } = useTime()
  const [footerError, setFooterError] = useState<{ text: string; retryAt?: number }>()
  const [busy, setBusy] = useState(false)
  // The latest image being read; an older read that finishes later is dropped.
  const reading = useRef(0)
  const mounted = useRef(true)
  useEffect(() => {
    mounted.current = true
    return () => {
      mounted.current = false
    }
  }, [])

  const context: Context = useMemo(
    () => ({
      serverName,
      taken: new Set(set.emoji.map((emoji) => emoji.name.toLowerCase())),
      limits: set.limits,
    }),
    [serverName, set],
  )
  const animated = !!picked && picked.frames > 1
  const clientNameError = nameProblem(name, context)
  const nameError =
    serverNameError ||
    (clientNameError && (nameTouched || (name.length >= 2 && name.length <= 32))
      ? clientNameError
      : '')

  useEffect(
    () => () => {
      if (picked) URL.revokeObjectURL(picked.url)
    },
    [picked],
  )

  const facts = (bytes: number, width: number, height: number): ImageFacts => ({
    bytes,
    width,
    height,
    frames: picked?.frames ?? 1,
    animated,
  })

  async function choose(file: File) {
    setFooterError(undefined)
    const mine = ++reading.current
    let result: PickResult
    try {
      result = await pick(file)
    } catch {
      result = { ok: false, reason: 'type' }
    }
    // Another image was chosen meanwhile, or the dialog closed: drop this one.
    if (mine !== reading.current || !mounted.current) {
      if (result.ok) URL.revokeObjectURL(result.picked.url)
      return
    }
    if (!result.ok) {
      setPicked(null)
      setFileError(pickProblem(result))
      return
    }
    const next = result.picked
    setPicked(next)
    setSquare(true)
    setCrop(squareIn(next.width, next.height))
    // An animated GIF is uploaded as it is, so it is checked now.
    const problem = imageProblem(
      {
        bytes: next.bytes.length,
        width: next.width,
        height: next.height,
        frames: next.frames,
        animated: next.frames > 1,
      },
      { ...context, limits: next.frames > 1 ? context.limits : null },
    )
    setFileError(problem ?? '')
  }

  async function submit() {
    if (busy) return
    setFooterError(undefined)
    if (!picked) {
      chooseButton.current?.focus()
      return
    }
    if (clientNameError || serverNameError) {
      setNameTouched(true)
      nameInput.current?.focus()
      return
    }
    if (fileError) {
      ;(animated ? chooseButton : cropArea).current?.focus()
      return
    }
    if (!canCreate) {
      setFooterError({ text: `You can no longer add emoji on ${serverName}.` })
      return
    }
    if (set.limits && set.emoji.length >= set.limits.emoji) {
      setFooterError({ text: limitProblem(serverName, set.limits.emoji) })
      return
    }
    setBusy(true)
    let image: ImageFacts | null = null
    try {
      const prepared = await prepare(picked, crop)
      image = facts(prepared.bytes.length, prepared.width, prepared.height)
      const problem = imageProblem(image, context)
      if (problem) {
        setFileError(problem)
        setBusy(false)
        ;(animated ? chooseButton : cropArea).current?.focus()
        return
      }
      const added = await addEmoji(server, name.toLowerCase(), base64(prepared.bytes))
      onClose(added)
    } catch (caught) {
      const error = asEmojiError(caught)
      const shown = refusal(error, name.toLowerCase(), image, context)
      if (shown.place === 'name') {
        setServerNameError(shown.text)
        nameInput.current?.focus()
      } else if (shown.place === 'file') {
        setFileError(shown.text)
        ;(animated ? chooseButton : cropArea).current?.focus()
      } else setFooterError(shown)
      setBusy(false)
    }
  }

  // A footer error (connection, rate limit, quota) leaves Add emoji available
  // to try again. While the server has the upload, nothing closes the dialog:
  // the emoji would be added after all.
  const blocked = !picked || !!fileError || !name || !!nameError || !!clientNameError
  const close = () => {
    if (!busy) onClose()
  }
  const src = picked?.url ?? ''

  const preview = (size: number) =>
    picked &&
    (animated ? (
      <img className="emoji-preview-image" src={src} alt="" style={{ width: size, height: size }} />
    ) : (
      <CropPreview src={src} width={picked.width} height={picked.height} crop={crop} size={size} />
    ))

  return (
    <Modal
      className="emoji-dialog emoji-add-dialog"
      labelledBy={`${id}-title`}
      initialFocus={chooseButton}
      onClose={close}
    >
      <header className="emoji-dialog-header">
        <h2 id={`${id}-title`}>Add emoji</h2>
        <p>{serverName} · PNG, JPEG or GIF</p>
      </header>
      <input
        ref={fileInput}
        type="file"
        hidden
        accept="image/png,image/jpeg,image/gif"
        aria-label="Emoji image"
        onChange={(event) => {
          const file = event.target.files?.[0]
          event.target.value = ''
          if (file) void choose(file)
        }}
      />
      <div className="emoji-add-body">
        <div className="emoji-add-image">
          {!picked ? (
            <div className="emoji-crop emoji-crop-empty" data-invalid={fileError ? '' : undefined}>
              <ImageIcon size={36} aria-hidden="true" />
              <button
                ref={chooseButton}
                type="button"
                className="button secondary"
                aria-describedby={`${id}-file`}
                onClick={() => fileInput.current?.click()}
              >
                Choose image
              </button>
            </div>
          ) : animated ? (
            <div className="emoji-crop emoji-crop-gif" data-invalid={fileError ? '' : undefined}>
              <img
                src={src}
                alt=""
                style={{ width: Math.min(picked.width, 200), height: Math.min(picked.height, 200) }}
              />
            </div>
          ) : (
            <div ref={cropArea} className="emoji-crop-wrap" tabIndex={-1}>
              <Crop
                src={src}
                width={picked.width}
                height={picked.height}
                crop={crop}
                square={square}
                onChange={(next) => {
                  setCrop(next)
                  if (fileError && !fileError.startsWith('This image is ')) return
                  setFileError('')
                }}
                describedBy={`${id}-file`}
              />
            </div>
          )}
          {picked && !animated && (
            <label className="emoji-keep-square">
              <input
                type="checkbox"
                checked={square}
                onChange={(event) => {
                  setSquare(event.target.checked)
                  if (event.target.checked) setCrop(squareIn(picked.width, picked.height, crop))
                }}
              />
              Keep square
            </label>
          )}
          <div id={`${id}-file`}>
            <p className="emoji-help">
              {!picked
                ? EMPTY_HELP
                : animated
                  ? `GIF · ${picked.width} × ${picked.height} · ${picked.frames} frames · ${kib(picked.bytes.length)} KiB`
                  : square
                    ? SQUARE_HELP
                    : FREE_HELP}
            </p>
            {fileError && (
              <p className="emoji-error" role="alert">
                {fileError}
              </p>
            )}
          </div>
        </div>
        <div className="emoji-add-preview">
          <h3>Preview</h3>
          <div className="emoji-preview-box">
            {picked ? (
              <>
                <p className="emoji-preview-message">
                  Soundcheck at 8 <span className="emoji-preview-inline">{preview(22)}</span>
                </p>
                <div className="emoji-preview-sizes">
                  <span className="emoji-preview-cell">{preview(28)}</span>
                  {preview(32)}
                  <span className="emoji-preview-reaction">
                    {preview(18)}
                    <span>1</span>
                  </span>
                </div>
                <p className="emoji-preview-caption">Message, picker, list and reaction sizes</p>
              </>
            ) : (
              <p className="emoji-preview-empty">
                Choose an image to see it in a message, the picker and a reaction.
              </p>
            )}
          </div>
          {picked && (
            <button
              ref={chooseButton}
              type="button"
              className="button secondary"
              onClick={() => fileInput.current?.click()}
            >
              Choose another image
            </button>
          )}
        </div>
      </div>
      <div className="emoji-add-name">
        <label htmlFor={`${id}-name`}>Name</label>
        {/* The input is only as wide as its text, so a click anywhere in the
            field goes to it. */}
        <div
          className="emoji-name-field"
          data-invalid={nameError ? '' : undefined}
          onMouseDown={(event) => {
            const input = nameInput.current
            if (!input || event.target === input) return
            event.preventDefault()
            input.focus()
            input.setSelectionRange(input.value.length, input.value.length)
          }}
        >
          <span aria-hidden="true">:</span>
          <span className="emoji-name-size" data-value={name || 'name'}>
            <input
              ref={nameInput}
              id={`${id}-name`}
              value={name}
              placeholder="name"
              autoComplete="off"
              spellCheck={false}
              aria-invalid={!!nameError}
              aria-describedby={`${id}-name-help`}
              onChange={(event) => {
                setName(event.target.value)
                setServerNameError('')
                setFooterError(undefined)
              }}
              onBlur={() => name && setNameTouched(true)}
              onKeyDown={(event) => {
                if (event.key !== 'Enter') return
                event.preventDefault()
                setNameTouched(true)
                void submit()
              }}
            />
          </span>
          <span aria-hidden="true">:</span>
        </div>
        <p
          id={`${id}-name-help`}
          className={nameError ? 'emoji-error' : 'emoji-help'}
          role={nameError ? 'alert' : undefined}
        >
          {nameError || NAME_HELP}
        </p>
      </div>
      <footer className="emoji-dialog-footer">
        {footerError ? (
          <p className="emoji-error" role="alert">
            {footerError.text}
            {footerError.retryAt !== undefined &&
              ' Try again at ' + clock.format(footerError.retryAt) + '.'}
          </p>
        ) : (
          <span />
        )}
        <button
          type="button"
          className="button secondary"
          aria-disabled={busy || undefined}
          onClick={close}
        >
          Cancel
        </button>
        <button
          type="button"
          className="button primary"
          disabled={blocked}
          aria-disabled={busy || undefined}
          onClick={() => void submit()}
        >
          Add emoji
        </button>
      </footer>
      <button
        type="button"
        className="emoji-dialog-close icon-button"
        aria-label="Close"
        aria-disabled={busy || undefined}
        onClick={close}
      >
        <X size={16} aria-hidden="true" />
      </button>
    </Modal>
  )
}

/** Add emoji at the server's emoji limit: the message and OK. */
export function LimitDialog({
  serverName,
  limit,
  onClose,
}: {
  serverName: string
  limit: number
  onClose: () => void
}) {
  const id = useId()
  const ok = useRef<HTMLButtonElement>(null)
  const count = limit.toLocaleString('en-US')
  return (
    <Modal
      className="emoji-dialog emoji-limit-dialog"
      labelledBy={`${id}-title`}
      describedBy={`${id}-message`}
      initialFocus={ok}
      onClose={onClose}
    >
      <header className="emoji-dialog-header">
        <h2 id={`${id}-title`}>Add emoji</h2>
        <p>
          {serverName} · {count} of {count} emoji
        </p>
      </header>
      <p className="emoji-limit-message" id={`${id}-message`}>
        <AlertCircle size={18} aria-hidden="true" />
        {limitProblem(serverName, limit)}
      </p>
      <footer className="emoji-dialog-footer">
        <span />
        <button ref={ok} type="button" className="button primary" onClick={onClose}>
          OK
        </button>
      </footer>
      <button
        type="button"
        className="emoji-dialog-close icon-button"
        aria-label="Close"
        onClick={onClose}
      >
        <X size={16} aria-hidden="true" />
      </button>
    </Modal>
  )
}
