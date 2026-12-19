import { liveSettings } from './live-settings.mjs'
import { chooseTool } from './administration.mjs'
import { openDock } from './dock.mjs'
import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'

function installStorage() {
  const mib = 1024 ** 2
  let policy = { needsChoice: true, period: null, revision: '0' }
  const usage = (files, size, stored, privateFiles = 0, privateSize = 0) => ({
    files,
    bytes: size * mib,
    storedBytes: stored * mib,
    reclaimableBytes: stored * mib,
    privateFiles,
    privateBytes: privateSize * mib,
  })
  const channels = [
    ['general', 'general', 37, 318],
    ['studio', 'studio', 28, 164],
    ['voice', 'Green Room', 15, 62],
  ]
  const members = [
    ['mina', 'Mina', 32, 242],
    ['owen', 'Owen', 26, 180],
    ['jules', 'Alex', 22, 122],
  ]
  const largest = [
    ['Live set.mp4', 22, 12],
    ['Rehearsal.webm', 19, 9],
    ['Cover.png', 17, 6],
    ['December mix.wav', 16, 1],
  ]
  const oldest = [
    ['October.pdf', 2, 1],
    ['Intro.mp3', 4, 2],
    ['Sunrise.jpg', 3, 5],
    ['Evening mix.wav', 8, 8],
  ]
  let pending
  window.applied = []
  window.changePeriod = (period) => {
    policy = { needsChoice: false, period, revision: String(Number(policy.revision) + 1) }
    window.emitRoomEvent('uploadPeriodChanged')
  }
  const install = () => {
    const { invoke } = window.__TAURI_INTERNALS__
    window.__TAURI_INTERNALS__.invoke = async (command, args) => {
      switch (command) {
        case 'get_upload_storage':
          return {
            policy,
            usage: usage(96, 640, 592, 16, 96),
            change: { actorName: 'Mina', changedAtMs: 1 },
          }
        case 'upload_breakdown':
          return (args.group === 'channel' ? channels : members).map(([id, name, files, size]) => ({
            id,
            name,
            files,
            bytes: size * mib,
          }))
        case 'upload_files': {
          const rows = args.sort === 'largest' ? largest : oldest
          return rows
            .map(([filename, size, day], i) => ({
              id: filename,
              filename,
              size: size * mib,
              createdAtMs: Date.UTC(2026, args.sort === 'largest' ? 11 : 9, day),
              channelId: channels[i % 3][0],
              channelName: channels[i % 3][1],
              memberId: members[i % 3][0],
              memberName: members[i % 3][1],
            }))
            .filter((file) => !(window.lostAccess && file.channelId === 'studio'))
        }
        case 'review_uploads': {
          const { rule } = args.change
          pending = {
            token: JSON.stringify(args.change),
            usage: !rule
              ? usage(34, 226, 208, 6, 32)
              : rule.kind === 'selection'
                ? usage(rule.ids.length, 22, 22)
                : rule.serverWide
                  ? usage(4, 83, 62, 2, 42)
                  : usage(2, 41, 41),
          }
          return pending
        }
        case 'apply_uploads':
          if (args.token !== pending.token || JSON.stringify(args.change) !== args.token)
            throw Error('Applied an unreviewed change')
          if (window.rejectConfirmation) {
            window.rejectConfirmation = false
            throw { code: 'conflict' }
          }
          window.applied.push(args.change)
          if (args.change.kind === 'retention') window.changePeriod(args.change.period)
          return pending
        default:
          return invoke(command, args)
      }
    }
  }
  if (window.__TAURI_INTERNALS__) install()
  else document.addEventListener('readystatechange', install, { once: true })
}

