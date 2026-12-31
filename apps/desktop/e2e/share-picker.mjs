import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'

export async function openPicker(page, images = []) {
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    members: [
      {
        id: 'jules',
        username: 'jules',
        displayName: 'Jules',
        presence: 'online',
        roleName: 'Member',
        otherRoles: [],
      },
    ],
  })
  await page.addInitScript((images) => {
    const invoke = window.__TAURI_INTERNALS__.invoke
    window.startedShares = []
    window.placements = {}
    let share = null
    window.setShareMetrics = (viewers, fps, bitrate) => {
      Object.assign(share, { viewers, fps, bitrate })
    }
    window.minimizeSource = () => {
      if (share.state === 'sharing') {
        share.id += '+'
        share.resumeSound = share.sound === 'on'
        share.state = 'paused'
        share.pauseOrigin = 'minimized'
        share.sound = 'off'
      }
      share.reason = 'minimized'
    }
    window.restoreSource = () => {
      share.reason = null
      if (share.pauseOrigin === 'minimized') {
        share.pauseOrigin = null
        share.state = 'sharing'
        share.sound = share.resumeSound ? 'on' : 'off'
        share.preset = share.resumePreset ?? share.preset
        share.resumePreset = null
        share.id += '+'
      }
    }
    const quality = {
      available: ['720p30', '1080p30', '1080p60', '1440p30', '1440p60'],
      recommended: '1080p60',
      uploadBps: 12000000,
    }
    window.__TAURI_INTERNALS__.invoke = async (command, args) => {
      if (command === 'position_viewer') {
        window.placements[args.label] = args
        return
      }
      if (command === 'screen_sources') {
        if (share && args.previousShare === share.id) share.pauseOrigin = 'user'
        return [
          ['Screen 1 · Built-in display', '3024 × 1964'],
          ['Screen 2 · Studio Display', '5120 × 2880'],
          ['Studio', 'Night Shift · Mix 03'],
          ['Notes', 'Episode outline'],
          ['Gallery', 'Midnight ridge'],
        ].map(([label, detail], i) => ({
          quality: window.disableSharing
            ? { available: [], recommended: null, uploadBps: null }
            : quality,
          reselected: args.retry === String(i),
          sound: true,
          keepSound: i === 2 && share?.resumeSound,
          id: String(i),
          label,
          detail,
          kind: i < 2 ? 'display' : 'window',
          icon: images[i + 3] ?? null,
        }))
      }
      if (command === 'screen_preview') {
        return (
          images[Number(args.source)] ??
          'data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///ywAAAAAAQABAAACAUwAOw=='
        )
      }
      if (command === 'start_screen_share') {
        window.startedShares.push(args)
        if (args.preset === '1440p30' || args.source === '0') {
          share = {
            server: args.serverId,
            channel: args.channelId,
            id:
              window.startedShares.length === 1 ? 'first' : 'fresh-' + window.startedShares.length,
            sound: args.sound ? 'on' : 'off',
            display: args.source === '0',
            source: args.source === '0' ? 'Screen 1' : 'Studio',
            state: 'sharing',
            viewers: 2,
            renditions: 'low rendition ready',
            error: null,
            preset: args.preset,
            cursor: args.cursor,
            quality,
            fps: 30,
            bitrate: 7800000,
            limit: null,
          }
        }
        return
      }
      if (command === 'screen_snapshot' && share)
        return structuredClone({ canShare: true, share, watching: [], tracks: [] })
      if (command === 'change_share_quality') {
        if (share?.id === args.id && share.reason === 'minimized') {
          share.resumePreset = args.preset
          return
        }
        if (!share || args.id !== share.id || share.state !== 'sharing')
          throw new Error('Stale quality change')
        if (args.preset === '1440p60') throw new Error('Test encoder failure')
        share.preset = args.preset
        share.fps = 59
        share.bitrate = 3200000
        share.limit = 'upload'
        return
      }
      if (command === 'share_privacy') {
        if (!share || args.id !== share.id) throw new Error('Stale action')
        if (args.paused) {
          share.pauseOrigin = 'user'
          share.resumeSound = share.sound === 'on'
          share.state = 'paused'
          share.sound = 'off'
        } else {
          if (args.replacement?.source === '1') {
            share.reason = window.lostOriginal ? 'closed' : 'failed'
            throw new Error('Display capture failed')
          }
          if (['closed', 'minimized'].includes(share.reason) && !args.replacement)
            throw new Error('Display disconnected')
          share.reason = null
          share.pauseOrigin = null
          share.sound = (args.replacement?.sound ?? share.resumeSound) ? 'on' : 'off'
          share.state = 'sharing'
          if (args.replacement) {
            share.display = args.replacement.source === '0'
            share.source = share.display ? 'Screen 1' : 'Studio'
            share.preset = args.replacement.preset
            share.limit = null
          } else if (share.resumePreset) share.preset = share.resumePreset
          share.resumePreset = null
        }
        share.id += '+'
        return structuredClone(share)
      }
      if (command === 'stop_share_sound') {
        if (args.id !== share.id) throw new Error('Unexpected publication')
        share.sound = 'off'
        return
      }
      if (command === 'stop_screen_share') {
        share = null
        return
      }
      return invoke(command, args)
    }
  }, images)
}

