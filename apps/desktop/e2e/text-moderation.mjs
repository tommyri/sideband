import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'

function moderationBridge() {
  const base = window.__TAURI_INTERNALS__.invoke
  let own = {}
  let target = {}
  window.timeouts = []
  window.restrict = (next) => {
    own = next
    window.emitRoomEvent('memberTimeoutChanged', { user: 'jules' })
  }
  window.__TAURI_INTERNALS__.invoke = async (command, args, options) => {
    if (command === 'get_posting_status') {
      return {
        serverTime: Date.now(),
        timeoutUntil: null,
        slowModeUntil: null,
        reason: '',
        ...(args.userId ? target : own),
      }
    }
    if (command === 'moderate_member') {
      window.timeouts.push(args.action)
      target = args.action.durationSeconds
        ? {
            timeoutUntil: Date.now() + args.action.durationSeconds * 1000,
            reason: args.action.reason,
          }
        : {}
      return
    }
    const result = await base(command, args, options)
    if (command === 'get_server_view') {
      for (const member of result.members) {
        member.canTimeout = member.id === 'owen'
        member.volume = 100
      }
    }
    if (command === 'chat_snapshot') result.canReact = result.reactions = true
    return result
  }
}

export async function checkTextModeration(page, url, openGeneral, withCustomEmoji) {
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    managedRooms: ['general', 'voice'],
    startInVoice: false,
  })
  await page.addInitScript(withCustomEmoji)
  await page.addInitScript(moderationBridge)
  await page.goto(url)
  await openGeneral(page)
  const button = (name) => page.getByRole('button', { name, exact: true })
  const shot = async (name) => {
    if (process.env.MODERATION_SHOT)
      await page.screenshot({
        path: `${process.env.MODERATION_SHOT}-${name}-${page.viewportSize().width}.png`,
      })
  }
  await button('Members').click()
  await page
    .getByRole('complementary', { name: 'Members' })
    .getByRole('button', { name: /Owen/ })
    .first()
    .click()
  await page.getByRole('menuitem', { name: 'View profile' }).click()
  const apply = button('Time out…')
  await apply.click()
  await page.keyboard.press('Escape')
  await apply.waitFor()
  assert.ok(await apply.evaluate((b) => b === document.activeElement))
  await apply.press('Enter')
  await page.getByRole('combobox', { name: 'Duration' }).selectOption('600')
  await page
    .getByLabel('Reason (optional)', { exact: true })
    .fill('Repeated posts during soundcheck')
  await shot('reason')
  await button('Time out').click()
  await button('Lift timeout…').waitFor()
  await button('Lift timeout…').scrollIntoViewIfNeeded()
  await shot('active')
  await button('Lift timeout…').click()
  await button('Lift timeout').click()
  await apply.waitFor()
  assert.deepEqual(
    await page.evaluate(() => window.timeouts.map((a) => a.durationSeconds)),
    [600, 0],
  )
  await button('Close member actions').click()
  await button('Close members').click()
  if (page.viewportSize().width <= 900) await button('Channels').click()
  await button('Room settings for general').click()
  await page.getByLabel('Slow mode', { exact: true }).selectOption('30')
  await shot('settings')
  await button('Save changes').click()
  await page.getByText('Changes saved.', { exact: true }).waitFor()
  await page.keyboard.press('Escape')
  if (page.viewportSize().width <= 900) await page.keyboard.press('Escape')
  const field = page.getByRole('textbox', { name: 'Message', exact: true })
  const send = button('Send')
  await page.locator('.chat-draft').waitFor()
  await page.locator('.chat-scroll [role=listitem]').first().hover()
  await button('Reply').first().click()
  await field.focus()
  await page.keyboard.type('I’ll bring the recorder :tapeloop:')
  await field.locator('img').waitFor()
  await page.evaluate(() =>
    window.restrict({
      timeoutUntil: Date.now() + 600000,
      slowModeUntil: Date.now() + 30000,
      reason: 'Repeated posts during soundcheck',
    }),
  )
  await page.locator('.chat .text-timeout').waitFor()
  await shot('blocked')
  assert.ok(await send.isDisabled())
  await page.keyboard.press('Enter')
  await page.keyboard.type('!')
  assert.ok(
    await field.evaluate((f) => f === document.activeElement && f.textContent.endsWith('!')),
  )
  await page.evaluate(() => window.restrict({ slowModeUntil: Date.now() + 1300 }))
  await page.getByText(/You can send again in/).waitFor()
  await shot('wait')
  assert.ok(await send.isDisabled())
  await page.locator('.chat .posting-notice').waitFor({ state: 'hidden' })
  assert.ok(await send.isEnabled())
  assert.equal(await page.evaluate(() => window.compactCall.messagesSent.length), 0)
  await page
    .getByText('You can send messages again.', { exact: true })
    .waitFor({ state: 'attached' })
  assert.equal(await field.locator('img').count(), 1)
  assert.ok(await page.getByText('Replying to Mina').isVisible())
}
