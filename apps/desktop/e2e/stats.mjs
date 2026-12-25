import assert from 'node:assert/strict'
import { writeFile } from 'node:fs/promises'
import { connectRoom } from './connected-room.mjs'
import { noStats, review, statsPages, yearReview } from './stats-fixture.mjs'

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
    assert.ok(
      await text.evaluate(
        (el) => el.scrollWidth <= el.clientWidth && el.scrollHeight <= el.clientHeight,
      ),
    )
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

async function goHome(page) {
  const button = (name) => page.getByRole('button', { name, exact: true })
  // A small window shows the servers along with the channels.
  if (page.viewportSize().width <= 900) await button('Channels').click()
  await button('Sideband').click()
  await page.getByRole('heading', { name: 'Your servers' }).waitFor()
}

/** The screen with a month or a year, and how it is reached and left. */
export async function checkStatsScreen(page, url) {
  const compact = page.viewportSize().width < 1164
  const shot = async (state) => {
    if (!process.env.STATS_SHOTS) return
    // The whole page, not just what fits in the window.
    const size = page.viewportSize()
    const height = await page.evaluate(
      () => document.querySelector('.server-directory').scrollHeight,
    )
    await page.setViewportSize({ ...size, height: Math.max(size.height, height) })
    await page.waitForTimeout(200)
    await page.screenshot({
      path: `${process.env.STATS_SHOTS}/Screen ${state}-${compact ? 'compact' : 'desktop'}.png`,
    })
    await page.setViewportSize(size)
  }
  const studio = Object.fromEntries(
    Object.entries(statsPages).map(([period, { summary, ...rest }]) => [
      period,
      { ...rest, summary: { ...summary, friends: 3_600_000 } },
    ]),
  )
  await page.addInitScript(connectRoom, {
    roomId: '01J00000000000000000000001',
    roomChat: true,
    roomName: 'Green Room',
    profileName: 'Alex',
    secondaryProfile: { id: 'studio', name: 'Studio', photo: null },
    startInVoice: false,
    talkKey: '',
    statsPages: { primary: statsPages, studio },
  })
  await page.goto(url)
  await page.evaluate(() => document.fonts.ready)
  const button = (name, root = page) => root.getByRole('button', { name, exact: true })
  await goHome(page)
  await shot('Home')
  const open = button('Your stats')
  await open.click()
  const heading = page.getByRole('heading', { name: 'Your stats' })
  await heading.waitFor()
  assert.ok(await heading.evaluate((el) => el === document.activeElement))
  const night = page.getByRole('region', { name: 'Time with friends' })
  await night.getByText('46 h 30 min', { exact: true }).waitFor()
  await night.getByText('5 h 20 min more than September').waitFor()
  await night.getByText('One lit window is 15 minutes').waitFor()
  await page.getByText('Mostly Friday and Saturday, 21 to 00').waitFor()
  await page.getByText('general · 12 October · 11 reactions').waitFor()
  const cut = await page.evaluate(() =>
    [...document.querySelectorAll('.stats-screen :is(h1, h2, h3, p, strong, b, span, dt, dd)')]
      .filter(
        (el) =>
          el.scrollWidth > el.clientWidth + 1 &&
          el.clientWidth &&
          !el.closest('.sr-only, .stats-tower'),
      )
      .map((el) => el.textContent),
  )
  assert.deepEqual(cut, [])
  const { scrollWidth, clientWidth } = await page
    .locator('.stats-screen')
    .evaluate(({ scrollWidth, clientWidth }) => ({ scrollWidth, clientWidth }))
  assert.equal(scrollWidth, clientWidth)
  await shot('Two profiles')
  await page.evaluate(() => (document.documentElement.dataset.theme = 'light'))
  await shot('Light')
  await page.evaluate(() => delete document.documentElement.dataset.theme)

  // The tallest tower comes first with the keyboard, and the arrows go on.
  const tower = page.getByRole('img', { name: /^Saturday 16 October/ })
  assert.equal(
    await tower.getAttribute('aria-label'),
    'Saturday 16 October, 6 h 40 min with friends, 20 min alone',
  )
  await tower.hover()
  await page.locator('.stats-tip').getByText('20 min alone').waitFor()
  const dimmed = page.getByRole('img', { name: /^Friday 1 October/ })
  await page.waitForFunction(
    (el) => getComputedStyle(el).opacity === '0.45',
    await dimmed.elementHandle(),
  )
  await shot('One day')
  await tower.focus()
  await page.keyboard.press('ArrowLeft')
  await page.locator('.stats-tip').getByText('Friday 15 October').waitFor()
  await button('Show all 14 people').click()
  await page.getByText('Guest 9').waitFor()
  await button('Show fewer people').click()

  await button('Year').click()
  await night.getByText('Almost 15 days without a break').waitFor()
  await shot('Year')
  await page.keyboard.press('ArrowLeft')
  const messages = page.getByRole('region', { name: 'Messages' })
  await messages.getByText('612', { exact: true }).waitFor()
  await button('Next year').click()
  await button('Month').click()
  await night.getByText('46 h 30 min', { exact: true }).waitFor()
  assert.equal(await button('Next month').getAttribute('aria-disabled'), 'true')
  await page.keyboard.press('ArrowLeft')
  await page.getByText(compact ? 'Sep 2027' : 'September 2027').waitFor()
  await button('Previous month').click()
  await messages.getByText('71 more than October').waitFor()
  await messages.getByText('Voice is counted from 25 December 2026').waitFor()
  await messages.getByText('One lit window is 4 messages').waitFor()
  assert.equal(await page.getByRole('heading', { name: 'Moments' }).count(), 0)
  await shot('Before voice')

  // The other choices stay when the profile changes.
  await button('Profile: Alex').click()
  await page.getByRole('menuitem', { name: 'Studio' }).click()
  await page.getByText('1 h', { exact: true }).waitFor()
  await page.getByText(compact ? 'Nov 2026' : 'November 2026').waitFor()
  await button('Profile: Studio').click()
  await page.getByRole('menuitem', { name: 'Alex' }).click()
  await messages.waitFor()

  await page.keyboard.press('Escape')
  await page.getByRole('heading', { name: 'Your servers' }).waitFor()
  assert.ok(await open.evaluate((el) => el === document.activeElement))
  await page.evaluate(() => (window.failStatsPage = true))
  await open.click()
  await page.getByText('Couldn’t read your stats.').waitFor()
  await page.evaluate(() => {
    window.failStatsPage = false
    window.statsMissed = true
  })
  await button('Try again').click()
  await page.getByText('Couldn’t read some of your stats.').waitFor()
  await shot('Couldn’t read')
  await page.evaluate(() => (window.statsMissed = false))
  await button('Try again').click()
  await page.getByText('Couldn’t read some of your stats.').waitFor({ state: 'hidden' })

  // Settings and back again.
  await button('Home').click()
  await button('Settings').first().click()
  const settings = page.getByRole('dialog', { name: 'Settings', exact: true })
  await settings.getByRole('button', { name: 'Privacy' }).click()
  await settings.getByRole('switch', { name: 'Record stats for Alex' }).click()
  await page.waitForFunction(() => !document.querySelector('[id="record-stats-primary"]').checked)
  await shot('Privacy')
  await button('Open your stats', settings).click()
  await settings.waitFor({ state: 'hidden' })
  await page.getByText('Recording is off. Nothing new is added.').waitFor()
  await shot('Recording off')
  await button('Open settings').click()
  await settings.getByRole('switch', { name: 'Record stats for Alex' }).click()
  await page.keyboard.press('Escape')
  await page.getByText('Recording is off. Nothing new is added.').waitFor({ state: 'hidden' })
  assert.ok(await heading.isVisible())

  // The first message is gone, so this is the next one.
  await button('Open the most loved message').click()
  await page.getByText('Ready for soundcheck?').waitFor()
}

