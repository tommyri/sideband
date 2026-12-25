import assert from 'node:assert/strict'

// 760 × 600 with the interface at 125% has 608 × 480 to lay out.
export const voiceSizes = [
  { name: 'desktop', viewport: { width: 1440, height: 900 } },
  { name: '760px', viewport: { width: 760, height: 600 } },
  { name: '125%', viewport: { width: 608, height: 480 }, deviceScaleFactor: 1.25 },
]
export const longRoom = 'Friday night listening party and after-show with the whole crew'
const late = { code: 'timeout', message: 'request timed out' }

/** Nothing in the voice bar may touch the message box or another control. */
async function assertClear(page, scene) {
  // Wait for the bar's row and the chat above it to take their new sizes.
  await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => done())))
  const found = await page.evaluate(() => {
    const visible = (element) => element.checkVisibility() && element.getClientRects().length > 0
    const rect = (element) => element.getBoundingClientRect()
    const name = (element) =>
      element.getAttribute('aria-label') || element.textContent.trim() || element.className
    const touch = (a, b) =>
      a.left < b.right - 0.5 &&
      b.left < a.right - 0.5 &&
      a.top < b.bottom - 0.5 &&
      b.top < a.bottom - 0.5
    const bar = document.querySelector('.voice-bar')
    const parts = [...bar.children].filter((part) => !part.matches('.sr-only'))
    const others = [
      ...document.querySelectorAll('.chat-composer, .chat-composer *, .room-toolbar, button'),
      ...document.querySelectorAll('.voice-dock-container .voice-dock'),
    ].filter((element) => !bar.contains(element) && visible(element))
    const problems = []
    for (const part of parts) {
      const box = rect(part)
      if (box.bottom > innerHeight + 0.5 || box.right > innerWidth + 0.5 || box.top < 0)
        problems.push(`${name(part)} leaves the window`)
      for (const other of others)
        if (touch(box, rect(other))) problems.push(`${name(part)} covers ${name(other)}`)
      for (const text of part.querySelectorAll('p, span:not(.sr-only)'))
        if (text.scrollHeight > text.clientHeight + 1 && getComputedStyle(text).display === 'block')
          problems.push(`${name(text)} is cut off`)
    }
    const inside = [...bar.querySelectorAll('button')].filter(visible)
    inside.forEach((a, i) =>
      inside.slice(i + 1).forEach((b) => {
        if (touch(rect(a), rect(b))) problems.push(`${name(a)} covers ${name(b)}`)
      }),
    )
    const field = document.querySelector('.chat-composer [aria-autocomplete="list"]')
    const at = rect(field)
    const top = document.elementFromPoint(at.left + at.width / 2, at.top + at.height / 2)
    if (!top?.closest('.chat-composer')) problems.push(`${name(top)} is over the message box`)
    return { parts: parts.length, problems }
  })
  assert.ok(found.parts > 0, `${scene}: the voice bar is empty`)
  assert.deepEqual(found.problems, [], scene)
}

