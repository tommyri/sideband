import type { BridgeEmojiRef } from '../../lib/generated/BridgeEmojiRef'
import type { CustomEmoji } from '../emoji/useEmojiSet'

/** Track exact occurrences across a textarea edit. The caret disambiguates
 * inserting an identical string before an existing occurrence. Rust checks
 * Markdown eligibility before submission and again in the write transaction. */
export function trackEmoji(
  before: string,
  after: string,
  caret: number,
  previous: readonly BridgeEmojiRef[],
  byName: ReadonlyMap<string, CustomEmoji>,
  selected?: { start: number; id: string },
): BridgeEmojiRef[] {
  const delta = after.length - before.length
  let right = after.length
  while (right > caret && right - delta > 0 && after[right - 1] === before[right - delta - 1])
    right--
  let left = 0
  while (left < right - delta && left < right && before[left] === after[left]) left++
  const retained = new Map<number, BridgeEmojiRef>()
  for (const ref of previous) {
    if (ref.start + ref.length <= left) retained.set(ref.start, ref)
    else if (ref.start + delta >= right) retained.set(ref.start + delta, ref)
  }
  // A formatting operation can touch both sides at once. Keep the IDs
  // of the unchanged tokens inside the wrapped text, in source order.
  const candidates = [...after.matchAll(/:([a-z0-9_+-]{2,32}):/gi)]
  const oldTokens = [...before.matchAll(/:([a-z0-9_+-]{2,32}):/gi)]
  if (
    previous.length &&
    candidates.length === oldTokens.length &&
    candidates.every((match, i) => match[0] === oldTokens[i]?.[0])
  ) {
    const byStart = new Map(previous.map((ref) => [ref.start, ref]))
    for (const [i, match] of candidates.entries()) {
      const ref = byStart.get(oldTokens[i]!.index)
      if (ref && !retained.has(match.index)) retained.set(match.index, ref)
    }
  }
  const refs: BridgeEmojiRef[] = []
  for (const m of candidates) {
    const start = m.index
    const length = m[0].length
    const old = retained.get(start)
    if (selected?.start === start) refs.push({ start, length, emojiId: selected.id })
    else if (old && old.length === length && before.slice(old.start, old.start + length) === m[0])
      refs.push({ ...old, start })
    else {
      const active = byName.get(m[1]!.toLowerCase())
      if (active) refs.push({ start, length, emojiId: active.id })
    }
  }
  return refs
}

// HAST offsets are UTF-16 indices into the original source, just like the
// textarea. Operate after sanitization and never insert HTML or image URLs.
type Node = {
  type: string
  tagName?: string
  value?: string
  children?: Node[]
  properties?: Record<string, unknown>
  position?: { start: { offset?: number }; end: { offset?: number } }
}

/** Split only the indicated source spans. A literal or deleted reference
 * becomes plain text in the span renderer even on a name collision. */
export function bindEmoji(content: string, refs: readonly BridgeEmojiRef[]) {
  return () => (tree: Node) => {
    const visit = (node: Node) => {
      if (!node.children || ['pre', 'code', 'a'].includes(node.tagName ?? '')) return
      node.children = node.children.flatMap((child): Node[] => {
        if (child.type !== 'text') {
          visit(child)
          return [child]
        }
        const from = child.position?.start.offset
        const to = child.position?.end.offset
        if (from === undefined || to === undefined || !child.value) return [child]
        const text = child.value
        const parts: Node[] = []
        let cursor = 0
        for (const [index, r] of refs.entries()) {
          if (r.start < from || r.start + r.length > to) continue
          const raw = content.slice(r.start, r.start + r.length)
          if (!/^:[a-z0-9_+-]+:$/i.test(raw)) continue
          // Markdown escapes and entities can shorten the rendered prefix.
          const source = content.slice(from, r.start)
          let at = r.start - from
          if (text.slice(0, at) !== source) {
            // A decoded entity could have synthesized another identical
            // token. Do not assign this ID to the wrong occurrence.
            if (content.slice(from, to).split(raw).length !== text.split(raw).length) continue
            const n = source.split(raw).length - 1
            at = -1
            for (let i = 0; i <= n; i++) {
              at = text.indexOf(raw, at + 1)
              if (at < 0) break
            }
          }
          if (at < cursor || text.slice(at, at + r.length) !== raw) continue
          if (at > cursor) parts.push({ type: 'text', value: text.slice(cursor, at) })
          parts.push({
            type: 'element',
            tagName: 'span',
            properties: { 'data-emoji-ref': String(index) },
            children: [{ type: 'text', value: raw }],
          })
          cursor = at + r.length
        }
        if (!parts.length) return [child]
        if (cursor < text.length) parts.push({ type: 'text', value: text.slice(cursor) })
        return parts
      })
    }
    visit(tree)
  }
}
