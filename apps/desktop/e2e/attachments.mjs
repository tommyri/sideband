import { foldChannels, openChannels } from './channels.mjs'
import { openDock } from './dock.mjs'
import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'

// The bridge returns small, real browser-decodable media. No external URLs,
// embedded binary fixtures or desktop file handlers are needed.
function withAttachments(compact) {
  const file = (id, filename, mime, size) => ({
    id,
    filename,
    mime,
    size: Math.round(size * 1024 * 1024),
  })
  const pictures = ['Night Shift.png', 'After the rain.jpg', 'Blue hour.jpg'].map((name, i) => ({
    ...file('pic' + i, name, i ? 'image/jpeg' : 'image/png', 5 - i),
    width: 912,
    height: 600,
  }))
  const notes = file('notes', 'Session notes.pdf', 'application/pdf', 1.8)
  const movie = file('movie', 'Rehearsal.webm', 'video/webm', 7.2)
  function frame(i) {
    const canvas = document.createElement('canvas')
    canvas.width = i === 3 ? 512 : 912
    canvas.height = i === 3 ? 288 : 600
    const ctx = canvas.getContext('2d')
    ctx.scale(canvas.width, canvas.height)
    ctx.fillStyle = ['#614a68', '#faaf82', '#6784aa', '#8278a8'][i]
    ctx.fillRect(0, 0, 1, 1)
    ctx.fillStyle = ['#ffdd9c', '#fff1bd', '#dff0f1', '#f7d8b5'][i]
    ctx.beginPath()
    ctx.ellipse(i === 1 ? 0.26 : 0.66, 0.35, 0.12, 0.18, 0, 0, Math.PI * 2)
    ctx.fill()
    ctx.fillStyle = ['#302e56', '#422944', '#182944', '#202441'][i]
    ctx.beginPath()
    for (const [x, y] of [
      [0, 0.7],
      [0.22, 0.44],
      [0.51, 0.65],
      [0.84, 0.4],
      [1, 0.56],
      [1, 1],
      [0, 1],
    ])
      ctx.lineTo(x, y)
    ctx.fill()
    return canvas
  }
  async function videoData() {
    const canvas = frame(3)
    const stream = canvas.captureStream()
    const recorder = new MediaRecorder(stream, { mimeType: 'video/webm;codecs=vp8' })
    const chunk = new Promise((resolve) => {
      recorder.ondataavailable = (e) => resolve(e.data)
    })
    recorder.start()
    for (let i = 0; i < 10; i++) {
      await new Promise(requestAnimationFrame)
      canvas.getContext('2d').fillRect(i / 10, 0.98, 0.1, 0.02)
    }
    recorder.stop()
    for (const track of stream.getTracks()) track.stop()
    return new Uint8Array(await (await chunk).arrayBuffer()).toBase64()
  }
  const scenario = new URL(location.href).searchParams.get('files')
  const previews = new Promise((resolve) => {
    window.releasePreviews = resolve
  })
  const bridge = window.__TAURI_INTERNALS__
  const invoke = bridge.invoke
  const pending = new Map()
  let period = { value: 7, unit: 'days' }
  window.setPeriod = (next) => {
    period = next
    window.emitRoomEvent('uploadPeriodChanged')
  }
  let showNotes = !compact || scenario !== 'uploads'
  window.showNotes = () => {
    showNotes = true
    window.emitRoomEvent('resynced')
  }
  const retired = new Map()
  window.retireFile = (id, removal) => {
    retired.set(id, removal)
    window.emitRoomEvent('resynced')
  }
  window.pendingDownloads = pending
  window.previews = []
  window.saves = []
  window.actions = []
  bridge.invoke = async (command, args) => {
    if (command === 'upload_period') return { period }
    if (command === 'cancel_attachment') {
      pending.get(args.transfer)?.({ code: 'attachment_cancelled', message: 'Cancelled.' })
      return
    }
    if (command === 'saved_attachment') {
      window.actions.push(args)
      return
    }
    if (command === 'attachment_transfer') {
      const { attachment, filename, autoPreview, save, transfer, progress } = args.request
      if (args.request.channel) return 'staged-' + transfer
      if (!save) {
        window.previews.push([attachment, autoPreview ?? null])
        if (attachment === 'movie') return videoData()
        if (attachment === 'bad') return btoa('invalid video')
        if (scenario === 'gallery') await previews
        const image = attachment === 'original' ? 0 : pictures.findIndex((p) => p.id === attachment)
        return frame(image).toDataURL(pictures[image].mime).split(',')[1]
      }
      window.saves.push(attachment)
      if (attachment !== 'notes') bridge.runCallback(progress.id, { index: 0, end: true })
      if (attachment === 'expired')
        throw { code: 'attachment_unavailable', message: 'This file has expired or was removed.' }
      if (attachment === 'notes') {
        bridge.runCallback(progress.id, { index: 0, message: Math.ceil(notes.size * 0.58) })
        try {
          await new Promise((resolve, reject) => {
            window.finishDownload = resolve
            pending.set(transfer, reject)
          })
        } finally {
          pending.delete(transfer)
          bridge.runCallback(progress.id, { index: 1, end: true })
        }
      }
      return { id: 'receipt-' + attachment, filename, canOpen: attachment !== 'archive' }
    }
    const value = await invoke(command, args)
    if (command !== 'chat_snapshot') return value
    const { channelId } = args
    const row = (attachments, content, i = 0) => ({
      ...value.messages[i],
      channelId,
      id: '0' + (i + 1),
      content,
      attachments: attachments.map((item) => ({ ...item, removal: retired.get(item.id) })),
      attachmentCount: attachments.length,
      authorId: i ? 'owen' : 'mina',
      authorName: i ? 'Owen' : 'Mina',
      createdAt: Date.now(),
      previews: [],
      deleted: false,
      replyTo: null,
      editedAt: null,
    })
    let messages
    if (channelId === 'voice') {
      messages = [row([movie], 'Here’s the take from last night.')]
    } else if (channelId === 'dm') {
      messages = [
        row([{ ...pictures[0], id: 'original', size: 8_180_000 }], 'I found the original cover.'),
      ]
    } else if (scenario === 'failures') {
      messages = [
        row(
          [
            file('bad', 'Broken.webm', 'video/webm', 1),
            file('archive', 'recordings.zip', 'application/zip', 8.4),
            { ...notes, id: 'expired' },
          ],
          'Old recordings',
        ),
      ]
    } else {
      messages = [
        row(
          compact && showNotes ? [...pictures, notes] : pictures,
          'Which one should we use for the show cover?',
        ),
      ]
      if (!compact) messages.push(row([notes], 'The first one! Here are the notes for tonight.', 1))
    }
    return { ...value, messages, lastRead: messages.at(-1).id }
  }
}

