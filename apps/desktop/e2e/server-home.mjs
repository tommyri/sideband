import assert from 'node:assert/strict'
import { openDock } from './dock.mjs'
import { connectRoom } from './connected-room.mjs'

// Use the same accounts in both layouts. Keep connection, default and profile
// creation separate so the test can detect a change to any of the other two.
function homeBridge(creating) {
  const bridge = window.__TAURI_INTERNALS__
  const invoke = bridge.invoke
  const tommy = { profileId: 'primary', userId: 't', name: 'Tommy', username: 'riska' }
  const studio = { profileId: 'studio', userId: 's', name: 'Studio', username: 'studio' }
  let profiles = creating ? [tommy] : [tommy, studio]
  const accounts = creating ? [tommy] : [tommy, studio]
  let connected = 'primary'
  let preferred = creating ? null : 'primary'
  let deviceName
  let removed = false
  window.actions = []
  bridge.invoke = async (command, args, options) => {
    if (command === 'get_snapshot') {
      if (removed) return { servers: [] }
      const snapshot = await invoke(command, args, options)
      const server = snapshot.servers[0]
      server.profileSelection = {
        memberships: structuredClone(accounts),
        revision: 'rev',
        defaultId: preferred,
      }
      server.status.kind = connected ? 'connected' : 'disconnected'
      server.connectedProfileId = connected
      server.deviceName = deviceName
      return snapshot
    }
    if (command === 'local_profiles')
      return {
        revision: 'v' + profiles.length,
        profiles: profiles.map((p) => ({
          id: p.profileId,
          name: p.name,
          memberships: accounts.includes(p)
            ? [{ serverId: 'night', name: 'Friday Games', username: p.username }]
            : [],
          devices: ['Laptop'],
          connected: p.profileId === connected ? ['night'] : [],
        })),
      }
    if (command === 'server_profile_choices')
      return {
        profiles: profiles.map((p) => ({
          id: p.profileId,
          name: p.name,
          username: accounts.includes(p) ? p.username : null,
        })),
        defaultId: preferred,
        revision: 'rev',
        conflict: false,
        unavailable: false,
      }
    switch (command) {
      case 'create_additional_profile':
        profiles = [tommy, studio]
        break
      case 'set_server_default':
        preferred = args.profileId
        break
      case 'rename_on_device':
        deviceName = args.name
        break
      case 'remove_server':
        removed = true
        break
      case 'disconnect':
        connected = null
        break
      case 'connect':
        if (args.membershipOnly) accounts.push(studio)
        else connected = args.input.profileId
        window.actions.push({ command, ...args })
        return { serverId: 'night', label: 'Friday Games', status: { kind: 'connected' } }
      default:
        return invoke(command, args, options)
    }
    window.actions.push({ command, ...args })
  }
}

const button = (where, name) => where.getByRole('button', { name, exact: typeof name === 'string' })

async function openHome(page, url, creating = false) {
  await page.addInitScript(connectRoom, {
    roomName: 'Lobby',
    serverName: 'Friday Games',
    profileName: 'Tommy',
    registrationMode: 'invite',
    startInVoice: false,
  })
  await page.addInitScript(homeBridge, creating)
  await page.goto(url)
  await openDock(page)
  await button(page, 'Sideband').click()
  const friday = page.getByRole('article', { name: 'Friday Games' })
  await friday.waitFor()
  return friday
}

