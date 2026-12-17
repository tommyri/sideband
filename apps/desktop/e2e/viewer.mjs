import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'

export async function setupViewer(page, member) {
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    members: [member('jules', 'Jules'), member('mina', 'Mina'), member('owen', 'Owen')],
    occupants: ['mina', 'owen'].map((userId) => ({ userId, channelId: 'voice' })),
  })
  await page.addInitScript(() => {
    const invoke = window.__TAURI_INTERNALS__.invoke
    window.video = {
      canShare: true,
      share: null,
      watching: [],
      tracks: [
        { user: 'mina', track: 7, channel: 'voice' },
        { user: 'owen', track: 8, channel: 'voice' },
      ],
    }
    window.placement = {}
    window.actions = []
    window.__TAURI_INTERNALS__.invoke = async (command, args) => {
      const { watching } = window.video
      if (command === 'screen_snapshot') return structuredClone(window.video)
      if (command === 'open_stream_viewer') {
        const { trackId } = args
        const existing = watching.find((v) => v.track === trackId)
        if (existing) return existing
        const item = {
          sound: {
            volume: 50,
            muted: watching.length > 0,
            lowerDuringSpeech: false,
            deafened: false,
          },
          quality: 'auto',
          full: { height: 1440, fps: 30 },
          low: { height: 360, fps: 15 },
          received: { height: 1440, fps: 30 },
          track: trackId,
          label: 'viewer-' + trackId,
          popped: false,
          state: 'playing',
        }
        watching.push(item)
        return structuredClone(item)
      }
      if (command === 'viewer_sound') {
        const item = watching.find((v) => v.label === args.label)
        item.sound = { ...item.sound, ...args.mix }
        return structuredClone(item.sound)
      }
      if (command === 'playback_quality') {
        const item = watching.find((v) => v.label === args.label)
        item.quality = args.quality
        item.received = args.quality === 'dataSaver' ? item.low : item.full
        return
      }
      if (command === 'position_viewer') {
        window.placement[args.label] = args
        return
      }
      if (command === 'viewer_action') {
        window.actions.push(args.action)
        if (args.action === 'stop')
          window.video.watching = watching.filter((v) => v.label !== args.label)
        if (args.action === 'popOut') watching.find((v) => v.label === args.label).popped = true
        if (args.action === 'return') watching.find((v) => v.label === args.label).popped = false
        return ''
      }
      return invoke(command, args)
    }
  })
}

