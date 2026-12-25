import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'

/** The message for a damaged settings file, at startup and on its two pages. */
export async function checkSettingsReset(page, url) {
  const compact = page.viewportSize().width < 972
  const shot = async (state) => {
    if (process.env.RESET_SHOTS)
      await page.screenshot({
        path: `${process.env.RESET_SHOTS}/${state}-${compact ? 'compact' : 'desktop'}.png`,
      })
  }
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    profileName: 'Jules',
    startInVoice: false,
    talkKey: '',
    buildVersion: '0.0.1',
    settingsReset: { audio: true, shortcuts: true },
  })
  // Leaving voice for an update asks its own question first.
  await page.addInitScript(() =>
    localStorage.setItem(
      'sideband.updateReturn',
      JSON.stringify({
        serverId: 'night',
        channelId: 'voice',
        room: 'Green Room',
        userId: 'jules',
        profileId: 'primary',
        version: '0.0.1',
        created: Date.now(),
        deafened: false,
      }),
    ),
  )
  await page.goto(url)
  await page.evaluate(() => document.fonts.ready)
  const button = (name, root = page) => root.getByRole('button', { name, exact: true })
  const bar = page.getByRole('region', { name: 'Settings were reset' })
  const rejoin = page.getByRole('region', { name: 'Return to voice' })
  await rejoin.waitFor()
  assert.equal(await bar.count(), 0)
  await button('Dismiss', rejoin).click()
  await bar.getByText('Audio settings and shortcuts were reset.').waitFor()
  assert.ok(await bar.evaluate((el) => el.scrollWidth <= el.clientWidth))
  await shot('Reset-Audio_and_shortcuts')
  await button('Open Audio', bar).click()
  const settings = page.getByRole('dialog', { name: 'Settings', exact: true })
  await settings.getByText('Audio settings were reset.').waitFor()
  await settings.getByLabel('Microphone', { exact: true }).waitFor()
  await shot('Reset-Audio_page')
  const picker = settings.getByRole('combobox', { name: 'Settings section' })
  const open = async (label) => {
    if (await picker.isVisible()) await picker.selectOption({ label })
    else await button(label, settings).click()
  }
  await open('Global shortcuts')
  await settings.getByText('Shortcuts were reset.').waitFor()
  await button('Set shortcut for toggle mute', settings).waitFor()
  await shot('Reset-Global_shortcuts_page')
  await button('Got it', settings).click()
  assert.equal(await button('Got it', settings).count(), 0)
  await open('Audio')
  await button('Got it', settings).click()
  await page.keyboard.press('Escape')
  await settings.waitFor({ state: 'hidden' })
  assert.equal(await bar.count(), 0)
}
