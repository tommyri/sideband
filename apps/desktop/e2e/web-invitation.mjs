import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { test } from './shard.mjs'
import { chromium } from 'playwright'
import { noTouching } from './touching.mjs'

const pageUrl = new URL('../../../crates/ss-server/src/http/join.html', import.meta.url)
const html = readFileSync(pageUrl, 'utf8')
const code = 'NightShiftInviteDemo_Q'
const host = 'nightshift.example'
const download = 'https://download.example.org/download/' + 'a'.repeat(40) + '/'

function hash(tag) {
  const block = html.split(`<${tag}>`)[1].split(`</${tag}>`)[0]
  return `'sha256-${createHash('sha256').update(block).digest('base64')}'`
}

const policy =
  "default-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'; " +
  `script-src ${hash('script')}; style-src ${hash('style')}`

export async function invitationPage(browser, options, install = false) {
  const context = await browser.newContext(options)
  const page = await context.newPage()
  page.setDefaultTimeout(3000)
  const requests = []
  const visits = []
  await context.route('**/*', async (route) => {
    const request = route.request()
    if (request.url() === download) {
      visits.push({ url: request.url(), headers: await request.allHeaders() })
      return route.fulfill({ contentType: 'text/html', body: 'Installation guide' })
    }
    requests.push(request.url())
    return route.fulfill({
      contentType: 'text/html',
      headers: { 'content-security-policy': policy },
      body: html.replace('data-install-link', install ? `href="${download}"` : ''),
    })
  })
  return { page, requests, visits }
}

test('HTTPS invitations hand off only on a guest gesture, using the page origin', async (t) => {
  const browser = noTouching(await chromium.launch())
  t.after(() => browser.close())
  for (const [https, voice, width, height] of [
    [8443, 443, 760, 600],
    [443, 443, 1440, 900],
    [443, 9987, 760, 600],
    [8443, 8443, 1440, 900],
  ]) {
    const { page, requests } = await invitationPage(browser, { viewport: { width, height } })
    const origin = 'https://' + host + (https === 443 ? '' : ':' + https)
    await page.goto(origin + '/join#' + (https === voice ? '' : voice + ':') + code)
    assert.equal(page.url(), origin + '/join')
    assert.equal(await page.locator('#address').innerText(), host)
    assert.equal(await page.locator('#voice').innerText(), String(voice))
    assert.equal(await page.locator('#https').innerText(), String(https))
    assert.ok(!(await page.content()).includes(code))
    const button = page.getByRole('button', { name: 'Open Sideband' })
    assert.ok(await button.isVisible())
    assert.ok((await button.boundingBox()).y < height)

    // Keep the test entirely local, including the custom protocol launch.
    await page.evaluate(() => {
      window.launches = []
      window.openSideband = (url) => window.launches.push(url)
      document.querySelector('button').click()
    })
    assert.deepEqual(await page.evaluate(() => window.launches), [])
    if (width === 760) {
      await page.keyboard.press('Tab')
      await page.keyboard.press('Enter')
    } else {
      await button.click()
    }
    const address = host + (voice === 443 ? '' : '%3A' + voice)
    const splitPort = https === voice ? '' : '&https=' + https
    assert.deepEqual(await page.evaluate(() => window.launches), [
      `sideband://join?address=${address}${splitPort}#p.${code}`,
    ])
    assert.deepEqual(requests, [origin + '/join'])
    await page.context().close()
  }
  const { page, requests } = await invitationPage(browser, { javaScriptEnabled: false })
  await page.goto(`https://${host}/join#${code}`)
  assert.ok(await page.getByText(/Copy the original link/).isVisible())
  assert.ok(await page.getByRole('button').isHidden())
  assert.deepEqual(requests, [`https://${host}/join`])
})

