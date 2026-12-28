import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'
import { openDock } from './dock.mjs'

// Exercise the browser decoder and visibility transitions without a provider key.
function sampleMedia() {
  const bridge = window.__TAURI_INTERNALS__
  const invoke = bridge.invoke
  const canvas = document.createElement('canvas')
  canvas.width = 336
  canvas.height = 180
  const ctx = canvas.getContext('2d')
  function frame(x) {
    ctx.fillStyle = '#463b5e'
    ctx.fillRect(0, 0, 336, 180)
    ctx.fillStyle = '#ffd995'
    ctx.beginPath()
    ctx.arc(160 + x, 100, 60, 0, Math.PI * 2)
    ctx.fill()
  }
  frame(0)
  const thumb = canvas.toDataURL('image/jpeg').split(',')[1]
  async function clip() {
    const stream = canvas.captureStream()
    const record = new MediaRecorder(stream, { mimeType: 'video/webm;codecs=vp8' })
    const data = new Promise((resolve) => {
      record.ondataavailable = (e) => resolve(e.data)
    })
    record.start()
    for (let x = 0; x < 48; x += 6) {
      await new Promise(requestAnimationFrame)
      frame(x)
    }
    record.stop()
    stream.getTracks().forEach((t) => t.stop())
    return new Uint8Array(await (await data).arrayBuffer()).toBase64()
  }
  let bytes
  window.thumbnailRequests = []
  const gifs = [
    'Jules celebrates',
    'Moonrise',
    'Sunset',
    'High five',
    'Night hike',
    'Confetti',
  ].map((title, id) => ({ id: String(100 + id), title }))
  bridge.invoke = async (command, args, options) => {
    if (command === 'attachment_transfer' && args.request.preview) {
      window.thumbnailRequests.push(args.request.preview)
      return JSON.stringify({ mime: 'image/jpeg', data: thumb })
    }
    if (command === 'search_gifs') {
      if (args.query === 'down') throw new Error('offline')
      return args.query === 'none' ? [] : gifs
    }
    if (command === 'gif_media') {
      bytes ??= clip()
      return {
        mime: 'video/webm',
        base64: await bytes,
        title: gifs.find((x) => x.id === args.gifId).title,
      }
    }
    const result = await invoke(command, args, options)
    if (command === 'chat_snapshot') {
      for (const message of result.messages) {
        if (message.id === '02') {
          message.previews.push(
            { url: 'https://maps.app.goo.gl/6Xv3', title: 'Bryggen', description: 'Bergen' },
            { url: 'https://skyss.no/boat', title: 'Ferry times' },
          )
          message.content =
            'This is the way up.\n\n' + message.previews.map((card) => card.url).join('   ')
        }
        if (message.id === '03') message.gifId = window.compactCall.messagesSent.at(-1).gifId
      }
    }
    return result
  }
}

