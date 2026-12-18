import { openDock } from './dock.mjs'
import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'

const button = (page, name) => page.getByRole('button', { name, exact: true })
const choice = (page, group, name) =>
  page.getByRole('group', { name: group, exact: true }).getByRole('radio', { name, exact: true })
const display = async (page) => {
  await (await openDock(page)).click()
  await button(page, 'Display').click()
}

export async function checkDisplay(page, url, openGeneral) {
  const errors = []
  page.on('pageerror', (error) => errors.push(error.message))
  page.on('console', (message) => {
    if (['error', 'warning'].includes(message.type())) errors.push(message.text())
  })
  await page.addInitScript(connectRoom, { roomName: 'Green Room' })
  await page.addInitScript(() => {
    const bridge = window.__TAURI_INTERNALS__
    const invoke = bridge.invoke
    bridge.invoke = (command, args, ...rest) => {
      if (command === 'apply_display') window.appearance = args
      return invoke(command, args, ...rest)
    }
  })
  await page.emulateMedia({ colorScheme: 'light' })
  await page.goto(url)
  await openGeneral(page)
  assert.equal(await page.title(), 'Sideband')
  const html = page.locator('html')
  const theme = () => html.getAttribute('data-theme')
  const row = page.locator('.chat-message').last()
  await row.getByText('I can bring the spare batteries.').waitFor()
  const comfortable = (await row.boundingBox()).height
  await display(page)
  const dark = choice(page, 'Theme', 'Dark')
  assert.equal(await theme(), 'dark')
  assert.ok(await dark.isChecked())
  await dark.press('ArrowRight')
  assert.equal(await theme(), 'light')
  await page.keyboard.press('ArrowRight')
  assert.ok(await choice(page, 'Theme', 'Match system').isChecked())
  await page.emulateMedia({ colorScheme: 'dark' })
  await page.waitForFunction(() => document.documentElement.dataset.theme === 'dark')
  await choice(page, 'Theme', 'Light').check()
  await choice(page, 'Time format', '12-hour').check()
  await choice(page, 'Message spacing', 'Compact').check()
  await page.getByText('6:07 PM').waitFor()
  await page.keyboard.press('Escape')
  await row.locator('time').filter({ hasText: /[AP]M/ }).waitFor()
  assert.ok((await row.boundingBox()).height < comfortable)
  await display(page)
  // Webview zoom changes the logical viewport. Reproduce that effect after
  // verifying each requested native zoom in the browser bridge.
  for (const size of [90, 100, 110, 125]) {
    const scale = choice(page, 'Text size', size + '%')
    await scale.check()
    assert.deepEqual(await page.evaluate(() => window.appearance), {
      theme: 'light',
      size,
      reveal: false,
    })
    await page.setViewportSize({
      width: Math.floor(76000 / size),
      height: Math.floor(60000 / size),
    })
    assert.ok(await scale.evaluate((el) => el === document.activeElement))
    const content = page.locator('.settings-content')
    assert.ok(await content.evaluate((el) => el.scrollWidth <= el.clientWidth))
  }
  await page.getByRole('combobox', { name: 'Settings section' }).waitFor()
  await choice(page, 'Message spacing', 'Compact').scrollIntoViewIfNeeded()
  await button(page, 'Close settings').click()
  await button(page, 'Close Channels').click()
  for (const control of [
    button(page, 'Leave voice'),
    button(page, 'Channels'),
    page.locator('.chat-composer textarea'),
  ]) {
    assert.ok(
      await control.evaluate((el) => {
        const r = el.getBoundingClientRect()
        return el.contains(document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2))
      }),
    )
  }
  await page.reload()
  await page.getByRole('heading', { name: 'Welcome', exact: true }).waitFor()
  assert.deepEqual(await page.evaluate(() => window.appearance), {
    theme: 'light',
    size: 125,
    reveal: true,
  })
  assert.equal(await theme(), 'light')
  assert.equal(await html.getAttribute('data-spacing'), 'compact')
  await (await openDock(page)).click()
  await page.getByRole('combobox', { name: 'Settings section' }).selectOption('display')
  assert.ok(await choice(page, 'Time format', '12-hour').isChecked())
  assert.equal(await page.locator('vite-error-overlay').count(), 0)
  assert.deepEqual(errors, [])
}

export async function checkLightSurfaces(page, url, openGeneral, withCustomEmoji, withReactions) {
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    startInVoice: false,
    permissions: { canCreateEmoji: true, canManageEmoji: true },
  })
  await page.addInitScript(withCustomEmoji, true)
  await page.addInitScript(withReactions)
  await page.goto(url)
  await openGeneral(page)
  await display(page)
  await choice(page, 'Theme', 'Light').check()
  await button(page, 'Close settings').click()
  if (await button(page, 'Close Channels').isVisible()) await button(page, 'Close Channels').click()
  const checkSurface = async (element) => {
    await element.waitFor()
    const [background, color] = await element.evaluate((el) => {
      const { backgroundColor, color } = getComputedStyle(el)
      return [backgroundColor, color]
    })
    assert.ok(
      ['rgb(241, 242, 239)', 'rgb(255, 255, 255)', 'rgb(247, 247, 245)'].includes(background),
      background,
    )
    assert.equal(color, 'rgb(26, 32, 38)')
  }
  const reaction = button(page, 'party popper, 24 reactions')
  await reaction.hover()
  await checkSurface(page.locator('.who-reacted'))
  await reaction.click()
  await checkSurface(page.locator('.toast'))
  const remove = page.getByRole('dialog', { name: 'Remove :tapeloop:?' })
  await button(page, 'Emoji').click()
  await page.getByRole('gridcell', { name: /^:tapeloop:/ }).click({ button: 'right' })
  await page.getByRole('menuitem', { name: 'Remove :tapeloop:' }).click()
  await checkSurface(remove)
  await button(page, 'Keep emoji').click()
  await page.keyboard.press('Escape')
  await (await openDock(page)).click()
  await button(page, 'Server administration').click()
  await button(page.getByRole('dialog', { name: 'Settings', exact: true }), 'Emoji').click()
  await button(page, 'Remove :tapeloop:').click()
  await checkSurface(remove)
  await button(page, 'Keep emoji').click()
}
