import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'
import { openChannels } from './channels.mjs'

/** Setting an activity, sharing a game, and what others then see. */
export async function checkActivity(page, url, member, openGeneral) {
  const { width } = page.viewportSize()
  const capture = async (name) => {
    if (process.env.ACTIVITY_SHOTS)
      await page.screenshot({ path: `${process.env.ACTIVITY_SHOTS}/${name}-${width}.png` })
  }
  const button = (name) => page.getByRole('button', { name, exact: true })
  const since = Date.now() - 42 * 60_000
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    startInVoice: false,
    openGame: 'Hades II',
    openPrograms: [
      { program: 'C:\\Games\\RuneLite\\RuneLite.exe', name: 'RuneLite', file: 'RuneLite.exe' },
      { program: 'C:\\Dolphin\\Dolphin.exe', name: 'Dolphin', file: 'Dolphin.exe' },
      { program: 'C:\\Firefox\\firefox.exe', name: 'Firefox', file: 'firefox.exe' },
    ],
    extraServers: 2,
    secondIdentity: { username: 'jules', displayName: 'Jules', profileId: null },
    members: [
      { ...member('mina', 'Mina'), activity: 'Hades II', gameSince: since },
      member('jules', 'Jules'),
      { ...member('owen', 'Owen'), activity: 'Dinner, back at nine' },
    ],
    occupants: [{ userId: 'mina', channelId: 'voice' }],
  })
  await page.goto(url)
  await openGeneral(page)

  // Typing opens the choices. The server in view is the first one it shows on.
  await openChannels(page)
  const profile = page.locator('.rail-avatar')
  const menu = page.locator('.quick-profile')
  const doing = menu.getByRole('textbox', { name: 'What are you doing?' })
  await profile.click()
  await capture('menu')
  await doing.fill('Up for a game')
  await menu.getByText('Shown on Night Shift', { exact: true }).waitFor()
  await capture('writing')
  await menu.getByRole('button', { name: 'Change', exact: true }).click()
  assert.equal(await menu.getByRole('switch').count(), 2, 'only connected servers')
  await capture('servers')
  await menu.getByRole('switch', { name: 'Night Shift' }).uncheck()
  assert.ok(await menu.getByRole('button', { name: 'Set activity' }).isDisabled())
  await menu.getByRole('switch', { name: 'Night Shift' }).check()
  await menu.getByLabel('Clears').selectOption('hour')
  await doing.press('Enter')
  await menu.getByText(/^Clears at .+ · Shown on Night Shift$/).waitFor()
  assert.ok(await page.evaluate(() => document.activeElement.matches('.own-activity-status')))
  await page.locator('.account-label').getByText('Up for a game', { exact: true }).waitFor()
  await capture('set')
  await menu.getByRole('button', { name: 'Clear', exact: true }).click()

  // It is offered again, with one click.
  await menu.getByRole('button', { name: 'Up for a game 1 hour' }).click()
  await menu.getByRole('button', { name: 'Edit', exact: true }).click()
  assert.equal(await doing.inputValue(), 'Up for a game')
  assert.equal(await menu.getByLabel('Clears').inputValue(), 'hour')
  await menu.getByRole('button', { name: 'Cancel', exact: true }).click()
  await menu.getByRole('button', { name: 'Clear', exact: true }).click()
  await doing.waitFor()
  assert.equal(await menu.getByText('From another computer').count(), 0)
  await capture('recent')
  await page.keyboard.press('Escape')

  // Nothing is shared before the member has seen it.
  const settings = page.getByRole('dialog', { name: 'Settings', exact: true })
  await page.locator('.dock-settings').click()
  if (await settings.getByRole('button', { name: 'Activity', exact: true }).isVisible())
    await settings.getByRole('button', { name: 'Activity', exact: true }).click()
  else await settings.getByLabel('Settings section').selectOption('activity')
  const share = settings.getByRole('switch', { name: 'Share the game I’m playing' })
  await share.click()
  const preview = settings.getByRole('region', { name: 'What others will see' })
  await preview.getByText('Playing Hades II').waitFor()
  await preview.getByText('Everyone on Night Shift').waitFor()
  assert.equal(await share.isChecked(), false)
  await capture('preview')
  await preview.getByRole('button', { name: 'Cancel' }).click()
  assert.equal(await share.isChecked(), false)
  await share.click()
  await preview.getByRole('button', { name: 'Share games' }).click()
  await settings.getByText('Shown to everyone on Night Shift').waitFor()
  assert.ok(await share.isChecked())
  await capture('settings')
  await settings.getByRole('button', { name: 'Hide this game' }).click()
  await settings.getByRole('button', { name: 'Show Hades II again' }).waitFor()
  await capture('hidden')
  assert.equal(await settings.getByText('Playing now').count(), 0)
  await settings.getByRole('button', { name: 'Show Hades II again' }).click()
  await settings.getByText('Playing now').waitFor()

  await addGame(page, settings, share, capture)
  await button('Close settings').click()

  // Others see the game, how long, and who else plays it.
  await profile.click()
  await menu.getByText('For 42 min · Shown on Night Shift').waitFor()
  await capture('game')
  await page.keyboard.press('Escape')
  const row = page.locator('.live-channels .live-member-button', { hasText: 'Mina' })
  await row.getByRole('img', { name: 'Playing Hades II' }).waitFor()
  await row.focus()
  const card = page.getByRole('tooltip')
  await card.getByText('Playing Hades II for 42 min').waitFor()
  await card.getByText('You are playing it too').waitFor()
  await capture('card')
  await button('Members').click()
  const panel = page.locator('.workspace-panel')
  await panel.getByText('Dinner, back at nine').waitFor()
  await capture('members')
  assert.ok(
    await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth),
    'the window does not scroll sideways',
  )
  await page.locator('#chat-member-mina').click()
  await capture('join')
  await page.getByRole('menuitem', { name: 'Join Green Room' }).click()
  await page.locator('.call-identity').getByText('Green Room').waitFor()
}

/** A game that no store knows, by keyboard, and removed again. */
async function addGame(page, settings, share, capture) {
  const focused = (locator) => locator.and(page.locator(':focus')).waitFor()
  const add = settings.getByRole('button', { name: 'Add a game…' })
  await add.press('Enter')
  await focused(settings.getByRole('heading', { name: 'Which one is your game?' }))
  await capture('pick')
  await settings.getByRole('button', { name: 'Cancel' }).click()
  await focused(add)
  await add.press('Enter')
  await settings.getByRole('button', { name: /^RuneLite/ }).press('Enter')
  const name = settings.getByLabel('Name of the game')
  await focused(name)
  assert.equal(await name.inputValue(), 'RuneLite')
  await name.fill(' ')
  assert.ok(await settings.getByRole('button', { name: 'Add game', exact: true }).isDisabled())
  await name.fill('Old School RuneScape')
  await settings.getByText('Playing Old School RuneScape').waitFor()
  await capture('name')
  await name.press('Enter')
  await focused(add)
  const now = settings.getByRole('region', { name: 'Playing now' })
  await now.getByText('Old School RuneScape').waitFor()
  await capture('added')
  await settings.getByRole('button', { name: 'Remove Old School RuneScape' }).click()
  await now.getByText('Hades II').waitFor()
  await focused(add)
  // It needs game sharing.
  await share.click()
  await add.waitFor({ state: 'detached' })
  await share.click()
  await settings.getByRole('button', { name: 'Share games' }).click()
  await add.waitFor()
}