/** One profile, in the light theme and before there is anything to show. */
export async function checkStatsEmpty(page, url) {
  const compact = page.viewportSize().width < 1164
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    profileName: 'Alex',
    startInVoice: false,
    talkKey: '',
    statsPages: { primary: noStats },
  })
  await page.goto(url)
  await goHome(page)
  await page.getByRole('button', { name: 'Your stats', exact: true }).click()
  await page.getByRole('heading', { name: 'The lights are still out' }).waitFor()
  assert.equal(await page.getByRole('button', { name: 'Year', exact: true }).count(), 0)
  assert.equal(await page.getByRole('button', { name: /^Profile:/ }).count(), 0)
  if (process.env.STATS_SHOTS)
    await page.screenshot({
      path: `${process.env.STATS_SHOTS}/Screen Nothing yet-${compact ? 'compact' : 'desktop'}.png`,
    })
  await page.getByRole('button', { name: 'Back to your servers' }).click()
  await page.getByRole('heading', { name: 'Your servers' }).waitFor()
}

/** No text is cut off or outside of the screen. */
async function uncut(screen, state) {
  const cut = await screen.evaluate((el) => {
    const edge = el.getBoundingClientRect()
    return [...el.querySelectorAll('h1, p, strong, b, small, span, dd, dt, text, button')]
      .filter((item) => {
        const box = item.getBoundingClientRect()
        return (
          (item.clientWidth && item.scrollWidth > item.clientWidth + 1) ||
          box.left < edge.left ||
          box.right > edge.right + 1 ||
          box.bottom > edge.bottom + 1
        )
      })
      .map((item) => item.textContent)
  })
  assert.deepEqual(cut, [], state)
}