test('a cancelled launch can retry in the original tab without storing the invitation', async (t) => {
  const browser = noTouching(await chromium.launch())
  t.after(() => browser.close())
  const { page, requests } = await invitationPage(browser)
  const landing = `https://${host}:8443/join`
  const original = landing + '#9987:' + code
  const expected = `sideband://join?address=${host}%3A9987&https=8443#p.${code}`
  const open = page.getByRole('button', { name: 'Open Sideband' })
  // Simulate a missing handler or a declined prompt. Neither gives the tab
  // proof of installation. Intercept before the first script on every load.
  await page.addInitScript(() => {
    window.launches = []
    window.addEventListener('DOMContentLoaded', () => {
      window.openSideband = (url) => window.launches.push(url)
    })
  })
  await page.goto(original)
  await open.click()
  const other = await page.context().newPage()
  await other.close()
  await page.bringToFront()
  assert.deepEqual(await page.evaluate(() => window.launches), [expected])
  await open.press('Enter')
  assert.deepEqual(await page.evaluate(() => window.launches), [expected, expected])
  assert.equal(page.url(), landing)
  assert.deepEqual(
    await page.evaluate(async () => [
      history.state,
      window.name,
      localStorage.length,
      sessionStorage.length,
      await indexedDB.databases(),
      await caches.keys(),
    ]),
    [null, '', 0, 0, [], []],
  )
  assert.deepEqual(await page.context().cookies(), [])
  await page.reload()
  assert.ok(await open.isHidden())
  assert.ok(await page.getByText('Reopen the invitation').isVisible())
  assert.ok(await page.getByRole('link').isHidden())
  await page.goto(original)
  await open.waitFor()
  assert.deepEqual(await page.evaluate(() => window.launches), [])
  await open.click()
  assert.deepEqual(await page.evaluate(() => window.launches), [expected])
  assert.deepEqual(requests, [landing, landing])
})

test('invalid fragments and non-public origins cannot launch a handoff', async (t) => {
  const browser = noTouching(await chromium.launch())
  t.after(() => browser.close())
  const { page } = await invitationPage(browser)
  await page.goto(`https://${host}/join#${code}`)
  const button = page.getByRole('button', { name: 'Open Sideband' })
  assert.ok(await button.isVisible())
  // A new fragment can reach the same tab without fetching another page.
  await page.goto(`https://${host}/join#9987:${code}`)
  await page.getByText('9987').waitFor()
  for (const url of [
    `https://${host}/join#host.example:${code}`,
    `https://${host}/join#0080:${code}`,
    `https://${host}/join#443:${code}`,
    `https://${host}/join#65536:${code}`,
    `https://${host}/join#${code.slice(0, -1)}R`,
    `https://${host}/join#${code}&address=other.example`,
    `https://${host}/join?address=other.example#${code}`,
    `https://127.0.0.1/join#${code}`,
    `https://studio.local/join#${code}`,
    `http://${host}/join#${code}`,
  ]) {
    await page.goto(url)
    await page.getByText(/incomplete or invalid/).waitFor()
    assert.ok(await button.isHidden())
    assert.ok(!(await page.content()).includes(code))
  }
})

test('Get Sideband opens only the pinned public revision. Returning requires a new gesture', async (t) => {
  const browser = noTouching(await chromium.launch())
  t.after(() => browser.close())
  const { page, requests, visits } = await invitationPage(
    browser,
    { viewport: { width: 760, height: 600 } },
    true,
  )
  const landing = `https://${host}:8443/join`
  await page.goto(landing + '#9987:' + code)
  await page.evaluate(() => {
    window.launches = []
    window.openSideband = (url) => window.launches.push(url)
  })
  const get = page.getByRole('link', { name: 'Get Sideband' })
  assert.equal(await get.getAttribute('href'), download)
  assert.ok(await get.evaluate((el) => el.getBoundingClientRect().bottom < innerHeight))
  assert.deepEqual(visits, [])
  const tab = page.context().waitForEvent('page', { timeout: 5000 })
  for (let i = 0; i < 3; i++) await page.keyboard.press('Tab')
  assert.ok(await get.evaluate((el) => el === document.activeElement))
  await page.keyboard.press('Enter')
  const guide = await tab
  await guide.waitForLoadState()
  assert.equal(guide.url(), download)
  assert.deepEqual(
    await guide.evaluate(() => [document.referrer, window.opener === null, window.name]),
    ['', true, ''],
  )
  assert.equal(visits.length, 1)
  assert.equal(visits[0].headers.referer, undefined)
  assert.equal(visits[0].headers.origin, undefined)
  assert.ok(!JSON.stringify(visits).includes(host))
  assert.ok(!JSON.stringify(visits).includes(code))
  await guide.close()
  await page.bringToFront()
  assert.ok(await page.getByText(/Once you’ve installed/).isVisible())
  assert.deepEqual(await page.evaluate(() => window.launches), [])
  await page.getByRole('button', { name: 'Open Sideband' }).click()
  assert.ok(await page.getByText(/If nothing opened/).isVisible())
  assert.deepEqual(await page.evaluate(() => window.launches), [
    `sideband://join?address=${host}%3A9987&https=8443#p.${code}`,
  ])
  assert.deepEqual(requests, [landing])
  assert.equal(page.url(), landing)
  await page.reload()
  assert.ok(await get.isHidden())
})

