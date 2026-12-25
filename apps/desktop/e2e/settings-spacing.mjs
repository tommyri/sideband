import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'
import { openDock } from './dock.mjs'

async function gap(first, second, expected) {
  const a = await first.boundingBox()
  const b = await second.boundingBox()
  assert.equal(b.y - a.y - a.height, expected, `Gap between ${first} and ${second}`)
}

export async function checkSettingsSpacing(page, url, assertReachable) {
  const { width, height } = page.viewportSize()
  const long = 'LongUnbrokenRoleName'.repeat(3)
  const adminRoles = ['Editor', 'Helper', long, '@everyone'].map((name, i) => ({
    id: name,
    name,
    position: 3 - i,
    editable: name !== long,
    isDefault: name === '@everyone',
    permissions: '0',
    color: null,
  }))
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    permissions: { canManageRoles: true },
    adminRoles,
  })
  const button = (name) => page.getByRole('button', { name, exact: true })
  const settings = page.getByRole('dialog', { name: 'Settings', exact: true })
  async function openSection(name) {
    const picker = settings.getByRole('combobox', { name: 'Settings section' })
    if (await picker.isVisible()) await picker.selectOption({ label: name })
    else await settings.getByRole('button', { name, exact: true }).click()
  }

  for (const zoom of [1, 1.25]) {
    await page.setViewportSize({ width: width / zoom, height: height / zoom })
    await page.goto(url)
    await (await openDock(page)).click()
    await settings.waitFor()
    await openSection('Audio')
    const audio = settings.locator('.audio-devices select')
    await audio.first().waitFor()
    const heights = await audio.evaluateAll((fields) => fields.map((el) => el.offsetHeight))
    assert.deepEqual(heights, [36, 36])
    await gap(
      settings.locator('.audio-devices p').first(),
      settings.locator('.audio-devices label').nth(1),
      16,
    )
    const shortcuts = settings.locator('summary', { hasText: 'Keyboard shortcuts' })
    await shortcuts.hover()
    await assertReachable(shortcuts)
    const advanced = await button('Advanced audio').boundingBox()
    const rect = await shortcuts.boundingBox()
    assert.ok(rect.x - (advanced.x + advanced.width) >= 8)
    await shortcuts.focus()
    await assertReachable(shortcuts)
    assert.ok(rect.y + rect.height < (await settings.locator('footer').boundingBox()).y)
    await openSection('Notifications')
    const mute = settings.locator('.notification-mute')
    await mute.scrollIntoViewIfNeeded()
    await gap(settings.getByRole('heading', { name: 'Night Shift' }), mute.locator('span'), 16)
    await gap(mute, settings.locator('.notification-channel').first(), 0)
    assert.equal(
      (await settings.getByLabel('Notifications for Green Room').boundingBox()).height,
      36,
    )
    await openSection('Server administration')
    const roles = page.getByRole('dialog', { name: 'Roles and permissions' })
    const nav = roles.getByRole('navigation', { name: 'Permission settings' })
    await nav.getByRole('button', { name: 'Roles', exact: true }).click()
    const create = button('Create role')
    await create.waitFor()
    await page.evaluate(() => document.fonts.ready)
    const list = roles.locator('.role-rows')
    const rows = list.locator('.role-row')
    await button('Edit @everyone').press('Tab')
    assert.ok(await create.evaluate((el) => el.matches(':focus-visible')))
    await assertReachable(create)
    await gap(nav, roles.locator('.role-search'), 20)
    await gap(list, create, 12)
    await rows.first().scrollIntoViewIfNeeded()
    await gap(rows.first(), rows.nth(1), 4)
    assert.ok(await roles.evaluate((el) => el.scrollWidth <= el.clientWidth))
    await button('Edit ' + long).click()
    await roles.getByText('Protected role', { exact: true }).waitFor()
    await button('Back to roles').click()
    await button('Edit @everyone').click()
    assert.ok(await button('Delete @everyone').isDisabled())
    await button('Back to roles').click()
    await button('Edit Helper').click()
    await button('Move Helper up').press('Enter')
    await roles.getByText('Permissions saved.').waitFor()
    assert.equal(await page.evaluate(() => window.lastRoleMove.before), 'Editor')
    await button('Back to roles').click()
    await rows.first().dragTo(rows.nth(1))
    await page.waitForFunction(() => window.lastRoleMove.before === 'Helper')
    await button('Edit Editor').click()
    await button('Delete Editor').click()
    const confirm = roles.getByLabel('Type the role name to confirm')
    assert.ok(await confirm.evaluate((el) => el === document.activeElement))
    await assertReachable(confirm)
    await gap(roles.getByText(/^This removes all/), roles.locator('.role-detail label'), 12)
    assert.ok(await button('Delete role permanently').isDisabled())
    await roles.getByRole('button', { name: 'Cancel' }).click()
    await create.waitFor()
  }
}
