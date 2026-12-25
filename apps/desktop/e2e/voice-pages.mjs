import assert from 'node:assert/strict'
import { longRoom, voiceSizes } from './voice-messages.mjs'

export const pageSizes = [
  voiceSizes[0],
  { name: '900px', viewport: { width: 900, height: 700 } },
  ...voiceSizes.slice(1),
]
export const topBars = ['no bar', 'Rejoin', 'Settings were reset', 'Your stats']

const late = { code: 'timeout', message: 'request timed out' }
export const longReason =
  'the session limit of this very busy community server was reached, so nobody can change ' +
  'their microphone until another member has left one of the voice rooms. '

/**
 * Measures the whole window: the page ends where the voice bar starts, the
 * message box is inside the window, and nothing in the voice bar touches a
 * control outside it. Only what is on screen counts, not what a page scrolled
 * away.
 */
export async function assertPage(page, scene, { parts, top = 0 } = {}) {
  await page.evaluate(
    () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => done()))),
  )
  const found = await page.evaluate(() => {
    const name = (element) =>
      (element.getAttribute('aria-label') || element.textContent.trim() || element.className).slice(
        0,
        60,
      )
    const seen = (element) => {
      if (!element.checkVisibility({ visibilityProperty: true })) return
      let { left, top, right, bottom } = element.getBoundingClientRect()
      for (let box = element.parentElement; box; box = box.parentElement) {
        if (getComputedStyle(box).overflow === 'visible') continue
        const clip = box.getBoundingClientRect()
        left = Math.max(left, clip.left)
        top = Math.max(top, clip.top)
        right = Math.min(right, clip.right)
        bottom = Math.min(bottom, clip.bottom)
      }
      if (right - left > 1 && bottom - top > 1) return { left, top, right, bottom }
    }
    const touch = (a, b) =>
      a.left < b.right - 0.5 &&
      b.left < a.right - 0.5 &&
      a.top < b.bottom - 0.5 &&
      b.top < a.bottom - 0.5
    const problems = []
    const voice = document.querySelector('.voice-bar')
    const within = (element) => {
      const box = element.getBoundingClientRect()
      if (
        box.top < -0.5 ||
        box.left < -0.5 ||
        box.bottom > innerHeight + 0.5 ||
        box.right > innerWidth + 0.5
      )
        problems.push(`${name(element)} leaves the window`)
      return box
    }
    const controls = [
      ...document.querySelectorAll(
        '.app-shell :is(button, a, input, select, .chat-composer, .voice-dock-container)',
      ),
    ].filter((element) => !voice.contains(element) && !element.closest('dialog'))
    const parts = [...voice.children].filter((part) => !part.matches('.sr-only'))
    for (const part of parts) {
      const box = within(part)
      for (const control of controls) {
        const other = seen(control)
        if (other && touch(box, other)) problems.push(`${name(part)} touches ${name(control)}`)
      }
    }
    for (const button of voice.querySelectorAll('button')) {
      within(button)
      const box = button.getBoundingClientRect()
      const hit = document.elementFromPoint((box.left + box.right) / 2, (box.top + box.bottom) / 2)
      if (!button.contains(hit)) problems.push(`${name(button)} is covered by ${name(hit)}`)
    }
    // The account controls leave the page's own controls free as well.
    const dock = seen(document.querySelector('.voice-dock-container'))
    for (const control of document.querySelectorAll('main :is(button, a, input, select)')) {
      const box = dock && seen(control)
      if (
        box &&
        !box.covered &&
        !document.querySelector('[data-channels-open]') &&
        touch(dock, box)
      )
        problems.push(`the account controls cover ${name(control)}`)
    }
    const composer = document.querySelector('.chat-composer')
    // The open Channels cover the page on purpose, and nothing in the voice bar.
    const covered = !!document.querySelector('[data-channels-open]')
    if (composer && !covered) {
      const text = composer.querySelector('[aria-autocomplete="list"]')
      const editor = composer.querySelector('.chat-editor')
      const parts = [composer, editor, text, ...editor.querySelectorAll('button')]
      const end = Math.max(...parts.map((part) => within(part).bottom))
      const start = Math.min(...parts.map((part) => part.getBoundingClientRect().top))
      if (start < document.querySelector('.room-toolbar').getBoundingClientRect().bottom - 0.5)
        problems.push('the message box starts above the page')
      const { left, right, top, bottom } = text.getBoundingClientRect()
      const hit = document.elementFromPoint((left + right) / 2, (top + bottom) / 2)
      if (!composer.contains(hit)) problems.push(`${name(hit)} is over the message box`)
      if (end > voice.getBoundingClientRect().top + 0.5)
        problems.push('the message box ends below the voice bar')
    }
    const workspace = document.querySelector('.app-workspace').getBoundingClientRect()
    const tops = [...document.querySelectorAll('.update-return')].filter((e) => e.checkVisibility())
    const above = tops.reduce((sum, e) => sum + e.getBoundingClientRect().height, 0)
    if (Math.abs(workspace.top - above) > 1) problems.push(`the page starts at ${workspace.top}`)
    const end = innerHeight - voice.getBoundingClientRect().height
    if (Math.abs(workspace.bottom - end) > 1)
      problems.push(`the page ends at ${workspace.bottom}, not at ${end}`)
    return { parts: parts.length, top: tops.length, problems }
  })
  assert.deepEqual(found.problems, [], scene)
  if (parts !== undefined) assert.equal(found.parts, parts, `${scene}: rows in the voice bar`)
  assert.equal(found.top, top, `${scene}: bars at the top`)
}

