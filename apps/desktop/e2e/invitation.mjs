import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'
import { invitationPage } from './web-invitation.mjs'

const code = 'Qj5aBXoMRZ0rjx2-D4_Gww'
const bytes = Buffer.concat([Buffer.from(code, 'base64url'), Buffer.alloc(32, 0xab)])
const direct =
  'sideband://join?address=nightshift.example&https=8443#s.' + bytes.toString('base64url')
const web = 'sideband://join?address=studio.example#p.' + code

const button = (page, name) => page.getByRole('button', { name, exact: true })
const capture = async (page, name) => {
  if (process.env.PROFILE_ACCESS_SHOT) {
    await page.evaluate(() => document.fonts.ready.then(() => true))
    await page.screenshot({
      path: process.env.PROFILE_ACCESS_SHOT + '/' + name + '-' + page.viewportSize().width + '.png',
    })
  }
}
async function setup(page, url, initial, { preferred = false, selfSigned = true } = {}) {
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    serverName: 'Night Shift',
    serverHost: 'nightshift.example',
    firstJoin: !preferred,
    savedProfile: preferred,
    profileName: preferred ? 'Jules' : null,
    startInVoice: false,
    selfSigned,
    registrationMode: 'invite',
  })
  await page.addInitScript(
    ({ initial, preferred }) => {
      if (preferred)
        localStorage.setItem(
          'sideband.startup',
          JSON.stringify({ serverId: 'night', profileId: 'primary', userId: 'jules' }),
        )
      const bridge = window.__TAURI_INTERNALS__
      const base = bridge.invoke
      window.trustWrites = 0
      bridge.invoke = async (command, args, options) => {
        if (command === 'current_app_link') {
          await new Promise((resolve) => setTimeout(resolve, 60))
          return initial
        }
        if (command === 'approve_fingerprint') window.trustWrites++
        if (command === 'probe_server' && window.failProbe) throw { code: window.failProbe }
        return base(command, args, options)
      }
    },
    { initial, preferred },
  )
  await page.goto(url)
  if (!initial && !preferred)
    await page.getByRole('main').getByRole('button', { name: 'Join a server' }).click()
}

export async function checkWebHandoff(page, url) {
  const viewport = page.viewportSize()
  const running = viewport.width === 760
  const host = 'nightshift.example'
  const target = running
    ? { host, port: 9987, httpsPort: 8443 }
    : { host, port: 443, httpsPort: 443 }
  const origin = running ? `https://${host}:8443` : `https://${host}`
  const { page: landing } = await invitationPage(page.context().browser(), { viewport })
  let launch
  try {
    await landing.goto(origin + '/join#' + (running ? '9987:' : '') + code)
    // Intercept only the external application launch. The server page generates
    // the actual URL and still requires an explicit click.
    await landing.evaluate(() => {
      window.openSideband = (link) => (window.launched = link)
    })
    await button(landing, 'Open Sideband').click()
    launch = await landing.evaluate(() => window.launched)
  } finally {
    await landing.context().close()
  }
  // Some URI serializers supply a root path for a bare authority.
  const delivered = launch.replace('://join?', '://join/?')
  await setup(page, url, running ? null : delivered, { selfSigned: false })
  if (running) {
    await page.getByLabel('Server address or invitation').waitFor()
    await page.evaluate((link) => window.openAppLink(link), delivered)
  }
  await page.getByText('Invitation code included').waitFor()
  await page.getByText(host, { exact: true }).waitFor()
  await page.getByText(`Voice port ${target.port} · HTTPS port ${target.httpsPort}`).waitFor()
  assert.equal(await page.evaluate(() => window.probeRequest), undefined)
  await capture(page, 'web-review')
  await button(page, 'Check server').click()
  await page.getByText('Verified domain').waitFor()
  assert.deepEqual(await page.evaluate(() => window.probeRequest), target)
  assert.equal(await page.evaluate(() => window.probeIdentity), 'public')
  await page.getByLabel('Profile name').fill('Tommy')
  await page.getByLabel('Username on Night Shift').fill('nightowl')
  assert.equal(await page.evaluate(() => window.signInRequest), undefined)
  await button(page, 'Join Night Shift').click()
  await button(page, 'Open #general').waitFor()
  const request = await page.evaluate(() => window.signInRequest)
  assert.deepEqual({ host: request.host, port: request.port, httpsPort: request.httpsPort }, target)
  assert.equal(request.invitationIdentity, 'public')
  assert.equal(request.inviteCode, code)
  assert.equal(await page.evaluate(() => window.trustWrites), 0)
}

