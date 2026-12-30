import { foldChannels, openChannels } from './channels.mjs'
import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'

export async function setupViewer(page, member, count = 2, extra = 0) {
  const guests = ['Mina', 'Owen', 'Sam', 'Ren'].slice(0, count)
  const users = guests.map((name) => name.toLowerCase())
  const audience = Array.from({ length: extra }, (_, i) => member('guest-' + i, 'Guest ' + i))
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    members: [
      member('jules', 'Jules'),
      ...guests.map((name, i) => member(users[i], name)),
      ...audience,
    ],
    occupants: [...users, ...audience.map((m) => m.id)].map((userId) => ({
      userId,
      channelId: 'voice',
    })),
  })
  await page.addInitScript((users) => {
    const invoke = window.__TAURI_INTERNALS__.invoke
    window.video = {
      canShare: true,
      share: null,
      watching: [],
      tracks: users.map((user, i) => ({ user, track: 7 + i, channel: 'voice' })),
    }
    window.placement = {}
    window.positions = []
    window.actions = []
    window.__TAURI_INTERNALS__.invoke = async (command, args) => {
      const { watching } = window.video
      if (command === 'screen_snapshot') return structuredClone(window.video)
      if (command === 'share_privacy' && args.id === window.video.share?.id && args.paused) {
        window.video.share = { ...window.video.share, state: 'paused', id: 'paused' }
        return structuredClone(window.video.share)
      }
      if (command === 'stop_screen_share') {
        window.video.share = null
        return
      }
      if (command === 'open_stream_viewer') {
        if (window.failStart) {
          window.failStart = false
          throw new Error('Test decoder unavailable')
        }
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
          tileLimited: false,
          receivingLow: false,
          received: { height: 1440, fps: 30 },
          track: trackId,
          label: 'viewer-' + trackId,
          popped: false,
          state: window.delayPicture ? 'connecting' : 'playing',
          pictureReady: !window.delayPicture,
        }
        watching.push(item)
        return structuredClone(item)
      }
      if (command === 'viewer_sound') {
        const item = watching.find((v) => v.label === args.label)
        if (item.sound.muted !== args.mix.muted) item.manualMute = true
        item.sound = { ...item.sound, ...args.mix }
        return structuredClone(item.sound)
      }
      if (command === 'playback_quality') {
        const item = watching.find((v) => v.label === args.label)
        item.quality = args.quality
        item.receivingLow =
          args.quality === 'dataSaver' || (item.tileLimited && args.quality === 'auto')
        item.received = item.receivingLow ? item.low : item.full
        return
      }
      if (command === 'position_viewer') {
        window.positions.push(args)
        window.placement[args.label] = args
        const item = watching.find((v) => v.label === args.label)
        if (users.length >= 3 && item && args.bounds) {
          item.tileLimited = args.tile
          item.receivingLow = item.quality === 'dataSaver' || (args.tile && item.quality === 'auto')
          item.received = item.receivingLow ? item.low : item.full
        }
        return
      }
      if (command === 'viewer_action') {
        if (args.action === 'select') {
          for (const player of watching) {
            if (player.sound && !player.popped && !player.manualMute)
              player.sound.muted = player.label !== args.label
          }
          return ''
        }
        window.actions.push(args.action)
        if (args.action === 'stop')
          window.video.watching = watching.filter((v) => v.label !== args.label)
        if (args.action === 'popOut') watching.find((v) => v.label === args.label).popped = true
        if (args.action === 'return') watching.find((v) => v.label === args.label).popped = false
        return ''
      }
      return invoke(command, args)
    }
  }, users)
}

