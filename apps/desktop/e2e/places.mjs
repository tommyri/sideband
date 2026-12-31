import { openChannels } from './channels.mjs'
// Where apps show in Sideband (#244): the channel list, chat, beside chat and a
// room, all in the whole window. places.tsx makes up the server and its members.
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

const SIZES = { desktop: [1440, 900], compact: [760, 600] }
async function open(t, { size = 'desktop', query = '', ...options } = {}) {
  const [width, height] = SIZES[size]
  const page = await browser.newPage({
    viewport: { width, height },
    timezoneId: 'Europe/Oslo',
    ...options,
  })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  const errors = []
  page.on('pageerror', (error) => errors.push(error.message))
  t.after(() => assert.deepEqual(errors, []))
  await page.goto(`http://127.0.0.1:${server.httpServer.address().port}/e2e/places.html?${query}`)
  await page.locator('.app-line').nth(2).waitFor({ state: 'attached' })
  const button = (name) => page.getByRole('button', { name, exact: true })
  /** Opens something in the channel list, which is a drawer in a small window. */
  const go = async (name) => {
    await openChannels(page)
    await button(name).click()
  }
  const shot = async (name) => {
    if (!process.env.CHAT_SHOTS) return
    await page.evaluate(() => document.fonts.ready)
    await page.waitForTimeout(300)
    await page.screenshot({ path: `${process.env.CHAT_SHOTS}/place-${name}-${size}.png` })
  }
  const heading = page.locator('.conversation-title h1')
  const panel = page.locator('.workspace-panel')
  return { page, button, go, shot, heading, panel }
}
const GENERAL = 'Open text channel general'
const change = (page, key, to) => page.evaluate(([key, to]) => world.change(key, to), [key, to])
const box = (at) => at.boundingBox()
/** What a row says, without the letters that stand for a photo. */
const cells = (row) =>
  row.locator('td').evaluateAll((all) => all.map((td) => td.innerText.split('\n').at(-1)))

test('the channel list says one thing about each app, and who it waits for', async (t) => {
  const { page, button, shot } = await open(t)
  const pip = button('Pip')
  const about = () => pip.getAttribute('aria-description')
  assert.equal(await about(), 'Hungry. Waiting for you')
  assert.equal(await pip.locator('.app-waits').count(), 1)
  assert.equal(await button('Power').getAttribute('aria-description'), 'Cheapest from 02 to 05')
  assert.deepEqual(await page.locator('.app-line').allInnerTexts(), [
    'Hungry',
    'Cheapest from 02 to 05',
    '5 have dived today',
  ])
  await shot('list')
  await change(page, 'fed', Date.UTC(2026, 11, 28, 17, 0))
  await page.getByText('Full and happy').waitFor()
  assert.equal(await about(), 'Full and happy')
  assert.equal(await pip.locator('.app-waits').count(), 0)
})

for (const size of ['desktop', 'compact'])
  test(`an app has a room of its own, with tabs and a table, ${size}`, async (t) => {
    const { page, button, go, shot, heading } = await open(t, { size })
    await go('Pip')
    await page.locator('.scene').waitFor()
    assert.match(await heading.innerText(), /Pip$/)
    assert.equal(await heading.evaluate((h1) => h1 === document.activeElement), true)
    if (size === 'desktop') assert.equal(await button('Pip').getAttribute('aria-current'), 'page')
    await shot('room')
    // The scene fills what the bar leaves.
    const [scene, main] = [await box(page.locator('.scene')), await box(page.getByRole('main'))]
    assert.equal(scene.x, main.x)
    assert.equal(scene.width, main.width)
    assert.equal(scene.y + scene.height, main.y + main.height)

    // The keyboard goes from tab to tab, and in from there.
    const attic = page.getByRole('tab', { name: 'Attic' })
    const diary = page.getByRole('tab', { name: 'Diary' })
    await attic.focus()
    await page.keyboard.press('ArrowLeft')
    assert.equal(await diary.getAttribute('aria-selected'), 'true')
    assert.equal(await diary.evaluate((tab) => tab === document.activeElement), true)
    assert.equal(await attic.getAttribute('tabindex'), '-1')
    const table = page.getByRole('table', { name: /^Latest/ })
    assert.deepEqual(await table.getByRole('columnheader').allInnerTexts(), [
      'When',
      'Who',
      'What',
      'Berries',
    ])
    assert.deepEqual(await cells(table.getByRole('row').nth(2)), [
      'Today 07:40',
      'You',
      'Played with a ball',
      '–',
    ])
    await shot('diary')
    // Someone in a table has their usual profile.
    await table.getByRole('button', { name: 'Noah' }).click()
    await page.getByRole('dialog', { name: 'Noah' }).waitFor()
    await button('Close member actions').click()

    // It stays on the same tab when something changes.
    await button('Play').click()
    await page.waitForFunction(() => document.querySelectorAll('.app-table tbody tr').length === 8)
    assert.equal(await diary.getAttribute('aria-selected'), 'true')
  })