async function checkProfileActions(page, username, join) {
  const actions = [join, button(page, 'I already have a profile'), button(page, 'Back')]
  const bounds = () => Promise.all(actions.map((action) => action.boundingBox()))
  const viewport = page.viewportSize()
  const checkRow = async () => {
    const row = await bounds()
    assert.equal((await username.boundingBox()).height, 42)
    for (const [index, box] of row.entries()) {
      assert.equal(box.height, 42)
      assert.equal(box.y, row[0].y)
      assert.ok(box.y + box.height <= page.viewportSize().height)
      if (index) assert.equal(box.x - row[index - 1].x - row[index - 1].width, 8)
    }
    return row
  }
  await checkRow()
  if (viewport.width !== 760) return
  // 760 × 600 in the webview at 125% interface size.
  await page.setViewportSize({ width: 608, height: 480 })
  const row = await checkRow()
  const inForm = (control) =>
    control.evaluate((el) => {
      const scroll = el.closest('.join-scroll').getBoundingClientRect()
      const rect = el.getBoundingClientRect()
      return rect.top >= scroll.top && rect.bottom <= scroll.bottom
    })
  const remember = page.getByRole('checkbox', { name: 'Remember this profile for Night Shift' })
  assert.ok(!(await inForm(remember)))
  await capture(page, 'confirm')
  await username.fill('night owl')
  const alert = page.getByRole('alert').filter({ hasText: 'Usernames can’t contain spaces.' })
  await alert.waitFor()
  assert.ok(await inForm(alert))
  assert.ok(await join.isDisabled())
  await capture(page, 'validation-live')
  await username.fill('nightowl')
  await page.keyboard.press('Tab')
  assert.ok(await inForm(button(page, 'Edit')))
  await page.keyboard.press('Tab')
  assert.ok(await remember.evaluate((el) => el === document.activeElement))
  assert.ok(await inForm(remember))
  assert.deepEqual(await bounds(), row)
  await capture(page, 'scrolled')
  await page.keyboard.press('Tab')
  assert.ok(await join.evaluate((el) => el === document.activeElement))
  assert.equal(await username.inputValue(), 'nightowl')
  await page.setViewportSize(viewport)
}

