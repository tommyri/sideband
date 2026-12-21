import { openDock } from './dock.mjs'
import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'

function devices(custom) {
  const invoke = window.__TAURI_INTERNALS__.invoke
  window.activity = []
  let release
  window.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
    if (['join_voice', 'save_audio', 'test_audio', 'stop_audio_test'].includes(cmd))
      window.activity.push({ cmd, ...args })
    if (cmd === 'audio_environment') {
      const env = await invoke(cmd, args)
      env.devices = [
        { id: 'mic', name: 'Microphone', input: true, output: false, inputChannels: 1 },
        { id: 'speakers', name: 'Speakers', input: false, output: true, inputChannels: 0 },
        { id: 'usb-in', name: 'USB Headset mic', input: true, output: false, inputChannels: 1 },
        { id: 'usb-out', name: 'USB Headset', input: false, output: true, inputChannels: 0 },
      ]
      env.defaultOutput = 'speakers'
      return env
    }
    if (cmd === 'welcome_page' && custom) {
      const data = await invoke(cmd, args)
      data.page.greeting =
        'We make music after hours. Share a rough mix, trade feedback or just listen in.'
      data.page.shortcuts = ['general', 'voice']
      data.author = 'Mina'
      data.page.announcement = {
        title: 'Friday listening session',
        body: 'We’ll meet in Green Room at 20:00 on Friday.',
      }
      return data
    }
    if (cmd === 'test_audio') {
      if (args.kind === 'output') return 0
      if (args.kind !== 'meter') throw new Error('Unexpected microphone playback')
      return new Promise((resolve) => {
        release = resolve
      })
    }
    if (cmd === 'stop_audio_test') {
      release?.(-16)
      release = null
      return
    }
    return invoke(cmd, args)
  }
}

export async function checkHeadset(page, url) {
  const width = page.viewportSize().width
  const errors = []
  page.on('pageerror', (err) => errors.push(err.message))
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    startInVoice: false,
    profileName: 'Tommy',
    talkKey: '',
    connectedIdentity: { username: 'nightowl', displayName: 'nightowl', profileId: 'primary' },
  })
  await page.addInitScript(devices, width > 760)
  const button = (name, root = page) => root.getByRole('button', { name, exact: true })
  const shot = async (name) => {
    if (process.env.HEADSET_SHOTS) {
      await page.evaluate(() => document.fonts.ready)
      await page.screenshot({
        path: process.env.HEADSET_SHOTS + '/headset-' + width + '-' + name + '.png',
      })
    }
  }
  const panel = page.getByRole('dialog', { name: 'Check your headset' })
  const offer = button('Check your headset', page.locator('.overview-tools'))
  const assertFits = async () => {
    assert.ok(
      await panel.evaluate(
        (el) => el.scrollHeight <= el.clientHeight + 1 && el.scrollWidth <= el.clientWidth + 1,
      ),
    )
  }
  const activity = () => page.evaluate(() => window.activity)
  const input = panel.getByRole('combobox', { name: 'Microphone' })
  const output = panel.getByRole('combobox', { name: 'Output device' })
  await page.goto(url)
  if (width > 760) await page.getByText('Friday listening session').waitFor()
  await offer.waitFor()
  await shot('welcome')
  assert.deepEqual(await activity(), [])
  await offer.press('Enter')
  await output.waitFor()
  await shot('start')
  await assertFits()
  assert.ok(await output.evaluate((el) => document.activeElement === el))
  await output.selectOption('usb-out')
  await button('Play test sound', panel).click()
  await panel.getByText(/Did you hear it/).waitFor()
  assert.deepEqual(
    (await activity()).map((t) => [t.kind, t.preferences.output]),
    [['output', 'usb-out']],
  )
  await input.selectOption('usb-in')
  await button('Test microphone', panel).press('Enter')
  await button('Stop test', panel).waitFor()
  await page.evaluate(() => window.emitAudioLevel(-16))
  await panel.getByText(/Input detected/).waitFor()
  assert.equal(await panel.getByRole('meter').getAttribute('aria-valuenow'), '-16')
  await shot('active')
  await assertFits()
  await page.keyboard.press('Escape')
  await panel.waitFor({ state: 'detached' })
  await page.waitForFunction(() => window.activity.some((t) => t.cmd === 'stop_audio_test'))
  assert.ok(await offer.evaluate((el) => document.activeElement === el))
  assert.deepEqual(
    (await activity()).map((t) => t.kind ?? t.cmd),
    ['output', 'meter', 'stop_audio_test'],
  )
  assert.equal((await activity())[1].preferences.input, 'usb-in')
  await offer.click()
  await input.waitFor()
  assert.equal(await input.inputValue(), '')
  assert.equal(await output.inputValue(), '')
  await input.selectOption('usb-in')
  await output.selectOption('usb-out')
  await button('Set up key', panel).click()
  await panel.waitFor({ state: 'detached' })
  const settings = page.getByRole('dialog', { name: 'Settings', exact: true })
  await button('Set up key', settings).click()
  await settings.getByText('Press a key or mouse button').waitFor()
  await page.evaluate(() =>
    window.finishCapture({ binding: { trigger: { key: 'Space' } }, label: 'Space' }),
  )
  await settings.getByText('Not listening yet · Apply to use Space').waitFor()
  await shot('key')
  await button('Apply', settings).click()
  await settings.getByText('Listening · Hold Space to speak').waitFor()
  await button('Check your headset', settings).click()
  await panel.getByText(/Hold Space to speak/).waitFor()
  await button('Done', panel).click()
  await panel.waitFor({ state: 'detached' })
  await button('Close settings').click()
  await offer.waitFor()
  const saved = await activity()
  assert.deepEqual(
    saved.map((t) => t.kind ?? t.cmd),
    ['output', 'meter', 'stop_audio_test', 'save_audio'],
  )
  assert.deepEqual(
    [saved[3].preferences.input, saved[3].preferences.output, saved[3].ptt.binding.trigger.key],
    ['usb-in', 'usb-out', 'Space'],
  )
  await page.reload()
  await button('Open #general').waitFor()
  await offer.waitFor()
  await (await openDock(page)).click()
  await button('Audio').click()
  await button('Check your headset', settings).waitFor()
  await shot('settings')
  await button('Check your headset', settings).click()
  await output.waitFor()
  await button('Cancel', panel).click()
  await panel.waitFor({ state: 'detached' })
  await button('Close settings').waitFor()
  assert.deepEqual(await activity(), [])
  // The persistent shortcut never starts audio without an explicit action.
  await button('Close settings').click()
  if (await page.locator('[data-channels-open]').count()) await button('Welcome').click()
  await offer.press('Enter')
  await panel.waitFor()
  await button('Cancel', panel).click()
  await offer.waitFor()
  assert.deepEqual(await activity(), [])
  assert.deepEqual(errors, [])
}