/** The half-year review from Home, with every scene, and later from its year. */
export async function checkStatsReview(page, url) {
  const compact = page.viewportSize().width < 1064
  const shot = async (state) => {
    if (!process.env.STATS_SHOTS) return
    // The lights are on and the moon has arrived.
    await page.waitForTimeout(1700)
    await page.screenshot({
      path: `${process.env.STATS_SHOTS}/Review ${state}-${compact ? 'compact' : 'desktop'}.png`,
    })
  }
  if (!process.env.STATS_SHOTS) await page.emulateMedia({ reducedMotion: 'reduce' })
  // The size of the design.
  await page.setViewportSize(compact ? { width: 760, height: 600 } : { width: 1280, height: 800 })
  await page.addInitScript(connectRoom, {
    roomId: '01J00000000000000000000001',
    roomChat: true,
    roomName: 'Green Room',
    profileName: 'Alex',
    startInVoice: false,
    talkKey: '',
    statsPages: { primary: statsPages },
    statsReviews: { primary: review },
  })
  await page.goto(url)
  await page.evaluate(() => document.fonts.ready)
  const button = (name, root = page) => root.getByRole('button', { name, exact: true })
  await goHome(page)
  const row = page.getByRole('region', { name: 'Half-year review' })
  await row.getByText('January to June, told as one night').waitFor()
  await shot('Home')
  await button('Watch', row).click()
  const screen = page.getByRole('main', { name: 'Half-year review' })
  const headline = (text) => screen.getByRole('heading', { name: text }).waitFor()
  const focused = async (name) =>
    assert.ok(await button(name, screen).evaluate((el) => el === document.activeElement))
  await headline('Your first half of 2027')
  await focused('Start')
  assert.deepEqual(await page.evaluate(() => window.statsReviewsSeen), ['primary 2027-H1'])
  assert.equal(await button('Back', screen).count(), 0)
  const whole = (state) => uncut(screen, state)
  const scenes = [
    ['Time', '220 h', 'On 128 days, 23 of them in a row'],
    ['People', 'Mina', '31 h of it just the two of you'],
    ['Week', 'Friday and Saturday', 'Mostly between'],
    ['Night', '7 h 55 min', 'With Mina, Owen, Jules and 5 others'],
    ['Room', '138 h', 'At most 14 people at once, on Friday 1 January'],
    ['Chat', '7,180 messages', '43,800 words, about 88 pages of a book'],
    ['Emoji', /412 times/, 'You cheer most for Owen: 210 reactions'],
    ['Shares', '72 h watched', 'for up to 11 at once'],
    ['You', 'Last one out', 'on 3 of every 10 evenings'],
    ['End', 'That was your first half', 'Longest night'],
  ]
  await shot('Cover')
  await whole('Cover')
  for (const [i, [name, title, text]] of scenes.entries()) {
    // Every way to go on.
    if (i % 3 === 0) await page.keyboard.press('ArrowRight')
    else if (i % 3 === 1) await page.keyboard.press('Space')
    else await button('Next', screen).click()
    await headline(title)
    await screen.getByText(text).first().waitFor()
    if (name === 'Chat') await button('Open the most loved message', screen).waitFor()
    await shot(name)
    await whole(name)
  }
  await focused('Done')
  await page.keyboard.press('ArrowRight')
  await headline('That was your first half')
  await button('Back', screen).click()
  await headline('Last one out')
  await button('5 of 11: Your longest night', screen).click()
  await headline('7 h 55 min')
  await page.evaluate(() => (document.documentElement.dataset.theme = 'light'))
  await shot('Light')
  await page.keyboard.press('Escape')
  await page.getByRole('heading', { name: 'Your servers' }).waitFor()
  assert.equal(await row.count(), 0)
  assert.ok(
    await button('Your stats').evaluate((el) => el === document.activeElement),
    'the focus is back on Home',
  )
  await page.evaluate(() => delete document.documentElement.dataset.theme)

  // From now on it is on its year.
  await button('Your stats').click()
  await page.getByRole('region', { name: 'Time with friends' }).waitFor()
  assert.equal(await row.count(), 0)
  await button('Year').click()
  await row.waitFor()
  assert.equal(await button('Not now', row).count(), 0)
  await shot('Year')
  await button('Watch', row).click()
  await headline('Your first half of 2027')
  await button('Close', screen).click()
  await row.waitFor()
  await button('Watch', row).click()
  await button('11 of 11: Good morning', screen).click()
  await button('Open your stats', screen).click()
  await row.waitFor()

  // In a tall, a low and a wide window.
  await button('Watch', row).click()
  for (const [width, height] of [
    [760, 1100],
    [1100, 600],
    [1900, 900],
  ]) {
    await page.setViewportSize({ width, height })
    for (const name of ['1 of 11', '3 of 11', '7 of 11', '11 of 11']) {
      await screen.getByRole('button', { name: new RegExp(`^${name}:`) }).click()
      await page.waitForTimeout(50)
      await whole(`${name} at ${width} by ${height}`)
      if (name === '3 of 11') await shot(`${width} by ${height}`)
    }
  }
  await button('7 of 11: You wrote', screen).click()
  await button('Open the most loved message', screen).click()
  await page.getByText('Ready for soundcheck?').waitFor()
}