export async function checkPicker(page, url) {
  await openPicker(page)
  await page.goto(url)
  const open = page
    .locator('.voice-dock')
    .getByRole('button', { name: 'Share screen', exact: true })
  await open.click()
  const picker = page.getByRole('dialog', { name: 'Choose what to share' })
  const share = picker.getByRole('button', { name: 'Share', exact: true })
  await picker.getByRole('radio', { name: /Built-in display/ }).waitFor()
  assert.equal(await share.isDisabled(), true)
  const sound = picker.getByRole('switch', { name: 'Share sound' })
  assert.ok(await sound.isChecked())
  await picker.getByText(/Includes notifications/).waitFor()
  await sound.press('Space')
  await picker.getByRole('tab', { name: 'Screens' }).press('ArrowRight')
  const windows = picker.getByRole('tab', { name: 'Windows', selected: true })
  await windows.waitFor()
  await windows.press('Tab')
  await page.keyboard.press('Tab')
  assert.equal(
    await picker
      .getByRole('radio', { name: /Studio/ })
      .evaluate((el) => el === document.activeElement),
    true,
  )
  await page.keyboard.press('ArrowRight')
  assert.equal(
    await picker.getByRole('radio', { name: /Notes.*Episode outline/ }).isChecked(),
    true,
  )
  await picker.getByRole('button', { name: 'Refresh' }).click()
  await picker.getByRole('radio', { name: /Notes/ }).waitFor()
  assert.equal(await share.isDisabled(), true)
  await picker.getByRole('checkbox', { name: 'Show cursor' }).uncheck()
  const gallery = picker.getByRole('radio', { name: /Gallery/ })
  await gallery.press('Space')
  assert.equal(await sound.isChecked(), false)
  await picker.getByText(/Only video will be shared/).waitFor()
  await picker.getByLabel('Quality', { exact: true }).click()
  await picker.getByRole('menuitemradio', { name: /720p/ }).click()
  const bounds = await picker.boundingBox()
  const viewport = page.viewportSize()
  assert.ok(bounds.y >= 0 && bounds.y + bounds.height <= viewport.height)
  assert.ok(bounds.x >= 0 && bounds.x + bounds.width <= viewport.width)
  assert.equal(
    await picker.evaluate(
      (el) => el.scrollWidth > el.clientWidth || el.scrollHeight > el.clientHeight,
    ),
    false,
  )
  await gallery.press('Enter')
  await picker.waitFor({ state: 'hidden' })
  assert.deepEqual(
    await page.evaluate(() =>
      window.startedShares.map(({ source, preset, cursor, sound }) => [
        source,
        preset,
        cursor,
        sound,
      ]),
    ),
    [['4', '720p30', false, false]],
  )
  await open.click()
  await picker.getByRole('radio', { name: /Built-in display/ }).waitFor()
  assert.equal(await share.isDisabled(), true)
  assert.ok(await sound.isChecked())
  assert.equal(await picker.getByLabel('Quality', { exact: true }).textContent(), '720p · 30 FPS')
  assert.equal(await picker.getByRole('checkbox', { name: 'Show cursor' }).isChecked(), false)
  await page.keyboard.press('Escape')
  await picker.waitFor({ state: 'hidden' })
}