export async function checkInvitation(page, url) {
  await setup(page, url, direct)
  const review = button(page, 'Check server')
  await page.getByText('Invitation code included').waitFor()
  assert.ok(await review.evaluate((el) => el === document.activeElement))
  assert.equal(await review.innerText(), 'Check server')
  await page.getByText('Check the server’s identity before choosing a profile.').waitFor()
  await capture(page, 'direct')
  assert.equal(await page.evaluate(() => window.probeRequest), undefined)
  await page.evaluate((link) => window.openAppLink(link), direct)
  await page.evaluate((link) => window.openAppLink(link), web)
  await button(page, 'Keep current').waitFor()
  assert.ok(await button(page, 'Keep current').evaluate((el) => el === document.activeElement))
  await capture(page, 'replace')
  await page.keyboard.press('Escape')
  await page.getByText('nightshift.example', { exact: true }).waitFor()
  // Measure the normal route from an already open link, after exercising
  // replacement. Keep the compact keyboard path and desktop pointer path.
  const keyboard = page.viewportSize().width === 760
  const activate = (control) => (keyboard ? control.press('Enter') : control.click())
  await activate(review)
  await page.getByText('Matches your invitation').waitFor()
  await capture(page, 'matched')
  const name = page.getByLabel('Profile name')
  const username = page.getByLabel('Username on Night Shift')
  const join = button(page, 'Join Night Shift')
  assert.ok(await name.evaluate((el) => el === document.activeElement))
  await name.fill('Tommy')
  if (keyboard) {
    await page.keyboard.press('Tab')
    assert.ok(await username.evaluate((el) => el === document.activeElement))
  }
  assert.equal(await username.inputValue(), '')
  assert.ok(await join.isDisabled())
  assert.equal(await page.getByLabel('Invite code').count(), 0)
  await username.fill('nightowl')
  assert.ok(await join.isEnabled())
  await checkProfileActions(page, username, join)
  await username.fill('👨‍💻🔥')
  assert.ok(await join.isDisabled())
  await username.fill('A\u030ase🌸')
  assert.ok(await join.isEnabled())
  await page.getByText('3–32 letters, numbers, emoji, underscores or dots.').waitFor()
  await capture(page, 'confirm')
  assert.equal(await page.evaluate(() => window.trustWrites), 0)
  assert.equal(await page.evaluate(() => window.signInRequest), undefined)
  if (keyboard) await username.press('Enter')
  else await join.click()
  await button(page, 'Open #general').waitFor()
  const request = await page.evaluate(() => window.signInRequest)
  assert.equal(request.username, 'Åse🌸')
  assert.equal(request.inviteCode, code)
  assert.equal(request.invitationIdentity, 'ab'.repeat(32))
  assert.equal(request.httpsPort, 8443)
  assert.equal(
    await page.evaluate(() => JSON.stringify(localStorage)).then((data) => data.includes(code)),
    false,
  )
  await activate(button(page, 'Open #general'))
  const editor = page.getByRole('textbox', { name: 'Message', exact: true })
  const reminder = page.getByRole('complementary', { name: 'Profile backup' })
  await editor.fill('See you in Green Room')
  assert.ok(await reminder.isHidden())
  if (keyboard) await editor.press('Enter')
  else await button(page, 'Send').click()
  await reminder.waitFor()
  await page.getByText('See you in Green Room', { exact: true }).waitFor()
  const { messagesSent, audioTests } = await page.evaluate(() => window.compactCall)
  assert.equal(messagesSent.length, 1)
  assert.equal(audioTests, 0)
  assert.equal(await page.evaluate(() => window.rejoinRequest), undefined)
}

export async function checkProfileRetry(page, url) {
  await setup(page, url, direct)
  await page.evaluate(() => {
    const bridge = window.__TAURI_INTERNALS__
    const base = bridge.invoke
    window.creations = 0
    window.attempts = 0
    bridge.invoke = async (command, args, options) => {
      if (command === 'create_local_profile' && ++window.creations === 1)
        throw { code: 'profile_locked' }
      if (command === 'connect') {
        if (++window.attempts === 1) throw { code: 'server_6' }
        if (window.attempts === 2) throw { code: 'server_4', message: 'Invalid invite' }
      }
      return base(command, args, options)
    }
  })
  await page.getByText('Invitation code included').waitFor()
  await button(page, 'Check server').click()
  await page.getByLabel('Profile name').fill('Tommy')
  const username = page.getByLabel('Username on Night Shift')
  const invite = page.getByLabel('Invite code')
  const join = button(page, 'Join Night Shift')
  await username.fill('night owl')
  assert.ok(await join.isDisabled())
  await capture(page, 'validation-live')
  await username.fill('owl')
  await button(page, 'Edit').click()
  assert.ok(await invite.evaluate((el) => el === document.activeElement))
  assert.equal(await invite.inputValue(), code)
  await capture(page, 'editing-live')
  await button(page, 'Done').click()
  await join.click()
  await page.getByText(/Unlock your system keyring/).waitFor()
  await capture(page, 'locked-live')
  await join.click()
  // The profile now exists locally. Retries use the existing-profile action.
  const retry = button(page, 'Join with profile')
  await page.getByText(/already taken/).waitFor()
  assert.ok(await username.evaluate((el) => el === document.activeElement))
  assert.ok(await retry.isDisabled())
  await capture(page, 'taken-live')
  await username.fill('nightowl')
  await username.press('Enter')
  await invite.waitFor()
  assert.ok(await invite.evaluate((el) => el === document.activeElement))
  assert.equal(await invite.inputValue(), code)
  assert.ok(await retry.isDisabled())
  await capture(page, 'rejected-live')
  await invite.fill('replacement')
  await invite.press('Enter')
  await button(page, 'Open #general').waitFor()
  const { creations, attempts, signInRequest } = await page.evaluate(() => ({
    creations: window.creations,
    attempts: window.attempts,
    signInRequest: window.signInRequest,
  }))
  assert.equal(creations, 2) // Locked once, then created once.
  assert.equal(attempts, 3)
  assert.equal(signInRequest.username, 'nightowl')
  assert.equal(signInRequest.inviteCode, 'replacement')
  assert.equal(signInRequest.invitationIdentity, 'ab'.repeat(32))
}

