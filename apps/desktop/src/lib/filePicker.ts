// WebView2 opens no file dialog while Sideband runs as administrator (see
// `file_dialog.rs`). The shell then opens one for every file field in the page,
// and the field gets the files as if it had opened its own.
import { invokeBridge, isTauri } from './tauri'

const EXTENSIONS: Record<string, string[]> = {
  'image/png': ['png'],
  'image/jpeg': ['jpg', 'jpeg', 'jfif'],
  'image/webp': ['webp'],
  'image/gif': ['gif'],
  'audio/wav': ['wav'],
}

/** The extensions for an `accept` attribute, none if it takes any file. */
export function extensionsFor(accept: string) {
  const kinds = accept.split(',').map((kind) => kind.trim().toLowerCase())
  const known = kinds.map((kind) => (kind.startsWith('.') ? [kind.slice(1)] : EXTENSIONS[kind]))
  // A filter without one of the kinds would hide files the field takes.
  return known.every((list) => !!list) ? [...new Set(known.flat())] : []
}

function typeOf(name: string) {
  const extension = name.slice(name.lastIndexOf('.') + 1).toLowerCase()
  return Object.keys(EXTENSIONS).find((type) => EXTENSIONS[type]!.includes(extension)) ?? ''
}

async function choose(input: HTMLInputElement) {
  const names = await invokeBridge<string[]>('choose_files', {
    extensions: extensionsFor(input.accept),
    multiple: input.multiple,
  })
  if (!names.length) return
  const files = new DataTransfer()
  for (const [index, name] of names.entries()) {
    // Every field refuses an empty file and says so, as it should for one that
    // cannot be read.
    const bytes = await invokeBridge<ArrayBuffer>('read_chosen_file', { index }).catch(
      () => new ArrayBuffer(0),
    )
    files.items.add(new File([bytes], name, { type: typeOf(name) }))
  }
  input.files = files.files
  input.dispatchEvent(new Event('change', { bubbles: true }))
}

export function installFilePicker() {
  let needed = false
  let open = false
  if (isTauri())
    void invokeBridge<boolean>('needs_native_picker').then(
      (answer) => (needed = answer),
      () => undefined,
    )
  // Also reached by `input.click()` and by a click on the field's label.
  const click = (event: MouseEvent) => {
    const input = event.target
    if (!needed || !(input instanceof HTMLInputElement) || input.type !== 'file') return
    event.preventDefault()
    if (open) return
    open = true
    void choose(input)
      .catch((error: unknown) => console.error('Could not choose a file', error))
      .finally(() => (open = false))
  }
  document.addEventListener('click', click, true)
  return () => document.removeEventListener('click', click, true)
}