export async function checkLiveQuality(page, url) {
  await openPicker(page)
  await page.goto(url)
  const button = (name) => page.getByRole('button', { name, exact: true })
  await button('Return to Green Room').click()
  await page
    .getByRole('region', { name: 'Voice controls' })
    .getByRole('button', { name: 'Share screen' })
    .click()
  await page.getByRole('tab', { name: 'Windows' }).click()
  await page.getByRole('radio', { name: /Studio/ }).click()
  await page.getByText(/Other Studio windows may be heard/).waitFor()
  const quality = button('Quality')
  assert.match(await quality.innerText(), /1080p · 60/)
  await quality.press('Enter')
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('Enter')
  assert.match(await quality.innerText(), /1440p · 30/)
  await button('Share').click()
  await button('Stop sharing').waitFor()
  await button('People in voice').click()
  await button('Preview').waitFor()
  assert.deepEqual(await page.evaluate(() => window.placements), {})
  await button('Preview').click()
  await page.getByText('Only you · Studio').waitFor()
  await page.waitForFunction(() => window.placements['preview-first']?.bounds)
  await button('Close preview').press('Escape')
  await page.waitForFunction(() =>
    document.activeElement?.classList.contains('local-preview-trigger'),
  )
  await page.waitForFunction(() => window.placements['preview-first']?.pause)
  await button('Preview').click()
  await page.waitForFunction(() => window.placements['preview-first']?.bounds)
  assert.equal(await page.evaluate(() => window.startedShares.length), 1)
  const details = button('Share details for Studio')
  assert.equal(await page.getByText('30 FPS · 7.8 Mb/s').count(), 0)
  await details.press('Enter')
  await page.getByText('30 FPS · 7.8 Mb/s').waitFor()
  await page.getByText('2 watching').waitFor()
  const panel = page.getByRole('dialog', { name: 'Share details' })
  const row = panel.locator('.share-actions')
  const changeSource = panel.getByRole('button', { name: 'Change source' })
  await changeSource.focus()
  await page.evaluate(() => window.setShareMetrics(0, 30, 7800000))
  await panel.getByText('Idle', { exact: true }).waitFor()
  await panel.getByText('LIVE · 0 watching').waitFor()
  assert.equal(await panel.getByText(/Mb\/s/).count(), 0)
  await page.evaluate(() => window.setShareMetrics(1, 0, 0))
  await panel.getByText('Measuring…', { exact: true }).waitFor()
  await page.evaluate(() => window.setShareMetrics(2, 30, 7800000))
  await panel.getByText('30 FPS · 7.8 Mb/s').waitFor()
  assert.ok(await changeSource.evaluate((el) => el === document.activeElement))
  const liveActions = await row.getByRole('button').evaluateAll((buttons) =>
    buttons.map((b) => ({
      ...b.getBoundingClientRect().toJSON(),
      color: getComputedStyle(b).color,
    })),
  )
  assert.equal(await quality.innerText(), 'Quality')
  assert.equal(liveActions.length, 3)
  for (const [i, r] of liveActions.entries()) {
    assert.ok(
      r.x >= 0 && r.right <= page.viewportSize().width && r.bottom <= page.viewportSize().height,
      JSON.stringify(r),
    )
    assert.equal(r.color, liveActions[0].color)
    assert.equal(r.height, 36)
    assert.equal(r.y, liveActions[0].y)
    assert.ok(Math.abs(r.width - liveActions[0].width) < 1)
    if (i) assert.ok(r.left - liveActions[i - 1].right >= 8)
  }
  await quality.click()
  await page.getByRole('menuitemradio', { name: /1440p · 60/ }).click()
  await panel.getByText(/Couldn’t switch to 60 FPS. You’re still sharing at 30 FPS/).waitFor()
  const saved = () =>
    page.evaluate(
      () =>
        JSON.parse(localStorage.getItem('sideband.share.' + window.startedShares[0].serverId))
          .preset,
    )
  assert.equal(await saved(), '1440p30')
  assert.ok(await quality.evaluate((el) => document.activeElement === el))
  await page.keyboard.press('Escape')
  await button('Dismiss quality notice').click()
  await button('Dismiss quality notice').waitFor({ state: 'detached' })
  await button('Pause').press('Enter')
  await button('Resume').waitFor()
  await page.waitForFunction(() => window.placements['preview-first']?.pause)
  assert.equal(await button('Preview').count(), 0)
  assert.ok(await button('Resume').evaluate((el) => document.activeElement === el))
  await button('Share details for Studio, paused').click()
  await panelPaused(page).getByText('Studio is paused').waitFor()
  await panelPaused(page).getByRole('button', { name: 'Choose another source' }).click()
  await page.getByRole('radio', { name: /Studio/ }).click()
  assert.ok(await page.getByRole('switch', { name: 'Share sound' }).isChecked())
  await page.getByRole('radio', { name: /Notes/ }).click()
  assert.ok(!(await page.getByRole('switch', { name: 'Share sound' }).isChecked()))
  await page.getByRole('tab', { name: 'Screens' }).click()
  await page.getByRole('radio', { name: /Screen 1/ }).click()
  assert.ok(!(await page.getByRole('switch', { name: 'Share sound' }).isChecked()))
  await page.keyboard.press('Escape')
  await button('Resume').click()
  await button('Preview').waitFor()
  assert.equal(await button('Close preview').count(), 0)
  await button('Stop sound').click()
  await button('Sound off').waitFor()
  await details.click()
  await panel.getByText('Sound off', { exact: true }).waitFor()
  await quality.click()
  await page.getByRole('menuitemradio', { name: /1080p · 60/ }).click()
  await page.getByText('Upload limited').waitFor()
  assert.equal(await saved(), '1080p60')
  assert.equal(await page.evaluate(() => window.startedShares.length), 1)
  await page.keyboard.press('Escape')
  assert.ok(await details.evaluate((el) => document.activeElement === el))
  assert.ok(await button('Sound off').isDisabled())
  await page.evaluate(() => window.minimizeSource())
  await page.getByText(/Sharing resumes when you restore it/).waitFor()
  await button('Share details for Studio, paused').click()
  const recovery = panelPaused(page)
  await recovery.getByText('Studio is minimized').waitFor()
  await recovery.getByText(/Sharing resumes when you restore this window/).waitFor()
  await quality.click()
  await page.getByRole('menuitemradio', { name: /720p · 30/ }).click()
  await recovery.getByText('720p · 30 FPS').waitFor()
  assert.ok(await button('Resume').isDisabled())
  assert.equal(await saved(), '1080p60')
  await page.keyboard.press('Escape')
  await page.evaluate(() => window.restoreSource())
  await details.click()
  await panel.getByText('720p', { exact: true }).waitFor()
  assert.equal(await saved(), '720p30')
  assert.equal(await page.evaluate(() => window.startedShares.length), 1)
  await page.keyboard.press('Escape')
  await button('Pause').click()
  await button('Resume').waitFor()
  await page.evaluate(() => window.minimizeSource())
  await page.getByText(/Restore it, then select Resume/).waitFor()
  await page.evaluate(() => window.restoreSource())
  await button('Resume').click()
  await details.waitFor()
  await page.evaluate(() => window.minimizeSource())
  await page.getByText(/Sharing resumes when you restore it/).waitFor()
  await button('Change source').click()
  await page.getByRole('dialog', { name: 'Change source' }).getByRole('radio').first().waitFor()
  await page.keyboard.press('Escape')
  await page.getByText(/Restore it, then select Resume/).waitFor()
  await page.evaluate(() => window.restoreSource())
  await button('Resume').click()
  await details.waitFor()
  const stop = await button('Stop sharing').boundingBox()
  const pause = await button('Pause').boundingBox()
  assert.ok(Math.abs(stop.y - pause.y) < 3, 'Pause and Stop stay together in the voice dock')
  const dock = await page.getByRole('region', { name: 'Voice controls' }).boundingBox()
  assert.ok(
    stop.x >= dock.x &&
      stop.y >= dock.y &&
      stop.x + stop.width <= dock.x + dock.width &&
      stop.y + stop.height <= dock.y + dock.height,
  )
  assert.ok(
    stop.y + stop.height <= page.viewportSize().height &&
      stop.x + stop.width <= page.viewportSize().width,
  )
  for (const [from, tab, to] of [
    ['Studio', 'Screens', 'Screen 1'],
    ['Screen 1', 'Windows', 'Studio'],
  ]) {
    await button('Share details for ' + from).click()
    await button('Change source').click()
    const picker = page.getByRole('dialog', { name: 'Change source' })
    await picker.getByRole('tab', { name: tab }).click()
    await picker.getByRole('radio', { name: new RegExp(to) }).click()
    assert.ok(!(await picker.getByRole('switch', { name: 'Share sound' }).isChecked()))
    await picker.getByRole('button', { name: 'Resume' }).click()
    await button('Share details for ' + to).waitFor()
    await button('Pause').waitFor()
    if (to === 'Screen 1') await checkRecovery(page, false)
  }
  assert.equal(await page.evaluate(() => window.startedShares.length), 1)
  await button('Stop sharing').click()
  const fresh = page.locator('.voice-dock').getByRole('button', { name: 'Share screen' })
  await fresh.waitFor()
  await startDisplay(page, fresh)
  await checkRecovery(page, true)
  await fresh.waitFor()
  await startDisplay(page, fresh)
  assert.equal(await page.evaluate(() => window.startedShares.length), 3)
  await button('Stop sharing').click()
  await fresh.waitFor()
}

