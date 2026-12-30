import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'

// A long conversation whose sent links get their cards when the test says so.
function linkConversation() {
  const bridge = window.__TAURI_INTERNALS__
  const invoke = bridge.invoke
  const start = Date.now() - 3_600_000
  const row = (id, content, createdAt, author) => ({
    id,
    channelId: 'general',
    deleted: false,
    authorId: author.toLowerCase(),
    authorName: author,
    username: author.toLowerCase(),
    content,
    replyTo: null,
    createdAt,
    editedAt: null,
    attachmentCount: 0,
    attachments: [],
    previews: [],
  })
  const rows = Array.from({ length: 40 }, (_, i) =>
    row(`a${String(i).padStart(2, '0')}`, `Line ${i}`, start + i * 1000, i % 3 ? 'Owen' : 'Mina'),
  )
  const sent = []
  const changed = () => window.emitRoomEvent('messagesChanged', { channel: 'general' })
  const addCard = (message, whole = true) => {
    message.previews = [
      {
        url: message.content,
        title: 'The ridge at sunset',
        description: whole ? 'A short climb from the southern shore.' : null,
        imageUrl: whole ? 'https://images.example/art.jpg' : null,
      },
    ]
    changed()
  }
  const list = () => document.querySelector('.chat-scroll')
  // `onMove` runs right after the list moves itself, so before the browser
  // reports that move with a scroll event.
  let onMove = null
  const scrollTo = Element.prototype.scrollTo
  Element.prototype.scrollTo = function (...args) {
    const from = this.scrollTop
    scrollTo.apply(this, args)
    if (this === list() && this.scrollTop !== from) {
      const run = onMove
      onMove = null
      if (run) setTimeout(run)
    }
  }
  window.following = {
    sent,
    lastRead: 'a39',
    position: () => {
      const { scrollTop, scrollHeight, clientHeight } = list()
      return { top: scrollTop, left: scrollHeight - scrollTop - clientHeight }
    },
    // The first card moves the list. Each next one arrives during that move.
    addCards: (messages = [...sent]) => {
      const next = () => {
        const message = messages.shift()
        if (!message) return
        onMove = next
        addCard(message)
      }
      next()
    },
    // A card can start with its title and grow when the rest arrives.
    addTitle: () => addCard(sent.at(-1), false),
    addCard: (id) => {
      const message = rows.find((entry) => entry.id === id)
      if (!sent.includes(message)) message.content = `https://example.com/${id}`
      addCard(message)
    },
    receive: (content) => {
      rows.push(row(`c${String(rows.length).padStart(2, '0')}`, content, Date.now(), 'Owen'))
      changed()
    },
    // A message arrives while the card of the last one is being drawn.
    addCardThenReceive: () => {
      const observer = new MutationObserver(() => {
        if (!document.querySelector('.chat-link-card')) return
        observer.disconnect()
        window.following.receive('Right behind the card')
      })
      observer.observe(list(), { childList: true, subtree: true })
      addCard(sent.at(-1))
    },
  }
  bridge.invoke = async (command, args, options) => {
    if (command === 'send_message') {
      // In order with what others send, as real ids are.
      const id = `c${String(rows.length).padStart(2, '0')}`
      sent.push(row(id, args.input.content, Date.now(), 'Jules'))
      rows.push(sent.at(-1))
      changed()
      return id
    }
    // The pictures keep loading. Their place in the card has a fixed size.
    if (command === 'attachment_transfer') return new Promise(() => {})
    const result = await invoke(command, args, options)
    if (command === 'chat_snapshot') {
      result.messages = structuredClone(rows)
      result.lastRead = window.following.lastRead
    }
    return result
  }
}

// Several frames without a move: measuring and following have finished.
const settle = (page) =>
  page.evaluate(async () => {
    let still = 0
    let last = ''
    while (still < 4) {
      await new Promise(requestAnimationFrame)
      const now = JSON.stringify(window.following.position())
      still = now === last ? still + 1 : 0
      last = now
    }
  })

