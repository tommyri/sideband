import { openChannels } from './channels.mjs'
// Server administration → Apps (#87): from a file to an app that everyone has,
// and back. install-native.ts makes up the server.
import assert from 'node:assert/strict'
import { after, before } from 'node:test'
import { describe, test } from './shard.mjs'
import { chromium } from 'playwright'
import { noTouching } from './touching.mjs'
import { createServer } from 'vite'
import { chooseTool } from './administration.mjs'
import { openDock } from './dock.mjs'

let browser, vite
before(async () => {
  vite = await createServer({ server: { port: 0, strictPort: false }, logLevel: 'error' })
  await vite.listen()
  browser = noTouching(await chromium.launch())
})
after(async () => {
  await browser?.close()
  await vite?.close()
})

const SIZES = { desktop: [1440, 900], compact: [760, 600] }
async function open(t, { size = 'desktop', query = '' } = {}) {
  const [width, height] = SIZES[size]
  const page = await browser.newPage({ viewport: { width, height }, timezoneId: 'Europe/Oslo' })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  const errors = []
  page.on('pageerror', (error) => errors.push(error.message))
  t.after(() => assert.deepEqual(errors, []))
  await page.goto(`http://127.0.0.1:${vite.httpServer.address().port}/e2e/install.html?${query}`)
  const button = (name) => page.getByRole('button', { name, exact: true })
  const administration = async () => {
    await openChannels(page)
    await button('Server menu for Night Shift').click()
    await page.getByRole('menuitem', { name: 'Server administration' }).click()
    await chooseTool(page, 'Apps')
  }
  await administration()
  const file = (options = {}) => page.evaluate((options) => server.makeFile(options), options)
  const give = async (text, name = 'krillion.sideband') =>
    page
      .locator('input[type=file][accept=".sideband"]')
      .setInputFiles({ name, mimeType: 'application/octet-stream', buffer: Buffer.from(text) })
  const shot = async (name) => {
    if (!process.env.CHAT_SHOTS) return
    await page.evaluate(() => document.fonts.ready)
    await page.waitForTimeout(300)
    await page.screenshot({ path: `${process.env.CHAT_SHOTS}/install-${name}-${size}.png` })
  }
  const calls = () => page.evaluate(() => server.calls.map(([command]) => command))
  const last = () => page.evaluate(() => server.calls.at(-1)[1])
  const notice = page.locator('.app-notice')
  const heading = page.locator('.app-heading h3')
  return { page, button, administration, file, give, shot, calls, last, notice, heading }
}
const waitFor = async (done) => {
  for (let tries = 0; !(await done()); tries++) {
    assert.ok(tries < 50, 'It took too long.')
    await new Promise((next) => setTimeout(next, 50))
  }
}
const role = (page, name) => page.getByRole('checkbox', { name })
const certain = (page) => page.getByRole('radio', { name: 'Certain roles' })

