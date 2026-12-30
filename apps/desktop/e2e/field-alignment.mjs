import { openChannels } from './channels.mjs'
import { chooseTool } from './administration.mjs'
import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'
import { liveSettings } from './live-settings.mjs'

async function checkRow(first, second, height = 40) {
  const measure = (control) =>
    control.evaluate((element) => {
      const { top, height, left, right } = element.getBoundingClientRect()
      const label = element.closest('label')?.getBoundingClientRect()
      return { top, height, left, right, labelTop: label?.top }
    })
  const [left, right] = await Promise.all([measure(first), measure(second)])
  const message = JSON.stringify({ left, right })
  assert.equal(left.height, height, message)
  assert.equal(right.height, height, message)
  assert.equal(left.top, right.top, message)
  assert.ok(right.left - left.right >= 8, message)
  if (right.labelTop != null) assert.equal(left.labelTop, right.labelTop, message)
}

export async function checkFieldAlignment(page, url, assertReachable) {
  const button = (name) => page.getByRole('button', { name, exact: true })
  const { width, height } = page.viewportSize()
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    permissions: { canManageChannels: true, canManageServer: true, canModerateMembers: true },
  })
  await page.addInitScript(liveSettings)
  const open = async (name) => {
    await button('Server menu for Night Shift').click()
    await page.getByRole('menuitem', { name: 'Server administration', exact: true }).click()
    await chooseTool(page, name)
  }
  // Native webview zoom reduces the available logical viewport.
  for (const scale of [1, 1.25]) {
    await page.setViewportSize({ width: width / scale, height: height / scale })
    await page.goto(url)
    await button('Search messages').click()
    await page.getByLabel('Search words').fill('soundcheck')
    const filters = button('Search filters')
    await filters.press('Enter')
    await filters.press('Tab')
    const form = page.locator('.workspace-search')
    const field = (name) => form.getByLabel(name)
    const search = form.getByRole('button', { name: 'Search', exact: true })
    await assertReachable(search)
    assert.ok(await field('Channel').evaluate((el) => document.activeElement === el))
    await checkRow(form.locator('.search-words'), filters, 42)
    await checkRow(field('Channel'), field('From'))
    await checkRow(field('After (UTC)'), field('Before (UTC)'))
    await checkRow(field('Contains'), search)
    await field('After (UTC)').fill('2026-12-19')
    await field('Before (UTC)').fill('2026-12-18')
    if (scale > 1) await filters.press('Enter')
    await search.press('Enter')
    await form.getByRole('alert').waitFor()
    assert.equal(await field('Before (UTC)').getAttribute('aria-invalid'), 'true')
    assert.ok(await field('Before (UTC)').evaluate((el) => el === document.activeElement))
    await checkRow(field('After (UTC)'), field('Before (UTC)'))
    await assertReachable(search)
    await page.keyboard.press('Escape')

    await openChannels(page)
    await open('Invites')
    await assertReachable(button('Create invite'))
    await checkRow(page.getByLabel('Maximum uses'), page.getByLabel('Expires after'))
    await checkRow(page.getByLabel('Expires after'), button('Create invite'))
    await page.keyboard.press('Escape')
    await open('Members')
    const members = page.getByRole('dialog', { name: 'Members', exact: true })
    await checkRow(
      members.getByLabel('Search members'),
      members.getByRole('button', { name: 'Search' }),
    )
    await page.keyboard.press('Escape')
    await open('Server settings')
    await checkRow(page.getByLabel('Choose icon'), button('Remove icon'))
    const sync = page.getByRole('checkbox', { name: /Offer profile sync/ })
    await sync.focus()
    await assertReachable(sync)
    assert.ok(
      await sync.evaluate((el) => {
        const label = el.closest('label').getBoundingClientRect()
        const box = el.getBoundingClientRect()
        return box.left === label.left && box.top - label.top <= 4
      }),
    )
    await page.keyboard.press('Escape')
    await open('Manage channels')
    await page
      .getByRole('row')
      .filter({ hasText: 'Green Room' })
      .getByRole('button', { name: 'Move' })
      .click()
    const move = page.getByRole('region', { name: 'Move channel' })
    const category = move.getByLabel('Category')
    const position = move.getByLabel('Position')
    await assertReachable(button('Move channel'))
    await checkRow(category, position)
    // Recreate the reported long hint without depending on the current copy.
    await move.locator('small').evaluate((hint) => {
      hint.style.maxWidth = '14ch'
    })
    await category.press('Tab')
    assert.ok(await position.evaluate((el) => el === document.activeElement))
    await checkRow(category, position)
    await position.fill('0')
    await button('Move channel').click()
    await move.getByRole('alert').waitFor()
    assert.equal(await position.getAttribute('aria-invalid'), 'true')
    await checkRow(category, position)
    await assertReachable(button('Move channel'))
  }
}
