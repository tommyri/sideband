import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'

export async function checkBackupReminder(page, url) {
  const compact = page.viewportSize().width === 760
  await page.addInitScript(connectRoom, {
    firstJoin: true,
    roomName: 'Green Room',
    startInVoice: false,
    connectedIdentity: { username: 'jules', displayName: 'Jules', profileId: 'primary' },
  })
  await page.addInitScript(() => {
    const base = window.__TAURI_INTERNALS__.invoke
    Object.defineProperty(navigator, 'clipboard', {
      value: {
        writeText: async (value) => {
          window.copiedText = value
        },
      },
    })
    let attempts = 0
    window.__TAURI_INTERNALS__.invoke = async (command, args, options) => {
      if (command === 'send_message') {
        attempts++
        if (attempts === 1) throw { code: 'server_1', message: 'Post refused' }
        if (attempts === 2)
          await new Promise((resolve) => {
            window.confirmMessage = resolve
          })
      }
      if (command === 'save_profile_backup')
        return {
          filename: 'Sample.sideband-backup',
          words: 'these twelve example words simulate a backup for this automated browser check',
        }
      return base(command, args, options)
    }
  })
  const button = (name) => page.getByRole('button', { name, exact: true })
  const join = async (create) => {
    await page.getByRole('main').getByRole('button', { name: 'Join a server' }).click()
    await page.getByLabel('Server address or invitation').fill('fridaygames.example')
    await button('Find server').click()
    if (create) await page.getByLabel('Profile name').fill('Jules')
    await page.getByLabel(/^Username on /).fill('jules')
    await button('Join with profile').click()
    await button('Open #general').click()
  }
  await page.goto(url)
  await join(true)
  const editor = page.getByRole('textbox', { name: 'Message', exact: true })
  const reminder = page.getByRole('complementary', { name: 'Profile backup' })
  await editor.waitFor()
  assert.ok(await reminder.isHidden())
  if (compact) {
    // The new profile survived an exit before sending its first message.
    await page.reload()
    await join(false)
  }
  await editor.fill('Hello everyone')
  await editor.press('Enter')
  await page.getByText(/Post refused/).waitFor()
  assert.ok(await reminder.isHidden())
  await editor.press('Enter')
  await page.waitForFunction(() => !!window.confirmMessage)
  assert.ok(await reminder.isHidden())
  await page.keyboard.type('Next')
  await page.evaluate(() => window.confirmMessage())
  await reminder.waitFor()
  const focused = () => editor.evaluate((field) => field === document.activeElement)
  assert.ok(await focused())
  await page.keyboard.type(' draft')
  const draft = () => editor.evaluate((field) => field.value ?? field.textContent)
  assert.equal(await draft(), 'Next draft')
  await page.getByText('Hello everyone', { exact: true }).waitFor()
  const screenshot = async (state) => {
    if (process.env.BACKUP_SHOT)
      await page.screenshot({
        path: `${process.env.BACKUP_SHOT}/reminder-${state}.png`,
      })
  }
  await screenshot(page.viewportSize().width)
  if (compact) {
    await button('Save a backup').click()
    await button('Back').waitFor()
    await screenshot('save')
    await button('Back').click()
    await button('Save a backup').click()
    await button('Save backup file').click()
    await button('Copy key').waitFor()
    await screenshot('words')
    await page.keyboard.press('Escape')
    await button('Return to recovery words').click()
    await button('Copy key').click()
    await button('Copied').waitFor()
    assert.equal(
      await page.evaluate(() => window.copiedText),
      'these twelve example words simulate a backup for this automated browser check',
    )
    await screenshot('copied')
    await button('I saved my key').click()
    await button('Done').waitFor()
    await screenshot('ready')
    await button('Done').click()
  } else {
    await button('Save a backup').click()
    await button('Save backup file').click()
    await button('Copy key').waitFor()
    await page.keyboard.press('Escape')
    await button('Leave backup').click()
    assert.ok(await button('Copy key').isHidden())
    await button('Later').click()
  }
  await reminder.waitFor({ state: 'hidden' })
  assert.ok(await focused())
  assert.equal(await draft(), 'Next draft')
  await editor.press('Enter')
  await page.waitForFunction(() => window.compactCall.messagesSent.length === 2)
  assert.ok(await reminder.isHidden())
}
