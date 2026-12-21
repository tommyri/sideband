import { chooseTool } from './administration.mjs'
import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'

export async function checkOrganization(page, url, member, openGeneral) {
  const { width } = page.viewportSize()
  const compact = width <= 900
  const capture = async (name) => {
    if (process.env.CHANNEL_SHOTS)
      await page.screenshot({ path: `${process.env.CHANNEL_SHOTS}/${name}-${width}.png` })
  }
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    permissions: { canManageChannels: true },
    canCreateInvites: false,
    managedRooms: ['general', 'voice', 'music', 'backstage'],
    members: [member('mina', 'Mina of the Northern Lights'), member('jules', 'Jules')],
    occupants: [{ userId: 'mina', channelId: 'voice' }],
    extraRooms: [
      { id: 'music', name: 'music', kind: 2, unread: true },
      { id: 'games', name: 'Game night', kind: 1 },
      { id: 'maps', name: 'maps', kind: 2, parentId: 'games' },
      { id: 'backstage', name: 'Backstage', parentId: 'games' },
      { id: 'photos', name: 'screenshots', kind: 2, parentId: 'games' },
    ],
  })
  await page.goto(url)
  const button = (name) => page.getByRole('button', { name, exact: true })
  await openGeneral(page)
  const message = page.getByRole('textbox', { name: 'Message', exact: true })
  await message.fill('Meet up later?')
  if (compact) await button('Channels').click()
  const tree = page.locator('#channel-tree')
  await capture('mixed')
  const participant = tree.locator('.live-member-button').filter({ hasText: 'Mina' })
  await participant.hover()
  await page.locator('.member-hover-card').waitFor()
  await capture('hover')
  await page.mouse.move(0, 0)
  const backstage = page.locator('#room-row-backstage')
  await backstage.press('Shift+F10')
  const settings = page.getByRole('menuitem', { name: 'Room settings' })
  await settings.waitFor()
  await capture('context')
  await page.keyboard.press('Escape')
  assert.ok(await backstage.evaluate((el) => el === document.activeElement))
  await backstage.click({ button: 'right' })
  await settings.click()
  await page.getByText('Backstage · Night Shift').waitFor()
  await page.keyboard.press('Escape')
  await page.waitForFunction(() => document.activeElement?.id === 'room-row-backstage')
  const server = button('Server menu for Night Shift')
  await server.click()
  await capture('menu')
  await page.getByRole('menuitem', { name: 'Server administration' }).click()
  await chooseTool(page, 'Manage channels')
  const modal = page.getByRole('dialog', { name: 'Manage channels' })
  const grip = (name) => modal.getByTitle('Drag ' + name, { exact: true })
  const row = (name) =>
    modal.locator('tr').filter({ has: page.getByTitle('Drag ' + name, { exact: true }) })
  const moves = () => page.evaluate(() => window.channelMoves ?? [])
  await grip('music').waitFor()
  await capture('manager')
  await grip('music').hover()
  await page.mouse.down()
  await row('general').hover({ position: { x: 100, y: 6 } })
  await row('general').hover({ position: { x: 105, y: 5 } })
  await modal.locator('[data-drop=before]').waitFor()
  await capture('before')
  await page.keyboard.press('Escape')
  await page.mouse.up()
  await modal.locator('[data-drop]').waitFor({ state: 'detached' })
  assert.deepEqual(await moves(), [])
  await grip('Game night').dragTo(row('Green Room'), { targetPosition: { x: 110, y: 4 } })
  await modal.getByText('Category moved.').waitFor()
  await capture('group')
  await button('New category').click()
  await modal.getByLabel('Name', { exact: true }).fill('Weekend')
  await button('Create category').click()
  await grip('Weekend').waitFor()
  await row('Weekend').evaluate((el) => el.scrollIntoView({ block: 'center' }))
  await grip('music').hover()
  await page.mouse.down()
  await row('Weekend').hover()
  const category = await row('Weekend').boundingBox()
  await row('Weekend').hover({ position: { x: 130, y: category.height / 2 } })
  await modal.locator('[data-drop=into]').waitFor()
  await capture('into')
  await page.mouse.up()
  await row('music').locator('small').filter({ hasText: 'Weekend' }).waitFor({ state: 'attached' })
  await capture('moved')
  await button('Close').click()
  assert.deepEqual(await moves(), [
    { kind: 'move', channel: 'games', parentId: null, position: 1 },
    { kind: 'move', channel: 'music', parentId: 'new-category', position: 0 },
  ])
  assert.deepEqual(await tree.locator('.room-channel-row .channel-name').allTextContents(), [
    'general',
    'maps',
    'Backstage',
    'screenshots',
    'Green Room',
    'music',
  ])
  // Match the logical viewport of a desktop webview at 125% interface size.
  const viewport = page.viewportSize()
  await page.setViewportSize({ width: viewport.width / 1.25, height: viewport.height / 1.25 })
  await page.evaluate(() => (document.documentElement.dataset.theme = 'light'))
  await participant.scrollIntoViewIfNeeded()
  const before = await participant.boundingBox()
  await page.keyboard.press('Tab')
  await participant.focus()
  const card = page.locator('.member-hover-card')
  await card.waitFor()
  await capture('light-focus')
  assert.deepEqual(await participant.boundingBox(), before)
  const box = await card.boundingBox()
  assert.ok(box.x >= before.x + before.width && box.x + box.width <= page.viewportSize().width)
  assert.ok(box.y >= 0 && box.y + box.height <= page.viewportSize().height)
  await page.keyboard.press('Escape')
  await card.waitFor({ state: 'detached' })
  if (compact) await button('Close Channels').click()
  assert.equal(await message.inputValue(), 'Meet up later?')
  assert.deepEqual(
    await page.evaluate(() => [window.compactCall.leaves, window.rejoinRequest ?? null]),
    [0, null],
  )
}
