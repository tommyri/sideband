import assert from 'node:assert/strict'
import { chooseTool } from './administration.mjs'
import { connectRoom } from './connected-room.mjs'
import { openDock } from './dock.mjs'

export async function checkRoleLevels(page, url) {
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    permissions: { canManageRoles: true },
  })
  await page.goto(url)
  await (await openDock(page)).click()
  await page.evaluate(() => {
    const bridge = window.__TAURI_INTERNALS__
    const invoke = bridge.invoke
    const members = [
      { id: 'jules', name: 'Jules', roleIds: ['Admin'], editable: true },
      { id: 'mina', name: 'Mina', roleIds: [], editable: true },
    ]
    const roles = ['Admin', 'Mod', 'User'].map((name, i) => ({
      id: name,
      name,
      position: 2 - i,
      isDefault: i === 2,
      editable: true,
      color: null,
      permissions: ['1', '8389040', '5631488'][i],
    }))
    bridge.invoke = async (command, args) => {
      if (command === 'role_admin_snapshot')
        return structuredClone({
          roles,
          members,
          administrator: true,
          manageRoles: true,
          manageChannels: true,
          supportsV2: true,
          createPosition: 1,
        })
      if (command === 'role_admin_action' && args.action.kind === 'assign') {
        members[1].roleIds = args.action.roles
        return
      }
      if (command === 'role_access') {
        window.previewRoles = args.roles
        return { server: '14020528', channels: { voice: '14020528' } }
      }
      return invoke(command, args)
    }
  })
  const settings = page.getByRole('dialog', { name: 'Settings', exact: true })
  const picker = settings.getByRole('combobox', { name: 'Settings section' })
  if (await picker.isVisible()) await picker.selectOption({ label: 'Server administration' })
  else await settings.getByRole('button', { name: 'Server administration', exact: true }).click()
  const dialog = await chooseTool(page, 'Roles and permissions')
  const button = (name) => dialog.getByRole('button', { name, exact: true })
  const inspect = async (selector) => {
    await dialog.locator(selector).waitFor()
    assert.ok(
      await dialog.locator('.role-dialog').evaluate((el) => el.scrollWidth <= el.clientWidth),
    )
  }
  await inspect('ol.role-list')
  assert.equal(await dialog.getByText('Unassigned').count(), 1)
  await button('Review Mod').click()
  await inspect('.role-review')
  await button('Member roles').click()
  await button('Assign roles to Mina').click()
  const mod = dialog.getByRole('checkbox', { name: 'Mod', exact: true })
  assert.ok(await dialog.getByRole('checkbox', { name: /User/ }).isDisabled())
  await mod.check()
  await inspect('.role-assignment')
  await button('Check access').click()
  await inspect('.role-review dd >> nth=0')
  assert.deepEqual(await page.evaluate(() => window.previewRoles), ['Mod'])
  await button('Back to Mina').click()
  await button('Save assignments').click()
  await dialog.getByText(/Roles saved/).waitFor()
  assert.ok(await mod.isChecked())
  await mod.uncheck()
  await button('Save assignments').click()
  await dialog.getByText(/Roles saved/).waitFor()
  await button('All roles').click()
  await dialog.getByText('Unassigned').waitFor()
}