for (const size of ['desktop', 'compact'])
  test(`the app beside chat follows you, and other panels only cover it, ${size}`, async (t) => {
    const { page, button, go, shot, heading, panel } = await open(t, { size })
    await go('Pip')
    await button('Show Pip beside chat').click()
    // It goes to a channel, with the app beside it and nothing on top of the chat.
    await panel.locator('.scene').waitFor()
    assert.match(await heading.innerText(), /general$/)
    await page.locator('.app-post .scene').nth(1).waitFor()
    await shot('beside')
    const [chat, app] = [await box(page.getByRole('main')), await box(panel)]
    assert.ok(chat.x + chat.width <= app.x + 1)
    assert.ok(app.width > 360)
    assert.equal(await page.locator('.workspace-panel-scrim').count(), 0)
    assert.equal(await page.getByRole('main').getAttribute('inert'), null)

    await go('Open text channel maps')
    assert.match(await heading.innerText(), /maps$/)
    assert.equal(await panel.locator('.scene').isVisible(), true)
    if (size === 'desktop') {
      await button('Members').click()
      await panel.getByRole('heading', { name: 'Members', exact: true }).waitFor()
      assert.equal(await panel.locator('.scene').isVisible(), false)
      await page.keyboard.press('Escape')
      await panel.locator('.scene').waitFor()
      assert.equal(await button('Members').evaluate((b) => b === document.activeElement), true)
      // Escape is for what comes and goes. The app stays until it's closed.
      await page.keyboard.press('Escape')
      assert.equal(await panel.locator('.scene').isVisible(), true)
    } else assert.equal(await button('Members').isVisible(), false)

    // Its room already shows it, and leaving brings it back.
    await button('Open Pip’s room').click()
    await page.getByRole('tab', { name: 'Attic' }).waitFor()
    assert.equal(await panel.isVisible(), false)
    await go(GENERAL)
    await panel.locator('.scene').waitFor()

    await page.reload()
    await page.locator('.app-line').nth(2).waitFor({ state: 'attached' })
    await go(GENERAL)
    await panel.locator('.scene').waitFor()
    assert.equal(await panel.evaluate((at) => at.contains(document.activeElement)), false)

    await button('Close Pip').click()
    assert.equal(await panel.isVisible(), false)
    assert.equal(await heading.evaluate((h1) => h1 === document.activeElement), true)
    await page.reload()
    await page.locator('.app-line').nth(2).waitFor({ state: 'attached' })
    await go(GENERAL)
    await page.locator('.app-post .scene').nth(1).waitFor()
    assert.equal(await panel.isVisible(), false)
  })

for (const size of ['desktop', 'compact'])
  test(`a card shows how things are now, and nothing moves, ${size}`, async (t) => {
    const { page, button, go, shot, panel } = await open(t, { size })
    await go('Pip')
    await button('Show Pip beside chat').click()
    const card = page.getByRole('group', { name: 'Card from Pip' })
    await card.locator('.scene').waitFor()
    await panel.locator('.scene').waitFor()
    // Cards draw a moment late, and the newest message still shows.
    await page.waitForTimeout(700)
    const last = page.getByText('Someone feed the owl, please.')
    const end = () =>
      page
        .locator('.chat-scroll')
        .evaluate((at) => at.scrollHeight - at.scrollTop - at.clientHeight)
    assert.ok((await end()) <= 8)
    const before = [await box(card), await box(last)]
    const feed = card.getByRole('button', { name: 'Feed Pip', exact: true })
    await feed.click()
    await feed.waitFor({ state: 'detached' })
    await card.getByText('Pip is full and happy', { exact: true }).waitFor()
    assert.deepEqual([await box(card), await box(last)], before)
    // Every other place shows it too.
    await panel.getByText('Pip is full and happy', { exact: true }).waitFor()
    await panel.getByText('You fed Pip just now.').waitFor()
    assert.equal(await button('Pip').locator('.app-waits').count(), 0)
    assert.deepEqual(await cells(panel.locator('tbody tr').first()), ['You', 'Fed Pip', '18:40'])
    await shot('fed')
    assert.equal(await page.evaluate(() => world.saved), 1)
  })

test('a failed press says so where the status was, also in a bar with tabs', async (t) => {
  const { page, button, go } = await open(t)
  await go('Pip')
  await page.evaluate(() => (world.fails = true))
  const before = await box(button('Feed Pip'))
  await page.locator('.app-bar').getByRole('button', { name: 'Feed Pip' }).click()
  await page.locator('.app-bar').getByRole('alert').waitFor()
  assert.equal(await page.getByRole('alert').innerText(), 'That didn’t go through. Try again.')
  assert.equal(await page.getByText('Nobody has fed Pip').count(), 0)
  assert.deepEqual(await box(button('Feed Pip')), before)
})