export async function checkAddress(page, url) {
  await setup(page, url, null)
  const field = page.getByLabel('Server address or invitation')
  await field.fill('nightshift.example')
  assert.ok(await button(page, 'Find server').isEnabled())
  await capture(page, 'manual-address')
  await field.press('Enter')
  await page.getByText('Trust this server?').waitFor()
  await capture(page, 'trust')
  await button(page, 'Security details').click()
  await capture(page, 'details')
  await page.keyboard.press('Escape')
  assert.equal(await field.inputValue(), 'nightshift.example')
  assert.equal(await page.evaluate(() => window.trustWrites), 0)
  await field.press('Enter')
  await button(page, 'Trust and continue').click()
  await page.getByText('Trusted on this computer').waitFor()
  assert.equal(await page.evaluate(() => window.trustWrites), 1)
  assert.equal(await page.evaluate(() => window.signInRequest), undefined)
}
export async function checkStartupLink(page, url) {
  await setup(page, url, direct, { preferred: true })
  await page.getByText('Invitation code included').waitFor()
  assert.equal(await page.evaluate(() => window.signInRequest), undefined)
  await page.evaluate(() => (window.failProbe = 'invitation_mismatch'))
  await button(page, 'Check server').click()
  await page.getByText('The server doesn’t match your invite').waitFor()
  await capture(page, 'mismatch')
  await button(page, 'Back').click()
  await page.keyboard.press('Escape')
  assert.equal(await page.evaluate(() => window.signInRequest), undefined)
  assert.equal(
    await page.evaluate(() => JSON.parse(localStorage.getItem('sideband.startup')).serverId),
    'night',
  )
}

export async function checkPairingFirst(page, url) {
  await setup(page, url, 'sideband://pair?relay=relay.example#ABCD')
  const pairing = page.getByRole('dialog', { name: 'Use an existing profile' })
  await pairing.getByLabel('Name this computer').fill('Gaming desktop')
  await page.evaluate((link) => window.openAppLink(link), direct)
  assert.equal(await pairing.getByLabel('Name this computer').inputValue(), 'Gaming desktop')
  assert.equal(await page.getByText('Invitation code included').count(), 0)
  await page.keyboard.press('Escape')
  await page.getByText('Invitation code included').waitFor()
  assert.equal(await page.evaluate(() => window.probeRequest), undefined)
  await button(page, 'Cancel').click()
  const field = page.getByLabel('Server address or invitation')
  assert.equal(await field.inputValue(), '')
  await page.evaluate(() =>
    window.openAppLink('sideband://join?address=games.example#s.privatetest'),
  )
  await page.getByText(/This link is incomplete or invalid/).waitFor()
  assert.equal(await field.inputValue(), '')
  assert.equal(await page.getByText(/privatetest/).count(), 0)
}