export async function setupAttachments(page) {
  const compact = page.viewportSize().width <= 900
  const members = ['Mina', 'Owen'].map((displayName) => ({
    id: displayName.toLowerCase(),
    username: displayName.toLowerCase(),
    displayName,
    presence: 'online',
    roleName: 'Member',
    activity: null,
  }))
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    startInVoice: compact,
    members,
    occupants: members.map(({ id }) => ({ userId: id, channelId: 'voice' })),
    permissions: {
      directMessages: [
        {
          id: 'dm',
          name: '',
          kind: 4,
          memberIds: ['jules', 'mina'],
          lastActivity: 1,
          unread: false,
          mentions: 0,
          unreadCount: null,
        },
      ],
    },
  })
  await page.addInitScript(withAttachments, compact)
}

export async function checkAttachments(page, url, openGeneral) {
  const errors = []
  page.on('pageerror', (e) => errors.push(e.message))
  await setupAttachments(page)
  const compact = page.viewportSize().width <= 900
  const button = (name, root = page) => root.getByRole('button', { name, exact: true })
  const channels = async () => {
    await openChannels(page)
  }
  const shot = async (state) => {
    if (!process.env.UPLOAD_SHOT) return
    await page.mouse.move(0, 0)
    await page.screenshot({
      path: `${process.env.UPLOAD_SHOT}/chat-${state}-${page.viewportSize().width}.png`,
    })
  }
  const staged = page.getByRole('list', { name: 'Attachments to send' })
  const stage = async (bytes = 128) => {
    const [picker] = await Promise.all([page.waitForEvent('filechooser'), button('Attach').click()])
    await picker.setFiles({
      name: 'Breakdown.pdf',
      mimeType: 'application/pdf',
      buffer: Buffer.alloc(bytes),
    })
    await staged.getByText('Files expire 7 days after upload.').waitFor()
    await button('Remove', staged).waitFor()
    assert.ok(await button('Send').isEnabled())
  }
  const clearUpload = async () => {
    await button('Remove', staged).click()
    await staged.waitFor({ state: 'detached' })
    assert.ok(await button('Send').isDisabled())
  }
  await page.goto(url + '/?files=gallery')
  await openGeneral(page)
  await foldChannels(page)
  const gallery = page.locator('.chat-gallery')
  await page.waitForFunction(() => window.previews.length >= 3)
  assert.deepEqual(await page.evaluate(() => window.previews.sort()), [
    ['pic0', 'image'],
    ['pic1', 'image'],
    ['pic2', 'image'],
  ])
  await page.evaluate(() => document.fonts.ready)
  const before = await gallery.boundingBox()
  assert.deepEqual([before.width, before.height], [552, compact ? 174 : 266])
  await page.evaluate(() => window.releasePreviews())
  const first = button('Enlarge Night Shift.png')
  await gallery.locator('img').nth(2).waitFor()
  await gallery
    .locator('img')
    .evaluateAll((images) => Promise.all(images.map((image) => image.decode())))
  assert.deepEqual(await gallery.boundingBox(), before)
  await first.press('Enter')
  const viewer = page.locator('.chat-lightbox')
  await viewer.getByText('1 of 3').waitFor()
  await page.keyboard.press('+')
  await viewer.getByText('150%').waitFor()
  await page.keyboard.press('-')
  await viewer.getByText('Fit').waitFor()
  await button('Zoom in', viewer).click()
  await viewer.getByText('150%').waitFor()
  await page.keyboard.press('ArrowLeft')
  await viewer.getByText('Blue hour.jpg').waitFor()
  await viewer.getByText('Fit').waitFor()
  await button('Next', viewer).click()
  await viewer.getByText('1 of 3').waitFor()
  await button('Save', viewer).click()
  await page.waitForFunction(() => window.saves.includes('pic0'))
  await page.keyboard.press('Escape')
  await viewer.waitFor({ state: 'hidden' })
  assert.ok(await first.evaluate((el) => el === document.activeElement))
  const card = page.getByRole('group', { name: 'Session notes.pdf' })
  const checkRetired = async (reason) => {
    await page.evaluate((value) => window.retireFile('notes', value), reason)
    const status = reason === 'expired' ? 'Expired' : 'Removed by an admin'
    await card.getByText(status, { exact: true }).waitFor()
    await page.waitForFunction(() => window.pendingDownloads.size === 0)
    assert.equal(await card.getByRole('button').count(), 0)
    assert.equal(await card.getByRole('progressbar').count(), 0)
    await card.scrollIntoViewIfNeeded()
    if (compact) {
      await card.hover()
      await page.mouse.wheel(0, 100)
      await button('Jump to latest').waitFor({ state: 'hidden' })
    }
    const box = await card.boundingBox()
    assert.deepEqual([box.width, box.height], [552, 76])
    assert.ok(box.y + box.height < (await page.locator('.chat-composer').boundingBox()).y)
    await shot(reason)
  }
  await button('Download', card).click()
  await card.getByText('58%').waitFor()
  assert.equal(await card.getByRole('progressbar').evaluate((el) => el.value), 58)
  await button('Cancel', card).click()
  await card.getByText('Download cancelled.').waitFor()
  await button('Download', card).click()
  await card.getByText('58%').waitFor()
  await page.evaluate(() => window.finishDownload())
  await button('Open', card).waitFor()
  assert.deepEqual(await page.evaluate(() => window.actions), [])
  await button('Open', card).click()
  await button('Show in folder', card).click()
  assert.deepEqual(await page.evaluate(() => window.actions), [
    { id: 'receipt-notes', action: 'open' },
    { id: 'receipt-notes', action: 'reveal' },
  ])
  await checkRetired('removed')
  await first.click()
  await viewer.getByText('1 of 3').waitFor()
  await page.evaluate(() => window.retireFile('pic1', 'expired'))
  await viewer.getByText('1 of 2').waitFor()
  await viewer.getByText('Night Shift.png', { exact: true }).waitFor()
  await page.evaluate(() => window.retireFile('pic0', 'removed'))
  await viewer.waitFor({ state: 'detached' })
  await button('Enlarge Blue hour.jpg').waitFor()
  assert.equal(await page.evaluate(() => window.previews.length), 3)
  await channels()
  await button(compact ? 'Show Green Room' : 'Open Green Room chat').click()
  await foldChannels(page)
  await page.waitForFunction(() => document.querySelector('video')?.poster)
  const video = page.locator('video')
  assert.equal(await video.evaluate((el) => el.paused && el.controls), true)
  const width = (await video.boundingBox()).width
  if (compact) assert.ok(width > 382 && width <= 512)
  else assert.equal(width, 512)
  assert.deepEqual(await page.evaluate(() => window.previews.at(-1)), ['movie', 'video'])
  await button('Play Rehearsal.webm').click()
  await page.waitForFunction(() => document.querySelector('video')?.currentTime > 0)
  await video.evaluate((el) => el.requestFullscreen())
  assert.ok(await video.evaluate((el) => document.fullscreenElement === el))
  await page.evaluate(() => document.exitFullscreen())
  await stage()
  await clearUpload()
  await channels()
  await button('Direct messages').click()
  await button('Open direct message Mina').click()
  await page.getByText(/Above the 5 MiB automatic preview limit/).waitFor()
  const size = await gallery.boundingBox()
  // The compact viewport caps the reserved height to leave room for voice.
  if (compact)
    assert.ok(size.y + size.height < (await page.locator('.chat-composer').boundingBox()).y)
  else assert.ok(Math.abs(size.width / size.height - 912 / 600) < 0.01)
  await button('Load image').click()
  await first.locator('img').evaluate((image) => image.decode())
  assert.equal(
    await first.locator('img').evaluate((image) => getComputedStyle(image).objectFit),
    'contain',
  )
  assert.deepEqual(await gallery.boundingBox(), size)
  assert.deepEqual(await page.evaluate(() => window.previews.at(-1)), ['original', null])
  await stage()
  await clearUpload()

  await page.goto(url + '/?files=uploads')
  await openGeneral(page)
  await foldChannels(page)
  await gallery.locator('img').nth(2).waitFor()
  await stage(Math.round(2.4 * 1024 * 1024))
  await staged.getByText('Breakdown.pdf · 2.4 MiB').waitFor()
  const strip = await staged.boundingBox()
  assert.equal(strip.width, (await page.locator('.chat-composer').boundingBox()).width)
  assert.equal(strip.height, 60)
  await shot('ready')
  await page.evaluate(() => window.setPeriod({ value: 1, unit: 'years' }))
  await staged.getByText('Files expire 1 year after upload.').waitFor()
  await page.evaluate(() => window.setPeriod(null))
  await staged.getByText(/Files expire/).waitFor({ state: 'hidden' })
  await clearUpload()
  await shot('cleared')
  if (compact) await page.evaluate(() => window.showNotes())
  await button('Download', card).click()
  await card.getByText('58%').waitFor()
  await checkRetired('expired')

  await page.goto(url + '/?files=failures')
  await openGeneral(page)
  await foldChannels(page)
  await page.getByText('This video can’t play on this device.').waitFor()
  await button('Download', card).click()
  await card.getByText('This file has expired or was removed.').waitFor()
  const archive = page.getByRole('group', { name: 'recordings.zip' })
  await button('Download', archive).click()
  await button('Show in folder', archive).waitFor()
  assert.equal(await button('Open', archive).count(), 0)
  await button('Show in folder', archive).click()
  assert.deepEqual(await page.evaluate(() => window.actions), [
    { id: 'receipt-archive', action: 'reveal' },
  ])
  await (await openDock(page)).click()
  await button('Display').click()
  const auto = page.getByRole('switch', { name: 'Automatically load media' })
  assert.ok(await auto.isChecked())
  await auto.uncheck()
  await button('Close settings').click()
  await page.goto(url)
  await openGeneral(page)
  await foldChannels(page)
  const manual = gallery.getByRole('button', { name: /Load image/ })
  await manual.first().waitFor()
  assert.deepEqual(await page.evaluate(() => window.previews), [])
  await manual.first().click()
  await first.waitFor()
  assert.deepEqual(await page.evaluate(() => window.previews), [['pic0', null]])
  assert.deepEqual(errors, [])
}