describe('the Apps page', () => {
  for (const size of ['desktop', 'compact'])
    test(`from a file to an app, ${size}`, async (t) => {
      const { page, button, file, give, shot, calls, last, notice, heading } = await open(t, {
        size,
      })
      await page.getByText('No apps yet').waitFor()
      await shot('empty')
      await give(await file())
      await heading.getByText('Install Krillion').waitFor()
      assert.equal(
        await page.evaluate(() => document.activeElement.textContent),
        'Install Krillion',
      )
      await page.getByText('Nobody reads them early, not even admins.').waitFor()
      await shot('review')
      // Nothing in the file has run, and nothing is on the server.
      assert.equal(await page.evaluate(() => server.ran), 0)

      await button('Try it first').locator('visible=true').click()
      await page.locator('.app-try .scene').waitFor()
      await page.locator('.app-try').getByText('Robin', { exact: true }).waitFor()
      await shot('try')
      // A press works, but only here.
      const picture = page.locator('.app-try .scene')
      const before = await picture.ariaSnapshot()
      await button('Dive deeper').click()
      await waitFor(async () => (await picture.ariaSnapshot()) !== before)
      assert.deepEqual(await calls(), [])
      const [scene, window] = await Promise.all(
        ['.app-try', '.admin-window'].map((at) => page.locator(at).boundingBox()),
      )
      assert.ok(Math.abs(scene.x + scene.width - window.x - window.width) <= 1)
      await page.keyboard.press('Escape')
      await heading.getByText('Install Krillion').waitFor()

      await certain(page).check()
      assert.ok(await button('Install Krillion').isDisabled())
      await role(page, 'Mod').check()
      await shot('roles')
      await page.getByRole('radio', { name: 'Everyone' }).check()
      await button('Install Krillion').click()
      await notice.getByText('Krillion is installed').waitFor()
      assert.equal((await last()).roles, null)
      await page.getByText('Everyone can use it').waitFor()
      await page.locator('.app-entry-line').getByText('Nobody has dived yet').waitFor()
      await shot('list')

      await button('Tell #general').click()
      await page.locator('.admin-window').waitFor({ state: 'detached' })
      await page.getByText('Krillion is here! You’ll find it below the channels.').waitFor()
      assert.deepEqual(await calls(), ['install_app'])
      await shot('tell')
    })

  test('who can use it changes when it is saved', async (t) => {
    const { page, button, shot, calls, last, notice } = await open(t, { query: 'installed' })
    await button('Manage Krillion').click()
    await certain(page).check()
    assert.ok(await button('Save changes').isDisabled())
    await role(page, 'Game night').check()
    await page.getByText('Krillion disappears for everyone else.').waitFor()
    await shot('edited')

    // Closing asks first, and so the choice is still here.
    await button('Close').click()
    await page.getByRole('dialog', { name: 'Discard your changes?' }).waitFor()
    await page.locator('.admin-discard').getByRole('button', { name: 'Cancel' }).click()

    await page.evaluate(() => (server.fails = { code: 'conflict' }))
    await button('Save changes').click()
    await notice.getByText('Check it and save again.').waitFor()
    await page.evaluate(() => server.change('app1', {}, { everyone: false, roleIds: ['mod'] }))
    await button('Save changes').click()
    await button('Update from a file').waitFor()
    assert.deepEqual((await last()).roles, ['game'])
    assert.equal((await last()).revision, 2)
    assert.equal((await calls()).length, 2)
    await button('Back to Apps').click()
    await page.getByText('Game night can use it').waitFor()
    assert.equal(await page.evaluate(() => document.activeElement.textContent), 'Manage')
  })

  for (const size of ['desktop', 'compact'])
    test(`whoever installs it chooses where it posts, ${size}`, async (t) => {
      const { page, button, file, give, shot, last, notice } = await open(t, { size })
      await give(await file({ post: true }))
      await page.getByText('When everyone’s in or the round closes.').waitFor()
      const where = page.getByRole('combobox', { name: 'Where it posts' })
      assert.equal(await where.inputValue(), 'general')
      await shot('review-post')
      await button('Install Krillion').click()
      await notice.getByText('Krillion is installed').waitFor()
      assert.equal((await last()).channel, 'general')
      await page.getByText('Posts in #general').waitFor()
      await shot('list-post')

      await button('Manage Krillion').click()
      await where.selectOption('Nowhere')
      await shot('edited-post')
      await button('Save changes').click()
      await button('Update from a file').waitFor()
      assert.deepEqual([(await last()).channel, (await last()).roles], [null, null])
      await button('Back to Apps').click()
      await page.getByText('Everyone can use it').waitFor()
      assert.equal(await page.getByText('Posts in').count(), 0)

      // A version that starts to post asks where.
      await page.evaluate(() => {
        server.apps[0].file = server.makeFile()
        server.change('app1', { hash: 'before' })
      })
      await button('Manage Krillion').click()
      await where.waitFor({ state: 'detached' })
      await give(await file({ version: '1.1', post: true }))
      await page.getByText('It asks for something new').waitFor()
      await button('Update Krillion').click()
      await notice.getByText('It can post in a channel now. Choose one below.').waitFor()
      assert.equal(await where.inputValue(), '')
    })

  test('someone else’s change shows before it is written over', async (t) => {
    const { page, button, notice } = await open(t, { query: 'installed' })
    await button('Manage Krillion').click()
    await certain(page).check()
    await role(page, 'Mod').check()
    await page.evaluate(() => server.change('app1', {}, { everyone: false, roleIds: ['game'] }))
    await notice.getByText('Someone else changed this app').waitFor()
    await button('Cancel').click()
    assert.ok(await role(page, 'Game night').isChecked())
    await page.evaluate(() => server.change('app1', {}, { removedAt: 1, deletesAt: 2 }))
    await page.getByText('Krillion is removed').waitFor()
  })

  for (const size of ['desktop', 'compact'])
    test(`an update, a removal and an undo, ${size}`, async (t) => {
      const { page, button, file, give, shot, calls, notice, heading } = await open(t, {
        size,
        query: 'installed',
      })
      // From the list too, since it is a file of an app that is here.
      await give(await file({ version: '1.1', extra: true }))
      await heading.getByText('Update Krillion').waitFor()
      await page.getByText('From version 1.0 to 1.1').waitFor()
      await page.getByText('It asks for something new').waitFor()
      assert.equal(
        await page.locator('.app-powers li strong').first().innerText(),
        'Share what members add New',
      )
      await button('Cancel').click()
      await give(await file({ version: '1.2' }))
      await page.getByText('It asks for nothing new').waitFor()
      await shot('update')
      await button('Update Krillion').click()
      await notice.getByText('Krillion is updated').waitFor()
      await page.getByText('Version 1.2 by Mina').waitFor()

      await button('Remove').click()
      await shot('remove')
      await button('Keep Krillion').click()
      await button('Remove').click()
      await button('Remove Krillion').click()
      await page.getByText('No other apps').waitFor()
      await shot('removed')
      await give(await file())
      await notice.getByText('It was removed not long ago.').waitFor()
      await button('Bring Krillion back').click()
      await notice.getByText('Krillion is back').waitFor()
      await button('Manage Krillion').click()
      await button('Remove').click()
      await button('Remove Krillion').click()
      await button('Delete Krillion now').click()
      // Outside the question is a no.
      await page.mouse.click(5, 5)
      await page.locator('.app-ask').waitFor({ state: 'detached' })
      await button('Delete Krillion now').click()
      await button('Delete for good').click()
      await page.getByText('No apps yet').waitFor()
      assert.deepEqual(await calls(), [
        'update_app',
        'remove_app',
        'restore_app',
        'remove_app',
        'delete_app',
      ])
    })

  test('a file that can’t be used says why, and what to do', async (t) => {
    const { page, file, give, shot, notice, calls } = await open(t)
    await give((await file()).replace('"fine"', '"changed"'))
    await notice.getByText('Krillion wasn’t installed').waitFor()
    await notice.getByText('Ask for a new copy.').waitFor()
    await shot('wrong')
    await give('not an app', 'holiday.jpg')
    await notice.getByText('holiday.jpg wasn’t installed').waitFor()
    await give('x'.repeat(4 * 1024 * 1024 + 1), 'film.mov')
    await notice.getByText('It’s larger than 4 MB').waitFor()
    assert.equal(await notice.count(), 1)
    assert.equal(await page.getByRole('alert').count(), 1)
    assert.deepEqual(await calls(), [])
  })

  test('a file can be dropped on the page', async (t) => {
    const { page, file, heading } = await open(t)
    const text = await file()
    const drop = await page.evaluateHandle((text) => {
      const data = new DataTransfer()
      data.items.add(new File([text], 'krillion.sideband'))
      return data
    }, text)
    const empty = page.locator('.app-empty')
    await empty.dispatchEvent('dragover', { dataTransfer: drop })
    await page.locator('[data-dropping]').waitFor()
    await empty.dispatchEvent('drop', { dataTransfer: drop })
    await heading.getByText('Install Krillion').waitFor()
    assert.equal(await page.locator('[data-dropping]').count(), 0)
  })

  test('an answer that never comes is found out from the list', async (t) => {
    const { page, button, file, give, notice, calls } = await open(t)
    await give(await file())
    await page.evaluate(() => (server.fails = { code: 'timeout' }))
    await button('Install Krillion').click()
    await notice.getByText('Krillion wasn’t installed').waitFor()
    await page.evaluate(() => (server.loses = true))
    await button('Install Krillion').click()
    await notice.getByText('Krillion is installed').waitFor()
    assert.equal((await calls()).length, 2)
  })

  test('Open goes to its room, and an app that isn’t for you has no Open', async (t) => {
    const { page, button, administration } = await open(t, { query: 'installed' })
    await button('Open Krillion').click()
    await page.locator('.admin-window').waitFor({ state: 'detached' })
    assert.equal(await page.locator('.conversation-title h1').innerText(), 'Night Shift\nKrillion')
    await administration()
    await page.evaluate(() =>
      server.change('app1', { canUse: false }, { everyone: false, roleIds: ['mod'] }),
    )
    await page.getByText('Mod can use it').waitFor()
    assert.equal(await button('Open Krillion').count(), 0)
  })

  test('Open closes Settings too, when that is where you came from', async (t) => {
    const { page, button } = await open(t, { query: 'installed' })
    await page.locator('.admin-window').getByRole('button', { name: 'Close', exact: true }).click()
    await (await openDock(page)).click()
    const settings = page.locator('.settings-window')
    await settings.waitFor()
    await button('Server administration').click()
    await chooseTool(page, 'Apps')
    await button('Open Krillion').click()
    await page.locator('.admin-window').waitFor({ state: 'detached' })
    await settings.waitFor({ state: 'detached' })
    assert.equal(await page.locator('.conversation-title h1').innerText(), 'Night Shift\nKrillion')
  })
})
