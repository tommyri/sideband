import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'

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
async function setup(page, url, initial, preferred = false) {
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    serverName: 'Night Shift',
    serverHost: 'nightshift.example',
    firstJoin: !preferred,
    savedProfile: preferred,
    profileName: preferred ? 'Jules' : null,
    startInVoice: false,
    selfSigned: true,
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
}

export async function checkInvitation(page, url) {
  await setup(page, url, direct)
  const find = button(page, 'Find server')
  await page.getByText('Invitation code included').waitFor()
  assert.ok(await find.evaluate((el) => el === document.activeElement))
  await capture(page, 'direct')
  assert.equal(await page.evaluate(() => window.probeRequest), undefined)
  await page.evaluate((link) => window.openAppLink(link), direct)
  await page.evaluate((link) => window.openAppLink(link), web)
  await button(page, 'Keep current').waitFor()
  assert.ok(await button(page, 'Keep current').evaluate((el) => el === document.activeElement))
  await capture(page, 'replace')
  await page.keyboard.press('Escape')
  await page.getByText('nightshift.example', { exact: true }).waitFor()
  await find.press('Enter')
  await page.getByText('Matches your invitation').waitFor()
  await capture(page, 'matched')
  await page.getByLabel('Profile name').fill('Tommy')
  await button(page, 'Continue').click()
  await page.getByLabel('Invite code').waitFor()
  assert.equal(await page.getByLabel('Invite code').inputValue(), code)
  await capture(page, 'confirm')
  assert.equal(await page.evaluate(() => window.trustWrites), 0)
  assert.equal(await page.evaluate(() => window.signInRequest), undefined)
  await button(page, 'Join with profile').click()
  await button(page, 'Open #general').waitFor()
  const request = await page.evaluate(() => window.signInRequest)
  assert.equal(request.inviteCode, code)
  assert.equal(request.invitationIdentity, 'ab'.repeat(32))
  assert.equal(request.httpsPort, 8443)
  assert.equal(
    await page.evaluate(() => JSON.stringify(localStorage)).then((data) => data.includes(code)),
    false,
  )
}

export async function checkAddress(page, url) {
  await setup(page, url, null)
  const field = page.getByLabel('Server address or invitation')
  await field.fill('nightshift.example')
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
  await setup(page, url, direct, true)
  await page.getByText('Invitation code included').waitFor()
  assert.equal(await page.evaluate(() => window.signInRequest), undefined)
  await page.evaluate(() => (window.failProbe = 'invitation_mismatch'))
  await button(page, 'Find server').click()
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
  const pairing = page.getByRole('dialog', { name: 'Profile and devices' })
  await pairing.getByLabel('Name of this computer').fill('Gaming desktop')
  await page.evaluate((link) => window.openAppLink(link), direct)
  assert.equal(await pairing.getByLabel('Name of this computer').inputValue(), 'Gaming desktop')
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
