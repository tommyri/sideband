import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'

// Holds every upload until the test ends it, in place of a slow server.
function holdUploads() {
  const bridge = window.__TAURI_INTERNALS__
  const { invoke } = bridge
  const held = new Map()
  window.uploads = []
  window.cancelledUploads = []
  window.endUpload = (filename, error) => {
    const { transfer, resolve, reject } = held.get(filename)
    held.delete(filename)
    if (error) reject({ code: 'attachment', message: error })
    else resolve('staged-' + transfer)
  }
  bridge.invoke = (command, args) => {
    if (command === 'cancel_attachment') {
      for (const [filename, { transfer, reject }] of held) {
        if (transfer !== args.transfer) continue
        held.delete(filename)
        window.cancelledUploads.push(filename)
        reject({ code: 'attachment_cancelled', message: 'Transfer cancelled.' })
      }
      return Promise.resolve()
    }
    if (command !== 'attachment_transfer' || !args.request.channel) return invoke(command, args)
    const { transfer, channel, filename } = args.request
    window.uploads.push({ transfer, channel, filename })
    return new Promise((resolve, reject) => held.set(filename, { transfer, resolve, reject }))
  }
}

/** #312: an upload belongs to its channel, not to the message box on screen. */
export async function checkSlowUpload(page, url, openGeneral) {
  const errors = []
  page.on('pageerror', (e) => errors.push(e.message))
  const compact = page.viewportSize().width <= 900
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    startInVoice: false,
    extraRooms: [{ id: 'music', kind: 2, name: 'music' }],
  })
  await page.addInitScript(holdUploads)
  await page.goto(url)
  await openGeneral(page)

  const button = (name, root = page) => root.getByRole('button', { name, exact: true })
  const staged = page.getByRole('list', { name: 'Attachments to send' })
  const row = (name) => staged.getByRole('listitem').filter({ hasText: name })
  const attach = async (...names) => {
    const [picker] = await Promise.all([page.waitForEvent('filechooser'), button('Attach').click()])
    await picker.setFiles(
      names.map((name) => ({ name, mimeType: 'text/plain', buffer: Buffer.from(name) })),
    )
  }
  const started = (count) => page.waitForFunction((n) => window.uploads.length === n, count)
  const open = async (channel) => {
    if (compact) await button('Channels').click()
    await button('Open text channel ' + channel).click()
    await page.getByRole('heading', { name: channel, exact: true }).waitFor()
    await button('Attach').waitFor()
  }

  await attach('Set list.txt', 'Stage plan.txt')
  await started(1)
  await row('Set list.txt').getByRole('progressbar').waitFor()
  await open('music')
  assert.equal(await staged.count(), 0)
  await page.evaluate(() => window.endUpload('Set list.txt'))
  // The next file starts while nobody looks at its channel.
  await started(2)
  await open('general')
  await button('Remove', row('Set list.txt')).waitFor()
  await row('Stage plan.txt').getByText('Uploading…').waitFor()
  assert.deepEqual(
    await staged
      .locator('strong')
      .allTextContents()
      .then((all) => all.map((t) => t.split(' ·')[0].trim())),
    ['Set list.txt', 'Stage plan.txt'],
  )
  assert.ok(await button('Send').isDisabled())

  await open('music')
  await page.evaluate(() => window.endUpload('Stage plan.txt', 'The file transfer failed.'))
  await open('general')
  await row('Stage plan.txt').getByText('The file transfer failed.').waitFor()
  await button('Retry upload').click()
  await started(3)
  await page.evaluate(() => window.endUpload('Stage plan.txt'))
  await button('Remove', row('Stage plan.txt')).waitFor()
  assert.ok(await button('Send').isEnabled())
  await open('music')
  assert.ok(await button('Send').isDisabled())

  // Losing the channel ends its upload, without anything shown elsewhere.
  await attach('Demo.txt')
  await started(4)
  await open('general')
  await page.evaluate(() => window.setRoomAccess('music', false))
  await page.waitForFunction(() => window.cancelledUploads.length === 1)
  assert.deepEqual(await page.evaluate(() => window.cancelledUploads), ['Demo.txt'])
  assert.deepEqual(await page.evaluate(() => window.uploads.map((upload) => upload.channel)), [
    'general',
    'general',
    'general',
    'music',
  ])

  await button('Send').click()
  await staged.waitFor({ state: 'detached' })
  const [sent, uploads] = await page.evaluate(() => [
    window.compactCall.messagesSent,
    window.uploads,
  ])
  assert.equal(sent.length, 1)
  assert.equal(sent[0].channelId, 'general')
  assert.deepEqual(sent[0].attachmentIds, [
    'staged-' + uploads[0].transfer,
    'staged-' + uploads[2].transfer,
  ])
  assert.deepEqual(errors, [])
}
