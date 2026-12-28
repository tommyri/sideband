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
  const addCard = (message) => {
    message.previews = [
      {
        url: message.content,
        title: 'The ridge at sunset',
        description: 'A short climb from the southern shore.',
        imageUrl: 'https://images.example/art.jpg',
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
    addCard: (id) => {
      const message = rows.find((entry) => entry.id === id)
      message.content = `https://example.com/${id}`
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
      const id = `b${sent.length}`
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
      result.lastRead = 'a39'
    }
    return result
  }
}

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
  // Several frames without a move: measuring and following have finished.
  const settled = () =>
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