function panelPaused(page) {
  return page.getByRole('dialog', { name: 'Sharing paused' })
}

async function startDisplay(page, fresh) {
  await fresh.click()
  const picker = page.getByRole('dialog', { name: 'Choose what to share' })
  const button = picker.getByRole('button', { name: 'Share', exact: true })
  const display = picker.getByRole('radio', { name: /Screen 1/ })
  await display.waitFor()
  assert.ok(await button.isDisabled())
  await display.click()
  await button.click()
  await page.getByRole('button', { name: 'Share details for Screen 1' }).waitFor()
}

async function checkRecovery(page, lost) {
  await page.evaluate((value) => {
    window.lostOriginal = value
  }, lost)
  const button = (name) => page.getByRole('button', { name, exact: true })
  await button('Share details for Screen 1').click()
  await button('Change source').click()
  const picker = page.getByRole('dialog', { name: 'Change source' })
  await picker.getByRole('radio', { name: /Screen 2/ }).click()
  assert.ok(!(await picker.getByRole('switch', { name: 'Share sound' }).isChecked()))
  await picker.getByRole('button', { name: 'Resume' }).press('Enter')
  const recovery = panelPaused(page)
  await recovery.getByText(lost ? 'Screen 1 is unavailable' : 'Screen 2 couldn’t start').waitFor()
  assert.ok(await recovery.evaluate((el) => el === document.activeElement))
  assert.equal(await recovery.getByLabel('Quality').count(), 0)
  const area = await recovery.boundingBox()
  assert.ok(
    area.y >= 0 &&
      area.x >= 0 &&
      area.x + area.width <= page.viewportSize().width &&
      area.y + area.height <= page.viewportSize().height,
  )
  if (page.viewportSize().width <= 760) {
    const dock = await page.getByRole('region', { name: 'Voice controls' }).boundingBox()
    assert.ok(dock.y - area.y - area.height >= 12)
  }
  const buttons = await recovery
    .getByRole('button')
    .evaluateAll((xs) => xs.map((x) => x.getBoundingClientRect().toJSON()))
  const last = buttons.at(-1)
  assert.ok(last.y - buttons[0].bottom >= 8)
  assert.ok(last.width === area.width - 32)
  if (lost) {
    assert.ok(await button('Resume').isDisabled())
    assert.equal(await recovery.getByRole('button', { name: /Resume/ }).count(), 0)
    await recovery.getByRole('button', { name: 'Stop sharing' }).click()
  } else {
    assert.ok(buttons[1].x - buttons[0].right >= 8)
    await page.keyboard.press('Escape')
    const details = button('Share details for Screen 1, paused')
    assert.ok(await details.evaluate((el) => el === document.activeElement))
    await details.press('Enter')
    await button('Resume Screen 1').click()
    await button('Pause').waitFor()
  }
}

