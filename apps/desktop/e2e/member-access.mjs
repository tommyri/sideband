import assert from 'node:assert/strict'
import { chooseTool } from './administration.mjs'
import { openChannels } from './channels.mjs'
import { connectRoom } from './connected-room.mjs'
import { liveSettings } from './live-settings.mjs'

const at = (day) => String(Date.UTC(2026, 11, day, 18, 14))
const member = (id, name, roles, more) => ({
  id,
  username: name.toLowerCase(),
  name,
  roles: [...roles, 'Everyone'],
  joinedAt: at(1),
  lastSessionAt: at(30),
  disabled: false,
  banned: false,
  canKick: true,
  canBan: true,
  canManageAccount: true,
  administrator: false,
  ...more,
})
const device = (id, added, used, connected = false) => ({
  id,
  addedAt: at(added),
  lastUsedAt: used && at(used),
  connected,
})
const protectedMember = { canKick: false, canBan: false }

/** Remove a lost computer, never the only one, and delete an account. */
export async function checkMemberAccess(page, url) {
  const { width } = page.viewportSize()
  const shot = async (state) => {
    if (process.env.ADMIN_SHOTS)
      await page.screenshot({
        path: `${process.env.ADMIN_SHOTS}/member-access-${width}-${state}.png`,
      })
  }
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    startInVoice: false,
    permissions: { canModerateMembers: true, canManageRoles: true },
    moderationMembers: [
      member('mika', 'Mika', ['Mod']),
      member('jonas', 'Jonas', []),
      member('rex', 'Rex', [], { ...protectedMember, banned: true }),
      member('ada', 'Ada', ['Admin'], { administrator: true }),
      member('jules', 'Jules', ['Admin'], {
        ...protectedMember,
        administrator: true,
        canManageAccount: false,
      }),
    ],
    memberDevices: {
      mika: [device('desktop', 2, 31, true), device('laptop', 14, 28), device('old', 3, null)],
      jonas: [device('only', 4, 30)],
    },
  })
  await page.addInitScript(liveSettings)
  await page.goto(url)
  await page.evaluate(() => document.fonts.ready)
  if (width > 600) await openChannels(page)
  await page.getByRole('button', { name: 'Server menu for Night Shift' }).click()
  await page.getByRole('menuitem', { name: 'Server administration' }).click()
  const panel = await chooseTool(page, 'Members')
  const actions = (name) => panel.getByRole('button', { name: `Actions for ${name}`, exact: true })
  const choose = async (name, action) => {
    await actions(name).click()
    await page.getByRole('menuitem', { name: action, exact: true }).click()
  }
  const dialog = page.locator('dialog.member-access-dialog')
  const button = (name) => dialog.getByRole('button', { name, exact: true })
  const fits = async () => {
    const box = await dialog.boundingBox()
    assert.ok(box.x >= 0 && box.x + box.width <= width, 'the dialog fits in the window')
    assert.equal(await dialog.evaluate((el) => el.scrollWidth <= el.clientWidth), true)
  }
  await actions('Mika').waitFor()
  assert.equal(await actions('Jules').count(), 0, 'nothing can be done to yourself')
  await actions('Mika').click()
  assert.deepEqual(await page.getByRole('menuitem').allTextContents(), [
    'Kick…',
    'Ban…',
    'Devices…',
    'Delete account…',
  ])
  await shot('menu')
  await page.keyboard.press('Escape')

  await choose('Mika', 'Devices…')
  const rows = panel.getByRole('listitem')
  await rows.first().waitFor()
  assert.match(await rows.nth(0).textContent(), /Connected now/)
  assert.match(await rows.nth(1).textContent(), /Last used/)
  assert.match(await rows.nth(2).textContent(), /Not signed in/)
  await shot('devices')
  await rows.nth(1).getByRole('button').click()
  await fits()
  await shot('remove')
  await page.keyboard.press('Escape')
  await dialog.waitFor({ state: 'detached' })
  assert.equal(await rows.count(), 3)
  assert.equal(
    await rows
      .nth(1)
      .getByRole('button')
      .evaluate((el) => el === document.activeElement),
    true,
  )
  await rows.nth(1).getByRole('button').click()
  await button('Remove device').click()
  await panel.getByText('Device removed.').waitFor()
  assert.equal(await rows.count(), 2)
  await shot('removed')
  await panel.getByRole('button', { name: 'Back to members' }).click()

  await choose('Jonas', 'Devices…')
  await rows.first().getByRole('button').click()
  await dialog.getByText('This is Jonas’s only device').waitFor()
  assert.equal(await button('Remove device').count(), 0)
  await fits()
  await shot('only')
  await button('Delete account…').click()
  await dialog.getByText('Delete Jonas’s account?').waitFor()
  assert.equal(await button('Delete account').isDisabled(), true)
  await dialog.getByRole('textbox').fill('jonas')
  await fits()
  await shot('delete')
  await button('Delete account').click()
  await panel.getByText('Jonas’s account was deleted.').waitFor()
  await actions('Mika').waitFor()
  assert.equal(await actions('Jonas').count(), 0)
  await shot('deleted')

  await choose('Rex', 'Delete account…')
  await dialog.getByText(/also ends the ban/).waitFor()
  await shot('banned')
  await button('Keep account').click()
  await choose('Ada', 'Delete account…')
  await shot('administrator')
  await button('Open roles').click()
  await page.getByRole('dialog', { name: 'Roles and permissions', exact: true }).waitFor()
}
