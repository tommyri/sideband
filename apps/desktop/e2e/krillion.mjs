// The first real app (#246): examples/apps/krillion in Sideband, from its file to
// a shared dive. install-native.ts makes up the server and keeps the seal.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { generateKeyPairSync } from 'node:crypto'
import { after, before, describe, test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { chromium } from 'playwright'
import { createServer } from 'vite'
import { makeAppFile } from '../../../scripts/app-file.mjs'

let browser, vite, krillion
before(async () => {
  const folder = fileURLToPath(new URL('../../../examples/apps/krillion', import.meta.url))
  krillion = makeAppFile(folder, generateKeyPairSync('ed25519').privateKey).file
  vite = await createServer({ server: { port: 0, strictPort: false }, logLevel: 'error' })
  await vite.listen()
  browser = await chromium.launch()
})
after(async () => {
  await browser?.close()
  await vite?.close()
})

const START = Date.UTC(2026, 6, 16)
const POINTS = {
  mina: [30, 30, 85, 30, 85, 10, 30],
  owen: [10, 30, 10, 30, 30, 10, 10],
  alex: [10, 30, 30, 30, 30, 100, 10],
}
const ANSWERS = {
  mina: ['Pavlova', 'Shrek and Fiona', 'Adyen', 'Robin', 'Skam', 'Onion', 'Lagos'],
  owen: ['Brownie', 'Jason and Lucia', 'Apple', 'Sparrow', 'Euphoria', 'Lasagna', 'Tokyo'],
  alex: ['Tiramisu', 'Ross and Rachel', 'Spotify', 'Wren', 'Heartstopper', 'Plywood', 'Delhi'],
}
const OWN = [
  ['', 0],
  ['Jason and Lucia', 30],
  ['Zaptec', 85],
  ['sparrow', 30],
  ['Hannah Montana', 10],
  ['Lasagna', 10],
  ['Tokyo', 10],
]
const dive = (who, points = POINTS[who]) => ({
  prompts: points.map((points, i) => ({ answer: ANSWERS[who][i], points })),
})

// Made-up screenshots, and what Sideband's own reader sees in ones like them.
const picture = (name) =>
  readFileSync(new URL(`../../../crates/ss-reader/tests/${name}.png`, import.meta.url))
const RESULT = picture('result')
const CATCH = picture('answers')
const text = (text, x, y, tall = 0.02) => ({ text, x, y, wide: 0.1, tall })
const result = (dive, score = '-1,750m') => [
  text(`DIVE #${dive} COMPLETE`, 0.67, 0.03),
  text('-1,100m', 0.84, 0.05),
  text('175', 0.02, 0.1, 0.1),
  text(score, 0.26, 0.16),
  text('BETTER THAN 7X OF TODAY’S PLAYERS', 0.02, 0.44),
]
/** The first question is half outside the picture, and small letters are read wrong. */
const rounds = OWN.flatMap(([answer, points], i) => {
  const y = 0.08 + i * 0.14 - (i ? 0.03 : 0)
  return [
    text(`${i % 2 ? 'NAME' : 'NANE'} SOMETHING (1,000+ I_`, 0.135, y),
    answer && text(answer, 0.132, y + 0.03, 0.03),
    answer && text(i % 3 ? `${points}` : `${points} +`, 0.9, y + 0.032),
    answer && text(`${i + 1}`, 0.02, y + 0.035),
    answer && text('33,106 other players chose this', 0.135, y + 0.075),
  ].filter(Boolean)
})
const sizes = (dive, score) => ({ [RESULT.length]: result(dive, score), [CATCH.length]: rounds })
const paste = (page, ...pictures) =>
  page.evaluate(
    (all) => {
      const clipboardData = new DataTransfer()
      for (const bytes of all)
        clipboardData.items.add(
          new File([Uint8Array.fromBase64(bytes)], 'image.png', { type: 'image/png' }),
        )
      const event = new ClipboardEvent('paste', { clipboardData, bubbles: true, cancelable: true })
      document.activeElement.dispatchEvent(event)
    },
    pictures.map((bytes) => bytes.toString('base64')),
  )

const SIZES = { desktop: [1440, 900], compact: [760, 600] }
async function open(t, { size = 'desktop', theme } = {}) {
  const [width, height] = SIZES[size]
  const page = await browser.newPage({
    viewport: { width, height },
    timezoneId: 'Europe/Oslo',
    colorScheme: theme,
  })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  const errors = []
  page.on('pageerror', (error) => errors.push(error.message))
  page.on('console', (message) => {
    if (/An app was stopped|form/.test(message.text())) errors.push(message.text())
  })
  t.after(() => assert.deepEqual(errors, []))
  // The first page has everything to load.
  await page.goto(`http://127.0.0.1:${vite.httpServer.address().port}/e2e/install.html?own`, {
    timeout: 30_000,
  })
  await page.waitForFunction(() => 'server' in window)
  await page.evaluate((file) => server.add(file), krillion)
  const someone = (who, ...more) =>
    page.evaluate(
      ([who, item, more]) => server.someone(who, 'dives', item, ...more),
      [who, dive(who), more],
    )
  await someone('mina', 1)
  await someone('owen', 1)
  await someone('alex', 1)
  await someone('mina')
  await someone('owen', 0, true)
  const button = (name) => page.getByRole('button', { name, exact: true })
  if (size === 'compact') await button('Channels').click()
  const line = page.locator('.app-line')
  await line.waitFor()
  const enter = async () => {
    await button('Krillion').click()
    await page.locator('.app-place .scene').waitFor()
  }
  const shot = async (name) => {
    if (!process.env.CHAT_SHOTS) return
    await page.evaluate(() => document.fonts.ready)
    await page.waitForTimeout(700)
    await page.screenshot({ path: `${process.env.CHAT_SHOTS}/krillion-${name}-${size}.png` })
  }
  const form = page.getByRole('dialog')
  const field = (name) => form.getByRole('textbox', { name, exact: true })
  const today = await page.evaluate(() => server.today())
  const number = (Date.parse(today) - START) / 86_400_000 + 1
  const fill = async (rounds = OWN) => {
    for (const [i, [answer, points]] of rounds.entries()) {
      await field(`Round ${i + 1}, Answer`).fill(answer)
      await field(`Round ${i + 1}, Points`).fill(`${points}`)
    }
  }
  const status = (text) => form.getByRole('status').getByText(text).waitFor()
  return { page, button, line, enter, shot, form, field, fill, status, number, someone }
}
const count = (page) =>
  page.evaluate(() => server.apps[0].entries.filter(({ by }) => by === 'jules').length)

describe('Krillion', () => {
  for (const size of ['desktop', 'compact'])
    test(`a dive is typed in, shared and fixed, ${size}`, async (t) => {
      const { page, button, line, enter, shot, form, field, fill, status, number } = await open(t, {
        size,
      })
      // Alex took part yesterday, so they are waited for.
      await line.getByText('2 of 4 dived').waitFor()
      await enter()
      await page.getByText('2 friends are already down there', { exact: true }).waitFor()
      await shot('sealed')
      // Nothing about the others is here yet.
      assert.equal(await page.getByText('Pavlova').count(), 0)

      await button('Add my dive').click()
      await form.getByRole('heading', { name: 'Add your dive' }).waitFor()
      await form.getByText('Only people who have added theirs can see it').waitFor()
      await shot('empty')
      await button('Share dive').click()
      await status('Round 1: Points must be filled in.')
      const first = field('Round 1, Points')
      assert.equal(await first.evaluate((at) => at === document.activeElement), true)
      await fill(OWN.with(3, ['sparrow', 101]))
      await field('Round 4, Points').blur()
      await status('Round 4: Points must be from 0 to 100.')
      await shot('wrong')
      // It can't be sent like this.
      await button('Share dive').click()
      assert.equal(await count(page), 0)
      await field('Round 4, Points').fill('30')
      await status('That makes 175 points, 1,750 m down')
      await form.getByRole('button', { name: /Only people who/ }).click()
      await form.getByText('Mina and Owen').waitFor()
      await shot('who')
      await page.keyboard.press('Escape')
      assert.equal(await form.getByText('Mina and Owen').count(), 0)

      // What is typed is still there after closing it.
      await page.keyboard.press('Escape')
      await form.waitFor({ state: 'hidden' })
      await button('Add my dive').click()
      assert.equal(await field('Round 3, Answer').inputValue(), 'Zaptec')

      await page.evaluate(() => (server.fails = { code: 'timeout', message: 'timeout' }))
      await button('Share dive').click()
      await status('Not shared. The server didn’t answer.')
      await shot('retry')
      await button('Try again').click()
      await form.waitFor({ state: 'hidden' })
      assert.equal(await count(page), 1)
      await page.getByRole('tab', { name: 'Depth' }).waitFor()
      // Everyone sinks from the surface, and the deepest arrives last.
      const deep = (name) =>
        page
          .locator('.scene-person', { hasText: name })
          .evaluate((at) => at.getBoundingClientRect().y)
      const early = await deep('M')
      await page.locator('.scene:not([data-moving])').waitFor()
      assert.ok((await deep('M')) > early + 100)
      assert.ok((await deep('M')) > (await deep('J')))
      await shot('depth')
      await page.getByRole('tab', { name: 'Catch' }).click()
      const row = page.getByRole('row').filter({ hasText: 'Jason and Lucia' })
      assert.equal(await row.getByText('30 · Same as you').count(), 1)
      await shot('catch')

      await button('Fix my dive').click()
      await form.getByRole('heading', { name: 'Fix your dive' }).waitFor()
      await form.getByText('Others have already seen your dive').waitFor()
      await field('Round 1, Answer').fill('Trifle')
      await field('Round 1, Points').fill('85')
      await status('That makes 260 points, 2,600 m down')
      await shot('fix')
      await button('Save changes').click()
      await form.waitFor({ state: 'hidden' })
      await page.getByText('Trifle').waitFor()
      assert.equal(await page.getByText(/^Changed \d\d:\d\d$/).count(), 2)

      // Yesterday is open for everyone, also for someone who missed it.
      await button('Earlier').click()
      await page.getByText(`Dive ${number - 1}`, { exact: true }).waitFor()
      await page.getByText('Closed · 3 of 3 dived').waitFor()
      assert.equal(await button('Fix my dive').count(), 0)
      await shot('yesterday')
      await button('Later').click()
      await page.getByText(`Dive ${number}`, { exact: true }).waitFor()
      assert.equal(await button('Later').getAttribute('aria-disabled'), 'true')
    })

  for (const size of ['desktop', 'compact'])
    test(`a dive is read from two screenshots, ${size}`, async (t) => {
      const { page, button, enter, shot, form, field, status, number } = await open(t, { size })
      const reads = (sizes) => page.evaluate((sizes) => (server.reads = sizes), sizes)
      await enter()
      await button('Add my dive').click()
      await form.getByText('Paste your two screenshots from Krillion.').waitFor()

      await reads(sizes(number - 1))
      await paste(page, RESULT, CATCH)
      await status(`That’s dive ${number - 1}. Today’s is ${number}.`)
      assert.equal(await field('Round 2, Answer').inputValue(), '')
      await button('Remove picture 1').click()
      await button('Remove picture 1').click()

      await reads(sizes(number))
      await paste(page, RESULT)
      await status('Now paste the one with your answers.')
      await form.locator('input[type=file]').setInputFiles({
        name: 'catch.png',
        mimeType: 'image/png',
        buffer: CATCH,
      })
      await status('The rounds match your score: 175 points, 1,750 m down')
      for (const [i, [answer, points]] of OWN.entries()) {
        assert.equal(await field(`Round ${i + 1}, Answer`).inputValue(), answer)
        assert.equal(await field(`Round ${i + 1}, Points`).inputValue(), `${points}`)
      }
      await shot('read')

      // Something is wrong, and it can't be shared before that is fixed.
      await field('Round 3, Points').fill('65')
      await status('The rounds make 155 points, but your screenshot says 175.')
      await shot('differs')
      await button('Share dive').click()
      assert.equal(await count(page), 0)
      // The pictures are still there after closing it.
      await page.keyboard.press('Escape')
      await button('Add my dive').click()
      await status('The rounds make 155 points, but your screenshot says 175.')
      await button('Remove picture 1').click()
      await status('That makes 155 points, 1,550 m down')
      await field('Round 3, Points').fill('85')

      await reads({})
      await paste(page, RESULT)
      await status('That file isn’t a picture Sideband can read.')
      assert.equal(await form.getByRole('img').count(), 1)
      await button('Enter it by hand').click()
      await form.getByText('Type your answers and what each was worth.').waitFor()
      assert.equal(await form.getByRole('img').count(), 0)
      await button('Paste pictures instead').click()
      await button('Share dive').click()
      await form.waitFor({ state: 'hidden' })
      assert.equal(await count(page), 1)
    })

  for (const size of ['desktop', 'compact'])
    test(`the answers open with your own dive, ${size}`, async (t) => {
      const { page, button, enter, shot, form, fill, number } = await open(t, { size })
      const today = await page.evaluate(() => server.today())
      const say = (...message) =>
        page.evaluate(
          ([channel, message]) => window.sayInApp(channel, ...message),
          [`answers ${today}`, message],
        )
      const about = (who, row) => ({ list: 'dives', id: `${who} ${today}`, row })
      await say('Mina', '85 for Skam. I’ll take it.', about('mina', 4), 200)
      await say('Owen', 'I said Apple. We don’t talk about it.', undefined, 170)
      await enter()
      const chat = page.getByRole('region', { name: 'Answers', exact: true })
      if (size === 'compact') {
        // There is room for one of them.
        assert.equal(await chat.count(), 0)
        await button('Answers').click()
        await page.locator('.app-place').waitFor({ state: 'hidden' })
      }
      await chat.getByText('Answers are sealed').waitFor()
      await chat
        .getByText('Mina and Owen are comparing answers. Add your dive to read along.')
        .waitFor()
      assert.equal(await page.getByText('85 for Skam').count(), 0)
      await shot('answers-sealed')
      if (size === 'compact') await button('Back to Krillion').click()

      await button('Add my dive').click()
      await fill()
      await button('Share dive').click()
      await form.waitFor({ state: 'hidden' })
      await page.locator('.scene:not([data-moving])').waitFor()
      if (size === 'compact') await button('Answers').click()
      await chat.getByText('Only the three who have added a dive').waitFor()
      const first = chat.getByRole('listitem').filter({ hasText: '85 for Skam' })
      await first.getByText('Mina · Round 5').waitFor()
      await first.getByText('Skam', { exact: true }).waitFor()
      await shot('answers')
      if (size === 'compact') await button('Back to Krillion').click()

      // A reply keeps the answer it is about.
      await page.getByRole('tab', { name: 'Catch' }).click()
      const cell = page.getByRole('cell').filter({ hasText: 'Pavlova' })
      await cell.hover()
      await cell.getByRole('button', { name: 'Reply about Pavlova' }).click()
      const box = chat.getByRole('textbox')
      await chat.locator('.chat-about').getByText('Mina · Round 1').waitFor()
      await page.waitForFunction(() => document.activeElement?.closest('.app-chat'))
      await box.pressSequentially('Always Pavlova')
      await shot('answers-reply')
      await page.keyboard.press('Enter')
      const sent = chat.getByRole('listitem').filter({ hasText: 'Always Pavlova' })
      await sent.getByText('Pavlova', { exact: true }).waitFor()
      assert.equal(await chat.locator('.chat-about').count(), 0)
      const input = await page.evaluate(() => window.compactCall.messagesSent.at(-1))
      assert.deepEqual(input.about, about('mina', 0))
      assert.equal(input.channelId, `answers ${today}`)

      // Yesterday has its own, which everyone can read now.
      if (size === 'compact') await button('Back to Krillion').click()
      await button('Earlier').click()
      await page.getByText(`Dive ${number - 1}`, { exact: true }).waitFor()
      if (size === 'compact') await button('Answers').click()
      await chat.getByText('This dive has closed. Everyone can read it.').waitFor()
      assert.equal(await chat.getByText('Always Pavlova').count(), 0)
    })

  for (const size of ['desktop', 'compact'])
    test(`the post in chat follows the seal and its own day, ${size}`, async (t) => {
      const { page, button, shot, form, fill, number, someone } = await open(t, { size })
      const today = await page.evaluate(() => server.today())
      const post = (day) =>
        page.evaluate(
          (day) => window.postFromApp('app1', day, 'Krillion', 'Today’s dive is open'),
          day,
        )
      await someone('alex')
      const yesterday = new Date(Date.parse(today) - 86_400_000).toISOString().slice(0, 10)
      await post(yesterday)
      await post(today)
      await page
        .getByRole('button', { name: /general/ })
        .first()
        .click()
      const cards = page.getByRole('group', { name: 'Card from Krillion' })
      const [before, now] = [cards.nth(0), cards.nth(1)]
      await before.getByText(`Dive ${number - 1} has closed`).waitFor()
      await before.getByText('went deepest: 3,000 m').waitFor()
      await before.getByText('got a krillion in round 6').waitFor()
      // It says no more than the app does.
      await now.getByText('Add your dive to see how deep they went.').waitFor()
      assert.equal(await now.getByText('went deepest').count(), 0)
      await shot('post-sealed')

      await now.getByRole('button', { name: 'Open dive' }).click()
      await button('Add my dive').click()
      await fill()
      await button('Share dive').click()
      await form.waitFor({ state: 'hidden' })
      if (size === 'compact') await button('Channels').click()
      await page
        .getByRole('button', { name: /general/ })
        .first()
        .click()
      await now.getByText(`Everyone’s in for dive ${number}`).waitFor()
      await now.getByText('went deepest: 3,000 m').waitFor()
      await shot('post')

      // Another day starts, and the card stays with its own.
      await page.evaluate(() => server.nextRound())
      await now.getByText(`Dive ${number} has closed`).waitFor()
      await before.getByRole('button', { name: 'Open dive' }).click()
      await page.getByText(`Dive ${number - 1}`, { exact: true }).waitFor()
    })

  test('a dive whose answer got lost is there once', async (t) => {
    const { page, button, enter, form, fill, status } = await open(t)
    await enter()
    await button('Add my dive').click()
    await fill()
    await page.evaluate(() => (server.loses = true))
    await button('Share dive').click()
    await status('Not shared. The server didn’t answer.')
    await page.evaluate(() => (server.loses = false))
    await button('Try again').click()
    await form.waitFor({ state: 'hidden' })
    assert.equal(await count(page), 1)
  })

  test('a day that closes while someone types loses nothing', async (t) => {
    const { page, button, enter, shot, form, fill, number } = await open(t)
    await page.context().grantPermissions(['clipboard-read', 'clipboard-write'])
    await enter()
    await button('Add my dive').click()
    await fill()
    await page.evaluate(() => server.nextRound())
    await form.getByRole('heading', { name: `Dive ${number} has closed` }).waitFor()
    await form.getByText('It closed at 06:00, before you shared yours.').waitFor()
    await shot('closed')
    await button('Copy what I typed').click()
    await button('Copied').waitFor()
    assert.match(
      await page.evaluate(() => navigator.clipboard.readText()),
      /^Rounds:\n1\. Answer: , Points: 0\n2\. Answer: Jason and Lucia, Points: 30/,
    )
    await button(`See dive ${number}`).click()
    await form.waitFor({ state: 'hidden' })
    await page.getByText(`Dive ${number}`, { exact: true }).waitFor()
    await page.getByRole('tab', { name: 'Catch' }).waitFor()
    assert.equal(await count(page), 0)
  })

  test('it can be tried before it is installed', async (t) => {
    const { page, shot } = await open(t)
    await page.evaluate(() => server.apps.splice(0))
    await page.evaluate(() => server.list())
    await page.getByRole('button', { name: 'Server menu for Night Shift' }).click()
    await page.getByRole('menuitem', { name: 'Server administration' }).click()
    const { chooseTool } = await import('./administration.mjs')
    await chooseTool(page, 'Apps')
    await page.locator('input[type=file][accept=".sideband"]').setInputFiles({
      name: 'krillion.sideband',
      mimeType: 'application/octet-stream',
      buffer: Buffer.from(krillion),
    })
    await page.getByRole('heading', { name: 'Install Krillion' }).waitFor()
    await shot('install')
    await page.getByRole('button', { name: 'Try it first' }).locator('visible=true').click()
    await page.getByRole('tab', { name: 'Catch' }).waitFor()
    await shot('try')
  })
})
