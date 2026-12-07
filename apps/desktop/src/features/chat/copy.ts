// Copying a selection that includes custom emoji (#78) gives `:name:` for
// each one: webviews differ in what they copy for an image, and none gives
// its name. Other selections copy as the webview does.

/** The selection as text and HTML with each custom emoji as its `:name:`, or null when it has none. */
export function selectionWithEmojiNames(
  selection: Selection | null,
): { text: string; html: string } | null {
  if (!selection || selection.isCollapsed || selection.rangeCount === 0) return null
  const copy = document.createElement('div')
  for (let i = 0; i < selection.rangeCount; i++)
    copy.append(selection.getRangeAt(i).cloneContents())
  const emoji = copy.querySelectorAll<HTMLElement>('.chat-emoji[data-emoji]')
  if (!emoji.length) return null
  for (const element of emoji) element.replaceWith(element.dataset.emoji!)
  // Laid out off screen, so `innerText` keeps the line breaks between
  // paragraphs and messages that the webview's own copy has.
  copy.style.cssText = 'position:fixed;left:-100000px;top:0;width:800px;white-space:normal'
  document.body.append(copy)
  try {
    const text = typeof copy.innerText === 'string' ? copy.innerText : copy.textContent
    return { text: text ?? '', html: copy.innerHTML }
  } finally {
    copy.remove()
  }
}

export function copyWithEmojiNames(event: ClipboardEvent | React.ClipboardEvent) {
  const copied = selectionWithEmojiNames(window.getSelection())
  if (!copied || !event.clipboardData) return
  event.preventDefault()
  event.clipboardData.setData('text/plain', copied.text)
  event.clipboardData.setData('text/html', copied.html)
}