test('an app that is gone leaves nothing behind', async (t) => {
  const { page, button, go, heading, panel } = await open(t)
  await go('Pip')
  await button('Show Pip beside chat').click()
  await panel.locator('.scene').waitFor()
  await go('Pip')
  await page.evaluate(() => world.remove())
  await page.waitForFunction(() => !document.querySelector('.app-row'))
  assert.match(await heading.innerText(), /Welcome$/)
  assert.equal(await button('Welcome').getAttribute('aria-current'), 'page')
  await go(GENERAL)
  // The words of the message are still there.
  await page.getByText('Pip is hungry').waitFor()
  assert.equal(await page.locator('.app-place').count(), 0)
  assert.equal(await panel.isVisible(), false)
})

test('an app that stops takes nothing with it', async (t) => {
  const { page, go, button, panel } = await open(t)
  await go('Pip')
  await button('Show Pip beside chat').click()
  await panel.locator('.scene').waitFor()
  await page.locator('.app-post .scene').nth(1).waitFor()
  await change(page, 'log', 'broken')
  await panel.getByText('Pip stopped on this computer').waitFor()
  await page.locator('.app-post').getByText('Pip stopped on this computer').waitFor()
  assert.equal(await page.locator('.app-post .app-stopped').count(), 1)
  // The other apps and the chat go on.
  assert.deepEqual(await page.locator('.app-line').allInnerTexts(), [
    'Cheapest from 02 to 05',
    '5 have dived today',
  ])
  const message = page.getByRole('textbox', { name: 'Message', exact: true })
  await message.fill('Still here')
  assert.equal(await message.inputValue(), 'Still here')
})

test('nothing shows where there are no apps', async (t) => {
  const { page } = await open(t)
  await page.evaluate(() => world.remove())
  await page.waitForFunction(() => !document.querySelector('.app-row'))
  assert.equal(await page.getByRole('heading', { name: 'Apps' }).count(), 0)
})

test('the line around something has its shape, by mouse and by keyboard', async (t) => {
  const { page, button, shot } = await open(t)
  await button('Power').click()
  const bar = page.locator('.scene > svg [data-thing]').nth(8)
  const { x, y, width } = await box(bar)
  await page.mouse.move(x + width / 2, y + 30)
  const line = page.locator('.scene-outline')
  await line.waitFor({ state: 'attached' })
  const edges = line.locator('mask + g rect')
  assert.equal(await edges.count(), 1)
  assert.equal(await edges.getAttribute('rx'), await bar.getAttribute('rx'))
  assert.equal(await edges.getAttribute('height'), await bar.getAttribute('height'))
  await shot('outline')
  // It never gets between the mouse and the shape.
  assert.equal(await line.evaluate((g) => getComputedStyle(g).pointerEvents), 'none')
  await page.mouse.move(5, 5)
  await line.waitFor({ state: 'detached' })
  await button('See the week').focus()
  await page.keyboard.press('Tab')
  assert.equal(await line.locator('mask + g rect').count(), 2)
  await shot('outline-keyboard')
})

test('nobody dives out of the picture', async (t) => {
  const { page, button } = await open(t)
  await button('Krillion').click()
  const scene = page.locator('.scene')
  await scene.waitFor()
  const before = await box(scene)
  const deeper = button('Dive deeper')
  for (const metres of ['5300', '6150']) {
    await deeper.click()
    await page.getByText(`You dived deepest: ${metres} metres.`).waitFor()
  }
  await deeper.waitFor({ state: 'detached' })
  await page.waitForFunction(() => !document.querySelector('.scene[data-moving]'))
  assert.deepEqual(await box(scene), before)
  const names = await page.locator('.scene-name > span').all()
  assert.equal(names.length, 5)
  for (const name of names) {
    const { y, height } = await box(name)
    assert.ok(y > before.y && y + height < before.y + before.height)
  }
})

test('a click outside closes a dialog, but keeps what someone typed', async (t) => {
  const { page, button, go } = await open(t)
  await go('Pip')
  const mina = page.locator('.scene-person', { hasText: 'M' }).first()
  const profile = page.getByRole('dialog', { name: 'Mina' })
  await mina.click()
  const card = await box(profile)
  // Empty space inside it isn't outside.
  await page.mouse.click(card.x + 4, card.y + 4)
  assert.equal(await profile.isVisible(), true)
  // Nor is a press that began inside.
  await page.mouse.move(card.x + 30, card.y + 30)
  await page.mouse.down()
  await page.mouse.move(20, 20)
  await page.mouse.up()
  assert.equal(await profile.isVisible(), true)
  await page.mouse.click(20, 20)
  await profile.waitFor({ state: 'detached' })
  assert.equal(await mina.evaluate((at) => at === document.activeElement), true)

  await button('Open profile for Jules').click()
  await page.locator('dialog.quick-profile').waitFor()
  await page.mouse.click(900, 300)
  await page.locator('dialog.quick-profile').waitFor({ state: 'detached' })
})

test('a disabled button never looks as if it is loading', async (t) => {
  const { page, go } = await open(t)
  await go(GENERAL)
  const send = page.getByRole('button', { name: 'Send' })
  assert.equal(await send.isDisabled(), true)
  assert.equal(await send.evaluate((at) => getComputedStyle(at).cursor), 'default')
})