/** Someone who began in May, and whose stats are partly gone. */
export async function checkStatsReviewLate(page, url) {
  const compact = page.viewportSize().width < 1064
  const { summary } = review
  const late = {
    ...review,
    firstMonth: '2027-05',
    voiceFrom: '2027-05-08',
    missed: true,
    traits: [],
    summary: {
      ...summary,
      towers: summary.towers.map((tower, i) => ({ ...tower, friends: i < 4 ? 0 : tower.friends })),
      people: summary.people.slice(0, 2),
      messages: 12,
      emoji: [],
      watched: 0,
      favourite: null,
    },
  }
  const little = { ...late, summary: { ...late.summary, people: [], friends: 60_000, home: null } }
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    profileName: 'Alex',
    secondaryProfile: { id: 'studio', name: 'Studio', photo: null },
    startInVoice: false,
    talkKey: '',
    statsPages: { primary: noStats, studio: statsPages },
    statsReviews: { primary: little, studio: late },
  })
  await page.goto(url)
  await goHome(page)
  const row = page.getByRole('region', { name: 'Half-year review' })
  await row.getByText('Your first two months').waitFor()
  await row.getByText('May and June, told as one night, for Studio').waitFor()
  await row.getByRole('button', { name: 'Watch' }).click()
  const screen = page.getByRole('main', { name: 'Half-year review' })
  await screen.getByText('May and June, across all your servers.').waitFor()
  await screen.getByText('Some of your stats couldn’t be read').waitFor()
  const bars = screen.getByRole('navigation', { name: 'Scenes' }).getByRole('button')
  assert.equal(await bars.count(), 8)
  const shot = async (state) => {
    if (process.env.STATS_SHOTS)
      await page.screenshot({
        path: `${process.env.STATS_SHOTS}/Review late ${state}-${compact ? 'compact' : 'desktop'}.png`,
      })
  }
  await shot('Cover')
  await bars.nth(1).click()
  await screen.getByRole('img', { name: 'May 29 h, June 22 h' }).waitFor()
  await bars.nth(2).click()
  await screen.getByText('And 1 other came by').waitFor()
  await shot('People')
  await bars.nth(6).click()
  await screen.getByRole('heading', { name: '27 h shared' }).waitFor()
  await screen.getByText('Your screen', { exact: true }).waitFor()
  await shot('Shares')
  await bars.nth(7).click()
  await screen.getByRole('heading', { name: 'Those were your first two months' }).waitFor()
}

