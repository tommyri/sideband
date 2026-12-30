import { expect, it } from 'vitest'
import { readRelease, releaseHistory } from './releaseHistory'

it('includes every published desktop preview and alpha in publication order', () => {
  expect(releaseHistory.map((entry) => entry.version)).toEqual(
    expect.arrayContaining([
      '0.1.4-alpha.10',
      '0.1.4-alpha.9',
      '0.1.4-alpha.8',
      '0.1.4-alpha.7',
      '0.1.4-alpha.6',
      '0.1.4-alpha.5',
      '0.1.4-alpha.4',
      '0.1.4-alpha.3',
      '0.1.4-alpha.2',
      '0.1.4-alpha.1',
      '0.1.1',
      '0.0.2',
      '0.0.1',
    ]),
  )
  for (const [index, release] of releaseHistory.entries()) {
    expect(release.title.trim()).not.toBe('')
    expect(release.sections.length).toBeGreaterThan(0)
    for (const section of release.sections) {
      expect(section.heading.trim()).not.toBe('')
      expect(section.changes.every((change) => change.trim().length > 0)).toBe(true)
    }
    if (index > 0)
      expect(Date.parse(release.date)).toBeLessThanOrEqual(
        Date.parse(releaseHistory[index - 1]!.date),
      )
  }
  expect(
    releaseHistory.find((entry) => entry.version === '0.1.4-alpha.5')?.sections[0],
  ).toMatchObject({
    heading: 'Screen sharing',
    changes: expect.arrayContaining([expect.stringContaining('freeze')]),
  })
})

it('reads Windows line endings and flags incomplete notes', () => {
  const source = '# Headline\r\n\r\n4 January 2027\r\n\r\n## Chat'
  expect(() => readRelease('1.0.0.md', source)).toThrow(/1\.0\.0.md/)
  expect(readRelease('1.0.0.md', source + '\r\n\r\n- One\r\n- Two').sections).toEqual([
    { heading: 'Chat', changes: ['One', 'Two'] },
  ])
})