export async function checkFollowing(page, url, openGeneral) {
  const errors = []
  page.on('pageerror', (e) => errors.push(e.message))
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    startInVoice: page.viewportSize().width <= 900,
  })
  await page.addInitScript(linkConversation)
  const cards = page.locator('.chat-link-card')
  const jump = page.getByRole('button', { name: 'Jump to latest', exact: true })
  const position = () => page.evaluate(() => window.following.position())
  const settled = () => settle(page)
  const open = async () => {
    await page.goto(url)
    await openGeneral(page)
    await page.getByText('Line 39', { exact: true }).waitFor()
    await settled()
    assert((await position()).left <= 8, 'opens at the newest message')
  }
  const send = async (count) => {
    const field = page.getByRole('textbox', { name: 'Message', exact: true })
    for (let i = 0; i < count; i++) {
      await field.fill(`https://example.com/${i}`)
      await field.press('Enter')
      await page.waitForFunction((sent) => window.following.sent.length === sent, i + 1)
      await page.waitForFunction(
        (input) => !input.textContent && !input.value,
        await field.elementHandle(),
      )
    }
    await settled()
  }
  const atNewest = async (what) => {
    await settled()
    assert((await position()).left <= 8, `${what}: ${JSON.stringify(await position())}`)
    assert.equal(await jump.count(), 0, what)
  }

  for (const count of [1, 2, 3]) {
    await open()
    await send(count)
    await atNewest(`${count} sent`)
    await page.evaluate(() => window.following.addCards())
    await page.waitForFunction(() => window.following.sent.every((row) => row.previews.length))
    await cards.last().waitFor()
    await atNewest(`cards for ${count} links`)
  }

  await open()
  await send(1)
  await page.evaluate(() => window.following.addCardThenReceive())
  await page.getByText('Right behind the card').waitFor()
  await atNewest('a message right behind a card')

  // Whoever scrolls up stays where they are and can return.
  await page.locator('.chat-scroll').hover()
  await page.mouse.wheel(0, -500)
  await jump.waitFor()
  await settled()
  const line = page.getByText('Line 36', { exact: true })
  const before = await line.boundingBox()
  await page.evaluate(() => {
    window.following.addCard('a39')
    window.following.receive('Below the reader')
  })
  await page.waitForFunction(() => window.following.position().left > 700)
  await settled()
  const after = await line.boundingBox()
  assert(Math.abs(after.y - before.y) <= 1, `moved from ${before.y} to ${after.y}`)
  assert.equal(await jump.count(), 1)
  await jump.click()
  await page.getByText('Below the reader').waitFor()
  await atNewest('after Jump to latest')

  // The keyboard leaves the newest message too.
  await page.locator('.chat-scroll').press('Home')
  await jump.waitFor()
  await settled()
  const { top } = await position()
  await page.evaluate(() => window.following.receive('While reading the start'))
  await page.waitForTimeout(100)
  await settled()
  assert.equal((await position()).top, top)
  assert.equal(await jump.count(), 1)
  assert.deepEqual(errors, [])
}

// "Keep your profile safe" takes room from the list and gives it back.
export async function checkFollowingPastNotice(page, url, openGeneral) {
  const errors = []
  page.on('pageerror', (e) => errors.push(e.message))
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    startInVoice: page.viewportSize().width <= 900,
    connectedIdentity: { username: 'jules', displayName: 'Jules', profileId: 'primary' },
  })
  await page.addInitScript(() => localStorage.setItem('sideband.firstBackup', 'pending'))
  await page.addInitScript(linkConversation)
  const notice = page.getByRole('complementary', { name: 'Profile backup' })
  const jump = page.getByRole('button', { name: 'Jump to latest', exact: true })
  const field = page.getByRole('textbox', { name: 'Message', exact: true })
  const position = () => page.evaluate(() => window.following.position())
  const send = async (i) => {
    await field.fill(`https://example.com/${i}`)
    await field.press('Enter')
    await page.waitForFunction((sent) => window.following.sent.length === sent, i + 1)
  }
  const open = async () => {
    await page.goto(url)
    await openGeneral(page)
    await page.getByText('Line 39', { exact: true }).waitFor()
    await settle(page)
  }
  const atNewest = async (what) => {
    await settle(page)
    assert((await position()).left <= 8, `${what}: ${JSON.stringify(await position())}`)
    assert.equal(await jump.count(), 0, what)
  }
  // "Jump to latest" must not even flash for a reader who never scrolled.
  const watchJump = () =>
    page.evaluate(() => {
      window.jumpShown = false
      new MutationObserver(() => {
        const tools = document.querySelector('.chat-history-tools')
        if (tools?.textContent.includes('Jump to latest')) window.jumpShown = true
      }).observe(document.body, { childList: true, subtree: true })
    })
  // The taller list moves as the notice closes, and the conversation changes
  // before the browser reports that move. It reports it once the change is
  // drawn but not yet measured. Reading a position lays the list out, as the
  // app itself does when it marks messages read.
  const closeThen = (change) =>
    page.evaluate(async (change) => {
      const list = document.querySelector('.chat-scroll')
      const later = [...document.querySelectorAll('.backup-reminder button')].at(-1)
      const last = () => window.following.sent.at(-1)
      await new Promise(requestAnimationFrame)
      await new Promise((resolve) => setTimeout(resolve))
      const { clientHeight } = list
      later.click()
      await null
      if (list.clientHeight <= clientHeight) throw new Error('the list did not grow')
      void list.scrollTop
      const drawn = new MutationObserver(() => {
        drawn.disconnect()
        list.dispatchEvent(new Event('scroll'))
      })
      drawn.observe(list, { childList: true, subtree: true })
      if (change === 'card') window.following.addCard(last().id)
      else window.following.receive('While the notice closes')
    }, change)

  // The notice appears after the first message. Links and cards keep coming.
  await open()
  await watchJump()
  for (let i = 0; i < 3; i++) {
    await send(i)
    await page.evaluate(() => window.following.addCards([window.following.sent.at(-1)]))
  }
  await notice.waitFor()
  await atNewest('the notice appears')
  assert.equal(await page.evaluate(() => window.jumpShown), false, 'as the notice appears')

  for (const change of ['card', 'message']) {
    await open()
    await send(0)
    await notice.waitFor()
    if (change === 'card') {
      await page.evaluate(() => window.following.addTitle())
      await page.locator('.chat-link-card').waitFor()
    }
    await atNewest(`before a ${change}`)
    await watchJump()
    await closeThen(change)
    await notice.waitFor({ state: 'hidden' })
    if (change === 'card') await page.getByText('A short climb from the southern shore.').waitFor()
    else await page.getByText('While the notice closes').waitFor()
    await atNewest(`a ${change} as the notice closes`)
    assert.equal(await page.evaluate(() => window.jumpShown), false, `${change}: no flash`)
  }

  // Whoever scrolled up is not moved by the notice or by what arrives.
  await open()
  await send(0)
  await notice.waitFor()
  await atNewest('before scrolling up')
  await page.locator('.chat-scroll').hover()
  await page.mouse.wheel(0, -500)
  await jump.waitFor()
  await settle(page)
  const { top } = await position()
  await closeThen('card')
  await notice.waitFor({ state: 'hidden' })
  await page.waitForFunction(() => window.following.sent.at(-1).previews.length)
  await settle(page)
  assert.equal((await position()).top, top)
  assert.equal(await jump.count(), 1)
  assert.deepEqual(errors, [])
}