/** Every voice state and message, with long names and reasons. `see` can look at each. */
export async function checkVoiceMessages(page, url, connectRoom, openGeneral, see = () => {}) {
  await page.addInitScript(connectRoom, {
    roomName: longRoom,
    extraRooms: [{ id: 'backstage', name: 'Backstage' }],
    startInVoice: false,
    scopedViews: true,
    talkingMode: 'vad',
  })
  await page.goto(url)
  await openGeneral(page)
  const bar = page.locator('.voice-bar')
  const row = page.locator('.voice-message')
  const scene = async (name) => {
    await assertClear(page, name)
    await see(name)
  }
  const click = (name) => bar.getByRole('button', { name }).click()
  const device = (capture) =>
    page.evaluate(
      (capture) =>
        window.emitRoomEvent('voiceDevice', {
          state: { kind: 'routes', capture, playback: 'wanted' },
        }),
      capture,
    )
  const join = async (name) => {
    const channels = page.getByRole('button', { name: 'Channels', exact: true })
    const drawer = await channels.isVisible()
    if (drawer) await channels.click()
    await page.getByRole('button', { name: `Open ${name} chat` }).click()
    await page.evaluate(() => (window.holdJoin = true))
    const button = page.locator('.join-voice')
    const { width } = await button.boundingBox()
    await button.click()
    await page.getByRole('button', { name: 'Joining…', exact: true }).waitFor()
    assert.ok(
      Math.abs((await button.boundingBox()).width - width) < 1,
      'the button keeps its width',
    )
  }

  await join(longRoom)
  await page.getByRole('button', { name: 'Joining…' }).waitFor()
  await bar.getByRole('button', { name: 'Cancel' }).waitFor()
  await scene('joining a first room')
  await bar.getByText('Taking longer than usual · Mic off').waitFor()
  await click('Cancel')
  await page.locator('.voice-joining').waitFor({ state: 'detached' })
  assert.equal(await page.evaluate(() => window.compactCall.leaves), 1)
  await page.evaluate((late) => window.answerJoin(late), late)
  assert.equal(await page.locator('.voice-failed, .voice-message').count(), 0)

  await page.waitForTimeout(350)
  await page.locator('.join-voice').click()
  await bar.getByRole('button', { name: 'Cancel' }).waitFor()
  await page.evaluate((late) => window.answerJoin(late), late)
  await bar.getByText('Couldn’t join · Night Shift didn’t answer in time').waitFor()
  await scene('a failed join')
  await click('Try again')
  await bar.getByText('Joining voice… · Mic off').waitFor()
  await page.evaluate(() => window.answerJoin())
  await bar.getByRole('button', { name: 'Leave voice' }).waitFor()
  await bar.locator('.call-identity').waitFor()

  // The last seat keeps its place while the room changes.
  const leave = bar.getByRole('button', { name: 'Leave voice' })
  const before = await leave.boundingBox()
  await join('Backstage')
  await bar.getByText('Joining voice… · Mic off').waitFor()
  assert.deepEqual(await leave.boundingBox(), before)
  await scene('switching rooms')
  await page.evaluate((late) => window.answerJoin(late), late)
  await bar.getByText(/No\slonger\sin\svoice/).waitFor()
  await scene('a failed switch')
  await click('Try again')
  await page.evaluate(() => window.answerJoin())
  await bar.locator('.call-identity').waitFor()

  await page.evaluate(() => window.moveVoice('voice', { ended: false }))
  await bar.getByText('Moved here · Joining voice… · Mic off').waitFor()
  await scene('moved by a moderator')
  await page.evaluate((late) => window.moveVoice('voice', { ended: true, error: late }), late)
  await bar.getByText(/Couldn’t move you here/).waitFor()
  await scene('a failed move')
  await click('Try again')
  await page.evaluate(() => window.answerJoin())
  await bar.locator('.call-identity').waitFor()

  await page.evaluate((late) => (window.refuseVoiceControl = late), late)
  await bar.getByRole('button', { name: 'Unmute' }).click()
  await row.getByText('Couldn’t unmute. Night Shift didn’t answer in time.').waitFor()
  await scene('an error in voice')
  await device('missing')
  await click('Dismiss message')
  await row.getByText('Microphone disconnected. Reconnecting…').waitFor()
  await scene('a notice in voice')
  await device('wanted')
  await row.waitFor({ state: 'detached' })

  const refusal =
    'the session limit of this very busy community server was reached, so nobody can change ' +
    'their microphone until another member has left one of the voice rooms'
  await page.evaluate((message) => {
    window.refuseVoiceControl = { code: 'server_9', message }
  }, refusal)
  await bar.getByRole('button', { name: 'Unmute' }).click()
  await row.getByText(/session limit/).waitFor()
  await scene('a long reason in voice')
  const channels = page.getByRole('button', { name: 'Channels', exact: true })
  if (await channels.isVisible()) {
    await channels.click()
    await page.locator('.voice-dock-container').waitFor()
    const [dock, message] = await Promise.all([
      page.locator('.voice-dock-container').boundingBox(),
      row.boundingBox(),
    ])
    assert.ok(dock.y + dock.height <= message.y, 'the account controls stay above the message')
    await see('a long reason with Channels open')
    await page.getByRole('button', { name: 'Close Channels' }).click()
  }
  // For 0.3 seconds after Cancel closes, a click in its place does nothing.
  await page.waitForTimeout(350)
  await leave.click()
  await page.locator('.call-identity').waitFor({ state: 'detached' })
  assert.equal(await row.count(), 0, 'the next voice action closes the message')

  await page.evaluate(() => {
    window.refuseLeave = { code: 'client', message: 'The audio worker did not stop in time' }
  })
  await page.locator('.join-voice').click()
  await page.evaluate(() => window.answerJoin())
  await bar.locator('.call-identity').waitFor()
  await page.waitForTimeout(350)
  await leave.click()
  await row.getByText('Couldn’t leave voice. The audio worker did not stop in time.').waitFor()
  await page.locator('.call-identity').waitFor({ state: 'detached' })
  await scene('an error outside voice')
  await click('Dismiss message')
  await row.waitFor({ state: 'detached' })
}
