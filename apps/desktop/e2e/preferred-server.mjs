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
  await page.getByText('Connect when you’re ready.').waitFor()
  assert.deepEqual(await requests('connect'), [])
  await button('Personal settings').click()
  await button('Startup').click()
  const manual = button(/Choose manually/)
  const friday = button(/Friday Games Tommy/)
  const night = button(/Night Shift Tommy/)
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
  await page.getByText('Can’t reach Night Shift.').waitFor()
  await button('Try again').click()
  await page.getByText('Unlock Tommy to continue.').waitFor()
  await button('Try again').click()
  await page.getByText('Night Shift’s certificate changed.').waitFor()
  await button('Cancel').click()
  await page.getByText('Verify Night Shift before connecting.').waitFor()
  await button('Review fingerprint').click()
  await button('Trust and connect').waitFor()
  assert.ok(await button('Trust and connect').isDisabled())
  await page.keyboard.press('Escape')
  await page.getByText('Night Shift’s certificate changed.').waitFor()
  assert.deepEqual(await requests('approve_fingerprint'), [])
  await button('Review fingerprint').click()
  await page.getByLabel('I compared the fingerprint and it matches.').check()
  await button('Trust and connect').click()
  await button('Open #general').waitFor()
  const startup = page.getByRole('checkbox', {
    name: 'Connect to Night Shift when Sideband starts',
  })
  assert.ok(await startup.isChecked())
  const attempts = await requests('connect')
  assert.equal(attempts.length, 5)
  assert.ok(
    attempts.every(
      ({ input }) => input.profileId === 'primary' && input.startup.userId === 'jules',
    ),
  )
  assert.equal((await requests('approve_fingerprint')).length, 1)
  // A later cold launch now succeeds without reviewing trust or opening a conversation.
  await page.evaluate(() => sessionStorage.setItem('recovered', 'true'))
  await page.reload()
  await button('Open #general').waitFor()
  assert.equal((await requests('connect')).length, 1)
  assert.deepEqual(await requests('approve_fingerprint'), [])
  assert.ok(await startup.isChecked())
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
  await startup.uncheck()
  await page.reload()
  await page.getByText('Connect when you’re ready.').waitFor()
  assert.deepEqual(await requests('connect'), [])
}