/** Not now is for good on Home. */
export async function checkStatsReviewLeft(page, url) {
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    profileName: 'Alex',
    startInVoice: false,
    talkKey: '',
    statsPages: { primary: statsPages },
    statsReviews: { primary: review },
  })
  await page.goto(url)
  await goHome(page)
  const row = page.getByRole('region', { name: 'Half-year review' })
  await row.getByRole('button', { name: 'Not now' }).click()
  await row.waitFor({ state: 'hidden' })
  assert.deepEqual(await page.evaluate(() => window.statsReviewsSeen), ['primary 2027-H1'])
  await page.getByRole('button', { name: 'Your stats', exact: true }).click()
  await page.getByRole('button', { name: 'Year', exact: true }).click()
  await row.waitFor()
}

const yearRoom = {
  roomId: '01J00000000000000000000001',
  roomChat: true,
  roomName: 'Green Room',
  profileName: 'Alex',
  startInVoice: false,
  talkKey: '',
  statsPages: { primary: statsPages },
  statsReviews: { primary: [review, yearReview] },
  statsOffer: '2027',
}
/** A screenshot in the size of the design, once everything is in place. */
function yearShots(page) {
  const compact = page.viewportSize().width < 1064
  return {
    size: compact ? { width: 760, height: 600 } : { width: 1280, height: 800 },
    shot: async (state) => {
      if (!process.env.STATS_SHOTS) return
      await page.waitForTimeout(2300)
      await page.screenshot({
        path: `${process.env.STATS_SHOTS}/Year ${state}-${compact ? 'compact' : 'desktop'}.png`,
      })
    },
  }
}

/** The year in review from Home, with every scene, and later from its year. */
export async function checkYearReview(page, url) {
  const { size, shot } = yearShots(page)
  if (!process.env.STATS_SHOTS) await page.emulateMedia({ reducedMotion: 'reduce' })
  await page.setViewportSize(size)
  await page.addInitScript(connectRoom, yearRoom)
  await page.goto(url)
  await page.evaluate(() => document.fonts.ready)
  const button = (name, root = page) => root.getByRole('button', { name, exact: true })
  await goHome(page)
  const row = page.getByRole('region', { name: 'Year in review' })
  await row.getByText('The whole year, as one train ride').waitFor()
  assert.equal(await button('First half', row).count(), 0)
  await shot('Home')
  await button('Watch', row).click()
  const screen = page.getByRole('main', { name: 'Year in review' })
  const headline = (text) => screen.getByRole('heading', { name: text }).waitFor()
  await headline('Your 2027')
  assert.deepEqual(await page.evaluate(() => window.statsReviewsSeen), ['primary 2027'])
  await screen.getByText('January to December, across all your servers.').waitFor()
  await shot('Cover')
  await uncut(screen, 'Cover')
  const scenes = [
    [
      'Time',
      '432 h',
      '18 days without a break',
      'Most of it in March',
      'One lit window is 4 hours',
    ],
    [
      'People',
      'Mina',
      '268 h together, 46 h just the two of you',
      'Most with you in 7 of 12 months',
      'Then Owen, 203 h, and Jules, 155 h. 31 more came by.',
    ],
    ['Days', '259 days', 'Your biggest day, 9 h 5 min', '23 days in a row'],
    ['Night', '8 h 40 min', 'With Mina, Owen, Jules and 6 others', '19:50', '04:30'],
    ['Rooms', 'Green Room', '290 h on Night Shift', 'Norwegian CS'],
    [
      'Talk',
      '107 h',
      '4 of every 10 minutes of talk were yours',
      'Longest without a pause: 6 min 3 s, in Backstage',
      'Everyone you heard, 154 h',
    ],
    ['Chat', '14,620 messages', '113,000 words, about 226 pages of a book', '19 reactions'],
    ['Emoji', /861 times/, 'You cheer most for Owen: 431 reactions'],
    ['Shares', '148 h watched', 'You watched Mina most'],
    ['You', 'Last one out', 'You turned off the lights 82 times,', '05:35'],
    ['End', 'That was your 2027', 'Next stop, 2028'],
  ]
  for (const [i, [name, title, ...texts]] of scenes.entries()) {
    if (i % 3 === 0) await page.keyboard.press('ArrowRight')
    else if (i % 3 === 1) await page.keyboard.press('Space')
    else await button('Next', screen).click()
    await headline(title)
    for (const text of texts) await screen.getByText(text).first().waitFor()
    if (name === 'Chat') await button('Open the most loved message', screen).waitFor()
    await shot(name)
    await uncut(screen, name)
  }
  // The half-year review said the same.
  assert.equal(await screen.getByText(/In July it said/).count(), 0)
  await button('Done', screen).waitFor()
  await page.keyboard.press('ArrowRight')
  await headline('That was your 2027')
  await page.keyboard.press('ArrowLeft')
  await headline('Last one out')
  await button('5 of 12: Your longest night', screen).click()
  await headline('8 h 40 min')
  await page.keyboard.press('Escape')
  await page.getByRole('heading', { name: 'Your servers' }).waitFor()
  assert.equal(await row.count(), 0)

  // Its year keeps it, beside the first half.
  await button('Your stats').click()
  await button('Year').click()
  await row.waitFor()
  await shot('Row')
  await button('First half', row).click()
  const half = page.getByRole('main', { name: 'Half-year review' })
  await half.getByRole('heading', { name: 'Your first half of 2027' }).waitFor()
  await button('Close', half).click()
  await button('Watch', row).click()
  for (const [width, height] of [
    [760, 1100],
    [1100, 600],
    [1900, 900],
  ]) {
    await page.setViewportSize({ width, height })
    for (let i = 1; i <= 12; i++) {
      await screen.getByRole('button', { name: new RegExp(`^${i} of 12:`) }).click()
      await page.waitForTimeout(50)
      await uncut(screen, `${i} at ${width} by ${height}`)
      if ([4, 5, 11].includes(i)) await shot(`${i} ${width} by ${height}`)
    }
  }
  await button('8 of 12: You wrote', screen).click()
  await button('Open the most loved message', screen).click()
  await page.getByText('Ready for soundcheck?').waitFor()
}

