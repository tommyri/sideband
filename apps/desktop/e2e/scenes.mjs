// Scenes that apps draw (#244), with real apps in the real worker. scenes.tsx
// takes the place of native code and the server.
import assert from 'node:assert/strict'
import { after, before } from 'node:test'
import { test } from './shard.mjs'
import { chromium } from 'playwright'
import { noTouching } from './touching.mjs'
import { createServer } from 'vite'

let browser, server
before(async () => {
  server = await createServer({ server: { port: 0, strictPort: false }, logLevel: 'error' })
  await server.listen()
  browser = noTouching(await chromium.launch())
})
after(async () => {
  await browser?.close()
  await server?.close()
})

const SIZES = { room: [1118, 840], compact: [760, 540], card: [570, 400], beside: [386, 800] }
async function open(t, query, size = 'room', options = {}) {
  const [width, height] = SIZES[size]
  const { lateFonts, ...context } = options
  const page = await browser.newPage({
    timezoneId: 'Europe/Oslo',
    viewport: { width, height },
    ...context,
  })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  const errors = []
  page.on('pageerror', (error) => errors.push(error.message))
  t.after(() => assert.deepEqual(errors, []))
  if (lateFonts) {
    // Until then, a font that is much wider.
    await page.addInitScript(() =>
      addEventListener('DOMContentLoaded', () => {
        const style = document.createElement('style')
        style.textContent = ':root { font-family: Inter, monospace !important }'
        document.head.append(style)
      }),
    )
    await page.route('**/*.woff2', async (route) => {
      await new Promise((done) => setTimeout(done, 700))
      await route.continue()
    })
  }
  const where = size === 'compact' ? 'room' : size
  const url = `http://127.0.0.1:${server.httpServer.address().port}/e2e/scenes.html`
  await page.goto(`${url}?bare&where=${where}&${query}`)
  await page.locator('.scene, .app-stopped').first().waitFor()
  await page.evaluate(async () => {
    await document.fonts.ready
    await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))
  })
  if (process.env.CHAT_SHOTS)
    await page.screenshot({
      path: `${process.env.CHAT_SHOTS}/scene-${query.replace(/code=.*/, 'own').replace(/\W+/g, '-')}-${size}.png`,
    })
  return page
}
/** An app with one scene. */
const code = (scene, more = '') =>
  'code=' +
  encodeURIComponent(
    `app({ view: (data) => [{ title: 'A test', says: 'Something.', shows: [0, 0, 400, 300],
      color: '#ffffff', scene: ${scene} }], ${more} })`,
  )
const focused = (page) => page.evaluate(() => document.activeElement.getAttribute('aria-label'))
const plate = (page) => page.locator('.scene-plate').innerText()
/** The line around what is marked: its colours, and if it has the size of the shape. */
const outline = (page, thing) =>
  page.evaluate((thing) => {
    const line = document.querySelector('.scene-outline')
    if (!line) return null
    const edges = [...line.querySelectorAll(':scope > g :is(rect, circle, path)')]
    const [around, shape] = [line.querySelector('mask > g'), document.querySelector(thing)].map(
      (element) => element.getBBox(),
    )
    return {
      colors: new Set(edges.map((edge) => getComputedStyle(edge).stroke)).size,
      fits: ['width', 'height'].every((side) => Math.abs(around[side] - shape[side]) < 1),
    }
  }, thing)
/** Text without the empty lines between paragraphs. */
const words = async (at) => (await at.innerText()).replace(/\n+/g, '\n')
const change = (page, key, to) => page.evaluate(([key, to]) => world.change(key, to), [key, to])

test('a screen reader hears the summary, who is here and every name in order', async (t) => {
  const page = await open(t, 'app=pip')
  const scene = page.getByRole('group', { name: 'Pip’s attic' })
  assert.equal(
    (await scene.locator('.sr-only').first().innerText()).trim(),
    'Pip is hungry and the bowl is empty. Mina, Owen, Jules and you are here.',
  )
  const names = await scene
    .locator('[data-stop]')
    .evaluateAll((all) => all.map((one) => one.getAttribute('aria-label')))
  assert.deepEqual(names, ['Mina', 'Owen, talking', 'Berry bowl, Feed Pip', 'Jules', 'You'])
  assert.equal(await scene.locator('svg').getAttribute('aria-hidden'), 'true')
})

