// Finds controls that touch each other on any screen that a test opens.
import assert from 'node:assert/strict'

// Runs in the page. Looks again shortly after each change.
function watch() {
  if (window !== top) return
  const seen = new Map()
  const found = new Set()
  window.touchingControls = found

  const boxed = (el) => {
    const style = getComputedStyle(el)
    const clear = (color) => /, 0\)$|\/ 0\)$|^transparent$/.test(color)
    return (
      !clear(style.backgroundColor) ||
      ['Top', 'Right', 'Bottom', 'Left'].some(
        (side) =>
          parseFloat(style[`border${side}Width`]) > 0 && !clear(style[`border${side}Color`]),
      )
    )
  }
  // Only things in the same layer and scroll area have a place next to each
  // other, also when they are scrolled out of view.
  const layer = (el) => {
    for (let at = el.parentElement; at; at = at.parentElement) {
      const { position, overflowX, overflowY } = getComputedStyle(at)
      if (/fixed|absolute|sticky/.test(position)) return at
      if (/auto|scroll/.test(overflowX + overflowY)) return at
    }
    return null
  }
  const name = (el) =>
    `${el.tagName.toLowerCase()}.${[...el.classList].join('.')} "${(
      el.getAttribute('aria-label') ||
      el.textContent ||
      ''
    )
      .trim()
      .slice(0, 40)}"`

  function look() {
    if (
      document
        .getAnimations()
        .some((a) => a.playState === 'running' && a.effect?.getTiming().iterations !== Infinity)
    )
      return later()
    const controls = []
    for (const el of document.querySelectorAll(
      'button, a.button, select, textarea, input:not([type=radio], [type=checkbox], [type=range], [type=hidden], [type=file])',
    )) {
      const box = el.getBoundingClientRect()
      if (box.width < 8 || box.height < 8 || !boxed(el)) continue
      if (!el.checkVisibility({ opacityProperty: true, visibilityProperty: true })) continue
      controls.push([el, box, layer(el)])
    }
    const now = new Set()
    for (let i = 0; i < controls.length; i++)
      for (let j = i + 1; j < controls.length; j++) {
        const [a, p, over] = controls[i]
        const [b, q, under] = controls[j]
        if (over !== under || a.contains(b) || b.contains(a)) continue
        const x = Math.max(p.left, q.left) - Math.min(p.right, q.right)
        const y = Math.max(p.top, q.top) - Math.min(p.bottom, q.bottom)
        // One on top of the other, such as Play on a picture.
        if (x < -4 && y < -4) continue
        const standard = a.matches('.button') || b.matches('.button')
        // Rows of a list and tools of one toolbar can be closer than actions.
        const near = standard ? 5.5 : 1.5
        const row = !standard && x < -4 && p.left === q.left && p.right === q.right
        if (row || !((x < near && y < -4) || (y < near && x < -4))) continue
        const pair = `${name(a)} and ${name(b)}: ${Math.max(x, y).toFixed(1)} px apart at ${innerWidth} px wide`
        now.add(pair)
        // Seen twice, so not halfway through a change.
        if (seen.has(pair)) found.add(pair)
      }
    const again = [...now].some((pair) => !seen.has(pair))
    seen.clear()
    for (const pair of now) seen.set(pair, true)
    if (again) later()
  }
  let timer
  function later() {
    timer ??= setTimeout(() => {
      timer = undefined
      look()
    }, 200)
  }
  addEventListener('DOMContentLoaded', () => {
    new MutationObserver(later).observe(document, {
      subtree: true,
      childList: true,
      attributes: true,
      attributeFilter: ['class', 'open', 'hidden', 'data-theme'],
    })
    addEventListener('resize', later)
    addEventListener('scroll', later, true)
    later()
  })
}

/** Every page of this browser fails its test when controls touch. */
export function noTouching(browser) {
  const newPage = browser.newPage.bind(browser)
  browser.newPage = async (options) => {
    const page = await newPage(options)
    await page.addInitScript(watch)
    const close = page.close.bind(page)
    page.close = async (...args) => {
      const found = page.isClosed()
        ? []
        : await page.evaluate(() => [...(window.touchingControls ?? [])]).catch(() => [])
      await close(...args)
      if (process.env.TOUCHING_LOG) {
        const { appendFileSync } = await import('node:fs')
        for (const pair of found) appendFileSync(process.env.TOUCHING_LOG, pair + '\n')
      } else assert.deepEqual(found, [], 'Controls that touch each other')
    }
    return page
  }
  return browser
}