const button = (page, name) => page.getByRole('button', { name, exact: true })

const setup = (page, connectRoom, topBar, options = {}) =>
  Promise.all([
    page.addInitScript(connectRoom, {
      roomName: longRoom,
      extraRooms: [{ id: 'backstage', name: 'Backstage' }],
      extraServers: 1,
      profileName: 'Jules',
      startInVoice: false,
      scopedViews: true,
      talkingMode: 'vad',
      buildVersion: '0.0.1',
      settingsReset: topBar === 'Settings were reset' ? { audio: true } : {},
      statsNotice: topBar === 'Your stats',
      ...options,
    }),
    topBar === 'Rejoin' &&
      page.addInitScript((room) => {
        const hint = {
          serverId: 'night',
          channelId: 'voice',
          room,
          userId: 'jules',
          profileId: 'primary',
          version: '0.0.1',
          created: Date.now(),
          deafened: false,
        }
        localStorage.setItem('sideband.updateReturn', JSON.stringify(hint))
      }, longRoom),
  ])

const notice = (page, message) =>
  page.evaluate(
    (message) => window.emitRoomEvent('voiceDevice', { state: { kind: 'unavailable', message } }),
    message,
  )

/** Every page with every kind of voice bar, below each bar that can be at the top. */
export async function checkVoicePages(page, url, connectRoom, openGeneral, topBar, see = () => {}) {
  await setup(page, connectRoom, topBar)
  await page.goto(url)
  await openGeneral(page)
  if (topBar !== 'no bar') await page.locator('.update-return').waitFor()
  let top = topBar === 'no bar' ? 0 : 1
  const channels = button(page, 'Channels')
  // Opening a server shows its Welcome page first.
  const open = async (name) => {
    if (await channels.isVisible()) await channels.click()
    await button(page, name).click()
    await page.locator('.chat-composer').waitFor()
  }
  const everywhere = async (state, parts) => {
    const look = async (where) => {
      await see(`${where}, ${state}`)
      await assertPage(page, `${where}, ${state}, ${topBar}`, { parts, top })
    }
    await open('Open text channel general')
    await look('a workspace')
    if (await channels.isVisible()) {
      await channels.click()
      await look('Channels')
    }
    await page.locator('.server-rail .brand-mark').click()
    await page.getByRole('heading', { name: 'Your servers' }).waitFor()
    await look('Home')
    await page
      .locator('.server-rail')
      .getByRole('button', { name: /Server 0/ })
      .click()
    await page.locator('.server-home').waitFor()
    await look('a disconnected server')
    await page
      .locator('.server-rail')
      .getByRole('button', { name: /Night Shift/ })
      .click()
    await page.locator('.live-workspace').waitFor()
  }
  await everywhere('outside voice', 0)
  await open(`Open ${longRoom} chat`)
  await page.evaluate(() => (window.holdJoin = true))
  await page.locator('.join-voice').click()
  await page.locator('.voice-joining').waitFor()
  await everywhere('joining', 1)
  await page.evaluate((late) => window.answerJoin(late), late)
  await page.locator('.voice-failed').waitFor()
  await everywhere('a failed join', 1)
  await button(page, 'Dismiss message').click()
  await notice(page, longReason.trim())
  await page.locator('.voice-message').waitFor()
  await everywhere('a message outside voice', 1)

  await open(`Open ${longRoom} chat`)
  await page.locator('.join-voice').click()
  await page.locator('.voice-joining').waitFor()
  await page.evaluate(() => window.answerJoin())
  await page.locator('.call-identity').waitFor()
  // Voice is back, so nothing is left to return to.
  if (topBar === 'Rejoin') top = 0
  if (!(await page.locator('.voice-message').isVisible())) await notice(page, longReason.trim())
  await everywhere('a message in voice', 2)
  await button(page, 'Dismiss message').click()
  await everywhere('in voice', 1)
}