test('the keyboard reaches everything, and one Tab leaves', async (t) => {
  const page = await open(t, 'app=pip', 'compact')
  const feed = page.getByRole('button', { name: 'Feed Pip', exact: true })
  const play = page.getByRole('button', { name: 'Play', exact: true })
  await feed.focus()
  await page.keyboard.press('Tab')
  assert.ok(await play.evaluate((element) => element === document.activeElement))
  await page.keyboard.press('Tab')
  assert.equal(await focused(page), 'Mina')
  await page.keyboard.press('ArrowRight')
  await page.keyboard.press('ArrowRight')
  assert.equal(await focused(page), 'Berry bowl, Feed Pip')
  assert.equal(await plate(page), 'Berry bowl\nFeed Pip')
  // The outline has two colours, and the shape of the bowl.
  assert.deepEqual(await outline(page, '.scene [data-thing="id bowl"]'), { colors: 2, fits: true })
  // The name stands above the bowl and inside the frame.
  const [name, bowl, frame] = await Promise.all(
    ['.scene-plate', '[data-stop="id bowl"]', '.scene'].map((s) => page.locator(s).boundingBox()),
  )
  assert.ok(name.y + name.height < bowl.y && name.y > frame.y)
  await page.keyboard.press('End')
  assert.equal(await focused(page), 'You')
  await page.keyboard.press('ArrowRight')
  assert.equal(await focused(page), 'Mina')
  await page.keyboard.press('Shift+Tab')
  assert.ok(await play.evaluate((element) => element === document.activeElement))
  await page.keyboard.press('Tab')
  await page.keyboard.press('Escape')
  assert.equal(await focused(page), 'Pip’s attic')
  await page.keyboard.press('Tab')
  assert.ok(await page.evaluate(() => !document.activeElement.closest('.scene')))
})

test('pressing a shape or its name does what the app says, once', async (t) => {
  const page = await open(t, 'app=pip&server=slow')
  const bowl = await page.locator('[data-stop="id bowl"]').boundingBox()
  await page.mouse.move(bowl.x + bowl.width / 2, bowl.y + bowl.height / 2)
  assert.equal(await plate(page), 'Berry bowl\nFeed Pip')
  await page.mouse.down()
  await page.mouse.up()
  // Nothing extra shows at first.
  assert.equal(await plate(page), 'Berry bowl\nFeed Pip')
  await page.getByText('Sending…').waitFor()
  await page.mouse.click(bowl.x + bowl.width / 2, bowl.y + bowl.height / 2)
  await page.getByText('You fed Pip just now.').waitFor()
  assert.equal(await plate(page), 'Berry bowl\nFull of berries')
  // One view at the start, one press and one new view.
  assert.equal(await page.evaluate(() => world.asked), 3)
})

test('a button waits, says so when it failed, and nothing moves', async (t) => {
  const page = await open(t, 'app=pip&server=fails', 'card')
  const card = page.locator('.app-place')
  const feed = page.locator('.app-button')
  const sizes = async () => [await card.boundingBox(), await feed.boundingBox()]
  const before = await sizes()
  await feed.click()
  assert.equal(await feed.getAttribute('data-waiting'), null)
  await page.locator('.app-button[data-waiting]').waitFor()
  assert.deepEqual(await sizes(), before)
  assert.equal(await feed.getAttribute('aria-disabled'), 'true')
  const alert = page.getByRole('alert')
  assert.equal(await alert.innerText(), 'That didn’t go through. Try again.')
  assert.deepEqual(await sizes(), before)
  assert.equal(await page.getByText('Nobody has fed Pip').count(), 0)
  await feed.click()
  assert.equal(await alert.count(), 0)
})

test('a chart has details that are not buttons', async (t) => {
  const page = await open(t, 'app=power', 'card')
  const bar = page.locator('[data-thing="id 08:00"]')
  await bar.hover()
  assert.equal(await plate(page), '138 øre\n08:00')
  await bar.click()
  assert.equal(await page.evaluate(() => world.asked), 1)
  await page.mouse.move(0, 0)
  assert.equal(await page.locator('.scene-plate').count(), 0)
  await page.keyboard.press('Tab')
  await page.keyboard.press('ArrowRight')
  assert.equal(await focused(page), '48 øre, 01:00')
  assert.equal(await page.locator('.scene [data-stop]').first().getAttribute('role'), 'img')
})

