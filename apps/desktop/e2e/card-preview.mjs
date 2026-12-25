import assert from 'node:assert/strict'
import { chooseTool } from './administration.mjs'
import { connectRoom } from './connected-room.mjs'
import { liveSettings } from './live-settings.mjs'

/** Answers for the webhook settings. The post is read, never judged, except for `http:`. */
function withWebhooks() {
  const bridge = window.__TAURI_INTERNALS__
  const invoke = bridge.invoke
  const row = (id, name, channelId, day, revokedAt = null) => ({
    id,
    name,
    channelId,
    createdBy: 'mina',
    createdAt: new Date(new Date().getFullYear(), ...day).getTime(),
    revokedAt,
    waiting: id === '1' ? window.preview.waiting : [],
  })
  const part = (given) => {
    if (given.text) return { kind: 'text', text: given.text, style: given.as ?? 'body' }
    if (given.button) return { kind: 'button', label: given.button, link: given.link }
    return { kind: 'picture', index: 0, source: given.picture, alt: given.alt, shape: 'wide' }
  }
  const canvas = document.createElement('canvas')
  canvas.width = canvas.height = 40
  window.preview = {
    tests: [],
    pictures: [],
    outcome: 'sent',
    waiting: [
      {
        id: 'ferry',
        name: 'The Last Ferry',
        posts: 7,
        postsAt: new Date().setHours(19, 15, 0, 0) + 24 * 60 * 60 * 1000,
      },
    ],
  }
  const channel = 'general'
  bridge.invoke = async (command, args, options) => {
    if (command === 'webhook_page')
      return [
        row('1', 'Jellyfin', channel, [11, 12]),
        row('2', 'Home server', channel, [11, 3]),
        row('3', 'Old weather bot', channel, [10, 8], Date.now()),
      ]
    if (command === 'post_waiting_group') return void (window.preview.waiting = [])
    if (command === 'preview_webhook_post') {
      const post = JSON.parse(args.post)
      const at = post.card.findIndex((given) => given.link?.startsWith('http:'))
      if (at >= 0)
        return {
          kind: 'problems',
          problems: [{ at: `card[${at}].link`, note: 'must start with https://' }],
        }
      return {
        kind: 'shown',
        name: 'Jellyfin',
        content: post.content,
        card: post.card.map(part),
        topic: post.topic?.name ?? null,
        group: null,
        changes: [],
      }
    }
    if (command === 'test_webhook_post') {
      window.preview.tests.push(args.post)
      return window.preview.outcome
    }
    if (command === 'attachment_transfer' && args.request.preview) {
      window.preview.pictures.push(args.request.preview)
      const data = canvas.toDataURL('image/jpeg').split(',')[1]
      return JSON.stringify({ mime: 'image/jpeg', data })
    }
    const result = await invoke(command, args, options)
    if (command === 'chat_snapshot' && window.preview.tests.length)
      result.messages = [
        {
          ...result.messages[0],
          id: '03',
          app: true,
          test: true,
          authorId: null,
          username: null,
          authorName: 'Jellyfin',
          content: 'Season 2 of The Last Ferry is ready',
          card: JSON.parse(window.preview.tests[0]).card.map(part),
          createdAt: new Date().setHours(19, 5, 0, 0),
        },
      ]
    return result
  }
}