/** The page of a server that Sideband opens by itself, and could not reach. */
export async function checkVoiceAtStartup(page, url, connectRoom, topBar, see = () => {}) {
  await setup(page, connectRoom, topBar, { savedProfile: true })
  await page.addInitScript(() => {
    const target = { serverId: 'server-0', profileId: 'primary', userId: 'jules' }
    localStorage.setItem('sideband.startup', JSON.stringify(target))
    const base = window.__TAURI_INTERNALS__.invoke
    window.__TAURI_INTERNALS__.invoke = async (command, args, options) => {
      if (command === 'connect') throw { code: 'timeout' }
      return base(command, args, options)
    }
  })
  await page.goto(url)
  await page.locator('.startup-connection').waitFor()
  await page.getByText('We couldn’t connect at startup').waitFor()
  if (topBar !== 'no bar') await page.locator('.update-return').waitFor()
  const top = topBar === 'no bar' ? 0 : 1
  const look = async (state, parts) => {
    await see(`startup, ${state}`)
    await assertPage(page, `startup, ${state}, ${topBar}`, { parts, top })
  }
  await look('outside voice', 0)
  await notice(page, longReason.trim())
  await page.locator('.voice-message').waitFor()
  await look('a message outside voice', 1)
}

/** A reaction that the server refuses, which shows a toast. */
function refuseReactions() {
  const base = window.__TAURI_INTERNALS__.invoke
  window.__TAURI_INTERNALS__.invoke = async (command, args, options) => {
    if (command === 'react')
      throw { code: 'message_limit', message: 'message reaction limit', limit: 2 }
    if (command === 'upload_period') return { period: null }
    if (command === 'attachment_transfer') return 'staged-' + args.request.transfer
    const value = await base(command, args, options)
    if (command !== 'chat_snapshot') return value
    const reactions = [{ emoji: '🔥', key: '🔥', count: 4 }]
    return {
      ...value,
      reactions: true,
      canReact: true,
      messages: value.messages.map((m, i) => (i ? m : { ...m, reactions, reactionsRevision: 1 })),
    }
  }
}

