import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'
import { openDock } from './dock.mjs'

export async function checkSyncServers(page, url, snapshot = async () => {}) {
  await page.addInitScript(connectRoom, { roomName: 'Green Room', profileName: 'Alex' })
  await page.goto(url)
  await page.evaluate(() => {
    const bridge = window.__TAURI_INTERNALS__
    const invoke = bridge.invoke
    const server = (name, host) => ({
      name,
      id: '[' + host + ']:443',
      hasPublicIcon: false,
      target: { host, port: 443, httpsPort: 443 },
    })
    const night = server('Night Shift', 'nightshift.example')
    const friday = server('Friday Games', 'fridaygames.example')
    const options = {
      profileId: 'primary',
      profileName: 'Alex',
      thisDevice: 'Gaming PC',
      otherDevices: ['MacBook'],
      servers: [night, friday],
      available: [night],
      stored: [],
      unchecked: 1,
    }
    window.deletes = 0
    bridge.invoke = async (command, args) => {
      if (command === 'sync_server_list')
        return structuredClone({
          ...options,
          stopped: !options.servers.length,
          chosen: options.servers[0] ?? null,
        })
      if (command === 'profile_sync_status')
        return {
          server: options.servers[0]?.name ?? null,
          reached: true,
          pending: false,
          servers: options.servers.map((server) => ({
            server,
            current: server === night,
            reach: 'available',
          })),
        }
      if (command === 'remove_sync_server') {
        const row = options.servers.find((s) => s.id === args.serverId)
        options.servers = options.servers.filter((s) => s !== row)
        options.stored.unshift(row)
        return
      }
      if (command === 'review_sync_copy') return 'revision'
      if (command === 'delete_sync_copy') {
        window.deletes++
        if (window.deletes === 1) throw new Error('offline')
        options.stored = options.stored.filter((s) => s.id !== args.serverId)
        return
      }
      return invoke(command, args)
    }
  })
  await (await openDock(page)).click()
  const settings = page.getByRole('dialog', { name: 'Settings', exact: true })
  const button = (name) => settings.getByRole('button', { name, exact: true })
  const picker = settings.getByRole('combobox', { name: 'Settings section' })
  await settings.waitFor()
  if (await picker.isVisible()) await picker.selectOption({ label: 'Profile sync' })
  else await button('Profile sync').click()
  await button('Manage Night Shift').waitFor()
  const actions = settings.locator('.sync-footer.peers .button')
  assert.deepEqual(
    await actions.evaluateAll((nodes) => nodes.map((el) => el.offsetHeight)),
    [36, 36],
  )
  const sizes = await actions.evaluateAll((nodes) => nodes.map((el) => el.offsetWidth))
  assert.equal(sizes[0], sizes[1])
  await snapshot('sync')
  await button('Manage Night Shift').click()
  await button('Back to servers').click()
  await button('Manage Friday Games').click()
  await snapshot('remove')
  await button('Remove server').click()
  await button('Manage Night Shift').click()
  await button('Back up first').waitFor()
  await snapshot('last')
  await button('Turn off sync').click()
  await button('Details Night Shift').waitFor()
  await snapshot('off')
  await button('Details Night Shift').click()
  await button('Delete stored copy…').click()
  await button('Delete copy').waitFor()
  await snapshot('delete')
  await page.keyboard.press('Escape')
  await button('Delete stored copy…').waitFor()
  assert.equal(await page.evaluate(() => window.deletes), 0)
  await button('Delete stored copy…').click()
  await button('Delete copy').click()
  await settings.getByText('Deletion not confirmed').waitFor()
  await button('Try again').click()
  await button('Delete copy').waitFor()
  assert.equal(await page.evaluate(() => window.deletes), 1)
  await button('Delete copy').click()
  await settings.getByText('Night Shift confirmed deletion of its copy.').waitFor()
  await button('Details Friday Games').waitFor()
}