export async function checkCardPreview(page, url, member) {
  const { width } = page.viewportSize()
  const compact = width < 972
  const errors = []
  page.on('pageerror', (e) => errors.push(e.message))
  const shot = async (name) => {
    if (process.env.CHAT_SHOTS)
      await page.screenshot({ path: `${process.env.CHAT_SHOTS}/preview-${name}-${width}.png` })
  }
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    startInVoice: false,
    permissions: { canManageServer: true, canManageWebhooks: true },
    members: [member('jules', 'Jules'), member('mina', 'Mina')],
  })
  await page.addInitScript(liveSettings)
  await page.addInitScript(withWebhooks)
  await page.goto(url)
  await page.evaluate(() => document.fonts.ready)
  if (compact) await page.getByRole('button', { name: 'Channels', exact: true }).click()
  await page.getByRole('button', { name: 'Server menu for Night Shift' }).click()
  await page.getByRole('menuitem', { name: 'Server administration' }).click()
  const dialog = await chooseTool(page, 'Webhooks')
  const preview = dialog.getByRole('button', { name: 'Preview a card from Jellyfin' })
  await preview.waitFor()
  assert.equal(await dialog.locator('[data-preview]').count(), 2)
  await shot('list')
  await dialog.getByText('7 posts so far. They go out as one card at 19:15').waitFor()
  await dialog.getByRole('button', { name: 'Post The Last Ferry now' }).click()
  await dialog.getByText('The Last Ferry was posted in #general.').waitFor()
  await dialog.getByText('7 posts so far').waitFor({ state: 'hidden' })
  await preview.click()
  await dialog.getByRole('heading', { name: 'Preview a card' }).waitFor()
  await shot('empty')

  const field = dialog.getByRole('textbox', { name: 'Post' })
  const status = dialog.locator('.card-preview footer [role=status]')
  const send = dialog.getByRole('button', { name: /^Send a test to/ })
  const side = async (name) => {
    if (compact) await dialog.getByRole('button', { name, exact: true }).click()
  }
  const example = `{
  "content": "Season 2 of The Last Ferry is ready",
  "card": [
    {"text": "The Last Ferry", "as": "title"},
    {"text": "Season 2 · 8 episodes", "as": "note"},
    {"text": "The harbour has closed for the winter, and someone has to keep the light on."},
    {"button": "Open in Jellyfin",
     "link": "https://jellyfin.example.org/show/42"}
  ]
}`
  if (compact) await field.fill(example)
  else {
    // The example takes the place of a post, and Undo brings the post back.
    await field.fill('{"content": "Mine", "card": []}')
    await dialog.getByRole('button', { name: 'Use an example' }).click()
    assert.equal(await field.inputValue(), example)
    await page.keyboard.press('ControlOrMeta+z')
    assert.equal(await field.inputValue(), '{"content": "Mine", "card": []}')
    await dialog.getByRole('button', { name: 'Use an example' }).click()
  }
  await page.waitForFunction(() => !document.querySelector('.card-preview-send').disabled)
  assert.equal(await status.innerText(), 'Nothing is sent while you edit.')
  // Each number sits beside its text, so both layers must wrap the same way.
  const layers = () =>
    dialog
      .locator('.post-editor')
      .evaluate((el) => [
        el.querySelector('.post-lines').getBoundingClientRect().height,
        el.querySelector('textarea').scrollHeight,
        el.clientHeight,
      ])
  const [lines, text, room] = await layers()
  assert(Math.abs(Math.max(lines, room) - text) <= 1, `${lines} ${text} ${room}`)
  await shot('ready')
  await side('Card')
  const card = dialog.locator('.app-card')
  await card.waitFor()
  const shown = await card.evaluate((el) => [el.offsetWidth, el.parentElement.clientWidth])
  assert.equal(shown[0], Math.min(520, shown[1]))
  await shot('ready-card')
  // The address shows above the window, not behind it.
  const link = dialog.getByRole('link', { name: /Open in Jellyfin/ })
  await link.hover()
  await dialog.locator('.card-address').waitFor()
  await page.mouse.move(1, 1)
  if (!compact) {
    const colour = (selector) =>
      dialog.locator(selector).evaluate((el) => getComputedStyle(el).backgroundColor)
    assert.equal(await colour('.card-preview-shown'), 'rgb(17, 22, 28)')
    await dialog.getByRole('button', { name: 'Light' }).click()
    assert.equal(await colour('.card-preview-shown'), 'rgb(247, 247, 245)')
    assert.equal(await colour('.post-editor'), 'rgb(13, 17, 22)')
    await shot('light')
    await dialog.getByRole('button', { name: 'Dark' }).click()
  }

  await side('Post')
  await field.fill(example.replace('https:', 'http:'))
  await status.getByText('Line 8: "link" must start with https://.').waitFor()
  assert(await send.isDisabled())
  assert.equal(await dialog.locator('.post-lines > [data-wrong]').count(), 1)
  // The colour lies behind the words, not over them.
  assert.equal(
    await dialog.locator('.post-lines > [data-wrong]').evaluate((el) => {
      const { left, top } = el.getBoundingClientRect()
      return document.elementFromPoint(left + 60, top + 10).tagName
    }),
    'TEXTAREA',
  )
  await shot('problem')
  await side('Card')
  await dialog.getByText('This is the last version that worked.').waitFor()
  await shot('problem-card')
  await side('Post')

  // A picture is asked for by its place in the post that was checked.
  const picture = example.replace(
    '"card": [',
    '"card": [{"picture": "https://a.example/pier.jpg", "alt": "Pier"},',
  )
  await field.fill(picture)
  await side('Card')
  await dialog.getByRole('img', { name: 'Pier' }).waitFor()
  assert.deepEqual(await page.evaluate(() => window.preview.pictures), [
    { webhook: '1', post: picture, picture: 0 },
  ])
  await side('Post')
  await field.fill(example)
  await page.waitForFunction(() => !document.querySelector('.card-preview-send').disabled)

  assert.deepEqual(await page.evaluate(() => window.preview.tests), [])
  await page.evaluate(() => (window.preview.outcome = 'unsure'))
  await send.click()
  await status.getByText('The connection dropped. The test may have been sent.').waitFor()
  await shot('unsure')
  await page.evaluate(() => (window.preview = { ...window.preview, tests: [], outcome: 'sent' }))
  await send.click()
  await status.getByText('Test sent to').waitFor()
  assert.equal(await page.evaluate(() => window.preview.tests.length), 1)
  await shot('sent')
  await status.getByRole('button', { name: /^Open #/ }).click()
  await dialog.waitFor({ state: 'hidden' })
  await page.locator('.app-tag', { hasText: 'TEST' }).waitFor()
  assert.deepEqual(await page.locator('.app-tag').allInnerTexts(), ['APP', 'TEST'])
  await shot('chat')
  assert.deepEqual(errors, [])
}