/** A picture of the year, with names only when the member wants them. */
export async function checkYearPicture(page, url) {
  const { size, shot } = yearShots(page)
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await page.setViewportSize(size)
  await page.addInitScript(connectRoom, yearRoom)
  await page.addInitScript(() => {
    navigator.clipboard.write = async ([item]) => {
      if (window.failCopy) throw new Error('No clipboard')
      window.copied = (await item.getType('image/png')).size
    }
  })
  await page.goto(url)
  await page.evaluate(() => document.fonts.ready)
  await goHome(page)
  await page.getByRole('button', { name: 'Watch', exact: true }).click()
  const review = page.getByRole('main', { name: 'Year in review' })
  await review.getByRole('button', { name: /^12 of 12:/ }).click()
  await review.getByRole('button', { name: 'Make a picture' }).click()
  const screen = page.getByRole('main', { name: 'Make a picture' })
  const picture = (text) => screen.getByRole('img', { name: text }).waitFor()
  const press = (name) => screen.getByRole('button', { name, exact: true }).click()
  const box = (name) => screen.getByRole('checkbox', { name })
  const says = (text) => screen.getByRole('status').getByText(text).waitFor()
  await picture(
    'Alex’s 2027. 432 h with friends. Friends: 34. Longest night: 8 h 40 min. I am: Last one out. Sideband',
  )
  assert.ok(await box('Your name and photo').isChecked())
  assert.ok(!(await box(/^Friends’ names/).isChecked()) && !(await box('Room names').isChecked()))
  await uncut(screen, 'Picture')
  await shot('Picture')
  await press('Save picture…')
  await says('Saved.')
  const saved = await page.evaluate(async () => {
    const image = new Image()
    image.src = 'data:image/png;base64,' + window.savedPicture
    await image.decode()
    return [image.width, image.height]
  })
  assert.deepEqual(saved, [1080, 1080])
  if (process.env.STATS_SHOTS)
    await writeFile(
      `${process.env.STATS_SHOTS}/Year saved.png`,
      Buffer.from(await page.evaluate(() => window.savedPicture), 'base64'),
    )
  await box(/^Friends’ names/).check()
  await box('Room names').check()
  await picture(/Most with: Mina\. Home room: Green Room\./)
  await says('Sideband doesn’t post it anywhere')
  await shot('Picture names')
  await press('Copy picture')
  await says('Copied. Paste it in a chat.')
  assert.ok((await page.evaluate(() => window.copied)) > 10_000)
  await shot('Picture copied')
  await page.evaluate(() => (window.failCopy = window.failPicture = true))
  await press('Copy picture')
  await says('Couldn’t copy the picture. Save it instead.')
  await press('Save picture…')
  await says('Couldn’t save the picture. Try another folder.')
  await shot('Picture failed')
  await box('Your name and photo').uncheck()
  await picture(/^2027\. 432 h/)
  await page.keyboard.press('Escape')
  await review.getByRole('heading', { name: 'That was your 2027' }).waitFor()
  assert.ok(
    await review
      .getByRole('button', { name: 'Make a picture' })
      .evaluate((el) => el === document.activeElement),
  )
  // Names are off again every time.
  await page.keyboard.press('Enter')
  await picture(/^Alex’s 2027\..* Friends: 34\./)
  await press('Back to the review')
  await review.getByRole('button', { name: 'Close' }).click()
  await page.getByRole('heading', { name: 'Your servers' }).waitFor()
}