test('twenty people have room, and never stand on something to press', async (t) => {
  for (const [size, lateFonts] of [['room'], ['compact'], ['compact', true]]) {
    const page = await open(t, 'app=pip&many', size, { lateFonts })
    const boxes = (selector) =>
      page.locator(selector).evaluateAll((all) =>
        all.map((one) => {
          const { left, top, right, bottom } = one.getBoundingClientRect()
          return { left, top, right, bottom, name: one.textContent }
        }),
      )
    const people = await boxes('.scene-person')
    const names = await boxes('.scene-name:not([data-hidden]) > span')
    const [bowl] = await boxes('[data-stop="id bowl"]')
    assert.equal(people.length, 20)
    const all = [...people, ...names, bowl]
    all.forEach((a, i) =>
      all.slice(i + 1).forEach((b) => {
        const apart =
          a.right <= b.left || b.right <= a.left || a.bottom <= b.top || b.bottom <= a.top
        assert.ok(apart, `${a.name} and ${b.name} overlap at ${size}`)
      }),
    )
    const shown = names.map(({ name }) => name)
    for (const name of ['You', 'Owen', 'Freya']) assert.ok(shown.includes(name), name)
    const said = await page.locator('.scene .sr-only').first().innerText()
    assert.match(said, /20 people are here\.$/)
  }
})

test('pressing someone opens their profile, also when the app has its own use for it', async (t) => {
  const page = await open(t, 'app=pip')
  await page.locator('[data-stop="id mina"]').click()
  assert.deepEqual(await page.evaluate(() => world.profiles), ['mina'])
  const scene = `[{ person: 'owen', x: 200, y: 150, more: 'Swap seats', does: 'swap' },
    { person: 'gone', x: 80, y: 150, fallback: 'Theo' }]`
  const own = await open(t, code(scene, 'actions: { swap: () => [] }'))
  const owen = own.locator('[data-stop=".0"]')
  await owen.hover()
  const name = own.locator('.scene-name').filter({ hasText: 'Owen' })
  assert.equal(await name.innerText(), 'Owen\nSwap seats')
  await owen.click()
  assert.deepEqual(await own.evaluate(() => world.profiles), [])
  await owen.click({ button: 'right' })
  // Someone who left has no profile to open.
  await own.getByRole('button', { name: 'Theo' }).click()
  assert.deepEqual(await own.evaluate(() => world.profiles), ['owen'])
})

test('words can be read in any colour', async (t) => {
  const page = await open(
    t,
    code(`[
      { box: [200, 300], fill: '#ffcf70' },
      { label: 'Summer record', x: 100, y: 50, color: '#fff3d6' },
      { label: 'Good', x: 100, y: 100, color: '#2a2342' },
      { label: 'Chosen for me', x: 100, y: 150 },
      { label: 'Half and half', x: 200, y: 200, color: '#ffcf70' },
      { group: [{ box: [200, 40], fill: '#000000' }], x: 200, y: 230, fade: 0.5 },
      { label: 'Grey', x: 300, y: 250, color: '#767676' },
      { label: 'Fine', x: 300, y: 50, color: '#767676' },
    ]`),
  )
  const looks = await page
    .locator('.scene-label > span')
    .evaluateAll((all) =>
      all.map((one) => [one.textContent, one.style.color, one.style.background]),
    )
  const plates = Object.fromEntries(looks.map(([name, , plate]) => [name, !!plate]))
  assert.deepEqual(plates, {
    'Summer record': true,
    Good: false,
    'Chosen for me': false,
    'Half and half': true,
    Grey: true,
    Fine: false,
  })
  assert.equal(looks[2][1], 'rgb(20, 24, 29)')
})

test('words stay inside a small frame, also when their font comes late', async (t) => {
  const page = await open(t, 'app=ocean', 'card', { lateFonts: true })
  const frame = await page.locator('.scene').boundingBox()
  const labels = await page.locator('.scene-label > span').all()
  assert.equal(labels.length, 5)
  for (const label of labels) {
    const { x, width } = await label.boundingBox()
    assert.ok(x >= frame.x && x + width <= frame.x + frame.width, `${x}`)
  }
  // Everything stands where it would have with the font from the start.
  const places = (page) =>
    page
      .locator('.scene-label, .scene-name, .scene-person')
      .evaluateAll((all) => all.map((one) => [one.textContent, one.style.transform]))
  assert.deepEqual(await places(page), await places(await open(t, 'app=ocean', 'card')))
})

