import type { Line } from 'sideband'

/** "NAME A TV SHOW (LIKE LOST) 11,000+" becomes "Name a TV show". */
const tidy = (prompt: string) => {
  const s = prompt.replace(/\s*\(.*$|\s+[\d,]+\+.*$/, '').toLowerCase().replace(/\btv\b/g, 'TV').replace(/\bun\b/g, 'UN')
  return s.charAt(0).toUpperCase() + s.slice(1)
}

/** Finds the dive in the words from Krillion's two screenshots, in any order. */
export function readDive(pictures: Line[][]) {
  const result = pictures.find((lines) => lines.some((l) => /DIVE\s*#?\s*\d+/i.test(l.text))) ?? []
  const answers = pictures.find((lines) => lines.some((l) => /other players/i.test(l.text))) ?? []
  const prompts = answers.filter((l) => /^NAME /.test(l.text))
  const rounds = prompts.map((prompt, i) => {
    const inside = answers.filter((l) => l.y > prompt.y && l.y < (prompts[i + 1]?.y ?? 1))
    const answer = inside.find((l) => Math.abs(l.x - prompt.x) < 0.03 && !/other players|no answer/i.test(l.text))
    const points = inside.find((l) => l.x > 0.8 && /^\d+/.test(l.text))
    return { prompt: tidy(prompt.text), answer: answer?.text ?? '', points: parseInt(points?.text ?? '0', 10) }
  })
  const dive = result.map((l) => /DIVE\s*#?\s*(\d+)/i.exec(l.text)?.[1]).find(Boolean)
  const score = result.find((l) => /^\d{1,3}$/.test(l.text))?.text
  return { ...(dive && { dive: Number(dive) }), ...(score && { score: Number(score) }), ...(rounds.length && { rounds }) }
}