// Real desktop native children sit above the webview. Check the IPC bounds,
// including transient changes, instead of relying on placeholder screenshots.
async function openMix(page, button, labels = ['viewer-7']) {
  await page.evaluate(() => {
    window.positions = []
    window.mixSample = null
  })
  const trace = page.context().tracing
  await trace.start({ snapshots: true })
  try {
    await button.press('Enter')
    await page.waitForFunction((labels) => {
      const strip = document.querySelector('.share-volume')
      const panel = strip?.getBoundingClientRect()
      const problems = []
      if (!panel) problems.push('volume panel missing')
      if (strip && strip.scrollWidth > strip.clientWidth) problems.push('horizontal overflow')
      if (panel?.bottom > innerHeight) problems.push('panel below viewport')
      const pictures = labels.map((label) => {
        const { bounds, pause } = window.placement?.[label] ?? window.layout ?? {}
        const rect = document
          .querySelector('[data-picture="' + label + '"]')
          ?.getBoundingClientRect()
        const bottom = bounds && bounds.bottom * innerHeight
        if (!Number.isFinite(bottom) || pause) problems.push(label + ' hidden or paused')
        if (!rect || rect.height <= 0) problems.push(label + ' missing or collapsed')
        if (bounds && panel && bottom > panel.top) problems.push(label + ' overlaps panel')
        if (bounds && rect && Math.abs(bottom - rect.bottom) >= 1)
          problems.push(label + ' bounds differ')
        return { label, bounds, pause, bottom, rect: rect?.toJSON() }
      })
      window.mixSample = {
        problems,
        viewport: [innerWidth, innerHeight, devicePixelRatio],
        focus: document.activeElement?.getAttribute('aria-label'),
        panel: panel?.toJSON(),
        widths: strip && [strip.clientWidth, strip.scrollWidth],
        pictures,
      }
      return problems.length === 0
    }, labels)
  } catch (error) {
    const sample = await page.evaluate(() => window.mixSample)
    const path = '../../reports/viewer-' + page.viewportSize().width + '-' + Date.now() + '.zip'
    await trace.stop({ path })
    throw new Error('Volume placement ' + JSON.stringify(sample) + ' · trace ' + path, {
      cause: error,
    })
  }
  await trace.stop()
  assert.equal(
    await page.evaluate(
      (labels) => window.positions.some((p) => labels.includes(p.label) && (!p.bounds || p.pause)),
      labels,
    ),
    false,
  )
}

async function checkFirstPicture(page, button) {
  await page.evaluate(() => {
    window.delayPicture = true
    window.failStart = true
  })
  await button('Watch Mina’s screen').click()
  await page.getByText('Couldn’t open Mina’s stream.', { exact: true }).waitFor()
  await page.locator('.viewer-notice').getByRole('button', { name: 'Try again' }).click()
  const waiting = page.locator('.viewer-picture [role=status]')
  await page.getByText('Connecting to Mina’s stream…').waitFor()
  assert.equal(await waiting.count(), 1)
  await page.waitForFunction(() => window.placement['viewer-7']?.bounds === null)
  await page.evaluate(() => {
    window.video.watching[0].pictureReady = true
  })
  await page.waitForFunction(() => window.placement['viewer-7'].bounds)
  assert.ok((await waiting.innerText()).includes('Connecting to Mina’s stream…'))
  await page.evaluate(() => {
    window.video.watching[0].state = 'playing'
  })
  await waiting.waitFor({ state: 'detached' })
  await page.evaluate(() => {
    Object.assign(window.video.watching[0], { state: 'reconnecting', pictureReady: false })
  })
  await page.getByText('Reconnecting to Mina’s stream…').waitFor()
  await page.evaluate(() => {
    window.video.watching[0].state = 'private'
  })
  await page.getByText('Sharing paused').waitFor()
  assert.equal(await page.getByText('Reconnecting to Mina’s stream…').count(), 0)
  await page.evaluate(() => {
    window.delayPicture = false
    Object.assign(window.video.watching[0], { state: 'playing', pictureReady: true })
  })
  await waiting.waitFor({ state: 'detached' })
}

