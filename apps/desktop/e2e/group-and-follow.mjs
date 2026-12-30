import { foldChannels, openChannels } from './channels.mjs'
import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'

const episodes = [
  'Low water',
  'The spare key',
  'Fog signal',
  'What the tide left',
  'Third watch',
  'A light in the kitchen',
  'The long pier',
  'Nobody’s boat',
  'Ice on the rope',
  'First ferry',
].map((title, i) => `${i + 1}  ·  ${title}`)
const card = [
  {
    kind: 'row',
    parts: [
      {
        kind: 'picture',
        index: 0,
        source: 'https://pictures.example/poster',
        alt: 'Poster for The Last Ferry',
        shape: 'poster',
      },
      {
        kind: 'column',
        parts: [
          { kind: 'text', text: 'The Last Ferry', style: 'title' },
          { kind: 'text', text: 'Season 2', style: 'note' },
          {
            kind: 'text',
            text: 'The harbour has closed for the winter, and someone has to keep the light on.',
            style: 'body',
          },
          {
            kind: 'button',
            label: 'Open in Jellyfin',
            link: 'https://jellyfin.example.org/show/42',
          },
        ],
      },
    ],
  },
]
const ferry = { id: 'ferry', name: 'The Last Ferry' }
const posts = {
  ten: { topic: ferry, group: { count: 10, label: 'new episodes', lines: episodes } },
  one: { topic: ferry, group: { count: 1, label: 'new episodes', lines: [episodes[0]] } },
  huge: {
    topic: ferry,
    group: {
      count: 214,
      label: 'new episodes',
      lines: Array.from({ length: 20 }, (_, i) => `${i + 1}  ·  Part ${i + 1}`),
    },
  },
}

const backups = { id: 'backups', name: 'Backups' }
const plain = (content, more) => ({ content, card: undefined, topic: backups, ...more })
const done = 'The backup is done. It took 12 minutes, and there is 1.2 TB left.'
/** Plain text from a bot. Each list is one conversation. */
const texts = {
  text: [plain(done, { reactions: [{ emoji: '👍', key: '👍', count: 1, me: false }] })],
  several: [plain('The backup has started.'), plain('The photo shelf is copied.'), plain(done)],
  // Another topic, and a post that went out as a webhook, stand alone.
  mixed: [
    plain('The backup has started.'),
    plain('The Last Ferry has a new season.', { topic: ferry }),
    plain(done),
    plain('The disk is almost full.', { authorId: null }),
  ],
}

/** A post about The Last Ferry, and a server that remembers what is followed. */
function withTopics({ card, posts, texts }) {
  const bridge = window.__TAURI_INTERNALS__
  const invoke = bridge.invoke
  const canvas = document.createElement('canvas')
  canvas.width = 200
  canvas.height = 300
  const ctx = canvas.getContext('2d')
  ctx.fillStyle = '#1f4a6b'
  ctx.fillRect(0, 0, 200, 300)
  const still = canvas.toDataURL('image/jpeg').split(',')[1]
  const known = [
    { id: 'ferry', name: 'The Last Ferry', channelId: 'general', sender: 'Jellyfin' },
    { id: 'backups', name: 'Backups', channelId: 'general', sender: 'Home server' },
  ]
  window.follows = { followed: ['backups'], refuse: false }
  bridge.invoke = async (command, args, options) => {
    const { followed, refuse } = window.follows
    if (command === 'followed_topics') return known.filter(({ id }) => followed.includes(id))
    if (command === 'follow_topic') {
      if (refuse) throw { code: 'timeout', message: 'the server didn’t answer' }
      window.follows.followed = followed.filter((id) => id !== args.topicId)
      if (args.followed) window.follows.followed.push(args.topicId)
      return
    }
    if (command === 'attachment_transfer' && args.request.preview)
      return JSON.stringify({ mime: 'image/jpeg', data: still })
    const result = await invoke(command, args, options)
    if (command === 'chat_snapshot') {
      const base = result.messages[0]
      const said = (id, name, content, minute) => ({
        ...base,
        id,
        authorName: name,
        username: name.toLowerCase(),
        content,
        createdAt: new Date().setHours(19, minute, 0, 0),
      })
      const post = localStorage.getItem('post') ?? 'ten'
      result.reactions = result.canReact = true
      if (texts[post])
        result.messages = [
          said('02', 'Mina', 'Is there room for the photos from Saturday?', 1),
          ...texts[post].map((text, i) => ({
            ...said(`0${i + 3}`, 'Home server', '', i + 4),
            app: true,
            authorId: 'homeserver',
            username: null,
            ...text,
          })),
          said('09', 'Owen', 'Plenty. Send them over.', 20),
        ]
      else
        result.messages = [
          said('02', 'Owen', 'Anything new to watch tonight?', 2),
          {
            ...said('03', 'Jellyfin', 'The Last Ferry', 15),
            app: true,
            authorId: null,
            username: null,
            card,
            ...posts[post],
          },
          said('09', 'Jules', 'Finally! After dinner?', 16),
        ]
      result.lastRead = '09'
    }
    return result
  }
}