test('things travel, and with reduced motion a trail shows where from', async (t) => {
  const at = (page) => page.locator('[data-stop="id alex"]').boundingBox()
  for (const reducedMotion of ['no-preference', 'reduce']) {
    const page = await open(t, 'app=ocean', 'room', { reducedMotion })
    const from = await at(page)
    const seen = page.evaluate(
      () =>
        new Promise((done) => {
          const person = document.querySelector('[data-stop="id alex"]')
          const seen = new Set()
          const look = () => {
            seen.add(Math.round(person.getBoundingClientRect().top))
            const scene = document.querySelector('.scene')
            if (scene.matches('[data-moving]') || scene.querySelector('.scene-trail'))
              end = Math.min(end, performance.now() + 1000)
            if (performance.now() < end) requestAnimationFrame(look)
            else done(seen.size)
          }
          let end = Infinity
          look()
        }),
    )
    await page.getByRole('button', { name: 'Dive deeper' }).click()
    const places = await seen
    const to = await at(page)
    assert.ok(to.y > from.y + 50)
    if (reducedMotion === 'reduce') {
      assert.equal(places, 2)
      assert.equal(await page.locator('.scene-trail').count(), 1)
    } else {
      assert.ok(places > 10, `${places} places`)
      assert.equal(await page.locator('.scene-trail').count(), 0)
    }
  }
})

test('changing the size of the window isn’t movement, also on the way', async (t) => {
  for (const onTheWay of [false, true]) {
    const page = await open(t, 'app=ocean')
    await page.getByRole('button', { name: 'Dive deeper' }).click()
    await page.locator('.scene[data-moving]').waitFor()
    if (!onTheWay) await page.locator('.scene:not([data-moving])').waitFor()
    const seen = page.evaluate(
      () =>
        new Promise((done) => {
          const person = document.querySelector('[data-stop="id alex"]')
          const seen = new Set()
          let end = Infinity
          const look = () => {
            if (innerWidth === 900) {
              end = Math.min(end, performance.now() + 1000)
              seen.add(getComputedStyle(person).transform)
            }
            if (performance.now() < end) requestAnimationFrame(look)
            else done(seen.size)
          }
          look()
        }),
    )
    await page.setViewportSize({ width: 900, height: 700 })
    // Where it was, and where it belongs. The height can change a moment later.
    const places = await seen
    assert.ok(places <= 3, `${places} places`)
  }
})

test('people who pass each other travel, and the keyboard follows them', async (t) => {
  const scene = `[
    { person: 'mina', id: 'mina', x: data.fed === 1 ? 350 : 50, y: 100, moves: 'travel' },
    { person: 'owen', id: 'owen', x: 200, y: 200, moves: 'travel' },
    { person: 'jules', id: 'jules', x: data.fed === 1 ? 50 : 350, y: 100, moves: 'travel' },
    data.fed === 1 && { person: 'noah', id: 'noah', x: 200, y: 40, moves: 'enter' },
  ]`
  const page = await open(t, code(scene))
  await page.keyboard.press('Tab')
  assert.equal(await focused(page), 'Mina')
  const seen = await page.evaluate(
    () =>
      new Promise((done) => {
        const seen = { mina: new Set(), jules: new Set() }
        let arrivals = 0
        document.addEventListener('animationstart', () => arrivals++)
        let end = Infinity
        const look = () => {
          for (const name in seen) {
            const person = document.querySelector(`[data-stop="id ${name}"]`)
            seen[name].add(Math.round(person.getBoundingClientRect().left))
          }
          if (document.querySelector('.scene[data-moving]'))
            end = Math.min(end, performance.now() + 1000)
          if (performance.now() < end) requestAnimationFrame(look)
          else done([seen.mina.size, seen.jules.size, arrivals])
        }
        world.change('fed', 1)
        look()
      }),
  )
  assert.ok(seen[0] > 10 && seen[1] > 10, `${seen} places`)
  // The picture and the name, once each.
  assert.equal(seen[2], 2)
  assert.equal(await focused(page), 'Mina')
  const order = await page
    .locator('[data-stop]')
    .evaluateAll((all) => all.map((one) => one.getAttribute('aria-label')))
  assert.deepEqual(order, ['Jules', 'Noah', 'Owen, talking', 'Mina'])
  await page.keyboard.press('ArrowRight')
  assert.equal(await focused(page), 'Jules')
})

test('an app that is too busy is slowed down and ends with the newest picture', async (t) => {
  const page = await open(t, 'app=pip')
  const asked = await page.evaluate(async () => {
    const before = world.asked
    const start = performance.now()
    for (let i = 0; performance.now() - start < 1000; i++) {
      world.change('note', 'Change ' + i)
      world.change('fed', Date.UTC(2026, 11, 28, 17))
      await new Promise(requestAnimationFrame)
    }
    world.change('note', 'The last one')
    return world.asked - before
  })
  assert.ok(asked <= 11, `${asked} pictures in a second`)
  await page.getByText('The last one').waitFor()
})