export async function checkViewer(page, url, member) {
  const errors = []
  page.on('pageerror', (e) => errors.push(e.message))
  await setupViewer(page, member)
  await page.goto(url)
  const button = (name) => page.getByRole('button', { name, exact: true })
  const channels = async () => {
    await openChannels(page)
  }
  const stage = page.locator('.viewer-grid')
  await button('Members').waitFor()
  await channels()
  await checkFirstPicture(page, button)
  await stage.waitFor()
  await page.waitForFunction(() => window.placement['viewer-7']?.bounds)
  // A small window closes chat when the picture opens. A large one keeps it.
  const closeChat = button('Close room chat')
  assert.equal(await closeChat.isVisible(), page.viewportSize().width > 900)
  if (await closeChat.isVisible()) await closeChat.click()
  const beforeMessage = await page.evaluate(() => window.placement['viewer-7'].bounds)
  await page.evaluate(() => window.previewRoomMessage('Soundcheck tonight'))
  await page.getByText('Soundcheck tonight').waitFor()
  await page.evaluate(
    () => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))),
  )
  assert.deepEqual(await page.evaluate(() => window.placement['viewer-7'].bounds), beforeMessage)
  const people = page.getByRole('group', { name: 'People in voice' })
  await people.waitFor()
  await button('Hide people').click()
  await people.waitFor({ state: 'detached' })
  await button('Room chat').click()
  const chat = page.locator('.workspace-panel[data-panel=chat]')
  await chat.waitFor()
  await chat.evaluate((node) => Promise.all(node.getAnimations().map((a) => a.finished)))
  const beforeCinema = await chat.boundingBox()
  await button('Cinema').click()
  const cinema = page.getByRole('dialog', { name: 'Cinema', exact: true })
  await cinema.waitFor()
  // Cinema restores focus on the next frame. If it lands between focusing
  // Volume and pressing Enter, the key closes Cinema instead of opening the mix.
  await cinema.locator('[data-tool=cinema]:focus').waitFor()
  await page.waitForFunction(() => window.placement['viewer-7'].bounds?.right > 0.9)
  assert.ok((await cinema.boundingBox()).width === page.viewportSize().width)
  await openMix(page, button('Volume for Mina’s share'))
  await page.keyboard.press('Escape')
  assert.ok(await cinema.isVisible())
  assert.deepEqual(await page.evaluate(() => window.actions), [])
  await page.keyboard.press('Escape')
  await cinema.waitFor({ state: 'detached' })
  await page.waitForFunction(() => document.activeElement?.dataset.tool === 'cinema')
  assert.deepEqual(await chat.boundingBox(), beforeCinema)
  assert.equal(await people.count(), 0)
  await button('Close room chat').click()
  await button('Show people').click()
  await people.waitFor()
  const volume = button('Volume for Mina’s share')
  const panel = page.getByRole('dialog', { name: 'Mina’s share' })
  const slider = panel.getByRole('slider')
  await openMix(page, volume)
  assert.equal(await slider.inputValue(), '50')
  assert.ok(await slider.evaluate((el) => document.activeElement === el))
  await slider.press('Home')
  await page.waitForFunction(() => window.video.watching[0].sound.volume === 0)
  await slider.press('End')
  await page.waitForFunction(() => window.video.watching[0].sound.volume === 100)
  await slider.fill('50')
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
  await foldChannels(page)
  const quality = button('Playback quality')
  await quality.click()
  await page.waitForFunction(
    () => !window.placement['viewer-7'].bounds && !window.placement['viewer-7'].pause,
  )
  await page.getByRole('menuitemradio', { name: /Data saver/ }).click()
  // Below 670 px, the player leaves the line out.
  const received = page.getByText('360p · 15 FPS', { exact: true })
  await received.waitFor({ state: page.viewportSize().width > 900 ? 'visible' : 'attached' })
  await quality.click()
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('Enter')
  await page.waitForFunction(() => window.video.watching[0].quality === 'preferFull')
  await page.evaluate(() => {
    const main = window.video.watching[0]
    main.receivingLow = true
    main.received = main.low
  })
  await stage.locator('.quality-slow').waitFor()
  await page.evaluate(() => {
    const main = window.video.watching[0]
    main.receivingLow = false
    main.received = main.full
  })
  await stage.locator('.quality-slow').waitFor({ state: 'detached' })
  await quality.click()
  await page.keyboard.press('Escape')
  await page.waitForFunction(() => window.placement['viewer-7']?.bounds)
  await button('Members').click()
  const members = page.locator('.workspace-panel[data-panel=members]')
  await members.waitFor()
  await page.waitForFunction(() => {
    const bounds = window.placement['viewer-7'].bounds
    return (
      bounds &&
      bounds.right * innerWidth <=
        document.querySelector('.workspace-panel').getBoundingClientRect().left
    )
  })
  await members.getByRole('button', { name: 'Watch Owen’s screen' }).click()
  if (await members.isVisible()) await button('Close members').click()
  await openMix(page, button('Volume for Owen’s share'), ['viewer-7', 'viewer-8'])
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
  await button('Cinema').click()
  await cinema.waitFor()
  await button('Fullscreen Mina’s screen').click()
  await page.getByRole('dialog', { name: 'Fullscreen share' }).waitFor()
  await openMix(page, volume)
  assert.equal(await slider.inputValue(), '25')
  assert.ok(await panel.getByRole('switch').isChecked())
  await page.keyboard.press('Escape')
  assert.ok(await button('Exit fullscreen').isVisible())
  await page.keyboard.press('Escape')
  await cinema.waitFor()
  assert.deepEqual(await page.evaluate(() => window.actions), ['fullscreen', 'exitFullscreen'])
  await page.waitForFunction(() => document.activeElement?.dataset.tool === 'fullscreen')
  await button('Exit cinema').click()
  await people.waitFor()
  // Focus returns a frame later. Before that, it could take the next key press.
  await page.waitForFunction(() => document.activeElement?.dataset.tool === 'cinema')
  await button('Grid').waitFor()
  assert.equal(await page.evaluate(() => window.video.watching.length), 2)
  await channels()
  await button('Open text channel general').click()
  const mini = page.locator('.viewer-float .viewer-tile')
  await mini.waitFor()
  const box = await mini.boundingBox()
  const composer = await page.locator('.chat-composer').boundingBox()
  assert.ok(box.y + box.height <= composer.y)
  await page.waitForFunction(() => window.placement['viewer-8']?.pause)
  await openMix(page, volume)
  const bounds = await panel.boundingBox()
  const expanded = await mini.boundingBox()
  assert.ok(expanded.height > box.height)
  assert.ok(expanded.y < box.y)
  assert.ok(Math.abs(expanded.y + expanded.height - box.y - box.height) < 1)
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
  await openMix(page, button('Volume for Owen’s share'), ['viewer-8'])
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
  await page.evaluate(() => {
    window.delayPicture = true
  })
  await button('Watch Owen’s screen').click()
  await page.getByText('Connecting to Owen’s stream…').waitFor()
  await stage.waitFor()
  await page.evaluate(() => {
    window.video.watching = window.video.watching.filter((v) => v.track !== 8)
    window.video.tracks = window.video.tracks.filter((v) => v.track !== 8)
  })
  await page.getByText('Owen stopped sharing.', { exact: true }).waitFor()
  await page.locator('.viewer-notice').getByRole('button', { name: 'Close' }).click()
  await stage.waitFor({ state: 'detached' })
  assert.deepEqual(errors, [])
}
export async function checkPopup(page, url) {
  await page.addInitScript(() => {
    window.actions = []
    window.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: 'viewer-7' } },
      invoke: async (command, args) => {
        if (command === 'position_viewer') {
          window.layout = args
          window.positions?.push(args)
        }
        if (command === 'popup_playback') {
          window.mix ??= { volume: 25, muted: false, deafened: false, lowerDuringSpeech: true }
          return {
            state: window.paused ? 'private' : (window.state ?? 'playing'),
            pictureReady: !window.paused && !window.state,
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
  await page.goto(url + '/viewer.html')
  await page.waitForFunction(() => window.layout?.bounds)
  const layout = await page.evaluate(() => window.layout)
  assert.equal(layout.label, 'viewer-7')
  assert.equal(layout.bounds.top, 46 / 600)
  assert.equal(await page.locator('.chat').count(), 0)
  await page.evaluate(() => {
    window.state = 'reconnecting'
  })
  await page.getByText('Reconnecting to Mina’s stream…').waitFor()
  // The main window's styles do not load here, so shared pieces bring their own.
  const css = (selector, property) =>
    page.locator(selector).evaluate((el, name) => getComputedStyle(el)[name], property)
  assert.equal(await css('.viewer-waiting .participant-avatar', 'borderRadius'), '50%')
  assert.equal(await css('.viewer-waiting .participant-avatar', 'width'), '64px')
  const button = (name) => page.getByRole('button', { name, exact: true })
  await page.evaluate(() => {
    window.paused = true
  })
  await page.getByText('Sharing paused').waitFor()
  await page.waitForFunction(() => !window.layout.bounds && !window.layout.pause)
  await page.evaluate(() => {
    window.paused = false
    window.state = 'connecting'
  })
  await page.getByText('Connecting to Mina’s stream…').waitFor()
  await page.evaluate(() => {
    window.state = null
  })
  await page.waitForFunction(() => window.layout.bounds)
  await button('Fullscreen').click()
  await button('Exit fullscreen').waitFor()
  await openMix(page, button('Volume for Mina’s share'))
  assert.equal(await css('.share-volume .settings-switch', 'width'), '46px')
  assert.equal(await page.getByRole('slider').inputValue(), '25')
  await page.getByRole('slider').fill('100')
  await page.waitForFunction(() => window.mix.volume === 100)
  await page.keyboard.press('Escape')
  assert.ok(await button('Exit fullscreen').isVisible())
  await page.keyboard.press('Escape')
  await button('Fullscreen').waitFor()
  await page.setViewportSize({ width: 350, height: 200 })
  await openMix(page, button('Volume for Mina’s share'))
  assert.ok((await page.locator('.viewer-picture').boundingBox()).height >= 48)
  await page.getByRole('button', { name: 'Close volume controls' }).click()
  assert.ok(await button('Volume for Mina’s share').evaluate((el) => document.activeElement === el))
  await button('Return to room').click()
  assert.deepEqual(await page.evaluate(() => window.actions), [
    'title',
    'fullscreen',
    'exitFullscreen',
    'return',
  ])
}

export async function checkGroup(page, url, member) {
  await setupViewer(page, member, 3)
  await page.goto(url)
  const button = (name) => page.getByRole('button', { name, exact: true })
  const tile = (track) => page.locator('[data-viewer="viewer-' + track + '"]')
  const pic = (track) => tile(track).locator('[data-picture]')
  const desktop = page.viewportSize().width > 960
  const stage = page.locator('.viewer-grid')
  const listen = async (tracks) =>
    page.waitForFunction((expected) => {
      const audible = window.video.watching
        .filter((v) => !v.sound.muted && !window.placement[v.label]?.pause)
        .map((v) => v.track)
      return String(expected) === String(audible)
    }, tracks)
  await button('Members').waitFor()
  for (const name of ['Mina', 'Owen', 'Sam']) {
    if (name === 'Mina') {
      await openChannels(page)
      await button('Watch ' + name + '’s screen').click()
    } else
      await page
        .getByRole('group', { name: 'People in voice' })
        .getByRole('button', { name: 'Watch ' + name })
        .click()
    await button('Volume for ' + name + '’s share').waitFor()
  }
  await page.waitForFunction(
    () => Object.values(window.placement).filter((p) => p.tile && p.bounds).length === 3,
  )
  await listen([7])
  // Starting a local publication never replaces the current viewing session.
  await page.evaluate(() => {
    window.video.share = {
      id: 'local',
      server: 'night',
      channel: 'voice',
      source: 'Studio',
      sound: 'off',
      state: 'sharing',
      viewers: 0,
      preset: '1080p30',
      quality: { available: ['1080p30'], recommended: '1080p30' },
    }
  })
  await button('Pause').waitFor()
  assert.equal(await button('Preview').count(), 0)
  await button('Cinema').click()
  const expanded = page.getByRole('dialog', { name: 'Cinema', exact: true })
  await expanded.waitFor()
  assert.equal(await expanded.locator('[data-picture]').count(), 3)
  await expanded.getByRole('button', { name: 'Pause sharing' }).click()
  await page.waitForFunction(() => window.video.share.state === 'paused')
  await expanded.getByRole('button', { name: 'Stop sharing' }).click()
  await page.waitForFunction(() => !window.video.share)
  await page.keyboard.press('Escape')
  await expanded.waitFor({ state: 'detached' })
  assert.equal(await stage.locator('[data-picture]').count(), 3)
  await listen([7])
  const quality = tile(7).getByRole('button', { name: 'Playback quality' })
  await quality.click()
  await page.getByText('Receiving 360p · 15 FPS for this tile size').waitFor()
  assert.equal(await stage.locator('.quality-slow').count(), 0)
  await page.getByRole('menuitemradio', { name: /Data saver/ }).click()
  await pic(7).dblclick()
  await button('Grid').waitFor()
  await page.waitForFunction(
    () => !window.placement['viewer-7'].tile && window.placement['viewer-7'].bounds,
  )
  assert.equal(await page.evaluate(() => window.video.watching[0].quality), 'dataSaver')
  if (desktop) {
    await page.waitForFunction(
      () => window.placement['viewer-9'].tile && window.placement['viewer-9'].bounds,
    )
    await pic(9).click()
  } else {
    await page.waitForFunction(
      () => window.placement['viewer-9'].pause && window.placement['viewer-8'].pause,
    )
    await button('Sam').press('Enter')
  }
  await listen([9])
  await page.waitForFunction(
    () => !window.placement['viewer-9'].tile && window.placement['viewer-9'].bounds,
  )
  await button('Grid').press('Space')
  await button('Focus Sam’s screen').waitFor()
  assert.ok(await button('Focus Sam’s screen').evaluate((b) => b === document.activeElement))
  await listen([9])

  // Returning from another chat restores the grid, even after switching in the mini player.
  await openChannels(page)
  await button('Open text channel general').click()
  await button('Choose share, watching Sam').click()
  await page.getByRole('menuitemradio', { name: 'Mina’s screen' }).click()
  await listen([7])
  await button('Return to room').click()
  await button('Focus Sam’s screen').waitFor()
  await page.waitForFunction(
    () => Object.values(window.placement).filter((p) => p.bounds && p.tile).length === 3,
  )
  await listen([7])
  if (desktop) {
    // The Windows GPU child forwards activations to the same controls.
    await page.evaluate(() => window.pictureClick('viewer-7', true))
    await button('Grid').waitFor()
    await page.evaluate(() => window.pictureClick('viewer-9', false))
    await listen([9])
  } else {
    await button('Focus Sam’s screen').press('Enter')
    await listen([9])
    await button('Grid').click()
  }
  await openMix(page, button('Volume for Owen’s share'), ['viewer-7', 'viewer-8', 'viewer-9'])
  await button('Unmute').click()
  await page.getByRole('slider').fill('25')
  await button('Mute').and(page.getByRole('dialog').getByRole('button')).click()
  await button('Unmute').click()
  await page.waitForFunction(
    () => window.video.watching[1].sound.volume === 25 && !window.video.watching[1].sound.muted,
  )
  if (desktop) assert.ok(await page.evaluate(() => !!window.placement['viewer-9'].bounds))
  await page.keyboard.press('Escape')
  await listen([8, 9])
  if (desktop) {
    await button('Hide thumbnails').click()
    await listen([9])
    await button('Show thumbnails').click()
    await listen([8, 9])
    await button('Focus Mina’s screen').press('Enter')
    await listen([7, 8])
  } else {
    await button('Focus Mina’s screen').press('Enter')
    await listen([7])
  }
  // The privacy slate clears a focused picture without selecting a new listener.
  await page.evaluate(() => {
    window.video.watching[0].state = 'private'
  })
  await tile(7).getByText('Sharing paused').waitFor()
  await page.waitForFunction(() => !window.placement['viewer-7'].bounds)
  assert.ok(await page.evaluate(() => window.video.watching[2].sound.muted))
  await page.evaluate(() => {
    window.video.watching[0].state = 'playing'
  })
  await page.waitForFunction(() => !!window.placement['viewer-7'].bounds)
  await button('Fullscreen Mina’s screen').click()
  await listen([7])
  await page.keyboard.press('Escape')
  await stage.waitFor()
  await page.waitForFunction(() => !!window.placement['viewer-7'].bounds)
  await page.evaluate(() => {
    window.video.watching = window.video.watching.filter((v) => v.track !== 7)
    window.video.tracks = window.video.tracks.filter((v) => v.track !== 7)
  })
  await page.getByText('Mina stopped sharing.').waitFor()
  assert.equal(await page.evaluate(() => window.placement['viewer-7'].bounds), null)
  await button('Focus Sam’s screen').waitFor()
  await listen([8])
  assert.equal(await page.evaluate(() => window.video.watching[0].sound.volume), 25)
}

export async function checkStrip(page, url, member) {
  await setupViewer(page, member, 4, 15)
  await page.goto(url)
  const button = (name) => page.getByRole('button', { name, exact: true })
  for (const name of ['Mina', 'Owen', 'Sam', 'Ren']) {
    await button('Watch ' + name + '’s screen').click()
    await button('Volume for ' + name + '’s share').waitFor()
  }
  const people = page.getByRole('group', { name: 'People in voice' })
  assert.ok(await people.evaluate((el) => el.scrollWidth > el.clientWidth))
  await people.getByRole('button').last().focus()
  await page.waitForFunction(() => document.querySelector('.viewer-people').scrollLeft > 0)
  await button('Focus Mina’s screen').click()
  await button('Close room chat').click()
  const visiblePair = (first, last, hidden) =>
    page.waitForFunction(
      ([first, last, hidden]) => {
        const p = (n) => window.placement['viewer-' + n]
        return p(7)?.bounds && !p(7).tile && p(first)?.bounds && p(last)?.bounds && p(hidden)?.pause
      },
      [first, last, hidden],
    )
  await visiblePair(8, 9, 10)
  await page.evaluate(() => window.pictureScroll('viewer-8', 1))
  await visiblePair(9, 10, 8)
  await button('Focus Owen’s screen').focus()
  await visiblePair(8, 9, 10)
  await button('Focus Owen’s screen').press('Enter')
  await page.waitForFunction(
    () => !window.placement['viewer-8'].tile && window.placement['viewer-8'].bounds,
  )
  await button('Focus Ren’s screen').press('Enter')
  await page.setViewportSize({ width: 760, height: 600 })
  await button('Ren').waitFor()
  await page.setViewportSize({ width: 608, height: 480 })
  await page.waitForFunction(() => {
    const names = document.querySelector('.viewer-tabs')
    const selected = names.querySelector('[aria-pressed=true]')
    const bounds = names.getBoundingClientRect()
    const tab = selected.getBoundingClientRect()
    return tab.left >= bounds.left && tab.right <= bounds.right
  })
  await page.waitForFunction(() =>
    [7, 8, 9].every((track) => window.placement['viewer-' + track]?.pause),
  )
}
