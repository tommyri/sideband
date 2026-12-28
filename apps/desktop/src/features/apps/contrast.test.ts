import { expect, test } from 'vitest'
import { contrast, over, readable, readColor } from './contrast'

test('reads colours', () => {
  expect(readColor('#fc7')).toEqual([255, 204, 119, 1])
  expect(readColor('#01020380')).toEqual([1, 2, 3, 128 / 255])
  expect(over([255, 255, 255, 0.5], [0, 0, 0, 1])).toEqual([127.5, 127.5, 127.5, 1])
  expect(contrast(readColor('#000'), readColor('#fff'))).toBe(21)
  // The best known colour on the edge.
  expect(contrast(readColor('#767676'), readColor('#fff'))).toBeCloseTo(4.54, 2)
})

test('changes nothing that can be read, and picks a colour when the author has none', () => {
  expect(readable('#767676', [readColor('#fff')])).toEqual({ color: 'rgb(118 118 118 / 1)' })
  expect(readable('', [readColor('#ffcf70')])).toEqual({ color: 'rgb(20 24 29 / 1)' })
  expect(readable('', [readColor('#123')])).toEqual({ color: 'rgb(255 255 255 / 1)' })
})

test('every colour can be read on everything', () => {
  const parts = ['00', '55', '99', 'ff']
  const colors = parts.flatMap((r) => parts.flatMap((g) => parts.map((b) => `#${r}${g}${b}`)))
  const read = (css: string) =>
    css.match(/[\d.]+/g)!.map(Number) as [number, number, number, number]
  for (const color of ['', ...colors, '#ffffff40']) {
    // Nobody knows what is behind this one.
    const sure = readable(color, null)
    expect(contrast(read(sure.color), read(sure.plate!))).toBeGreaterThan(4.45)
    for (const back of colors) {
      const behind = [readColor(back), readColor('#808080')]
      const look = readable(color, behind)
      for (const below of behind) {
        const on = look.plate ? over(read(look.plate), below) : below
        // The colours in CSS are whole numbers.
        expect(contrast(over(read(look.color), on), on)).toBeGreaterThan(4.45)
      }
    }
  }
})
