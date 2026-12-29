import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'

export async function checkPreferredServer(page, url) {
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    savedProfile: true,
    startInVoice: false,
    profileName: 'Tommy',
    extraServers: 1,
  })
  await page.addInitScript(() => {
    const base = window.__TAURI_INTERNALS__.invoke
    window.requests = []
    window.__TAURI_INTERNALS__.invoke = async (command, args, options) => {
      window.requests.push({ command, args })
      if (command === 'get_snapshot') {
        const snapshot = await base(command, args, options)
        const [night, friday] = snapshot.servers
        friday.label = 'Friday Games'
        friday.host = 'friday.example'
        // The synchronized default is independent from the startup preference.
        night.profileSelection = {
          defaultId: 'another',
          revision: 'synced',
          memberships: [
            ...night.profileSelection.memberships,
            { profileId: 'another', userId: 'sam', name: 'Sam' },
          ],
        }
        return snapshot
      }
      if (command === 'connect' && !sessionStorage.getItem('recovered')) {
        switch (window.requests.filter((r) => r.command === 'connect').length) {
          case 1:
            return new Promise((resolve) => {
              window.lateReply = () =>
                resolve({ serverId: 'night', label: 'Late', status: { kind: 'connected' } })
            })
          case 2:
            throw { code: 'timeout' }
          case 3:
            throw { code: 'profile_locked' }
          case 4:
            throw {
              code: 'fingerprint_changed',
              fingerprint: 'c019652e8b12a1d4036e3c89eb6d4742012fd7a22535a15d8bd4c25ea99c34ca',
              previousFingerprint: '01'.repeat(32),
            }
        }
      }
      if (command === 'disconnect') return
      return base(command, args, options)
    }
  })
  const button = (name) => page.getByRole('button', { name, exact: typeof name === 'string' })
  const requests = (command) =>
    page.evaluate(
      (name) => window.requests.filter((r) => r.command === name).map((r) => r.args),
      command,
    )
  await page.goto(url)
  await page.getByRole('heading', { name: 'Your servers' }).waitFor()
  assert.deepEqual(await requests('connect'), [])
  await button('Settings').click()
  await button('Startup and closing').click()
  const manual = button(/Show Home/)
  const friday = button(/Friday Games Start on Welcome as Tommy/)
  const night = button(/Night Shift Start on Welcome as Tommy/)
  assert.equal(await manual.getAttribute('aria-pressed'), 'true')
  await friday.click()
  await manual.click()
  await manual.press('Tab')
  assert.ok(await night.evaluate((node) => node === document.activeElement))
  await night.press('Enter')
  assert.equal(await night.getAttribute('aria-pressed'), 'true')
  assert.equal(await friday.getAttribute('aria-pressed'), 'false')
  await page.keyboard.press('Escape')
  await button('Friday Games').click()
  await page.getByText('Sideband will open Night Shift as Tommy next time you start it.').waitFor()
  assert.deepEqual(await requests('connect'), [])
  await page.reload()
  await page.getByText('Opening Night Shift as Tommy…').waitFor()
  const [first] = await requests('connect')
  assert.equal(first.input.profileId, 'primary')
  assert.equal(first.input.startup.userId, 'jules')
  assert.equal(first.input.defaultRevision, undefined)
  await page.keyboard.press('Escape')
  await page.getByText('Automatic connection cancelled.').waitFor()
  await page.evaluate(() => window.lateReply())
  assert.deepEqual(await requests('disconnect'), [
    { serverId: 'night', startupAttempt: first.input.startup.attempt },
  ])
  await button('Connect as Tommy').click()
  await page.getByText('We couldn’t connect at startup').waitFor()
  await button('Summary for host').click()
  const summary = page.getByLabel('Host summary')
  assert.match(await summary.innerText(), /Automatic startup/)
  assert.doesNotMatch(await summary.innerText(), /Tommy|Night Shift|nightshift|primary|jules/i)
  await page.keyboard.press('Escape')
  assert.equal((await requests('connect')).length, 2)
  await button('Try again').click()
  await page.getByText('Unlock Tommy to continue.').waitFor()
  await button('Try again').click()
  await page.getByText('Night Shift’s identity changed').waitFor()
  await button('Stay disconnected').click()
  await page.getByText('You’re disconnected').waitFor()
  await button('Review change').click()
  await page.getByText('This server’s identity changed').waitFor()
  assert.equal(await page.getByText('Saved fingerprint').count(), 0)
  await button('Security details').click()
  await page.getByText('Saved fingerprint').waitFor()
  await page.keyboard.press('Escape')
  await page.getByText('This server’s identity changed').waitFor()
  await page.keyboard.press('Escape')
  await page.getByText('You’re disconnected').waitFor()
  assert.deepEqual(await requests('approve_fingerprint'), [])
  const attempts = await requests('connect')
  assert.equal(attempts.length, 4)
  assert.ok(
    attempts.every(
      ({ input }) => input.profileId === 'primary' && input.startup.userId === 'jules',
    ),
  )
  // The operator restores the old identity before a later cold launch.
  await page.evaluate(() => sessionStorage.setItem('recovered', 'true'))
  await page.reload()
  await button('Open #general').waitFor()
  assert.equal((await requests('connect')).length, 1)
  assert.deepEqual(await requests('approve_fingerprint'), [])
  await button('Startup settings').click()
  assert.equal(await night.getAttribute('aria-pressed'), 'true')
  for (const command of [
    'join_voice',
    'chat_snapshot',
    'chat_action',
    'start_screen_share',
    'open_stream_viewer',
    'test_audio',
  ]) {
    assert.deepEqual(await requests(command), [])
  }
  await manual.click()
  await page.reload()
  await page.getByRole('heading', { name: 'Your servers' }).waitFor()
  assert.deepEqual(await requests('connect'), [])
}

export async function checkSavedRetry(page, url) {
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    savedProfile: true,
    startInVoice: false,
    profileName: 'Tommy',
  })
  await page.addInitScript(() => {
    const bridge = window.__TAURI_INTERNALS__
    const invoke = bridge.invoke
    window.reconnects = []
    bridge.invoke = async (command, args, options) => {
      if (command === 'connect') {
        window.reconnects.push(args.input)
        if (window.reconnects.length === 1) throw { code: 'timeout', message: 'private-host:443' }
      }
      const value = await invoke(command, args, options)
      if (command === 'get_snapshot') value.servers[0].profileSelection.defaultId = 'primary'
      return value
    }
  })
  const button = (name) => page.getByRole('button', { name, exact: true })
  await page.goto(url)
  await button('Night Shift').click()
  await button('Connect as Tommy').click()
  await page.getByText('We couldn’t reconnect in time').waitFor()
  await button('Summary for host').click()
  const summary = await page.getByLabel('Host summary').textContent()
  assert.match(summary, /Reconnect to saved server/)
  assert.doesNotMatch(summary, /Tommy|nightshift|private-host|jules|443/i)
  if (process.env.PROFILE_ACCESS_SHOT)
    await page.screenshot({
      path: process.env.PROFILE_ACCESS_SHOT + '/saved-' + page.viewportSize().width + '.png',
    })
  await page.keyboard.press('Escape')
  assert.equal(await page.evaluate(() => window.reconnects.length), 1)
  await button('Try again').click()
  await button('Open #general').waitFor()
  const attempts = await page.evaluate(() => window.reconnects)
  assert.equal(attempts.length, 2)
  assert.equal(attempts[0].profileId, 'primary')
  assert.deepEqual(attempts[0], attempts[1])
}