// The failed HTTPS request can contain the full URL. Neither its text nor
// surrounding invitation fields may reach the clipboard or manual selection.
export async function checkConnectionHelp(page, url) {
  await setup(page, url, direct)
  await page.evaluate((link) => {
    const bridge = window.__TAURI_INTERNALS__
    const base = bridge.invoke
    window.probes = 0
    window.creations = 0
    window.logins = []
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: {
        writeText: async (text) => {
          if (window.copied) throw new Error('Clipboard unavailable')
          window.copied = text
        },
      },
    })
    bridge.invoke = async (command, args, options) => {
      if (command === 'test_build_identity')
        return {
          commit: '3ecee3b' + 'f'.repeat(33),
          version: '0.1.3',
          target: 'x86_64-pc-windows-msvc',
        }
      if (command === 'probe_server' && ++window.probes === 1)
        throw { code: 'server_details', message: link, detail: 'C:\\Users\\private' }
      if (command === 'create_local_profile') window.creations++
      if (command === 'connect') {
        window.logins.push(args.input)
        if (window.logins.length === 1) throw { code: 'connection_lost', message: link }
      }
      return base(command, args, options)
    }
  }, direct)
  const trigger = button(page, 'Summary for host')
  const retry = button(page, 'Try again')
  const preview = page.getByLabel('Host summary')
  const focused = (control) => control.evaluate((el) => el === document.activeElement)
  await button(page, 'Check server').click()
  await page.getByRole('alert').filter({ hasText: 'We couldn’t load the server details' }).waitFor()
  await capture(page, 'connection-details')
  assert.ok(await focused(retry))
  await page.keyboard.press('Tab')
  assert.ok(await focused(trigger))
  await page.keyboard.press('Enter')
  await page.getByText(/Sideband 0.1.3/).waitFor()
  assert.ok(await focused(page.getByRole('heading', { name: 'Summary for your host' })))
  const expected =
    'Sideband 0.1.3  ·  3ecee3b  ·  Windows\nStep    Find server\nThe server answered, but its details didn’t load.'
  assert.equal(await preview.textContent(), expected)
  await capture(page, 'connection-summary')
  await button(page, 'Copy summary').click()
  await page.getByText(/Copied. Paste the summary/).waitFor()
  assert.equal(await page.evaluate(() => window.copied), expected)
  await button(page, 'Copy summary').click()
  await page.getByText(/Clipboard blocked/).waitFor()
  assert.equal(await page.evaluate(() => getSelection().toString()), expected)
  await capture(page, 'connection-blocked')
  await page.keyboard.press('Escape')
  await trigger.waitFor()
  assert.ok(await focused(trigger))
  assert.equal(await page.evaluate(() => window.probes), 1)
  assert.equal(await page.evaluate(() => window.trustWrites), 0)
  await retry.click()
  await page.getByLabel('Profile name').fill('Tommy')
  await page.getByLabel('Username on Night Shift').fill('nightowl')
  await button(page, 'Join Night Shift').click()
  await page.getByText('We lost the connection while joining').waitFor()
  await capture(page, 'connection-retry')
  await trigger.click()
  assert.match(await preview.textContent(), /Join with profile/)
  assert.doesNotMatch(await preview.textContent(), /Night Shift|nightowl|Tommy|sideband:\/\//i)
  await button(page, 'Back').click()
  assert.equal(await page.getByLabel('Username on Night Shift').inputValue(), 'nightowl')
  await retry.click()
  await button(page, 'Open #general').waitFor()
  const [first, next] = await page.evaluate(() => window.logins)
  assert.equal(first.inviteCode, code)
  assert.deepEqual(first, next)
  assert.equal(await page.evaluate(() => window.creations), 1)
}
