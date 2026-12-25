import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'

/** The first notice about stats, the switch for each profile and deletion. */
export async function checkStats(page, url) {
  const compact = page.viewportSize().width < 972
  const shot = async (state) => {
    if (process.env.STATS_SHOTS)
      await page.screenshot({
        path: `${process.env.STATS_SHOTS}/${state}-${compact ? 'compact' : 'desktop'}.png`,
      })
  }
  const room = {
    roomName: 'Green Room',
    profileName: 'Alex',
    startInVoice: false,
    talkKey: '',
    statsNotice: true,
  }
  await page.addInitScript(connectRoom, {
    ...room,
    settingsReset: { audio: true, shortcuts: true },
  })
  await page.goto(url)
  await page.evaluate(() => document.fonts.ready)
  const button = (name, root = page) => root.getByRole('button', { name, exact: true })
  const bar = page.getByRole('region', { name: 'Your stats' })
  const notices = () => page.evaluate(() => window.statsNotices)
  // Recording must not start behind the message about lost settings.
  const reset = page.getByRole('region', { name: 'Settings were reset' })
  await reset.waitFor()
  await page.locator('.stats-notice').waitFor({ state: 'attached' })
  assert.equal(await bar.count(), 0)
  await page.waitForTimeout(100)
  assert.deepEqual(await notices(), [])
  await button('Dismiss', reset).click()
  await bar.getByText('Sideband now records your stats.').waitFor()
  await page.waitForFunction(() => window.statsNotices.length)
  assert.deepEqual(await notices(), [['primary', false]])
  for (const text of await bar.locator('strong, span').all())
    assert.ok(await text.evaluate((el) => el.scrollWidth <= el.clientWidth))
  await shot('First notice')

  await button('Open Privacy', bar).click()
  const settings = page.getByRole('dialog', { name: 'Settings', exact: true })
  const heading = settings.getByRole('heading', { name: 'Your stats' })
  await heading.waitFor()
  assert.ok(await heading.evaluate((el) => el === document.activeElement))
  const inside = async (item) => {
    const [a, b] = [
      await item.boundingBox(),
      await settings.locator('.settings-content').boundingBox(),
    ]
    return a.y >= b.y && a.y + a.height <= b.y + b.height
  }
  assert.ok(await inside(button('Delete my stats', settings)))
  assert.deepEqual((await notices()).at(-1), ['primary', true])
  await shot('On')
  const record = settings.getByRole('switch', { name: 'Record my stats' })
  await record.click()
  await settings.getByText('Recording is off. Earlier stats stay').waitFor()
  assert.equal(await record.isChecked(), false)
  await shot('Off')
  await record.click()
  await settings.getByText('Your stats stay on this computer.').waitFor()

  await button('Delete my stats', settings).click()
  const dialog = page.getByRole('dialog', { name: 'Delete your stats?' })
  await dialog.waitFor()
  assert.ok(await button('Cancel', dialog).evaluate((el) => el === document.activeElement))
  await shot('Delete')
  await page.keyboard.press('Escape')
  await dialog.waitFor({ state: 'hidden' })
  assert.ok(await settings.isVisible())
  await button('Delete my stats', settings).click()
  await page.evaluate(() => (window.failStatsDeletion = true))
  await button('Delete my stats', dialog).click()
  await dialog.getByRole('alert').waitFor()
  await shot('Delete failed')
  await page.evaluate(() => (window.failStatsDeletion = false))
  await button('Try again', dialog).click()
  await settings.getByText('Nothing has been recorded yet.').waitFor()
  await shot('Deleted')
  await page.keyboard.press('Escape')
  await settings.waitFor({ state: 'hidden' })
  assert.equal(await page.locator('.stats-notice').count(), 0)
}

/** Each profile on a computer is told and asked by itself. */
export async function checkStatsProfiles(page, url) {
  const compact = page.viewportSize().width < 972
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    profileName: 'Alex',
    secondaryProfile: { id: 'studio', name: 'Studio', photo: null },
    startInVoice: false,
    talkKey: '',
    statsNotice: true,
  })
  await page.goto(url)
  const bar = page.getByRole('region', { name: 'Your stats' })
  await bar.getByText('Sideband now records stats for Alex.').waitFor()
  await bar.getByRole('button', { name: 'Open Privacy' }).click()
  const settings = page.getByRole('dialog', { name: 'Settings', exact: true })
  await settings.getByRole('switch', { name: 'Record stats for Studio' }).click()
  await page.waitForFunction(() => !document.querySelector('[id="record-stats-studio"]').checked)
  assert.ok(await settings.getByRole('switch', { name: 'Record stats for Alex' }).isChecked())
  if (process.env.STATS_SHOTS)
    await page.screenshot({
      path: `${process.env.STATS_SHOTS}/Two profiles-${compact ? 'compact' : 'desktop'}.png`,
    })
  await settings.getByRole('button', { name: 'Delete stats for Alex' }).click()
  await page.getByRole('dialog', { name: 'Delete Alex’s stats?' }).waitFor()
}