export async function checkServerHome(page, url) {
  const friday = await openHome(page, url)
  const dialog = page.getByRole('dialog')
  const actions = () => page.evaluate(() => window.actions)
  assert.equal(await button(page, 'Server cards').getAttribute('aria-pressed'), 'true')
  await button(page, 'Compact list').click()
  await page.reload()
  await openDock(page)
  await button(page, 'Sideband').click()
  assert.equal(await button(page, 'Compact list').getAttribute('aria-pressed'), 'true')

  await button(friday, /Default profile for Friday Games/).click()
  await button(dialog, /Studio/).click()
  await dialog.waitFor({ state: 'hidden' })
  assert.deepEqual(await actions(), [
    { command: 'set_server_default', serverId: 'night', profileId: 'studio', revision: 'rev' },
  ])
  await friday
    .getByText(/@riska/)
    .first()
    .waitFor()
  await button(page, 'Server cards').click()
  await button(friday, 'Switch…').click()
  assert.ok(await button(dialog, 'Cancel').evaluate((el) => el === document.activeElement))
  await button(dialog, 'Cancel').click()
  assert.equal((await actions()).length, 1)
  await button(friday, 'Switch…').click()
  await button(dialog, 'Switch to @studio').click()
  await dialog.waitFor({ state: 'hidden' })
  const change = (await actions()).at(-1)
  assert.equal(change.expectedUserId, 's')
  assert.equal(change.input.profileId, 'studio')
  assert.equal(change.input.rememberRevision, undefined)

  const reconnect = async () => {
    await button(friday, 'Manage Friday Games').click()
    await button(dialog, 'Disconnect').click()
    await button(friday, 'Connect').click()
  }
  await reconnect()
  await button(friday, 'Open').waitFor()
  assert.equal((await actions()).at(-1).input.defaultRevision, 'rev')
  await button(page, 'Change…').click()
  await button(dialog, /Friday Games.*Tommy/).click()
  assert.equal(
    await page.evaluate(() => JSON.parse(localStorage.getItem('sideband.startup')).profileId),
    'primary',
  )
  await button(page, 'Change…').click()
  await button(dialog, 'Show Home').click()
  await button(page, 'Compact list').click()
  await button(friday, /Default profile for Friday Games, Studio/).click()
  await button(dialog, 'Ask each time').click()
  await reconnect()
  await button(dialog, /Tommy/).click()
  await dialog.waitFor({ state: 'hidden' })
  await button(friday, /Default profile for Friday Games, Ask each time/).waitFor()
  const visit = (await actions()).at(-1)
  assert.equal(visit.expectedUserId, 't')
  assert.equal(visit.input.rememberRevision, undefined)
}

export async function checkEnrollment(page, url) {
  const friday = await openHome(page, url, true)
  const dialog = page.getByRole('dialog')
  assert.equal(await button(friday, /Default profile/).count(), 0)
  await button(page, 'Your profiles').click()
  await button(dialog, 'Create profile').click()
  await dialog.getByLabel('Profile name on your devices').fill('Studio')
  await button(dialog, 'Create profile').click()
  await button(dialog, /Studio/).waitFor()
  await button(dialog, /Close/).click()
  await button(friday, 'Manage Friday Games').click()
  await button(dialog, 'Join with another profile…').click()
  await dialog.getByLabel(/^Username on /).fill('studio')
  await dialog.getByLabel('Invite code').fill('Qj5aBXoMRZ0rjx2-D4_Gww')
  await button(dialog, 'Join as Studio').click()
  await dialog.waitFor({ state: 'hidden' })
  await button(friday, 'Switch…').waitFor()
  assert.match(await friday.innerText(), /Connected as @riska/)
  const [create, join] = await page.evaluate(() => window.actions)
  assert.deepEqual(create, { command: 'create_additional_profile', name: 'Studio', revision: 'v1' })
  assert.equal(join.command, 'connect')
  assert.equal(join.membershipOnly, true)
  assert.equal(join.input.mode, 'profile')
  assert.equal(join.input.profileId, 'studio')
  assert.equal(join.input.username, 'studio')
  assert.equal(join.input.rememberRevision, undefined)
}

export async function checkHomeManagement(page, url) {
  const friday = await openHome(page, url, true)
  const dialog = page.getByRole('dialog')
  await button(friday, 'Manage Friday Games').click()
  await button(dialog, 'Disconnect').click()
  await button(friday, 'Connect').click()
  await button(friday, 'Open').waitFor()
  const direct = await page.evaluate(() => window.actions.at(-1))
  assert.equal(direct.expectedUserId, 't')
  assert.equal(direct.input.mode, 'linkedProfile')
  assert.equal(direct.input.profileId, 'primary')
  assert.equal(direct.input.defaultRevision, undefined)
  await button(friday, 'Manage Friday Games').click()
  await button(dialog, 'Rename on this computer…').click()
  await dialog.getByLabel('Name', { exact: true }).fill('Friday Club')
  await button(dialog, 'Save').click()
  const manage = button(page, 'Manage Friday Club')
  await manage.click()
  await button(dialog, 'Remove from this computer…').click()
  await page.keyboard.press('Escape')
  await manage.click()
  await button(dialog, 'Remove from this computer…').click()
  await button(dialog, 'Remove server').click()
  await page.getByRole('heading', { name: 'Welcome to Sideband' }).waitFor()
  assert.deepEqual(await page.evaluate(() => window.actions.slice(2)), [
    { command: 'rename_on_device', serverId: 'night', name: 'Friday Club' },
    { command: 'remove_server', serverId: 'night', localOnly: true },
  ])
}