export async function checkPreparation(page, url) {
  await openPicker(page)
  await page.goto(url)
  await page.evaluate(() => {
    window.disableSharing = true
  })
  await page.locator('.voice-dock').getByRole('button', { name: 'Share screen' }).click()
  const picker = page.getByRole('dialog', { name: 'Choose what to share' })
  await picker.getByRole('radio', { name: /Built-in display/ }).click()
  const retry = picker.getByRole('button', { name: 'Try again' })
  await retry.hover()
  await retry.click()
  const help = picker.getByRole('button', { name: 'Get help' })
  await help.waitFor()
  await help.focus()
  await page.keyboard.press('Shift+Tab')
  assert.ok(await retry.evaluate((el) => el === document.activeElement))
  await retry.hover()
  const list = await picker.locator('#stream-choices').boundingBox()
  const dimensions = await picker.getByText('3024 × 1964').boundingBox()
  assert.ok(
    dimensions.y + dimensions.height <= list.y + list.height,
    'Screen dimensions should stay visible',
  )
  const r = await retry.boundingBox()
  const h = await help.boundingBox()
  const footer = await picker.locator('footer').boundingBox()
  const actions = await picker.locator('.quality-field').boundingBox()
  const hint = await picker.locator('.quality-hint').boundingBox()
  assert.ok(r.y - footer.y >= 16)
  assert.ok(actions.y - r.y - r.height >= 16)
  assert.ok(h.x - r.x - r.width >= 8)
  assert.ok(r.x - hint.x - hint.width >= 16)
  assert.ok(footer.y + footer.height <= page.viewportSize().height)
  await page.evaluate(() => {
    window.disableSharing = false
  })
  await retry.press('Enter')
  await retry.waitFor({ state: 'detached' })
  assert.ok(await picker.getByRole('radio', { name: /Built-in display/ }).isChecked())
  assert.ok(await picker.getByRole('button', { name: 'Share', exact: true }).isEnabled())
  assert.equal(await page.evaluate(() => window.startedShares.length), 0)
}
