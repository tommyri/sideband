import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'
import { liveSettings } from './live-settings.mjs'
import { chooseTool } from './administration.mjs'

export async function checkServerAccess(page, url) {
  const width = page.viewportSize().width
  const capture = async (view, name) => {
    if (process.env.ACCESS_SHOTS)
      await view.screenshot({
        path: process.env.ACCESS_SHOTS + '/access-' + width + '-' + name + '.png',
      })
  }
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    startInVoice: false,
    permissions: { canManageServer: true },
  })
  await page.addInitScript(liveSettings)
  await page.goto(url)
  if (width < 972) await page.getByRole('button', { name: 'Channels', exact: true }).click()
  await page.getByRole('button', { name: 'Server menu for Night Shift' }).click()
  await page.getByRole('menuitem', { name: 'Server administration' }).click()
  const admin = await chooseTool(page, 'Server settings')
  const mode = admin.getByRole('combobox', { name: /Registration/ })
  const requirePassword = admin.getByRole('checkbox', { name: /Require a server password/ })
  const save = admin.getByRole('button', { name: 'Save settings' })
  assert.equal(await mode.inputValue(), 'invite')
  await mode.selectOption('open')
  assert.equal(await requirePassword.isChecked(), false)
  await requirePassword.check()
  await requirePassword.uncheck()
  await requirePassword.evaluate((el) => el.scrollIntoView({ block: 'center' }))
  await capture(page, 'open')
  await save.click()
  await page.getByRole('button', { name: 'Open registration' }).click()
  await page.waitForFunction(
    () => document.querySelector('.server-settings-actions button.primary')?.disabled,
  )
  await requirePassword.check()
  const field = admin.locator('input[type=password]')
  await field.fill('example')
  await field.evaluate((el) => el.scrollIntoView({ block: 'center' }))
  await capture(page, 'protect')
  await save.click()
  await field.waitFor({ state: 'detached' })
  await mode.selectOption('closed')
  await save.click()
  await page.getByRole('button', { name: 'Close registration' }).click()
  await requirePassword.waitFor({ state: 'detached' })

  for (const protectedServer of [false, true]) {
    const guest = await page.context().browser().newPage({ viewport: page.viewportSize() })
    try {
      guest.setDefaultTimeout(4500)
      await guest.addInitScript(connectRoom, {
        roomName: 'Green Room',
        firstJoin: true,
        serverPasswordRequired: protectedServer,
      })
      await guest.goto(url)
      await guest.getByRole('main').getByRole('button', { name: 'Join a server' }).click()
      const address = guest.getByLabel('Server address or invitation')
      await address.evaluate((field) => {
        const data = new DataTransfer()
        data.setData('text/plain', 'https://fridaygames.example/join#Qj5aBXoMRZ0rjx2-D4_Gww')
        field.dispatchEvent(new ClipboardEvent('paste', { bubbles: true, clipboardData: data }))
      })
      await guest.getByRole('button', { name: 'Join server', exact: true }).click()
      await guest.getByRole('textbox', { name: 'Profile name' }).fill('Mina')
      await guest.getByRole('textbox', { name: /Username on/ }).fill('mina')
      await capture(guest, protectedServer ? 'profile' : 'plain')
      await guest.getByRole('button', { name: 'Join with profile' }).click()
      if (protectedServer) {
        const prompt = guest.locator('.server-password-dialog')
        await prompt.waitFor()
        assert.equal(await guest.evaluate(() => !!window.signInRequest), false)
        assert.equal(await prompt.getByLabel('Remember password').isChecked(), false)
        await capture(guest, 'password')
        await prompt.getByLabel('Server password').fill('example')
        await prompt.getByRole('button', { name: 'Join with profile' }).click()
      }
      await guest.waitForFunction(() => !!window.signInRequest)
      assert.equal(
        await guest.evaluate(() => window.signInRequest.serverPassword === 'example'),
        protectedServer,
      )
      assert.equal(await guest.evaluate(() => window.signInRequest.inviteCode), '')
    } finally {
      await guest.close()
    }
  }

  const returning = await page.context().browser().newPage({ viewport: page.viewportSize() })
  try {
    returning.setDefaultTimeout(4500)
    await returning.addInitScript(connectRoom, {
      roomName: 'Green Room',
      savedProfile: true,
      startInVoice: false,
      profileName: 'Mina',
    })
    await returning.addInitScript(() => {
      const bridge = window.__TAURI_INTERNALS__
      const invoke = bridge.invoke
      window.connections = 0
      bridge.invoke = async (command, args, options) => {
        if (command === 'connect') {
          window.connections++
          if (window.connections === 1) throw { code: 'server_13' }
          if (
            args.input.profileId !== 'primary' ||
            !args.input.rememberPassword ||
            args.input.serverPassword !== 'replacement'
          )
            throw { code: 'server_12' }
        }
        const value = await invoke(command, args, options)
        if (command === 'get_snapshot') {
          const selection = value.servers[0].profileSelection
          selection.defaultId = 'primary'
          selection.memberships[0].passwordSaved = true
          selection.memberships[0].username = 'mina'
        }
        return value
      }
    })
    await returning.goto(url)
    await returning
      .getByRole('navigation', { name: 'Servers' })
      .getByRole('button', { name: 'Night Shift' })
      .click()
    await returning.getByRole('button', { name: 'Connect as Mina' }).click()
    const prompt = returning.locator('.server-password-dialog')
    await prompt.getByText(/Reconnecting is paused/).waitFor()
    await capture(returning, 'stale')
    const update = prompt.getByRole('button', { name: 'Update and reconnect' })
    assert.equal(await update.isDisabled(), true)
    assert.equal(await returning.evaluate(() => window.connections), 1)
    await prompt.getByLabel('Server password').fill('replacement')
    await update.click()
    await returning.getByRole('button', { name: 'Open #general' }).waitFor()
    assert.equal(await returning.evaluate(() => window.connections), 2)
  } finally {
    await returning.close()
  }
}
