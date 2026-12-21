import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'
import { liveSettings } from './live-settings.mjs'

/** Navigate through the same administration window at either layout. */
export async function chooseTool(page, section) {
  const dialog = page.locator('.admin-window')
  await dialog.waitFor()
  if ((await dialog.getAttribute('aria-label')) !== section) {
    const picker = dialog.locator('.admin-title [aria-expanded="false"]')
    if (await picker.isVisible()) await picker.click()
    const rows = dialog.getByRole('navigation', { name: 'Administration sections' })
    await rows.getByRole('button', { name: section, exact: true }).click()
  }
  await page.getByRole('dialog', { name: section, exact: true }).waitFor()
  return dialog
}

export async function checkAdministration(page, url) {
  const width = page.viewportSize().width
  const compact = width < 972
  const shot = async (state) => {
    if (process.env.ADMIN_SHOTS)
      await page.screenshot({
        path: process.env.ADMIN_SHOTS + '/admin-' + width + '-' + state + '.png',
      })
  }
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    startInVoice: false,
    permissions: {
      canManageServer: true,
      canManageRoles: true,
      canManageChannels: true,
      canModerateMembers: true,
      canManageWebhooks: true,
      canManageEmoji: true,
      canViewAuditLog: true,
    },
  })
  await page.addInitScript(liveSettings)
  await page.goto(url)
  await page.evaluate(() => document.fonts.ready)
  if (compact) await page.getByRole('button', { name: 'Channels', exact: true }).click()
  const trigger = page.getByRole('button', { name: 'Server menu for Night Shift' })
  const open = async () => {
    await trigger.click()
    await page.getByRole('menuitem', { name: 'Server administration' }).click()
    return chooseTool(page, 'Server settings')
  }
  const dialog = await open()
  const field = dialog.getByLabel('Server name', { exact: true })
  const greeting = dialog.getByLabel('Greeting', { exact: true })
  await field.waitFor()
  await shot('settings')
  assert.equal(await dialog.locator('.admin-panel').count(), 1)
  assert.equal(
    await dialog.locator('nav[aria-label="Administration sections"] div > button').count(),
    10,
  )
  await field.fill('Night Shift Radio')
  if (compact) {
    await dialog.locator('.admin-title [aria-expanded]').press('Enter')
    await shot('picker')
    await page.keyboard.press('Escape')
    await field.waitFor()
  }
  const settings = dialog.locator('.server-settings')
  await field.evaluate((el) => el.setSelectionRange(3, 8))
  const before = await settings.evaluate((el) => {
    el.scrollTop = 60
    return el.scrollTop
  })
  await chooseTool(page, 'Roles and permissions')
  await chooseTool(page, 'Welcome page')
  await greeting.waitFor()
  await shot('welcome')
  await greeting.fill('See you this Friday')
  await dialog.getByRole('button', { name: 'Preview', exact: true }).click()
  await page.locator('.welcome-preview').getByText('See you this Friday').waitFor()
  await page.getByRole('button', { name: 'Back to editor' }).click()
  await chooseTool(page, 'Server settings')
  assert.equal(await field.inputValue(), 'Night Shift Radio')
  assert.equal(await settings.evaluate((el) => el.scrollTop), before)
  assert.deepEqual(await field.evaluate((el) => [el.selectionStart, el.selectionEnd]), [3, 8])
  const save = dialog.getByRole('button', { name: 'Save settings', exact: true })
  await save.click()
  await page.waitForFunction(
    () => document.querySelector('.admin-window > nav [aria-current]')?.dataset.dirty === 'false',
  )
  await chooseTool(page, 'Welcome page')
  assert.equal(await greeting.inputValue(), 'See you this Friday')
  await greeting.press('Escape')
  const confirm = page.getByRole('dialog', { name: 'Discard your changes?' })
  await confirm.getByText(/Welcome page/).waitFor()
  await shot('discard')
  await confirm.getByRole('button', { name: 'Cancel' }).click()
  assert.ok(await greeting.evaluate((el) => el === document.activeElement))
  await greeting.press('Escape')
  await confirm.getByRole('button', { name: 'Discard changes' }).click()
  await dialog.waitFor({ state: 'hidden' })
  assert.ok(await trigger.evaluate((el) => el === document.activeElement))
  await open()
  assert.equal(await field.inputValue(), 'Night Shift Radio')
  await chooseTool(page, 'Welcome page')
  assert.equal(await greeting.inputValue(), '')
  // Refresh snapshots missed by a suspended section before editing again.
  await chooseTool(page, 'Server settings')
  await field.fill('My local edit')
  await chooseTool(page, 'Invites')
  await page.evaluate(() => window.changeSettings({ name: 'Remote edit' }))
  await dialog.getByRole('button', { name: 'Create invite' }).click()
  await dialog.getByRole('button', { name: 'Copy invitation' }).waitFor()
  await chooseTool(page, 'Server settings')
  assert.equal(await dialog.locator('.invitation-result').count(), 0)
  await dialog.getByText(/Mina changed these settings/).waitFor()
  assert.ok(await save.isDisabled())
  assert.equal(await field.inputValue(), 'My local edit')
}