test('no scene can keep Sideband busy, and its words can still be read', async (t) => {
  const labels = `...Array.from({ length: 200 }, (_, i) =>
    ({ label: 'Label ' + i, x: (i * 37) % 400, y: (i * 53) % 300, color: '#ffffff' }))`
  const wave = `'M0 0' + Array.from({ length: 12 }, (_, i) => 'q9 ' + (i % 2 ? 90 : -90) + ' 9 9').join('')`
  for (const heavy of [
    `{ box: [400, 300], x: data.fed % 9, fill: '#ffffff03', line: '#000000', thick: 2 }`,
    `{ path: ${wave}, size: 8, y: i % 300 + data.fed % 9, fill: '#ffffff20', line: '#00000020', thick: 9 }`,
  ]) {
    const page = await open(
      t,
      code(`[...Array.from({ length: 780 }, (_, i) => (${heavy})), ${labels}]`),
    )
    const longest = await page.evaluate(async () => {
      let longest = 0
      let last = performance.now()
      const start = last
      while (last - start < 2500) {
        world.change('fed', Math.round(last))
        await new Promise((done) => setTimeout(done, 4))
        const now = performance.now()
        longest = Math.max(longest, now - last)
        last = now
      }
      return longest
    })
    // It took 6 to 20 seconds before the work had a limit.
    assert.ok(longest < 1500, `${longest} ms`)
    const plain = await page
      .locator('.scene-label > span')
      .evaluateAll((all) => all.filter((one) => !one.style.background).length)
    assert.equal(plain, 0)
  }
})

test('an app that stops keeps its last picture, and a person starts it again', async (t) => {
  const own = code(
    `[data.fed === 1 ? (() => { for (;;); })() : data.fed === 2 ? nope : { circle: 9, fill: '#123456', says: 'Dot', does: 'x' }]`,
  )
  const page = await open(t, own)
  const stopped = page.locator('.app-stopped')
  await page.keyboard.press('Tab')
  assert.equal(await focused(page), 'Dot')
  await change(page, 'fed', 1)
  await stopped.waitFor()
  assert.equal(
    await words(stopped.getByRole('status')),
    'Pip stopped on this computer\nIt took too long to answer. Everything shared in it is safe.',
  )
  assert.equal(await page.locator('.scene circle').count(), 1)
  assert.equal(await page.locator('.app-picture').getAttribute('inert'), '')
  assert.equal(await page.evaluate(() => document.activeElement.textContent), 'Start again')
  await change(page, 'fed', 3)
  assert.equal(await stopped.count(), 1)
  await page.keyboard.press('Enter')
  await stopped.waitFor({ state: 'detached' })

  // The second time, it says who can help.
  await change(page, 'fed', 2)
  await stopped.waitFor()
  assert.equal(
    await words(stopped.getByRole('status')),
    'Pip stopped again\nSomething in it still goes wrong. Owen added it and can look for an update.',
  )
  await page.getByRole('button', { name: 'Message Owen' }).click()
  assert.deepEqual(await page.evaluate(() => world.profiles), ['message owen'])

  // Without protection, nothing runs.
  await page.evaluate(() => (world.refuses = true))
  await page.getByRole('button', { name: 'Start again' }).click()
  await page.getByText('Apps can’t run on this computer').waitFor()
  assert.equal(await page.locator('.scene').count(), 0)
  assert.match(await stopped.innerText(), /They need Windows 11 version 24H2 or later\./)
})

test('offline, the picture stays but nothing in it can be pressed', async (t) => {
  const page = await open(t, 'app=pip&offline')
  await page.getByRole('button', { name: 'Feed Pip', exact: true }).click({ force: true })
  await page.locator('[data-thing="id bowl"]').first().click()
  assert.equal(await plate(page), 'Berry bowl\nFeed Pip')
  assert.equal(await page.evaluate(() => world.asked), 1)
})

test('a scene stays in its frame and keeps its colours in light mode', async (t) => {
  const huge = code(`[{ box: [90000, 90000], x: -45000, y: -45000, fill: '#ff0000' },
    { label: 'Settings', x: 200, y: -4, tall: 5000 }]`)
  const page = await open(t, huge, 'card')
  const top = await page.evaluate(() => document.elementFromPoint(2, 2).closest('.scene'))
  assert.equal(top, null)
  const clip = await page.locator('.scene').evaluate((element) => getComputedStyle(element).contain)
  assert.equal(clip, 'strict')
  const plates = []
  for (const query of ['app=pip', 'app=pip&light']) {
    const pip = await open(t, query)
    plates.push(
      await pip
        .locator('.scene-name strong')
        .first()
        .evaluate((element) => getComputedStyle(element).color),
    )
  }
  assert.equal(plates[0], plates[1])
})