export async function checkGroupAndFollow(page, url, member, openGeneral) {
  const { width } = page.viewportSize()
  const compact = width <= 900
  const errors = []
  page.on('pageerror', (e) => errors.push(e.message))
  const shot = async (name) => {
    if (process.env.CHAT_SHOTS)
      await page.screenshot({ path: `${process.env.CHAT_SHOTS}/follow-${name}-${width}.png` })
  }
  const show = async (post) => {
    await page.evaluate((name) => localStorage.setItem('post', name), post)
    await page.reload()
    await openGeneral(page)
    await foldChannels(page)
    await page.locator('.topic-strip').first().waitFor()
    if (posts[post]) await page.locator('.card-picture img').waitFor()
    await page.evaluate(() => document.fonts.ready)
  }
  // The channel list stays open under Settings in a small window.
  const closeSettings = async () => {
    await page.keyboard.press('Escape')
    await page.getByRole('dialog', { name: 'Settings' }).waitFor({ state: 'hidden' })
    if (compact && (await page.locator('[data-channels-open]').count()))
      await page.mouse.click(720, 300)
  }
  const openSettings = async () => {
    await openChannels(page)
    await page.getByRole('button', { name: 'Settings', exact: true }).first().click()
  }
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    startInVoice: false,
    members: [member('jules', 'Jules'), member('mina', 'Mina'), member('owen', 'Owen')],
  })
  await page.addInitScript(withTopics, { card, posts, texts })
  await page.goto(url)

  // The count and three lines belong to the card, then Sideband's own row.
  await show('ten')
  const strip = page.locator('.topic-strip')
  const lines = page.locator('.card-group li')
  await page.getByText('10 new episodes').waitFor()
  assert.deepEqual(await lines.allInnerTexts(), episodes.slice(0, 3))
  const [outer, inner] = await page.evaluate(() =>
    ['.app-card', '.topic-strip'].map((name) => {
      const { left, right, bottom, height } = document.querySelector(name).getBoundingClientRect()
      return { left, right, bottom, height }
    }),
  )
  // It reaches the edges of the card, inside the border.
  assert.deepEqual(
    [inner.left - outer.left, outer.right - inner.right, outer.bottom - inner.bottom],
    [1, 1, 1],
  )
  assert.equal(inner.height, 48)
  await shot('ten')
  await page.getByRole('button', { name: 'Show all 10' }).click()
  assert.equal(await lines.count(), 10)
  await page.getByRole('button', { name: 'Show less' }).scrollIntoViewIfNeeded()
  await shot('all')
  await page.getByRole('button', { name: 'Show less' }).click()
  assert.equal(await lines.count(), 3)

  // Nothing changed, so it says that and can be tried again.
  await page.evaluate(() => (window.follows.refuse = true))
  await strip.getByRole('button', { name: 'Follow' }).click()
  await strip.getByText('Couldn’t follow. Nothing changed.').waitFor()
  await shot('failed')
  await page.evaluate(() => (window.follows.refuse = false))
  await strip.getByRole('button', { name: 'Try again' }).click()
  await strip.getByText('You’ll be notified about The Last Ferry').waitFor()
  const button = strip.getByRole('button', { name: 'Following' })
  assert.equal((await button.boundingBox()).width, 108)
  await shot('following')
  await page.evaluate(() => (document.documentElement.dataset.theme = 'light'))
  await shot('light')
  await page.evaluate(() => (document.documentElement.dataset.theme = 'dark'))

  // Muting the server wins, and the card says so.
  await openSettings()
  const settings = page.getByRole('dialog', { name: 'Settings' })
  await settings.getByRole('switch', { name: 'Mute this server' }).click()
  await settings.getByRole('button', { name: 'Save changes' }).click()
  await settings.getByText('Changes saved').waitFor()
  await closeSettings()
  await strip.getByText('Night Shift is muted, so you won’t be notified.').waitFor()
  await shot('muted')
  await strip.getByRole('button', { name: 'Change in Settings' }).click()
  const heading = settings.getByRole('heading', { name: 'Night Shift' })
  await heading.waitFor()
  assert(await heading.evaluate((el) => el === document.activeElement))
  await settings.getByRole('switch', { name: 'Mute this server' }).click()
  await settings.getByRole('button', { name: 'Save changes' }).click()
  await settings.getByText('Changes saved').waitFor()

  // The same topics in Settings. A row stays, so a slip is easy to undo.
  await settings.getByText('Jellyfin in #general').scrollIntoViewIfNeeded()
  await heading.evaluate((el) => el.scrollIntoView({ block: 'start' }))
  await shot('topics')
  await settings.getByRole('button', { name: 'Unfollow The Last Ferry' }).click()
  await settings.getByText('Not following').waitFor()
  await shot('unfollowed')
  await settings.getByRole('button', { name: 'Unfollow Backups' }).click()
  await settings.getByRole('button', { name: 'Follow Backups', exact: true }).waitFor()
  assert(
    await settings.evaluate((el) =>
      [...el.querySelectorAll('*')].every(
        (e) =>
          e.scrollWidth <= e.clientWidth + 1 ||
          !e.clientWidth ||
          getComputedStyle(e).overflowX === 'visible',
      ),
    ),
  )
  await closeSettings()
  await strip.getByText('Get notified about The Last Ferry').waitFor()
  await page.evaluate(() => (window.follows.followed = []))
  await openSettings()
  const empty = settings.getByText('You don’t follow anything in Night Shift yet.')
  await empty.scrollIntoViewIfNeeded()
  await heading.evaluate((el) => el.scrollIntoView({ block: 'start' }))
  await shot('none')
  await closeSettings()

  // A group with one post is only its line. A very large one says what's left out.
  await show('one')
  assert.deepEqual(await lines.allInnerTexts(), [episodes[0]])
  assert.equal(await page.getByText(/new episodes/).count(), 0)
  await shot('one')
  await show('huge')
  await page.getByRole('button', { name: 'Show all 214' }).click()
  assert.equal(await lines.count(), 21)
  await page.getByText('and 194 more').scrollIntoViewIfNeeded()
  await shot('huge')

  // Plain text has the same row in a box as wide as a card, above reactions.
  await show('text')
  const [text, row, reactions] = await page.evaluate(() => {
    const row = document.querySelector('.topic-strip')
    return [row.previousElementSibling, row, row.nextElementSibling].map((el) => {
      const { left, top, bottom, width, height } = el.getBoundingClientRect()
      return { name: el.className, left, top, bottom, width, height }
    })
  })
  assert.equal(text.name, 'chat-body')
  assert.match(reactions.name, /reaction/)
  assert.deepEqual([row.left - text.left, row.top - text.bottom], [0, 8])
  assert.deepEqual([row.width, row.height], [compact ? 446 : 520, 48])
  await strip.getByText('You’ll be notified about Backups').waitFor()
  await shot('text-following')
  await page.evaluate(() => (document.documentElement.dataset.theme = 'light'))
  await shot('text-light')
  await page.evaluate(() => (document.documentElement.dataset.theme = 'dark'))
  await strip.getByRole('button', { name: 'Following' }).click()
  await strip.getByText('Get notified about Backups').waitFor()
  await shot('text')

  // Posts under one name share the row of the last one.
  const under = () =>
    page
      .locator('.chat-message:has(.topic-strip)')
      .evaluateAll((all) => all.map((el) => el.querySelector('.chat-body').innerText))
  await show('several')
  assert.deepEqual(await under(), [done])
  await shot('several')
  await show('mixed')
  assert.deepEqual(
    await under(),
    texts.mixed.map(({ content }) => content),
  )
  assert.deepEqual(errors, [])
}
