import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'

export async function openPicker(page, images = []) {
  await page.addInitScript(connectRoom, { roomName: 'Green Room' })
  await page.addInitScript((images) => {
    const invoke = window.__TAURI_INTERNALS__.invoke
    window.startedShares = []
    window.__TAURI_INTERNALS__.invoke = async (command, args) => {
      if (command === 'screen_sources') {
        return [
          ['Screen 1 · Built-in display', '3024 × 1964'],
          ['Screen 2 · Studio Display', '5120 × 2880'],
          ['Studio', 'Night Shift · Mix 03'],
          ['Notes', 'Episode outline'],
          ['Gallery', 'Midnight ridge'],
        ].map(([label, detail], i) => ({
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
  await picker.getByLabel('Quality').selectOption('720p30')
  await picker.getByRole('checkbox', { name: 'Show cursor' }).uncheck()
  const gallery = picker.getByRole('radio', { name: /Gallery/ })
  await gallery.press('Space')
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
  assert.equal(await picker.getByLabel('Quality').inputValue(), '720p30')
  assert.equal(await picker.getByRole('checkbox', { name: 'Show cursor' }).isChecked(), false)
  await page.keyboard.press('Escape')
  await picker.waitFor({ state: 'hidden' })
}
