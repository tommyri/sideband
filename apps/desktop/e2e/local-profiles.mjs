import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'
import { openDock } from './dock.mjs'

export async function checkLocalProfiles(page, url) {
  await page.addInitScript(connectRoom, { roomName: 'Green Room', profileName: 'Gaming PC' })
  await page.goto(url)
  await page.evaluate(() => {
    const bridge = window.__TAURI_INTERNALS__
    const invoke = bridge.invoke
    const create = (id, name, username) => ({
      id,
      name,
      photo: null,
      devices: ['Gaming PC'],
      memberships: [{ serverId: 'night', name: 'Night Shift', username }],
      connected: [],
      unsynced: true,
    })
    let profiles = [create('primary', 'Gaming PC', 'alex.pc')]
    window.actions = []
    bridge.invoke = async (command, args) => {
      if (command === 'local_profiles') return { profiles, revision: 'v' + profiles.length }
      if (command === 'pair_join')
        return { kind: 'compare', device: 'Gaming PC', phrase: 'maple · lantern · river' }
      if (command === 'pair_update') {
        if (args.action === 'check') return { kind: 'ready' }
        if (args.action === 'install') {
          profiles = [
            {
              ...create('mac', 'Alex', 'alex'),
              devices: ['Gaming PC', 'MacBook'],
              connected: ['night'],
            },
            ...profiles,
          ]
          return { kind: 'linked', name: 'Alex' }
        }
      }
      if (command === 'remove_local_profile') {
        window.actions.push(args)
        profiles = profiles
          .filter((p) => p.id !== args.profileId)
          .map((p) => ({ ...p, connected: [] }))
        return
      }
      if (command === 'get_snapshot') {
        const snapshot = await invoke(command, args)
        snapshot.servers[0].profileSelection.memberships = profiles.map((p) => ({
          profileId: p.id,
          userId: p.id,
          name: p.name,
          username: p.memberships[0].username,
        }))
        return snapshot
      }
      if (command === 'set_server_default') window.actions.push(args)
      return invoke(command, args)
    }
  })
  await (await openDock(page)).click()
  const settings = page.getByRole('dialog', { name: 'Settings', exact: true })
  const button = (name) => settings.getByRole('button', { name, exact: true })
  const shot = async (name) => {
    if (process.env.LOCAL_PROFILES_SHOT)
      await page.screenshot({
        path:
          process.env.LOCAL_PROFILES_SHOT + '/' + name + '-' + page.viewportSize().width + '.png',
      })
  }
  await button('Profile and devices').click()
  await button('Link this computer').click()
  await settings
    .getByLabel('Sync server or private link')
    .fill('sideband://pair?relay=nightshift.example#ABCDE-FGHIJ-KLMNO-PQRST-UVWXY-Z')
  await button('Continue').click()
  await settings.getByText('maple · lantern · river').waitFor()
  await button('Finish linking').click()
  await button('Manage Alex').waitFor()
  await shot('both')
  assert.equal(await button('Choose').count(), 0)
  await page.keyboard.press('Escape')
  await settings.waitFor({ state: 'hidden' })
  await page.getByRole('button', { name: 'Sideband', exact: true }).click()
  await page.getByRole('button', { name: /Default profile for Night Shift/ }).click()
  await page
    .getByRole('dialog')
    .getByRole('button', { name: /Alex @alex/ })
    .click()
  await page.getByRole('dialog').waitFor({ state: 'hidden' })
  await page
    .getByRole('article', { name: 'Night Shift' })
    .getByRole('button', { name: 'Open', exact: true })
    .click()
  // Opening via the connected account must not pin later Manage actions to it.
  await openDock(page)
  await page.getByRole('button', { name: /^Open profile for / }).click()
  await page.getByRole('button', { name: 'Manage profile' }).click()
  await settings.getByRole('heading', { name: 'Gaming PC', exact: true }).waitFor()
  await button('Back').click()
  await button('Manage Alex').click()
  await settings.getByRole('heading', { name: 'Alex', exact: true }).waitFor()
  await shot('manage')
  await button('Remove from this computer').click()
  await settings.getByText('Connected to Night Shift').waitFor()
  assert.equal(await button('Remove locally').count(), 0)
  await button('Back to profile').click()
  await button('Back').click()
  for (const name of ['Gaming PC', 'Alex']) {
    await button('Manage ' + name).click()
    await button('Remove from this computer').click()
    const field = settings.getByLabel('Type ' + name + ' to confirm')
    await field.fill(name.toLowerCase())
    assert.ok(await button('Remove locally').isDisabled())
    await page.keyboard.press('Escape')
    await button('Remove from this computer').click()
    assert.equal(await field.inputValue(), '')
    await shot('remove' + name.replace(' ', ''))
    await field.fill(name)
    await button('Remove locally').click()
  }
  await button('Create profile').waitFor()
  assert.deepEqual(await page.evaluate(() => window.actions), [
    { serverId: 'night', profileId: 'mac', revision: 'initial' },
    { profileId: 'primary', name: 'Gaming PC', revision: 'v2' },
    { profileId: 'mac', name: 'Alex', revision: 'v1' },
  ])
  await shot('empty')
  for (const [width, height] of [
    [1440, 900],
    [1152, 720],
    [760, 600],
    [608, 480],
  ]) {
    await page.setViewportSize({ width, height })
    const sizes = await settings.locator('.local-actions button').evaluateAll((buttons) =>
      buttons.map((b) => {
        const { x, y, width, height } = b.getBoundingClientRect()
        return { x, y, width, height, overflow: b.scrollWidth > b.clientWidth }
      }),
    )
    assert.equal(sizes.length, 3)
    for (const [i, b] of sizes.entries()) {
      assert.equal(b.height, 36)
      assert.equal(b.overflow, false)
      assert.ok(Math.abs(b.width - sizes[0].width) < 1)
      if (i) {
        const a = sizes[i - 1]
        if (width >= 1152) assert.ok(Math.abs(b.x - a.x - a.width - 8) < 1 && b.y === a.y)
        else assert.ok(b.x === a.x && b.y - a.y - a.height === 8)
      }
    }
  }
}