export async function checkViewer(page, url, member) {
  const errors = []
  page.on('pageerror', (e) => errors.push(e.message))
  await setupViewer(page, member)
  await page.goto(url)
  const button = (name) => page.getByRole('button', { name, exact: true })
  const channels = async () => {
    if (await button('Channels').isVisible()) await button('Channels').click()
  }
  const stage = page.locator('.viewer-grid')
  await button('Members').waitFor()
  await channels()
  await button('Watch Mina’s screen').click()
  await stage.waitFor()
  await page.waitForFunction(() => window.placement['viewer-7']?.bounds)
  const volume = button('Volume for Mina’s share')
  const panel = page.getByRole('dialog', { name: 'Mina’s share' })
  const slider = panel.getByRole('slider')
  await volume.press('Enter')
  await page.waitForFunction(
    () => !window.placement['viewer-7'].bounds && !window.placement['viewer-7'].pause,
  )
  assert.equal(await slider.inputValue(), '50')
  assert.ok(await slider.evaluate((el) => document.activeElement === el))
  await slider.press('ArrowLeft')
  await page.waitForFunction(() => window.video.watching[0].sound.volume === 49)
  await panel.getByRole('button', { name: 'Mute' }).click()
  await slider.fill('25')
  await panel.getByRole('switch').check()
  await page.waitForFunction(() => {
    const s = window.video.watching[0].sound
    return s.muted && s.volume === 25 && s.lowerDuringSpeech
  })
  await panel.getByRole('button', { name: 'Unmute' }).click()
  await page.keyboard.press('Escape')
  assert.ok(await volume.evaluate((el) => document.activeElement === el))
  await page.evaluate(() => {
    window.video.watching[0].sound.deafened = true
  })
  await page.getByTitle('Deafened · All shares are silent').waitFor()
  await volume.click()
  await panel.getByText('Deafened · All shares are silent').waitFor()
  assert.equal(await slider.inputValue(), '25')
  await page.keyboard.press('Escape')
  await page.evaluate(() => {
    window.video.watching[0].sound.deafened = false
  })
  await page.getByTitle('Deafened · All shares are silent').waitFor({ state: 'detached' })
  const quality = button('Playback quality')
  await quality.click()
  await page.waitForFunction(
    () => !window.placement['viewer-7'].bounds && !window.placement['viewer-7'].pause,
  )
  await page.getByRole('menuitemradio', { name: /Data saver/ }).click()
  await page.getByText('360p · 15 FPS', { exact: true }).waitFor()
  await quality.click()
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('Enter')
  await page.waitForFunction(() => window.video.watching[0].quality === 'preferFull')
  await page.evaluate(() => {
    const main = window.video.watching[0]
    main.received = main.low
  })
  await stage.locator('.quality-slow').waitFor()
  await page.evaluate(() => {
    const main = window.video.watching[0]
    main.received = main.full
  })
  await stage.locator('.quality-slow').waitFor({ state: 'detached' })
  await quality.click()
  await page.keyboard.press('Escape')
  await page.waitForFunction(() => window.placement['viewer-7']?.bounds)
  await button('Members').click()
  await page.waitForFunction(() => !window.placement['viewer-7'].bounds)
  await page
    .getByRole('dialog', { name: 'Members', exact: true })
    .getByRole('button', { name: 'Watch Owen’s screen' })
    .click()
  await button('Volume for Owen’s share').click()
  await button('Unmute').click()
  await page.keyboard.press('Escape')
  await page.waitForFunction(() => !window.video.watching[1].sound.muted)
  await page.evaluate(() => {
    window.video.watching[0].state = 'private'
    window.video.tracks[0].paused = true
  })
  await page.getByText('Sharing paused').waitFor()
  await page.waitForFunction(
    () =>
      !window.placement['viewer-7'].bounds &&
      !window.placement['viewer-7'].pause &&
      window.placement['viewer-8'].bounds,
  )
  assert.equal(await volume.count(), 0)
  assert.ok(await button('Volume for Owen’s share').isVisible())
  await page.evaluate(() => {
    window.video.watching[0].state = 'playing'
    window.video.tracks[0].paused = false
  })
  await volume.waitFor()
  await button('Focus Mina’s screen').click()
  await button('Fullscreen Mina’s screen').click()
  await page.getByRole('dialog', { name: 'Fullscreen share' }).waitFor()
  await volume.click()
  assert.equal(await slider.inputValue(), '25')
  assert.ok(await panel.getByRole('switch').isChecked())
  await page.keyboard.press('Escape')
  assert.ok(await button('Exit fullscreen').isVisible())
  await page.keyboard.press('Escape')
  await stage.waitFor()
  assert.deepEqual(await page.evaluate(() => window.actions), ['fullscreen', 'exitFullscreen'])
  await page.waitForFunction(() => document.activeElement?.dataset.tool === 'fullscreen')
  await channels()
  await button('Open text channel general').click()
  const mini = page.locator('.viewer-float .viewer-tile')
  await mini.waitFor()
  const box = await mini.boundingBox()
  const composer = await page.locator('.chat-composer').boundingBox()
  assert.ok(box.y + box.height <= composer.y)
  await page.waitForFunction(() => window.placement['viewer-8']?.pause)
  await volume.click()
  const bounds = await panel.boundingBox()
  assert.ok(bounds.y + bounds.height <= composer.y)
  assert.equal(await slider.inputValue(), '25')
  await page.keyboard.press('Escape')
  await button('Choose share, watching Mina').click()
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('Enter')
  await page.waitForFunction(
    () => window.placement['viewer-7'].pause && window.placement['viewer-8'].bounds,
  )
  const grip = button('Move mini player')
  const beforeMove = await page.evaluate(() => window.placement['viewer-8'].bounds)
  await grip.press('ArrowLeft')
  await grip.press('ArrowUp')
  const moved = await mini.boundingBox()
  assert.ok(moved.x < box.x && moved.y < box.y)
  await page.waitForFunction((start) => {
    const now = window.placement['viewer-8'].bounds
    return now && now.left < start.left && now.top < start.top
  }, beforeMove)
  const handle = await grip.boundingBox()
  await page.mouse.move(handle.x + 6, handle.y + 10)
  await page.mouse.down()
  await page.mouse.move(box.x + 20, box.y + 18, { steps: 5 })
  await page.mouse.up()
  await page.waitForFunction(
    () => !document.querySelector('.viewer-float').hasAttribute('data-left'),
  )
  assert.ok(await button('Choose share, watching Owen').isVisible())
  await button('Return to room').click()
  await stage.waitFor()
  await button('Grid').click()
  await button('Pop out Mina’s screen').click()
  await page.locator('[data-viewer="viewer-7"]').waitFor({ state: 'hidden' })
  await channels()
  await button('Open text channel general').click()
  await page.evaluate(() => {
    window.video.watching.find((v) => v.track === 8).sound = null
  })
  await button('Volume for Owen’s share').waitFor({ state: 'detached' })
  await button('Stop watching Owen’s screen').click()
  await mini.waitFor({ state: 'detached' })
  await page.getByRole('heading', { name: 'general', exact: true }).waitFor()
  assert.deepEqual(
    await page.evaluate(() => window.video.watching.map((v) => [v.track, v.popped])),
    [[7, true]],
  )
  await channels()
  await button('Watch Owen’s screen').click()
  await stage.waitFor()
  await page.evaluate(() => {
    window.video.watching = window.video.watching.filter((v) => v.track !== 8)
    window.video.tracks = window.video.tracks.filter((v) => v.track !== 8)
  })
  await page.getByText('Owen stopped sharing.', { exact: true }).waitFor()
  await stage.waitFor({ state: 'detached' })
  assert.deepEqual(errors, [])
}
export async function checkPopup(page, url) {
  await page.addInitScript(() => {
    window.actions = []
    window.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: 'viewer-7' } },
      invoke: async (command, args) => {
        if (command === 'position_viewer') window.layout = args
        if (command === 'popup_playback') {
          window.mix ??= { volume: 25, muted: false, deafened: false, lowerDuringSpeech: true }
          return {
            paused: !!window.paused,
            sound: window.paused ? null : structuredClone(window.mix),
          }
        }
        if (command === 'viewer_sound') {
          window.mix ??= { volume: 25, muted: false, deafened: false, lowerDuringSpeech: true }
          window.mix = { ...window.mix, ...args.mix }
          return structuredClone(window.mix)
        }
        if (command === 'viewer_action') {
          window.actions.push(args.action)
          return 'Mina’s screen'
        }
      },
    }
  })
  await page.goto(url + '/#viewer')
  await page.waitForFunction(() => window.layout?.bounds)
  const layout = await page.evaluate(() => window.layout)
  assert.equal(layout.label, 'viewer-7')
  assert.equal(layout.bounds.top, 46 / 600)
  assert.equal(await page.locator('.chat').count(), 0)
  const button = (name) => page.getByRole('button', { name, exact: true })
  await page.evaluate(() => {
    window.paused = true
  })
  await page.getByText('Sharing paused').waitFor()
  await page.waitForFunction(() => !window.layout.bounds && !window.layout.pause)
  await page.evaluate(() => {
    window.paused = false
  })
  await button('Fullscreen').click()
  await button('Exit fullscreen').waitFor()
  await button('Volume for Mina’s share').click()
  assert.equal(await page.getByRole('slider').inputValue(), '25')
  await page.getByRole('slider').fill('100')
  await page.waitForFunction(() => window.mix.volume === 100)
  await page.keyboard.press('Escape')
  assert.ok(await button('Exit fullscreen').isVisible())
  await page.keyboard.press('Escape')
  await button('Fullscreen').waitFor()
  await button('Return to room').click()
  assert.deepEqual(await page.evaluate(() => window.actions), [
    'title',
    'fullscreen',
    'exitFullscreen',
    'return',
  ])
}
