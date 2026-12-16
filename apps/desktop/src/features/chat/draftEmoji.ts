import { fromMarkdown } from 'mdast-util-from-markdown'
import type { BridgeEmojiRef } from '../../lib/generated/BridgeEmojiRef'
import type { EmojiSet } from '../emoji/useEmojiSet'
import { standaloneRun } from './rich-model'

/** UTF-16 offsets in the unmodified draft. Each displayed image occupies one
 * caret step, while its text, spelling and length remain available to callers. */
export type DraftEmoji = { start: number; end: number; image: string }

export function draftEmoji(
  text: string,
  refs: readonly BridgeEmojiRef[],
  catalog: Pick<EmojiSet, 'byName'>,
): DraftEmoji[] {
  if (!catalog.byName.size || !/:[a-z0-9_+-]{2,32}:/i.test(text)) return []
  const bindings = new Map(refs.map((ref) => [ref.start, ref]))
  const images: DraftEmoji[] = []

  // Inspect source slices, never decoded Markdown or a pasted image URL.
  // Text nodes exclude formatting delimiters, code and image alt text.
  const tree = fromMarkdown(text)
  function visit(node: (typeof tree.children)[number]) {
    if (node.type === 'link' || node.type === 'linkReference') return
    if ('children' in node) {
      for (const child of node.children) visit(child)
      return
    }
    if (node.type !== 'text') return
    const offset = node.position?.start.offset
    const limit = node.position?.end.offset
    if (offset === undefined || limit === undefined) return
    const source = text.slice(offset, limit)
    for (const run of source.matchAll(/(?::[a-z0-9_+-]+:)+/gi)) {
      if (!standaloneRun(source, run.index, run[0].length)) continue
      for (const token of run[0].matchAll(/:([a-z0-9_+-]+):/gi)) {
        const start = offset + run.index + token.index
        const emoji = catalog.byName.get(token[1]!.toLowerCase())
        if (!emoji) continue
        const ref = bindings.get(start)
        // A deleted emoji must not change identity if its name is reused.
        if (ref && ref.emojiId !== emoji.id) continue
        let open = start
        while (text[open - 1] === '\\') open--
        if ((start - open) % 2) continue
        images.push({ start, end: start + token[0].length, image: emoji.image })
      }
    }
  }
  for (const child of tree.children) visit(child)
  return images
}
