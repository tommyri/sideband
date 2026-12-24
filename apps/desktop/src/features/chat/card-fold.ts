// A card shows this many lines of paragraphs, all together, and of each
// title, note or strong text.
const PARAGRAPH_LINES = 6
const LINE_LIMIT = 2

/**
 * Cut the card's text to its limits, or show all of it when `open`. Returns
 * the place of the last top-level part with text to open, or -1. Lines depend
 * on the width and font, so they are measured, and on elements React leaves
 * alone apart from their text.
 */
export function foldText(card: HTMLElement, open: boolean) {
  const texts = Array.from(card.querySelectorAll<HTMLElement>('.card-text'))
  for (const text of texts) {
    text.hidden = false
    delete text.dataset.cut
  }
  const lines = texts.map((text) =>
    Math.round(text.scrollHeight / parseFloat(getComputedStyle(text).lineHeight)),
  )
  let left = PARAGRAPH_LINES
  let last = -1
  texts.forEach((text, i) => {
    const count = lines[i] || 0
    const paragraph = text.dataset.style === 'body'
    const room = paragraph ? left : LINE_LIMIT
    if (paragraph) left = Math.max(0, left - count)
    if (count <= room) return
    last = Number(text.closest<HTMLElement>('[data-place]')?.dataset.place ?? -1)
    if (open) return
    if (!room) text.hidden = true
    else {
      text.dataset.cut = ''
      text.style.setProperty('--lines', String(room))
    }
  })
  return last
}
