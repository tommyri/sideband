import type { DraftEmoji } from './draftEmoji'

/** All editor state uses offsets in the unmodified UTF-16 source, including
 * selection endpoints on either side of a one-step image. */
export type Endpoints = { anchor: number; focus: number }

const source = (node: Node) => {
  if (node instanceof HTMLImageElement) return node.alt
  if (node instanceof HTMLBRElement) return node.nextSibling ? '\n' : ''
  return node.textContent ?? ''
}

export function readText(field: HTMLElement) {
  return Array.from(field.childNodes, source).join('')
}

export function readRange(field: HTMLElement): Endpoints | null {
  const selection = window.getSelection()
  if (!selection || !field.contains(selection.anchorNode) || !field.contains(selection.focusNode))
    return null

  const offset = (node: Node | null, index: number) => {
    let position = 0
    for (const [i, child] of field.childNodes.entries()) {
      if (node === field && i === index) break
      if (node === child) return position + index
      position += source(child).length
    }
    return position
  }
  return {
    anchor: offset(selection.anchorNode, selection.anchorOffset),
    focus: offset(selection.focusNode, selection.focusOffset),
  }
}

export function writeRange(field: HTMLElement, { anchor, focus }: Endpoints) {
  const point = (position: number): [Node, number] => {
    for (const [i, child] of field.childNodes.entries()) {
      if (!position) return [field, i]
      const length = source(child).length
      if (position <= length) {
        return child.nodeType === Node.TEXT_NODE ? [child, position] : [field, i + 1]
      }
      position -= length
    }
    return [field, field.childNodes.length]
  }
  const selection = window.getSelection()
  selection?.setBaseAndExtent(...point(anchor), ...point(focus))
  // Programmatic insertions such as pasting a paragraph leave the native
  // scroller where it was. Reveal the caret without scrolling the chat.
  if (selection?.isCollapsed && field.scrollHeight > field.clientHeight) {
    const box = field.getBoundingClientRect()
    const cursor = selection.getRangeAt(0).getBoundingClientRect()
    if (!cursor.height) return
    if (cursor.bottom > box.bottom) field.scrollTop += cursor.bottom - box.bottom + 8
    else if (cursor.top < box.top) field.scrollTop += cursor.top - box.top - 8
  }
}

function matches(field: HTMLElement, value: string, images: DraftEmoji[]) {
  let offset = 0
  let index = 0
  for (const node of field.childNodes) {
    if (node instanceof HTMLImageElement) {
      const image = images[index++]
      if (image?.start !== offset || image.image !== node.getAttribute('src')) return false
    }
    const text = source(node)
    if (!value.startsWith(text, offset)) return false
    offset += text.length
  }
  return offset === value.length && index === images.length
}

// Leave native text editing (including IME and spell check) alone unless the
// visual representation changed. Never parse a pasted string as HTML.
export function renderDraft(field: HTMLElement, value: string, images: DraftEmoji[]) {
  if (matches(field, value, images)) return false
  const fragment = document.createDocumentFragment()
  let offset = 0
  for (const { start, end, image } of images) {
    if (start > offset) fragment.append(value.slice(offset, start))
    const img = document.createElement('img')
    img.alt = value.slice(start, end)
    img.draggable = false
    img.src = image
    fragment.append(img)
    offset = end
  }
  if (offset < value.length) fragment.append(value.slice(offset))
  // An empty last line needs a caret stop in a contenteditable.
  if (value.endsWith('\n')) fragment.append(document.createElement('br'))
  field.replaceChildren(fragment)
  return true
}
