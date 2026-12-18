import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { chromium } from 'playwright'

const pageUrl = new URL('../../../crates/ss-server/src/http/join.html', import.meta.url)
const html = readFileSync(pageUrl, 'utf8')
const code = 'NightShiftInviteDemo_Q'
const host = 'nightshift.example'

function hash(tag) {
  const block = html.split(`<${tag}>`)[1].split(`</${tag}>`)[0]
  return `'sha256-${createHash('sha256').update(block).digest('base64')}'`
}

const policy =
  "default-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'; " +
  `script-src ${hash('script')}; style-src ${hash('style')}`

async function invitationPage(browser, options) {
  const page = await browser.newPage(options)
  page.setDefaultTimeout(3000)
  const requests = []
  await page.route('**/*', (route) => {
    requests.push(route.request().url())
    return route.fulfill({
      contentType: 'text/html',
      headers: { 'content-security-policy': policy },
      body: html,
    })
  })
  return { page, requests }
}

test('HTTPS invitations hand off only on a guest gesture, using the page origin', async (t) => {
  const browser = await chromium.launch()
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
    await page.close()
  }
  const { page, requests } = await invitationPage(browser, { javaScriptEnabled: false })
  await page.goto(`https://${host}/join#${code}`)
  assert.ok(await page.getByText(/copy the original link/).isVisible())
  assert.ok(await page.getByRole('button').isHidden())
  assert.deepEqual(requests, [`https://${host}/join`])
})

test('invalid fragments and non-public origins cannot launch a handoff', async (t) => {
  const browser = await chromium.launch()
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
    `https://${host}/join`,
  ]) {
    await page.goto(url)
    await page.getByText(/incomplete or invalid/).waitFor()
    assert.ok(await button.isHidden())
    assert.ok(!(await page.content()).includes(code))
  }
})