/** Before New Year, for someone who began in October and has less to tell. */
export async function checkYearReviewLate(page, url) {
  const { size, shot } = yearShots(page)
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await page.setViewportSize(size)
  const { summary, year } = yearReview
  const late = {
    ...yearReview,
    firstMonth: '2027-10',
    voiceFrom: '2027-10-04',
    missed: true,
    traits: [{ kind: 'nightOwl', amount: 40 * 3_600_000, of: 124 * 3_600_000 }],
    year: {
      ...year,
      people: year.people.map((member, i) => (i < 9 ? null : member)),
      days: year.days.map((day, i) => (i < 276 || i > 352 ? 0 : day)),
      rooms: year.rooms.slice(0, 1),
      talk: year.talk.map((talk, i) => (i < 9 ? { own: 0, heard: 0 } : talk)),
    },
    summary: {
      ...summary,
      current: true,
      towers: summary.towers.map((tower, i) => ({ ...tower, friends: i < 9 ? 0 : tower.friends })),
      friends: 124 * 3_600_000,
      friendsBefore: 86 * 3_600_000,
      days: 51,
      streak: { ...summary.streak, amount: 6, day: '2027-11-22', lastDay: '2027-11-27' },
      messages: 12,
      emoji: [],
      watched: 0,
      shared: 0,
    },
  }
  await page.addInitScript(connectRoom, {
    ...yearRoom,
    statsReviews: { primary: [review, late] },
  })
  await page.goto(url)
  await goHome(page)
  const row = page.getByRole('region', { name: 'Year in review' })
  await row.getByText('Your first three months').waitFor()
  await row.getByText('October until today, as one train ride').waitFor()
  await row.getByRole('button', { name: 'Watch' }).click()
  const screen = page.getByRole('main', { name: 'Year in review' })
  await screen.getByText('October until today, across all your servers.').waitFor()
  await screen.getByText('Still counting. The last days are added by New Year.').waitFor()
  await screen.getByText('Some of your stats couldn’t be read').waitFor()
  const bars = screen.getByRole('navigation', { name: 'Scenes' }).getByRole('button')
  assert.equal(await bars.count(), 9)
  const texts = [
    [],
    ['38 h more than the year before', 'Most of it in October'],
    ['Most with you in 2 of 3 months'],
    ['6 days in a row'],
    [],
    [],
    [],
    ['In July it said Last one out', 'After midnight'],
    ['Almost there', 'Still counting', 'Those were your first three months'],
  ]
  for (const [i, lines] of texts.entries()) {
    await bars.nth(i).click()
    for (const line of lines) await screen.getByText(line).first().waitFor()
    await shot(`late ${i + 1}`)
    await uncut(screen, `late ${i + 1}`)
  }
}

/** Not now is for good on Home, and says nothing about other reviews. */
export async function checkYearReviewLeft(page, url) {
  await page.addInitScript(connectRoom, yearRoom)
  await page.goto(url)
  await goHome(page)
  const row = page.getByRole('region', { name: 'Year in review' })
  await row.getByRole('button', { name: 'Not now' }).click()
  await row.waitFor({ state: 'hidden' })
  assert.deepEqual(await page.evaluate(() => window.statsReviewsSeen), ['primary 2027'])
  await page.getByRole('button', { name: 'Your stats', exact: true }).click()
  await page.getByRole('button', { name: 'Year', exact: true }).click()
  await row.waitFor()
}
