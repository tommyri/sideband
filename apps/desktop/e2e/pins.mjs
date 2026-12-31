import assert from 'node:assert/strict'
import { foldChannels } from './channels.mjs'
import { connectRoom } from './connected-room.mjs'

// Message links carry whole ids.
const id = (number) => '01J123456789ABCDEFGHJKMNP' + number
const rows = [
  [
    id(1),
    'Mina',
    'Valheim starts at 20:00 tonight. Server is **valheim.nightshift.example:2456**, password `mead`.',
    40,
  ],
  [id(2), 'Owen', 'Perfect, I just updated.', 38],
  [id(3), 'Mina', 'Bring food for the swamp this time 😅', 34],
  [
    id(4),
    'Jules',
    'House rules for new people:\n\n1. Mute when you eat\n2. No spoilers before Sunday\n3. Ask before you invite someone',
    20,
  ],
  [id(5), 'Owen', 'Rule 1 is about me, right?', 18],
  [id(6), 'Owen', 'I will be ten minutes late.', 17],
]
const names = ['Mina', 'Jules', 'Owen']

async function open(page, url, member, openGeneral, options) {
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    startInVoice: false,
    generalId: '01J123456789ABCDEFGHJKMNPQ',
    members: names.map((name) => member(name.toLowerCase(), name)),
    conversationRows: rows,
    ...options,
  })
  await page.goto(url)
  // The narrowest window starts with only the list of channels.
  if (page.viewportSize().width > 600) await openGeneral(page)
  else await page.getByRole('button', { name: 'Open text channel general', exact: true }).click()
}
const capture = async (page, name) => {
  if (!process.env.CHANNEL_SHOTS) return
  await page.waitForTimeout(250)
  await page.screenshot({
    path: `${process.env.CHANNEL_SHOTS}/${name}-${page.viewportSize().width}.png`,
  })
}
const focused = (locator) => locator.evaluate((el) => el === document.activeElement)

/** Pin from a message's menu, read the list, jump back to the message, unpin. */
export async function checkPins(page, url, member, openGeneral, assertReachable) {
  const { width } = page.viewportSize()
  const compact = width <= 900
  await open(page, url, member, openGeneral, { pinned: [id(4)], canManageMessages: true })
  const button = (name) => page.getByRole('button', { name, exact: true })
  const row = (number) => page.locator(`[data-message-id="${id(number)}"]`)
  const draft = 'I can host tonight.'
  const composer = page.getByRole('textbox', { name: 'Message', exact: true })
  await composer.fill(draft)

  // From the keyboard, on a message that follows another one by the same author.
  await row(6).getByRole('button', { name: 'More actions' }).press('Enter')
  await capture(page, 'pins-menu')
  await page.getByRole('menuitem', { name: 'Pin message', exact: true }).press('Enter')
  await row(6).getByText('Pinned', { exact: true }).waitFor()
  await page.getByText('Message pinned.').waitFor({ state: 'attached' })

  const toggle = button('Pinned messages').first()
  await assertReachable(toggle)
  await toggle.press('Enter')
  const panel = page.getByRole('complementary', { name: 'Pinned' })
  await panel.getByText('2 pinned messages · Newest pin first').waitFor()
  const cards = panel.locator('.pin')
  assert.deepEqual(await cards.locator('strong').first().allTextContents(), ['Owen'])
  await cards.nth(1).getByText('Mute when you eat').waitFor()
  assert.deepEqual(
    await page
      .locator('.chat-rich ol')
      .evaluateAll((lists) => [
        ...new Set(lists.map((list) => getComputedStyle(list).listStyleType)),
      ]),
    ['decimal'],
    'Numbered lists show their numbers',
  )
  await assertReachable(button('Jump to message by Owen'))
  await capture(page, 'pins-list')
  assert.equal(
    await panel.evaluate((el) => el.scrollWidth > el.clientWidth),
    false,
    'The list must fit its panel',
  )

  // Someone else pins while the list is open.
  await page.evaluate((ids) => window.setPins(ids), [id(1), id(6), id(4)])
  await panel.getByText('3 pinned messages · Newest pin first').waitFor()
  await cards.first().getByText('Pinned by Mina').waitFor()

  await button('Jump to message by Mina').press('Enter')
  await page.waitForFunction(
    (target) => document.activeElement?.dataset?.messageId === target,
    id(1),
  )
  assert.equal(await composer.inputValue(), draft)
  if (compact) {
    await panel.waitFor({ state: 'hidden' })
    await button('Back to pinned').press('Enter')
    await panel.waitFor()
  } else assert.ok(await panel.isVisible())
  const jumped = button('Jump to message by Mina')
  await page.waitForFunction(() => document.querySelector('.pin-jump[aria-current]'))
  if (compact) assert.ok(await focused(jumped))

  // Focus moves on to what took the place of the card.
  await button('Unpin message by Mina').press('Enter')
  await panel.getByText('2 pinned messages · Newest pin first').waitFor()
  await page.waitForFunction(() => document.activeElement?.classList.contains('pin-jump'))
  assert.ok(await focused(button('Jump to message by Owen')))

  await page.keyboard.press('Escape')
  await panel.waitFor({ state: 'hidden' })
  assert.ok(await focused(toggle))
  await foldChannels(page)
  assert.equal(await row(1).getByText('Pinned', { exact: true }).count(), 0)
}

export async function checkPinStates(page, url, member, openGeneral) {
  await open(page, url, member, openGeneral, { pinned: [id(4), id(1)], canManageMessages: true })
  const button = (name) => page.getByRole('button', { name, exact: true })
  const panel = page.getByRole('complementary', { name: 'Pinned' })
  await button('Pinned messages').click()
  await panel.getByText('2 pinned messages · Newest pin first').waitFor()

  // The server refuses, because the channel is full or the permission is gone.
  await page.evaluate(() => {
    window.refusePins = { code: 'forbidden', message: 'You can’t manage messages here.' }
  })
  await button('Unpin message by Jules').click()
  await panel.getByRole('alert').getByText('You can’t manage messages here.').waitFor()
  assert.equal(await panel.locator('.pin').count(), 2)

  // The permission goes while the list is open.
  await page.evaluate(() => {
    window.refusePins = null
    window.setManageMessages(false)
  })
  await button('Unpin message by Jules').waitFor({ state: 'hidden' })
  assert.equal(await panel.locator('.pin').count(), 2)
  await page
    .locator(`[data-message-id="${id(1)}"]`)
    .getByRole('button', { name: 'More actions' })
    .press('Enter')
  await page.getByRole('menuitem', { name: 'Copy link', exact: true }).waitFor()
  assert.equal(await page.getByRole('menuitem', { name: 'Unpin message' }).count(), 0)
  await page.keyboard.press('Escape')

  await page.evaluate(
    (ids) => {
      window.refusePins = { code: 'network', message: 'No answer.' }
      window.setPins(ids)
    },
    [id(4), id(1)],
  )
  await panel.getByText('Pinned messages couldn’t be loaded.').waitFor()
  assert.equal(await panel.locator('.pin').count(), 0)
  await capture(page, 'pins-failed')
  await page.evaluate(() => {
    window.refusePins = null
  })
  await button('Try again').click()
  await panel.getByText('2 pinned messages · Newest pin first').waitFor()

  await page.evaluate(() => {
    window.setManageMessages(true)
    window.setPins([])
  })
  await panel.getByRole('heading', { name: 'No pinned messages yet' }).waitFor()
  await panel.getByText('choose Pin message').waitFor()
  await capture(page, 'pins-empty')
}