/** The longest message beside the fullest message box, and then a toast. */
export async function checkFullComposer(
  page,
  url,
  connectRoom,
  openGeneral,
  topBar,
  see = () => {},
) {
  await setup(page, connectRoom, topBar, { startInVoice: true })
  await page.addInitScript(refuseReactions)
  await page.goto(url)
  await openGeneral(page)
  const bar = page.locator('.voice-bar')
  const row = page.locator('.voice-message')
  await bar.locator('.call-identity').waitFor()
  const top = topBar === 'no bar' ? 0 : 1
  const look = async (state, parts) => {
    await see(state)
    await assertPage(page, `${state}, ${topBar}`, { parts, top })
  }
  // A toast is above the message box, also after a voice row has moved it.
  const clearOfToast = async (below) => {
    await page.waitForTimeout(100)
    const [toast, box] = await Promise.all(
      [page.locator('.toast'), below].map((part) => part.boundingBox()),
    )
    assert.ok(toast.y + toast.height <= box.y, `a toast at ${toast.y} covers ${box.y}`)
  }
  const refuse = async (message) => {
    await page.evaluate((message) => {
      window.refuseVoiceControl = { code: 'server_9', message }
    }, message)
    await bar.getByRole('button', { name: 'Mute' }).click()
    await row.waitFor()
  }
  await button(page, 'fire, 4 reactions').click()
  await page.locator('.toast').waitFor()
  await clearOfToast(page.locator('.chat-composer'))
  await refuse(longReason.trim())
  await see('a toast with a message')
  await clearOfToast(page.locator('.chat-composer'))
  if (await button(page, 'Channels').isVisible()) await button(page, 'Channels').click()
  await page.locator('.server-rail .brand-mark').click()
  await page.getByRole('heading', { name: 'Your servers' }).waitFor()
  await see('a toast on Home')
  await clearOfToast(bar)
  await button(page, 'Close').click()
  await page
    .locator('.server-rail')
    .getByRole('button', { name: /Night Shift/ })
    .click()
  await openGeneral(page)
  await button(page, 'Dismiss message').click()

  const compose = async () => {
    const message = page.locator('.chat-scroll li, .chat-scroll [role="listitem"]').last()
    await message.hover()
    await button(page, 'Reply').last().click()
    const [picker] = await Promise.all([
      page.waitForEvent('filechooser'),
      button(page, 'Attach').click(),
    ])
    await picker.setFiles(
      Array.from({ length: 10 }, (_, i) => ({
        name: `Field recording number ${i + 1} from the north entrance.txt`,
        mimeType: 'text/plain',
        buffer: Buffer.alloc(128),
      })),
    )
    await page.getByRole('list', { name: 'Attachments to send' }).waitFor()
    const input = page.getByRole('textbox', { name: 'Message', exact: true })
    await input.fill('One')
    for (const line of ['Two', 'Three', 'Four', 'Five', 'Six']) {
      await input.press('Shift+Enter')
      await page.keyboard.insertText(line)
    }
  }
  await compose()
  await look('a full message box', 1)
  await refuse(longReason.repeat(12).trim())
  await look('a full message box with the longest message', 2)

  // The text scrolls by itself, also from the keyboard.
  const text = row.locator('.voice-text')
  await row.getByRole('button', { name: 'Dismiss message' }).focus()
  await page.keyboard.press('Shift+Tab')
  assert.ok(await text.evaluate((e) => e === document.activeElement))
  await page.keyboard.press('End')
  await page.waitForFunction(
    (e) => e.scrollTop + e.clientHeight >= e.scrollHeight - 2,
    await text.elementHandle(),
  )
  await see('the end of the longest message')

  // The other room has a line about switching above its messages.
  if (await button(page, 'Channels').isVisible()) await button(page, 'Channels').click()
  await button(page, 'Open Backstage chat').click()
  await page.locator('.join-voice').click()
  await bar.getByRole('button', { name: 'Return to Backstage' }).waitFor()
  await row.waitFor({ state: 'detached' })
  if (await button(page, 'Channels').isVisible()) await button(page, 'Channels').click()
  await button(page, `Open ${longRoom} chat`).click()
  await page.locator('.join-voice').waitFor()
  await compose()
  await refuse(longReason.repeat(12).trim())
  await look('a full message box in another room', 2)

  // A failed switch has as much to say.
  await page.evaluate(() => (window.holdJoin = true))
  await page.locator('.join-voice').click()
  await page.locator('.voice-joining').waitFor()
  await page.evaluate(
    (message) => window.answerJoin({ code: 'server_9', message }),
    longReason.repeat(12),
  )
  await page.locator('.voice-failed').waitFor()
  await look('a failed join with the longest reason', 1)
}