export async function checkStorage(page, url) {
  const errors = []
  page.on('pageerror', (e) => errors.push(e.message))
  const shot = async (name) => {
    if (process.env.UPLOAD_SHOT)
      await page.screenshot({ path: process.env.UPLOAD_SHOT + '/storage-' + name + '.png' })
  }
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    startInVoice: false,
    permissions: { canManageServer: true, canModerateMembers: true },
    extraRooms: [{ id: 'studio', kind: 2, name: 'studio' }],
  })
  await page.addInitScript(installStorage)
  await page.addInitScript(liveSettings)
  await page.goto(url)
  const button = (name) => page.getByRole('button', { name, exact: true })
  const tab = (name) => page.getByRole('tab', { name, exact: true })
  const storage = page.getByRole('dialog', { name: 'Storage', exact: true })
  const review = page.locator('.storage-review')
  const checkFileRange = async () => {
    const visible = await storage.locator('.inventory-files').evaluate((list) => {
      const bottom = list.getBoundingClientRect().bottom
      return Array.from(list.querySelectorAll('.inventory-file')).filter((file) => {
        const box = file.getBoundingClientRect()
        return box.y + box.height / 2 <= bottom
      }).length
    })
    assert.ok(visible >= 2)
    await storage.getByText('1–' + visible + ' of 80 files').waitFor()
  }
  const escape = () => page.keyboard.press('Escape')
  const focused = (element) => element.evaluate((el) => el === document.activeElement)
  await button('Keep forever').waitFor()
  await page.evaluate(() => document.fonts.ready)
  await shot('upgrade')
  await escape()
  await storage.waitFor({ state: 'hidden' })
  assert.deepEqual(await page.evaluate(() => window.applied), [])
  await page.reload()
  await (await openDock(page)).click()
  await button('Server administration').click()
  await page.locator('.admin-window').waitFor()
  await shot('entry')
  await chooseTool(page, 'Storage')
  await storage.getByText('#studio').waitFor()
  await shot('overview')
  await storage.getByRole('button', { name: 'Members', exact: true }).click()
  await storage.getByText('Owen').waitFor()
  await shot('members')
  await tab('Overview').focus()
  await page.keyboard.press('ArrowRight')
  assert.equal(await focused(tab('Files')), true)
  const first = storage.getByRole('checkbox', { name: /Live set/ })
  await first.waitFor()
  await checkFileRange()
  await shot('files')
  await first.focus()
  await page.keyboard.press('Space')
  assert.ok(await first.isChecked())
  await shot('selected')
  await button('Oldest').click()
  await storage.getByText('October.pdf').waitFor()
  await button('Largest').click()
  await first.waitFor()
  assert.ok(await first.isChecked())
  await button('Review removal').click()
  await review.getByText('Remove 1 file?').waitFor()
  assert.equal(await focused(review.getByRole('button', { name: 'Cancel' })), true)
  await escape()
  await review.waitFor({ state: 'detached' })
  assert.ok(await first.isChecked())

  await tab('Retention').click()
  await button('Set a period').click()
  const amount = storage.getByLabel('Retention amount')
  await amount.fill('0')
  assert.equal(await button('Review changes').isDisabled(), true)
  await amount.fill('7')
  await shot('period')
  await button('Review changes').click()
  await review.getByText('6 · 32 MiB').waitFor()
  await shot('shorten')
  await escape()
  await review.waitFor({ state: 'detached' })
  assert.equal(await amount.inputValue(), '7')
  assert.deepEqual(await page.evaluate(() => window.applied), [])
  await page.evaluate(() => window.changePeriod(null))
  await button('Load changes').waitFor()
  assert.equal(await amount.inputValue(), '7')
  await shot('stale')
  await button('Load changes').click()
  await button('Set a period').click()
  await button('Review changes').click()
  await button('Save and expire').click()
  await storage.getByText('Changes saved').waitFor()
  await shot('saved')
  assert.deepEqual(await page.evaluate(() => window.applied), [
    { kind: 'retention', period: { value: 7, unit: 'days' }, revision: '1' },
  ])

  await tab('Files').click()
  await button('Clean up by rule').click()
  const scope = storage.getByRole('checkbox', { name: /Include private/ })
  await scope.check()
  await button('Older than').click()
  assert.equal(await scope.isChecked(), false)
  await button('Member').click()
  assert.equal(await scope.count(), 0)
  await button('Larger than').click()
  await scope.check()
  await shot('rule')
  await button('Review removal').click()
  await review.getByText('2 · 42 MiB').waitFor()
  assert.equal(await focused(review.getByRole('button', { name: 'Cancel' })), true)
  await shot('confirm')
  await page.evaluate(() => {
    window.rejectConfirmation = true
  })
  await button('Remove files').click()
  await button('Review again').click()
  await button('Remove files').click()
  await storage.getByText('4 files removed').waitFor()
  await shot('result')
  assert.deepEqual(await page.evaluate(() => window.applied.slice(1)), [
    { kind: 'cleanup', rule: { kind: 'largerThan', bytes: 18 * 1024 ** 2, serverWide: true } },
  ])
  await button('Done').click()
  await storage.waitFor({ state: 'hidden' })
  assert.equal(await focused(button('Server administration')), true)
  await button('Server administration').click()
  await page.setViewportSize({ width: 608, height: 480 })
  await chooseTool(page, 'Storage')
  await storage.getByText('#studio').waitFor()
  await page.evaluate(() => (document.documentElement.dataset.theme = 'light'))
  await shot('scaled')
  await button('View files').click()
  await first.waitFor()
  await checkFileRange()
  await shot('scaled-files')
  await button('Clean up by rule').click()
  await scope.check()
  await shot('scaled-rule')
  await button('Review removal').click()
  await review.getByText('2 · 42 MiB').waitFor()
  await review.getByRole('button', { name: 'Cancel' }).click()
  await tab('Retention').click()
  await amount.waitFor()
  await shot('scaled-retention')
  assert.ok(await storage.evaluate((el) => el.scrollWidth <= el.clientWidth))
  await amount.fill('4')
  await tab('Files').click()
  await storage.getByRole('button', { name: 'Cancel' }).click()
  const restricted = storage.getByRole('checkbox', { name: /Rehearsal.webm/ })
  await restricted.check()
  await button('Review removal').click()
  await review.getByText(/Rehearsal.webm/).waitFor()
  await page.evaluate(() => {
    window.lostAccess = true
    window.setRoomAccess('studio', false)
  })
  await review.waitFor({ state: 'detached' })
  await first.waitFor()
  assert.equal(await restricted.count(), 0)
  assert.equal(await button('Review removal').isDisabled(), true)
  await tab('Retention').click()
  assert.equal(await amount.inputValue(), '4')
  assert.equal(await page.evaluate(() => window.applied.length), 2)
  await escape()
  assert.deepEqual(errors, [])
}