// The “New messages” line marks what came while the reader was away, and goes
// once they have seen it, without moving the newest message.
export async function checkNewLine(page, url, openGeneral) {
  const errors = []
  page.on('pageerror', (e) => errors.push(e.message))
  await page.addInitScript(connectRoom, { roomName: 'Green Room', startInVoice: false })
  await page.addInitScript(linkConversation)
  await page.addInitScript(() => {
    window.following.lastRead = 'a37'
    window.away = false
    document.hasFocus = () => !window.away
  })
  const line = page.locator('.chat-unread')
  const receive = (content) => page.evaluate((text) => window.following.receive(text), content)
  const away = (value) => page.evaluate((next) => (window.away = next), value)
  const above = () => line.evaluate((e) => e.closest('[data-message-id]').dataset.messageId)
  const atNewest = async (what) => {
    await settle(page)
    const position = await page.evaluate(() => window.following.position())
    assert(position.left <= 8, `${what}: ${JSON.stringify(position)}`)
  }
  await page.goto(url)
  await openGeneral(page)
  await line.waitFor()
  assert.equal(await above(), 'a38')
  await atNewest('opened with the line')
  if (process.env.NEW_LINE_SHOT)
    await page.screenshot({ path: `${process.env.NEW_LINE_SHOT}-seen.png` })
  await line.waitFor({ state: 'detached' })
  await atNewest('after the line went')
  if (process.env.NEW_LINE_SHOT)
    await page.screenshot({ path: `${process.env.NEW_LINE_SHOT}-gone.png` })

  await receive('Watched as it came')
  await page.getByText('Watched as it came').waitFor()
  await atNewest('a watched message')
  assert.equal(await line.count(), 0, 'no line above a message watched as it came')

  await away(true)
  await receive('Missed first')
  await receive('Missed second')
  await page.getByText('Missed second').waitFor()
  assert.equal(await above(), 'c41')
  await page.waitForTimeout(4000)
  assert.equal(await line.count(), 1, 'the line waits for the reader')
  await away(false)
  await line.waitFor({ state: 'detached' })
  await atNewest('back again')

  await away(true)
  await receive('Missed before a reply')
  await line.waitFor()
  await away(false)
  const field = page.getByRole('textbox', { name: 'Message', exact: true })
  await field.fill('On my way')
  await field.press('Enter')
  await line.waitFor({ state: 'detached', timeout: 1500 })
  await atNewest('after posting')
  assert.deepEqual(errors, [])
}
