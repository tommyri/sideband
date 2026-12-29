import { linkKey } from './link-model'
import { nostrLink, safeLink } from './rich-model'

type Node = {
  type: string
  tagName?: string
  value?: string
  children?: Node[]
  properties?: Record<string, unknown>
}

/** Something to read, unlike a space or a line break. */
const visible = (node: Node) => (node.tagName ? node.tagName !== 'br' : !!node.value?.trim())
const words = (node: Node): string =>
  node.value ?? (node.children ?? []).map((child) => words(child)).join('')

/** The link that a word or an anchor is, when it shows its own address. */
function shown(node: Node): string | null {
  const text = words(node)
  const key = linkKey(text)
  if (!key) return null
  if (node.type === 'text') return key
  // Words that lead somewhere else are part of what the author wrote.
  const href = node.properties?.href
  return node.tagName === 'a' && typeof href === 'string' && safeLink(href) === safeLink(text)
    ? key
    : null
}

/**
 * Leaves out links on a line of their own when a card stands in for them. A
 * link in a sentence, a list or a quote stays, and so does one with other words.
 */
export function withoutCarded(carded: string) {
  const cards = new Set(carded.split(' '))
  return () => (tree: Node) => {
    tree.children = tree.children?.filter((block) => {
      if (block.tagName !== 'p' || !block.children || words(block).includes('||')) return true
      const lines: Node[][] = [[]]
      for (const child of block.children) {
        if (child.type !== 'text') {
          lines.at(-1)!.push(child)
          continue
        }
        for (const [i, value] of child.value!.split('\n').entries()) {
          if (i) lines.push([])
          if (value) lines.at(-1)!.push({ ...child, value })
        }
      }
      let changed = false
      const kept = lines.flatMap((line) => {
        // Nostr links and invitations are plain text here, so look at each word.
        const parts = line.flatMap((node) =>
          node.type === 'text'
            ? node
                .value!.split(/(\s+)/)
                .filter(Boolean)
                .map((value) => ({ ...node, value }))
            : [node],
        )
        const links = parts.filter(visible)
        const only = links.every((node) => shown(node) || nostrLink(words(node)))
        if (!links.length || !only || !links.some((node) => cards.has(shown(node) ?? '')))
          return [line]
        changed = true
        const rest = links.filter((node) => !cards.has(shown(node) ?? ''))
        return rest.length
          ? [rest.flatMap((node, i) => (i ? [{ type: 'text', value: ' ' }, node] : [node]))]
          : []
      })
      if (!changed) return true
      // Empty lines around a link that went away go with it.
      const empty = (line?: Node[]) => !!line && !line.some(visible)
      while (empty(kept[0])) kept.shift()
      while (empty(kept.at(-1))) kept.pop()
      block.children = kept.flatMap((line, i) =>
        i ? [{ type: 'text', value: '\n' }, ...line] : line,
      )
      return kept.length > 0
    })
  }
}