test('copy keeps the original invitation, handles denial and forgets stale results on a new link', async (t) => {
  const browser = noTouching(await chromium.launch())
  t.after(() => browser.close())
  for (const install of [true, false]) {
    const { page, visits } = await invitationPage(browser, {}, install)
    const landing = `https://${host}:8443/join`
    const original = landing + '#443:' + code
    await page.goto(original)
    const copy = page.getByRole('button', { name: 'Copy invitation' })
    const link = page.getByRole('textbox', { name: 'Invitation link' })
    assert.equal(await page.getByText('Need Sideband?').isVisible(), !install)
    await page.evaluate(() => {
      Object.defineProperty(navigator, 'clipboard', {
        value: {
          writeText(text) {
            window.copied = text
          },
        },
      })
      document.querySelector('#copy').click()
    })
    assert.equal(await page.evaluate(() => window.copied), undefined)
    await copy.click()
    await page.getByText(/Invitation copied/).waitFor()
    assert.equal(await page.evaluate(() => window.copied), original)
    assert.ok(!(await page.content()).includes(code))
    await page.evaluate(() => {
      navigator.clipboard.writeText = () => Promise.reject(new Error('denied'))
    })
    await copy.click()
    await link.waitFor()
    assert.ok(
      await link.evaluate(
        (el) =>
          el === document.activeElement &&
          el.readOnly &&
          el.selectionStart === 0 &&
          el.selectionEnd === el.value.length,
      ),
    )
    assert.equal(await link.inputValue(), original)
    assert.ok(await page.getByRole('link').isHidden())
    await page.goto(landing + '#9987:' + code)
    await page.getByText('9987').waitFor()
    assert.equal(await page.locator('#manual').inputValue(), '')
    await page.evaluate(() => {
      navigator.clipboard.writeText = () =>
        new Promise((_, reject) => {
          window.deny = reject
        })
    })
    await copy.click()
    await page.goto(original)
    await page.getByText('443', { exact: true }).waitFor()
    await page.evaluate(() => window.deny())
    assert.ok(await link.isHidden())
    assert.equal(await page.getByRole('status').innerText(), '')
    assert.deepEqual(visits, [])
    await page.context().close()
  }
})

test('phone invitations explain how to continue on a computer without launching or downloading', async (t) => {
  const browser = noTouching(await chromium.launch())
  t.after(() => browser.close())
  const { page, requests, visits } = await invitationPage(
    browser,
    { userAgent: 'iPhone Mobile', viewport: { width: 390, height: 844 } },
    true,
  )
  await page.goto(`https://${host}/join#${code}`)
  assert.ok(await page.getByText('Keep your invitation private.').isVisible())
  assert.equal(await page.locator('#address').innerText(), host)
  assert.equal(await page.getByRole('button').count(), 0)
  assert.equal(await page.getByRole('link').count(), 0)
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth))
  assert.deepEqual(requests, [`https://${host}/join`])
  assert.deepEqual(visits, [])
})