export async function checkRicherChat(page, url, openGeneral) {
  const { width } = page.viewportSize()
  const errors = []
  page.on('pageerror', (e) => errors.push(e.message))
  page.on('request', (r) => {
    if (/^https?:/.test(r.url()) && !r.url().startsWith(url + '/')) errors.push(r.url())
  })
  const shot = async (name) => {
    if (process.env.CHAT_SHOTS)
      await page.screenshot({ path: `${process.env.CHAT_SHOTS}/${name}-${width}.png` })
  }
  const button = (name, root = page) => root.getByRole('button', { name, exact: true })
  const toggle = (name) => page.getByRole('switch', { name, exact: true })
  const link = 'https://youtu.be/5bGjW7d37oE?t=134'
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    startInVoice: width <= 900,
    linkPreview: {
      url: link,
      title: 'The ridge at sunset',
      description: 'A short climb from the southern shore.',
      imageUrl: 'https://images.example/art.jpg',
      siteName: 'YouTube',
    },
  })
  await page.addInitScript(sampleMedia)
  await page.goto(url)
  await openGeneral(page)
  await page.locator('.link-thumbnail img').waitFor()
  assert.deepEqual(await page.evaluate(() => window.thumbnailRequests), [
    { message: '02', url: link, alone: true, size: width <= 900 ? 'small' : 'medium' },
  ])
  const cards = page.locator('.chat-link-card')
  assert.deepEqual(await cards.evaluateAll((nodes) => nodes.map((node) => node.dataset.layout)), [
    width <= 900 ? 'compact' : 'video',
    'compact',
    'compact',
  ])
  assert.equal(await page.locator('iframe.link-player').count(), 0)
  assert(
    await cards.evaluateAll((nodes) => nodes.every((node) => node.scrollWidth <= node.clientWidth)),
  )
  await shot('links')
  await cards.first().hover()
  await button('Hide link preview', cards.first()).click()
  await button('Show link preview').press('Enter')
  assert(
    await cards
      .first()
      .locator('.link-open')
      .evaluate((el) => el === document.activeElement),
  )
  await (await openDock(page)).click()
  await button('Privacy').click()
  assert(await toggle('Show link previews').isChecked())
  await toggle('Show link previews').uncheck()
  await shot('privacy')
  await button('Display').click()
  assert(await toggle('Autoplay GIFs').isChecked())
  await toggle('Autoplay GIFs').uncheck()
  await button('Privacy').click()
  assert(!(await toggle('Show link previews').isChecked()))
  await page.reload()
  await openGeneral(page)
  await page.getByText(/This is the way up/).waitFor()
  assert.equal(await page.locator('.chat-link-card').count(), 0)
  assert.deepEqual(await page.evaluate(() => window.thumbnailRequests), [])
  const message = page.locator('.chat-message').first()
  await message.hover()
  await button('Reply', message).click()
  const field = page.getByRole('textbox', { name: 'Message', exact: true })
  await field.fill('First try!')
  await button('GIF').click()
  const dialog = page.getByRole('dialog', { name: 'GIFs' })
  const search = dialog.getByRole('searchbox')
  await search.fill('none')
  await button('Clear search').click()
  await search.fill('down')
  await button('Try again').waitFor()
  await search.fill('celebrate')
  await button('Play Jules celebrates').waitFor()
  await shot('picker')
  await search.press('ArrowDown')
  await page.keyboard.press('ArrowRight')
  assert(await button('Preview Moonrise').evaluate((el) => el === document.activeElement))
  await page.keyboard.press('Enter')
  await button('Add to message').waitFor()
  await page.keyboard.press('Escape')
  await search.waitFor()
  await page.keyboard.press('Escape')
  await dialog.waitFor({ state: 'detached' })
  await page.getByText('Replying to Mina', { exact: true }).waitFor()
  await button('GIF').click()
  await button('Play Jules celebrates').click()
  await button('Pause', dialog).click()
  await shot('gif-preview')
  await button('Add to message').click()
  await button('Remove').click()
  await button('GIF').click()
  await button('Preview Jules celebrates').click({ position: { x: 12, y: 12 } })
  await button('Add to message').click()
  await page.locator('.gif-draft video').waitFor()
  await shot('gif-draft')
  assert.equal(await field.inputValue(), 'First try!')
  assert.equal(await page.evaluate(() => window.compactCall.messagesSent.length), 0)
  await button('Send').click()
  const sent = page.locator('.gif-message')
  await button('Play', sent).click()
  await page.waitForFunction(() => document.querySelector('.gif-message video')?.paused === false)
  await button('Pause', sent).click()
  await button('Play', sent).click()
  const input = await page.evaluate(() => window.compactCall.messagesSent[0])
  assert.equal(input.gifId, '100')
  assert.equal(input.replyTo, '01')
  assert.equal(input.content, 'First try!')
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await (await openDock(page)).click()
  await button('Display').click()
  await toggle('Autoplay GIFs').check()
  await page.getByText(/Reduced motion is on/).scrollIntoViewIfNeeded()
  await shot('display')
  await page.keyboard.press('Escape')
  if (width <= 900) await button('Open text channel general').click()
  await button('Play', sent).waitFor()
  await page.emulateMedia({ reducedMotion: 'no-preference' })
  await page.waitForFunction(() => document.querySelector('.gif-message video')?.paused === false)
  await shot('gif-sent')
  assert.deepEqual(errors, [])
}
