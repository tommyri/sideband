import { chooseTool } from './administration.mjs'
import { openDock } from './dock.mjs'
import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'
import { liveSettings } from './live-settings.mjs'

// The shell of a Sideband that runs as administrator on Windows.
function asAdministrator() {
  const bridge = window.__TAURI_INTERNALS__
  const invoke = bridge.invoke
  window.dialogs = []
  // Set before each dialog: name, and a color for a picture or a size.
  window.choice = []
  const bytes = async ({ color, size = 64 }) => {
    if (!color) return new ArrayBuffer(size)
    const canvas = document.createElement('canvas')
    canvas.width = canvas.height = 96
    const ctx = canvas.getContext('2d')
    ctx.fillStyle = color
    ctx.fillRect(0, 0, 96, 96)
    return (await new Promise((done) => canvas.toBlob(done))).arrayBuffer()
  }
  bridge.invoke = async (command, args) => {
    if (command === 'needs_native_picker') return true
    if (command === 'choose_files') {
      window.dialogs.push(args)
      return window.choice.map(({ name }) => name)
    }
    if (command === 'read_chosen_file') return bytes(window.choice[args.index])
    if (command === 'attachment_transfer') return 'uploaded'
    return invoke(command, args)
  }
}

/** File fields use the shell's dialog where the web view cannot open one. */
export async function checkNativePicker(page, url, openGeneral, openAudioSettings) {
  const button = (name) => page.getByRole('button', { name, exact: true })
  let ownDialogs = 0
  page.on('filechooser', () => ownDialogs++)
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    profileName: 'Alex Morgan',
    talkingMode: 'vad',
    permissions: { canManageChannels: true, canManageServer: true, canModerateMembers: true },
  })
  await page.addInitScript(liveSettings)
  await page.addInitScript(asAdministrator)
  await page.goto(url)
  const choose = async (control, choice, dialog) => {
    await page.evaluate((next) => {
      window.choice = next
      window.dialogs = []
    }, choice)
    await control.click()
    await page.waitForFunction(() => window.dialogs.length)
    assert.deepEqual(await page.evaluate(() => window.dialogs), [dialog])
  }
  const pictures = ['png', 'jpg', 'jpeg', 'jfif', 'webp']

  // A button that clicks a hidden field, for several files.
  await openGeneral(page)
  const any = { extensions: [], multiple: true }
  await choose(button('Attach'), [{ name: 'Set list.pdf' }, { name: 'Mix.flac' }], any)
  const staged = page.getByRole('list', { name: 'Attachments to send' })
  await staged.getByText('Set list.pdf').waitFor()
  await staged.getByText('Mix.flac').waitFor()
  await choose(button('Attach'), [{ name: 'Film.mkv', size: 25 * 1024 * 1024 + 1 }], any)
  await page.getByText('Files must be between 1 byte and 25 MiB.').waitFor()
  await choose(button('Attach'), [], any)

  // A field that shows itself.
  await button('Server menu for Night Shift').click()
  await page.getByRole('menuitem', { name: 'Server administration', exact: true }).click()
  await chooseTool(page, 'Server settings')
  await choose(page.getByLabel('Choose icon'), [{ name: 'icon.png', color: '#87c2aa' }], {
    extensions: pictures,
    multiple: false,
  })
  await page.getByAltText('Server icon preview').waitFor()
  await page.reload()

  await openDock(page)
  await openAudioSettings(page)
  await button('Profile and devices').click()
  await page.getByRole('button', { name: /^Manage Alex/ }).click()
  await button('Edit profile').click()
  await choose(button('Choose photo…'), [{ name: 'Me.PNG', color: '#6784aa' }], {
    extensions: pictures,
    multiple: false,
  })
  await page.locator('.profile-editor .profile-picture img').waitFor()
  assert.equal(ownDialogs, 0)
}
