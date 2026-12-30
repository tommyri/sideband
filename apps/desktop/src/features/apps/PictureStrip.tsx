import { X } from 'lucide-react'
import { useEffect, useRef } from 'react'
import { MAX_PICTURES, type Picture } from './pictures'

const images = (files: FileList | null | undefined) =>
  [...(files ?? [])].filter(({ type }) => type.startsWith('image/'))

/** Pictures that are pasted, dropped or chosen, beside each other. */
export function PictureStrip({
  pictures,
  add,
  remove,
}: {
  pictures: Picture[]
  add: (files: File[]) => void
  remove: (id: number) => void
}) {
  const more = useRef<HTMLInputElement>(null)
  // A paste goes to the page, also when no field has the focus.
  const latest = useRef(add)
  useEffect(() => {
    latest.current = add
  })
  useEffect(() => {
    const take = (event: Event, data: DataTransfer | null) => {
      const files = images(data?.files)
      if (!files.length) return
      event.preventDefault()
      latest.current(files)
    }
    const paste = (event: ClipboardEvent) => take(event, event.clipboardData)
    const drop = (event: DragEvent) => take(event, event.dataTransfer)
    const over = (event: DragEvent) => {
      if (event.dataTransfer?.types.includes('Files')) event.preventDefault()
    }
    document.addEventListener('paste', paste)
    document.addEventListener('drop', drop)
    document.addEventListener('dragover', over)
    return () => {
      document.removeEventListener('paste', paste)
      document.removeEventListener('drop', drop)
      document.removeEventListener('dragover', over)
    }
  }, [])
  return (
    <div className="app-form-pictures" role="group" aria-label="Pictures">
      {pictures.map(({ id, url, lines }, at) => (
        <span key={id} data-reading={!lines || undefined}>
          <img src={url} alt={`Picture ${at + 1}`} />
          <button
            type="button"
            className="app-form-close"
            aria-label={`Remove picture ${at + 1}`}
            onClick={() => {
              remove(id)
              more.current?.focus()
            }}
          >
            <X size={14} aria-hidden="true" />
          </button>
        </span>
      ))}
      {pictures.length < MAX_PICTURES && (
        <label>
          <input
            ref={more}
            type="file"
            accept="image/png,image/jpeg,image/webp"
            multiple
            onChange={(event) => {
              const files = [...(event.target.files ?? [])]
              event.target.value = ''
              if (files.length) add(files)
            }}
          />
          <strong>{pictures.length ? 'Paste another' : 'Paste here'}</strong>
          <small>or choose a file</small>
        </label>
      )}
    </div>
  )
}
