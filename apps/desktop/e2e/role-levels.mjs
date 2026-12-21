import assert from 'node:assert/strict'
import { chooseTool } from './administration.mjs'
import { connectRoom } from './connected-room.mjs'
import { openDock } from './dock.mjs'

export async function checkRoleLevels(page, url) {
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    permissions: { canManageRoles: true, canManageChannels: true },
    extraRooms: [
      { id: 'staff', kind: 2, name: 'staff' },
      { id: 'briefing', name: 'Briefing' },
    ],
    privateRooms: ['briefing'],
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
    for (let i = 0; i < 65; i++)
      members.push({ id: String(i), name: 'Tester ' + i, roleIds: [], editable: true })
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
        window.assignment = args.action
        members[1].roleIds = args.action.roles
        return
      }
      if (command === 'role_overrides' && args.channel === 'staff')
        return [
          { roleId: 'User', deny: '1536', allow: '0' },
          { roleId: 'Mod', allow: window.exception?.allow ?? '512', deny: '0' },
        ]
      if (command === 'role_access') {
        window.previewRoles = args.roles
        const current = {
          staff: members[1].roleIds.length ? '528' : '0',
          voice: '14020528',
          general: '1536',
          briefing: '0',
        }
        const channels = {
          ...current,
          staff: args.proposed ? '1552' : args.roles.includes('Mod') ? '528' : '0',
        }
        const reasons = Object.fromEntries(
          Object.keys(channels).map((id) => [
            id,
            {
              administrator: false,
              inviteRequired: id === 'briefing',
              rules:
                id === 'staff'
                  ? [
                      { roleId: 'User', deny: '1536', allow: '0' },
                      ...(args.roles.includes('Mod')
                        ? [{ roleId: 'Mod', allow: args.proposed ? '1536' : '512', deny: '0' }]
                        : []),
                    ]
                  : [],
            },
          ]),
        )
        return { server: '14020528', current, channels, reasons }
      }
      if (command === 'role_admin_action' && args.action.kind === 'override') {
        window.exception = args.action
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
  const browser = dialog.locator('.role-browser')
  const tab = (name) => browser.getByRole('navigation').getByRole('button', { name, exact: true })
  const inspect = async (state) => {
    await page.evaluate(() => document.fonts.ready)
    assert.ok(
      await browser.evaluate((el) =>
        [el, ...el.querySelectorAll('.role-detail,.role-scroll,.role-status,.role-footer')].every(
          (box) => box.scrollWidth <= box.clientWidth + 1,
        ),
      ),
    )
    if (process.env.ROLE_SHOT)
      await page.screenshot({
        path: `${process.env.ROLE_SHOT}-${state}-${page.viewportSize().width}.png`,
      })
  }
  const search = browser.getByLabel('Search members')
  await search.waitFor()
  await inspect('members')
  await search.fill('Mina')
  assert.equal(await browser.locator('.role-row').count(), 1)
  await search.press('Tab')
  await button('Assign roles to Mina').press('Enter')
  const mod = dialog.getByRole('checkbox', { name: 'Mod', exact: true })
  assert.ok(await dialog.getByRole('checkbox', { name: /User/ }).isDisabled())
  await mod.check()
  await dialog.getByText(/will be able to see #staff/).waitFor()
  await inspect('add')
  await button('Check access').click()
  const channel = dialog.getByRole('combobox', { name: 'Channel' })
  await channel.selectOption('staff')
  await dialog.getByText('Hidden → Can view').waitFor()
  await dialog.getByText(/Mod allows .*View channel.*priority over User/).waitFor()
  await inspect('access')
  await channel.selectOption('briefing')
  await dialog.getByText('Mina needs an invitation').waitFor()
  assert.deepEqual(await page.evaluate(() => window.previewRoles), ['Mod'])
  await button('Back to Mina').click()
  await button('Save changes').click()
  await dialog.getByText(/Roles saved for Mina/).waitFor()
  assert.deepEqual(await page.evaluate(() => window.assignment.expected), [])
  assert.ok(await mod.isChecked())
  await button('Done').click()
  await tab('Roles').click()
  await button('Edit Mod').click()
  await button('Back to roles').waitFor()
  await inspect('roles')
  await button('Back to roles').click()
  await tab('Channels').click()
  await button('#staff').click()
  await dialog.getByRole('combobox', { name: 'Role' }).selectOption('Mod')
  await dialog
    .getByRole('group', { name: 'Send messages' })
    .getByRole('radio', { name: 'Allow' })
    .check()
  await inspect('allow')
  await button('Check access').click()
  await button('Check Mina').click()
  await dialog.getByText('Can’t post → Can post').waitFor()
  await button('Back to #staff').click()
  await button('Save changes').click()
  await dialog.getByText(/^Saved\./).waitFor()
  assert.deepEqual(await page.evaluate(() => window.exception.expected), {
    allow: '512',
    deny: '0',
  })
  assert.equal(await page.evaluate(() => window.exception.allow), '1536')
  await button('Done').click()
  await tab('Members').click()
  await button('Assign roles to Mina').click()
  await mod.uncheck()
  await button('Save changes').click()
  await dialog.getByText(/Roles saved for Mina/).waitFor()
  assert.deepEqual(await page.evaluate(() => window.assignment.expected), ['Mod'])
  assert.ok(!(await mod.isChecked()))
}
