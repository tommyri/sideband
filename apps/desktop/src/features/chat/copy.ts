// Copying a selection that includes custom emoji (#78) gives `:name:` for
// each one: webviews differ in what they copy for an image, and none gives
// its name. The text is the webview's own text for the selection, read while
// each selected image is briefly replaced by its name, so line breaks and
// spacing stay exactly as the webview copies them. Other selections copy as
// the webview does.

const EMOJI = '.chat-emoji[data-emoji]'

function selectedEmoji(ranges: Range[]) {
  const found = new Set<HTMLElement>()
  for (const range of ranges) {
    const common = range.commonAncestorContainer
    const scope = common instanceof Element ? common : common.parentElement
    if (!scope) continue
    const around = scope.closest<HTMLElement>(EMOJI)
    if (around) found.add(around)
    for (const element of scope.querySelectorAll<HTMLElement>(EMOJI))
      if (range.intersectsNode(element)) found.add(element)
  }
  return found
}

/** The selection as text and HTML with each custom emoji as its `:name:`, or null when it has none. */
export function selectionWithEmojiNames(
  selection: Selection | null,
): { text: string; html: string } | null {
  if (!selection || selection.isCollapsed || selection.rangeCount === 0) return null
  const ranges = Array.from({ length: selection.rangeCount }, (_, i) => selection.getRangeAt(i))
  const restore: (() => void)[] = []
  try {
    for (const element of selectedEmoji(ranges)) {
      // An emoji whose image failed already shows its name as text, and one
      // the selection only touches the edge of is not copied.
      const image = element.querySelector('img')
      if (!image || !ranges.some((range) => range.intersectsNode(image))) continue
      // Inserted before the image, so a range that takes in the image takes
      // in the name and one that starts after it does not.
      const name = document.createTextNode(element.dataset.emoji!)
      element.insertBefore(name, element.firstChild)
      const style = image.getAttribute('style')
      image.style.display = 'none'
      restore.push(() => {
        name.remove()
        if (style === null) image.removeAttribute('style')
        else image.setAttribute('style', style)
      })
    }
    if (!restore.length) return null
    const text = selection.toString()
    const html = document.createElement('div')
    for (const range of ranges) html.append(range.cloneContents())
    for (const image of html.querySelectorAll(`${EMOJI} img`)) image.remove()
    return { text, html: html.innerHTML }
  } finally {
    for (const undo of restore) undo()
  }
}

export function copyWithEmojiNames(event: ClipboardEvent | React.ClipboardEvent) {
  if (!event.clipboardData) return
  const copied = selectionWithEmojiNames(window.getSelection())
  if (!copied) return
  event.preventDefault()
  event.clipboardData.setData('text/plain', copied.text)
  event.clipboardData.setData('text/html', copied.html)
}
