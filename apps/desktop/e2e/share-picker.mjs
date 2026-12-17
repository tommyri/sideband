import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'

export async function openPicker(page, images = []) {
  await page.addInitScript(connectRoom, { roomName: 'Green Room' })
  await page.addInitScript((images) => {
    const invoke = window.__TAURI_INTERNALS__.invoke
    window.startedShares = []
    let share = null
    const quality = {
      available: ['720p30', '1080p30', '1080p60', '1440p30', '1440p60'],
      recommended: '1080p60',
      uploadBps: 12000000,
    }
    window.__TAURI_INTERNALS__.invoke = async (command, args) => {
      if (command === 'screen_sources') {
        return [
          ['Screen 1 · Built-in display', '3024 × 1964'],
          ['Screen 2 · Studio Display', '5120 × 2880'],
          ['Studio', 'Night Shift · Mix 03'],
          ['Notes', 'Episode outline'],
          ['Gallery', 'Midnight ridge'],
        ].map(([label, detail], i) => ({
          quality,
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
        if (args.preset === '1440p30') {
          share = {
            server: args.serverId,
            channel: args.channelId,
            source: 'Studio',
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
        if (args.preset === '1440p60') throw new Error('Test encoder failure')
        share.preset = args.preset
        share.fps = 59
        share.bitrate = 3200000
        share.limit = 'upload'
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
  const open = page.getByRole('button', { name: 'Share screen', exact: true })
  await open.click()
  const picker = page.getByRole('dialog', { name: 'Choose what to share' })
  const share = picker.getByRole('button', { name: 'Share', exact: true })
  await picker.getByRole('radio', { name: /Built-in display/ }).waitFor()
  assert.equal(await share.isDisabled(), true)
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
      window.startedShares.map(({ source, preset, cursor }) => [source, preset, cursor]),
    ),
    [['4', '720p30', false]],
  )
  await open.click()
  await picker.getByRole('radio', { name: /Built-in display/ }).waitFor()
  assert.equal(await share.isDisabled(), true)
  assert.equal(await picker.getByLabel('Quality', { exact: true }).textContent(), '720p · 30 FPS')
  assert.equal(await picker.getByRole('checkbox', { name: 'Show cursor' }).isChecked(), false)
  await page.keyboard.press('Escape')
  await picker.waitFor({ state: 'hidden' })
}

export async function checkLiveQuality(page, url) {
  await openPicker(page)
  await page.goto(url)
  const button = (name) => page.getByRole('button', { name, exact: true })
  await button('Share screen').click()
  await page.getByRole('tab', { name: 'Windows' }).click()
  await page.getByRole('radio', { name: /Studio/ }).click()
  const quality = button('Quality')
  assert.match(await quality.innerText(), /1080p · 60/)
  await quality.press('Enter')
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('Enter')
  assert.match(await quality.innerText(), /1440p · 30/)
  await button('Share').click()
  await button('Stop sharing').waitFor()
  await page.getByText('30 FPS · 7.8 Mb/s').waitFor()
  await quality.click()
  await page.getByRole('menuitemradio', { name: /1440p · 60/ }).click()
  await page.getByText(/Still sharing at 1440p/).waitFor()
  const saved = () =>
    page.evaluate(
      () =>
        JSON.parse(localStorage.getItem('sideband.share.' + window.startedShares[0].serverId))
          .preset,
    )
  assert.equal(await saved(), '1440p30')
  assert.ok(await quality.evaluate((el) => document.activeElement === el))
  await button('Dismiss quality notice').click()
  await quality.click()
  await page.getByRole('menuitemradio', { name: /1080p · 60/ }).click()
  await page.getByText('Upload limited').waitFor()
  assert.equal(await saved(), '1080p60')
  assert.equal(await page.evaluate(() => window.startedShares.length), 1)
  const stop = await button('Stop sharing').boundingBox()
  assert.ok(
    stop.y + stop.height <= page.viewportSize().height &&
      stop.x + stop.width <= page.viewportSize().width,
  )
  await button('Stop sharing').click()
  await button('Share screen').waitFor()
}
