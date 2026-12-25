import assert from 'node:assert/strict'
import { chooseTool } from './administration.mjs'
import { connectRoom } from './connected-room.mjs'
import { liveSettings } from './live-settings.mjs'

/** Keep administration edits through lost connections, and never a credential. */
export async function checkOfflineAdministration(page, url) {
  const { width } = page.viewportSize()
  const compact = width < 972
  const shot = async (state) => {
    if (process.env.OFFLINE_SHOTS)
      await page.screenshot({
        path: `${process.env.OFFLINE_SHOTS}/${state}-${compact ? 'compact' : 'desktop'}.png`,
      })
  }
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    startInVoice: false,
    scopedViews: true,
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
  await page.addInitScript(() => {
    let current = {
      revision: '1',
      page: {
        accent: 'mint',
        greeting: 'Welcome in.',
        cover: null,
        announcement: null,
        shortcuts: [],
        sections: {},
        order: ['introduction', 'announcement', 'shortcuts'],
      },
      author: null,
      coverImage: null,
      change: null,
      fieldChanges: [],
    }
    window.publishes = 0
    /** How the next publish ends: null is a normal one. */
    window.interrupt = null
    window.publishWelcome = (greeting, actorName = 'Owen') => {
      const change = { actorName, actorUsername: actorName.toLowerCase(), changedAtMs: Date.now() }
      current = {
        ...current,
        revision: String(Number(current.revision) + 1),
        page: { ...current.page, greeting },
        change,
        fieldChanges: [{ ...change, field: 'greeting' }],
      }
    }
    window.welcomeRequest = (update) => {
      if (update) {
        window.publishes++
        if (update.revision !== current.revision) throw { code: 'conflict' }
        if (window.interrupt !== 'lost') window.publishWelcome(update.page.greeting, 'Jules')
        if (window.interrupt) return new Promise(() => {})
      }
      return structuredClone(current)
    }
  })
  await page.addInitScript(() => {
    const roles = ['Admin', 'Mod', 'User'].map((name, i) => ({
      id: name,
      name,
      position: 2 - i,
      isDefault: i === 2,
      editable: i > 0,
      color: null,
      permissions: ['1', '8389040', '5631488'][i],
    }))
    const webhooks = []
    window.changeRole = (permissions) => (roles[1].permissions = permissions)
    window.roleSaves = 0
    window.emojiLimits = { imageBytes: 131072, frames: 50, emoji: 1000, addsPer10Minutes: 30 }
    window.emojiSaves = []
    /** Where another administrator moved a channel. */
    window.moved = {}
    const install = () => {
      const { invoke } = window.__TAURI_INTERNALS__
      window.__TAURI_INTERNALS__.invoke = async (command, args) => {
        switch (command) {
          case 'role_admin_snapshot':
            return structuredClone({
              roles,
              members: [{ id: 'mina', name: 'Mina', roleIds: ['Mod'], editable: true }],
              administrator: true,
              manageRoles: true,
              manageChannels: true,
              supportsV2: true,
              createPosition: 1,
            })
          case 'role_admin_action':
            window.roleSaves++
            if (window.interrupt !== 'lost') roles[1].permissions = args.action.fields.permissions
            return window.interrupt ? new Promise(() => {}) : undefined
          case 'webhook_page':
            return structuredClone(webhooks)
          case 'create_server_webhook':
            webhooks.unshift({
              id: '0'.repeat(25) + (webhooks.length + 1),
              channelId: 'general',
              name: 'Jellyfin',
              createdBy: 'jules',
              createdAt: Date.now(),
              revokedAt: null,
              waiting: [],
            })
            return { id: webhooks[0].id, url: 'https://nightshift.example/hooks/one-time-secret' }
          case 'get_emoji':
            return structuredClone({
              supported: true,
              current: true,
              emoji: [],
              limits: window.emojiLimits,
              ceilings: { imageBytes: 524288, frames: 100, emoji: 5000, addsPer10Minutes: 100 },
            })
          case 'set_emoji_limits': {
            const { serverId: _, ...limits } = args.input
            window.emojiSaves.push(limits)
            return { ...Object.assign(window.emojiLimits, limits) }
          }
          case 'channel_admin_snapshot': {
            const snapshot = await invoke(command, args)
            for (const channel of snapshot.channels)
              Object.assign(channel, window.moved[channel.id])
            return snapshot
          }
          default:
            return invoke(command, args)
        }
      }
    }
    if (window.__TAURI_INTERNALS__) install()
    else document.addEventListener('readystatechange', install, { once: true })
  })
  await page.goto(url)
  await page.evaluate(() => document.fonts.ready)
  if (compact) await page.getByRole('button', { name: 'Channels', exact: true }).click()
  await page.getByRole('button', { name: 'Server menu for Night Shift' }).click()
  await page.getByRole('menuitem', { name: 'Server administration' }).click()
  const dialog = await chooseTool(page, 'Welcome page')
  const button = (name) => dialog.getByRole('button', { name, exact: true })
  const connection = (kind) => page.evaluate((kind) => window.roomConnection(kind), kind)
  const greeting = dialog.getByLabel('Greeting', { exact: true })
  const publish = button('Publish')
  const lost = dialog.getByText('Connection lost · Your changes stay here.')
  const fits = async () =>
    assert.ok(
      await dialog.evaluate((el) => el.scrollWidth <= el.clientWidth + 1),
      'administration fits its window',
    )

  await greeting.fill('Bring one sound from your week.')
  await connection('reconnecting')
  await lost.waitFor()
  assert.ok(await greeting.evaluate((el) => el === document.activeElement))
  assert.ok(await greeting.evaluate((el) => el.readOnly))
  assert.ok(await publish.isDisabled())
  assert.ok(await button('Preview').isEnabled())
  await fits()
  await shot('Offline-Welcome_edit')
  if (compact) {
    await dialog.locator('.admin-title [aria-expanded="false"]').click()
    await shot('Offline-Choose_a_section')
  }
  const sections = dialog.getByRole('navigation', { name: 'Administration sections' })
  assert.ok(await sections.getByRole('button', { name: 'Audit log', exact: true }).isDisabled())
  if (compact) await page.keyboard.press('Escape')
  await greeting.press('Escape')
  const confirm = page.getByRole('dialog', { name: 'Discard your changes?' })
  await confirm.getByText(/You’re offline, so nothing can be saved yet/).waitFor()
  await shot('Offline-Close_with_edits')
  await confirm.getByRole('button', { name: 'Cancel' }).click()
  await connection('connected')
  await dialog.getByText('Connected again. You can publish your changes.').waitFor()
  assert.equal(await greeting.inputValue(), 'Bring one sound from your week.')
  assert.ok(await publish.isEnabled())
  assert.equal(await page.evaluate(() => window.publishes), 0)
  await shot('Back_online-Welcome_edit')

  // Without an answer, only the server's own version decides what is shown.
  for (const [ending, text] of [
    ['lost', 'Couldn’t save. Your changes are still here.'],
    ['saved', 'Published'],
  ]) {
    const before = await page.evaluate((ending) => {
      window.interrupt = ending
      return window.publishes
    }, ending)
    await publish.click()
    await page.waitForFunction((n) => window.publishes === n + 1, before)
    await connection('reconnecting')
    await dialog.getByText(/^The connection dropped while saving\./).waitFor()
    assert.equal(await dialog.getByText('Published', { exact: true }).count(), 0)
    await page.evaluate(() => (window.interrupt = null))
    await connection('connected')
    await dialog.getByText(text, { exact: true }).waitFor()
    assert.equal(await page.evaluate(() => window.publishes), before + 1)
    assert.equal(await greeting.inputValue(), 'Bring one sound from your week.')
  }

  await greeting.fill('Something else')
  await connection('reconnecting')
  await lost.waitFor()
  await page.evaluate(() => window.publishWelcome('Owen was here.'))
  await connection('connected')
  await button('Review changes').waitFor()
  assert.equal(await dialog.getByText(/^Connected again/).count(), 0)
  assert.equal(await greeting.inputValue(), 'Something else')
  assert.ok(await publish.isDisabled())
  await shot('Changed-Welcome_edit')

  await chooseTool(page, 'Roles and permissions')
  await dialog.locator('.role-browser').getByRole('navigation').getByText('Roles').click()
  await button('Edit Mod').click()
  const permission = dialog.getByRole('checkbox', { name: /^Kick members/ })
  await permission.click()
  await connection('reconnecting')
  await lost.waitFor()
  assert.ok(await permission.isDisabled())
  await fits()
  await shot('Offline-Role_edit')
  await connection('failed')
  await dialog.getByText('Couldn’t reconnect. Your changes stay here.').waitFor()
  await button('Try again').waitFor()
  await shot('Offline-Couldn’t_reconnect')
  await connection('connected')
  await dialog.getByText('Connected again. You can save your changes.').waitFor()
  assert.ok(!(await permission.isChecked()))
  await shot('Back_online-Role_edit')
  for (const [ending, text, state] of [
    ['lost', 'Couldn’t save. Your changes are still here.', 'Not_saved'],
    ['saved', 'Permissions saved.', 'Saved'],
  ]) {
    const before = await page.evaluate((ending) => {
      window.interrupt = ending
      return window.roleSaves
    }, ending)
    // The button offers to try again after a save that did not arrive.
    await dialog.locator('.role-panel .button.primary').click()
    await page.waitForFunction((n) => window.roleSaves === n + 1, before)
    await connection('reconnecting')
    await dialog.getByText(/^The connection dropped while saving\./).waitFor()
    await shot('Interrupted_save-B-Offline')
    await page.evaluate(() => (window.interrupt = null))
    await connection('connected')
    await dialog.getByText(text, { exact: true }).waitFor()
    assert.equal(await page.evaluate(() => window.roleSaves), before + 1)
    assert.ok(!(await permission.isChecked()))
    await shot('Interrupted_save-B-' + state)
  }
  await permission.click()
  await connection('reconnecting')
  await lost.waitFor()
  await page.evaluate(() => window.changeRole('16'))
  await connection('connected')
  await button('Reload roles').waitFor()
  assert.equal(await dialog.getByText(/^Connected again/).count(), 0)
  await shot('Changed-Role-A-Reload')
  await button('Reload roles').click()
  await page
    .getByRole('dialog', { name: 'Discard changes to Mod?' })
    .getByRole('button', { name: 'Discard' })
    .click()
  await button('Reload roles').waitFor({ state: 'detached' })

  await chooseTool(page, 'Webhooks')
  await dialog.getByRole('textbox', { name: 'Name', exact: true }).fill('Jellyfin')
  await dialog.getByLabel('Text channel').selectOption('general')
  await button('Create webhook').click()
  await dialog.getByRole('textbox', { name: 'Webhook URL' }).waitFor()
  assert.ok((await page.content()).includes('one-time-secret'))
  await connection('reconnecting')
  await dialog.getByText('The URL for Jellyfin is no longer shown.').waitFor()
  assert.ok(!(await page.content()).includes('one-time-secret'))
  await shot('Webhook_URL-Offline')
  await connection('connected')
  await dialog.getByRole('table').waitFor()
  await shot('Webhook_URL-Back_online')

  await chooseTool(page, 'Invites')
  await button('Create invite').click()
  await button('Copy invitation').waitFor()
  await connection('reconnecting')
  await dialog.getByText(/no longer shown/).waitFor()
  assert.equal(await dialog.locator('.invitation-result').count(), 0)
  assert.ok(!(await page.content()).includes('Qj5aBXoMRZ0rjx2'))
  await shot('Invite-Offline')
  await connection('connected')
  await button('Dismiss').waitFor()
  await shot('Invite-Back_online')
  await button('Dismiss').click()
  await dialog.getByText(/no longer shown/).waitFor({ state: 'detached' })

  // What someone else changed meanwhile is never overwritten without a review.
  await chooseTool(page, 'Emoji')
  await button('Limits').click()
  const frames = dialog.getByLabel('Animation frames', { exact: true })
  await frames.fill('40')
  await connection('reconnecting')
  await lost.waitFor()
  await page.evaluate(() => (window.emojiLimits.frames = 20))
  await connection('connected')
  await dialog.getByText('Emoji limits changed. Editor unknown.').waitFor()
  assert.equal(await frames.inputValue(), '40')
  assert.ok(await button('Save limits').isDisabled())
  await fits()
  await shot('Changed-Emoji_limits')
  await button('Review changes').click()
  const review = page.getByRole('dialog', { name: 'Review emoji limits' })
  await review.getByRole('radio', { name: 'Mine · 40' }).check()
  await shot('Changed-Review_emoji_limits')
  await review.getByRole('button', { name: 'Apply choices' }).click()
  assert.deepEqual(await page.evaluate(() => window.emojiSaves), [])
  await button('Save limits').click()
  await dialog.getByText('Emoji limits saved.').waitFor()
  assert.deepEqual(await page.evaluate(() => window.emojiSaves), [{ frames: 40 }])

  await chooseTool(page, 'Manage channels')
  await dialog
    .getByRole('row', { name: /Green Room/ })
    .getByRole('button', { name: 'Move', exact: true })
    .click()
  await connection('reconnecting')
  await lost.waitFor()
  await page.evaluate(() => (window.moved.voice = { position: 7 }))
  await connection('connected')
  await dialog.getByText(/^This channel changed or was removed on the server\./).waitFor()
  assert.ok(await button('Move channel').isDisabled())
  await fits()
  await shot('Changed-Move_channel')
  await button('Cancel').click()

  // Lost access discards the edits at once. Nothing brings them back.
  await chooseTool(page, 'Roles and permissions')
  await permission.click()
  await connection('reconnecting')
  await lost.waitFor()
  await page.evaluate(() =>
    window.setPermissions({ canManageRoles: false, canManageChannels: false }),
  )
  await connection('connected')
  await dialog.getByText('You can no longer manage roles on Night Shift.').waitFor()
  assert.equal(await sections.getByText('Roles and permissions').count(), 0)
  await shot('Access_lost-Next_section')
  await button('Dismiss').click()
  await chooseTool(page, 'Server settings')
  await dialog.getByLabel('Server name', { exact: true }).fill('Late Shift')
  await connection('reconnecting')
  await lost.waitFor()
  await page.evaluate(() =>
    window.setPermissions({
      canManageServer: false,
      canCreateInvites: false,
      canModerateMembers: false,
      canManageWebhooks: false,
      canManageEmoji: false,
      canViewAuditLog: false,
    }),
  )
  await connection('connected')
  await page
    .getByText('You can no longer manage Night Shift. Your unsaved changes were discarded.')
    .waitFor()
  assert.equal(await dialog.count(), 0)
  await shot('Access_lost-Window_closed')
}
