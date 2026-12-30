import { foldChannels, openChannels } from './channels.mjs'
import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'

const text = (value, style = 'body') => ({ kind: 'text', text: value, style })
const button = (label, link) => ({ kind: 'button', label, link })
const row = (...parts) => ({ kind: 'row', parts })
const column = (...parts) => ({ kind: 'column', parts })
const picture = (name, alt, shape) => ({
  kind: 'picture',
  index: 0,
  source: `https://pictures.example/${name}`,
  alt,
  shape,
})
const event = [
  picture('wharf', 'Wooden houses on the wharf at blue hour', 'wide'),
  text('Music on the wharf', 'title'),
  text('Saturday at 20:00   ·   Bergenhus Fortress', 'note'),
  text('Doors open at 19:00. Bring something warm.'),
  row(
    button('Get tickets', 'https://wharf.example/tickets/saturday'),
    button('Open map', 'https://maps.example/wharf'),
  ),
]
const album = [
  row(
    picture('album', 'Album cover with northern lights over a fjord', 'square'),
    column(
      text('Harbour Lights', 'title'),
      text('North Pier   ·   10 tracks', 'note'),
      button('Listen', 'https://northpier.example/harbour-lights'),
    ),
  ),
]
const season = [
  row(
    picture('poster', 'Poster for The Last Ferry', 'poster'),
    column(
      text('The Last Ferry', 'title'),
      text('Season 2   ·   8 episodes', 'note'),
      text('The harbour has closed for the winter, and someone has to keep the light on.'),
      button('Open in Jellyfin', 'https://jellyfin.example.org/show/42'),
    ),
  ),
]
const fact = (name, value) => column(text(name, 'note'), text(value, 'strong'))
const backup = [
  text('The backup is done', 'title'),
  row(fact('Took', '12 minutes'), fact('Size', '48 GB'), fact('Free space', '1.2 TB')),
]
const story = [
  text('What changed this week', 'title'),
  text('The media shelf has a new disk, so there is room for about 400 more films.'),
  text('Subtitles now load for the older shows too. If one is out of step, tell Mina.'),
  text('The server restarts on Sunday at 06:00. It should be back within ten minutes.'),
  text('Next up is the photo shelf. Send Mina anything you don’t want moved.'),
  text('Thanks to Owen for the disk, and to Noah for finding out why it was so loud.'),
  button('Read more', 'https://nas.home:8443/notes'),
]
const reminder = [
  text('Dentist tomorrow', 'title'),
  text('Tuesday at 09:15', 'note'),
  text('You asked me to remind you the day before.'),
]
const plain = {
  Reminders: 'Dentist tomorrow, Tuesday at 09:15',
  'What’s on': 'Music on the wharf, Saturday at 20:00.',
  'New music': 'New album: Harbour Lights by North Pier',
  Jellyfin: 'Season 2 of The Last Ferry is ready',
  'Home server': 'News from the home server',
}

/** Replaces the conversation with posts from webhooks, and draws a picture for each. */
function withCards({ posts, plain }) {
  const bridge = window.__TAURI_INTERNALS__
  const invoke = bridge.invoke
  const canvas = document.createElement('canvas')
  canvas.width = 640
  canvas.height = 480
  const ctx = canvas.getContext('2d')
  ctx.fillStyle = '#1f4a6b'
  ctx.fillRect(0, 0, 640, 480)
  ctx.fillStyle = '#ffd995'
  ctx.beginPath()
  ctx.arc(320, 240, 120, 0, Math.PI * 2)
  ctx.fill()
  const still = canvas.toDataURL('image/jpeg').split(',')[1]
  window.pictures = { state: localStorage.getItem('pictures') ?? 'shown', asked: [], links: [] }
  bridge.invoke = async (command, args, options) => {
    if (command === 'attachment_transfer' && args.request.preview) {
      window.pictures.asked.push(args.request.preview)
      if (window.pictures.state === 'loading') return new Promise(() => {})
      if (window.pictures.state === 'failed') throw new Error('not found')
      return JSON.stringify({ mime: 'image/jpeg', data: still })
    }
    if (command === 'open_chat_link') return void window.pictures.links.push(args.url)
    const result = await invoke(command, args, options)
    if (command === 'chat_snapshot') {
      const wanted = JSON.parse(localStorage.getItem('posts')) ?? Object.keys(posts)
      result.messages = [
        ...wanted.map((name, i) => ({
          ...result.messages[0],
          id: `0${i + 3}`,
          app: true,
          authorId: null,
          username: null,
          authorName: name.split(' / ')[0],
          content: plain[name.split(' / ')[0]],
          card: posts[name],
          createdAt: new Date().setHours(9, 12 + i, 0, 0),
        })),
        {
          ...result.messages[0],
          id: '09',
          authorName: 'Noah',
          username: 'noah',
          content: 'Who’s coming on Saturday?',
          createdAt: new Date().setHours(17, 44, 0, 0),
        },
      ]
      result.lastRead = '09'
    }
    return result
  }
}

export async function checkPostCards(page, url, member, openGeneral) {
  const { width } = page.viewportSize()
  const compact = width <= 900
  const errors = []
  page.on('pageerror', (e) => errors.push(e.message))
  page.on('request', (r) => {
    if (/^https?:/.test(r.url()) && !r.url().startsWith(url + '/')) errors.push(r.url())
  })
  const show = async (posts, { pictures = 'shown', linkPreviews = true } = {}) => {
    await page.evaluate(
      (saved) => {
        for (const [key, value] of Object.entries(saved)) localStorage.setItem(key, value)
      },
      {
        posts: JSON.stringify(posts),
        pictures,
        'sideband.display.v1': JSON.stringify({ linkPreviews }),
      },
    )
    await page.reload()
    await openGeneral(page)
    await foldChannels(page)
    await page.locator('.app-card').first().waitFor()
  }
  const shot = async (name) => {
    if (process.env.CHAT_SHOTS)
      await page.screenshot({ path: `${process.env.CHAT_SHOTS}/${name}-${width}.png` })
  }
  const box = (selector) =>
    page
      .locator(selector)
      .first()
      .evaluate((el) => {
        const { width, height } = el.getBoundingClientRect()
        return [Math.round(width), Math.round(height)]
      })
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    startInVoice: false,
    roomChat: false,
    members: [
      member('jules', 'Jules'),
      member('mina', 'Mina'),
      { ...member('bot', 'Reminders'), bot: true },
    ],
    directMessages: [
      {
        id: 'dm',
        kind: 4,
        name: '',
        memberIds: ['jules', 'bot'],
        lastActivity: 1,
        unread: false,
        unreadCount: null,
        mentions: 0,
      },
    ],
  })
  await page.addInitScript(withCards, {
    plain,
    posts: {
      'What’s on': event,
      'New music': album,
      Jellyfin: season,
      'Home server': backup,
      'Home server / story': story,
      Reminders: reminder,
    },
  })
  await page.goto(url)

  // A wide picture fills the top. The app asks for it by its place, not its address.
  await show(['What’s on'])
  await page.getByRole('img', { name: 'Wooden houses on the wharf at blue hour' }).waitFor()
  assert.deepEqual(await page.evaluate(() => window.pictures.asked), [
    { message: '03', picture: 0 },
  ])
  assert.deepEqual(await box('.card-picture'), compact ? [444, 132] : [518, 207])
  assert.equal((await box('.app-card'))[0], compact ? 446 : 520)
  await shot('event')
  const tops = await page
    .locator('.card-button')
    .evaluateAll((all) => all.map((el) => el.getBoundingClientRect().top))
  assert.equal(tops[0], tops[1], 'Both buttons fit side by side')
  await page.evaluate(() => (document.documentElement.dataset.theme = 'light'))
  await shot('light')
  await page.evaluate(() => (document.documentElement.dataset.theme = 'dark'))

  // Tab reaches each button. Its site shows, and the whole address when focused.
  const tickets = page.getByRole('link', { name: 'Get tickets wharf.example' })
  await page.locator('.chat-message').first().focus()
  await page.keyboard.press('Tab')
  for (let i = 0; i < 4 && !(await tickets.evaluate((el) => el === document.activeElement)); i++)
    await page.keyboard.press('Tab')
  assert(await tickets.evaluate((el) => el === document.activeElement))
  await page
    .locator('.card-address', { hasText: 'https://wharf.example/tickets/saturday' })
    .waitFor()
  // The address keeps clear of its button, also when something above the
  // messages moves the button without a scroll.
  const clear = () =>
    page.waitForFunction(() => {
      const button = document.activeElement.getBoundingClientRect()
      const address = document.querySelector('.card-address').getBoundingClientRect()
      const gap = Math.max(address.top - button.bottom, button.top - address.bottom)
      return [20, 4].includes(Math.round(gap))
    })
  await clear()
  await shot('focus')
  await page.locator('.chat').evaluate((el) => (el.style.paddingTop = '30px'))
  await clear()
  await page.locator('.chat').evaluate((el) => (el.style.paddingTop = ''))
  await page.keyboard.press('Enter')
  assert.deepEqual(await page.evaluate(() => window.pictures.links), [
    'https://wharf.example/tickets/saturday',
  ])
  await page.keyboard.press('Tab')
  await page.locator('.card-address', { hasText: 'https://maps.example/wharf' }).waitFor()
  await page.keyboard.press('Escape')
  assert.equal(await page.locator('.card-address').count(), 0)

  await show(['New music', 'Home server'])
  await page.locator('.card-picture img').waitFor()
  assert.deepEqual(await box('.card-picture'), compact ? [84, 84] : [92, 92])
  await shot('small')
  await show(['Jellyfin'])
  await page.locator('.card-picture img').waitFor()
  assert.deepEqual(await box('.card-picture'), compact ? [84, 126] : [100, 150])
  await shot('poster')

  // A picture that is loading or missing leaves the rest of the card alone.
  await show(['New music', 'What’s on'], { pictures: 'loading' })
  await page.getByText('Loading picture…').waitFor()
  await shot('loading')
  await show(['New music', 'What’s on'], { pictures: 'failed' })
  await page.getByText('Picture unavailable').waitFor()
  await shot('failed')
  await page.evaluate(() => (window.pictures.state = 'shown'))
  await page.getByRole('button', { name: 'Try again' }).last().click()
  await page.getByRole('img', { name: 'Wooden houses on the wharf at blue hour' }).waitFor()
  assert(await page.locator('[data-shape=wide]').evaluate((el) => el === document.activeElement))

  // Six lines, then Show more.
  await show(['Home server / story'])
  const last = page.getByText('Thanks to Owen for the disk')
  assert(!(await last.isVisible()))
  await page.getByRole('link', { name: 'Read more nas.home:8443' }).waitFor()
  await shot('long')
  await page.getByRole('button', { name: 'Show more' }).click()
  await last.waitFor()
  await shot('longer')
  await page.getByRole('button', { name: 'Show less' }).press('Enter')
  await last.waitFor({ state: 'hidden' })

  // With previews off, nothing is requested until the reader asks for it.
  await show(['New music', 'What’s on'], { linkPreviews: false })
  await page.getByText('Wooden houses on the wharf at blue hour').waitFor()
  assert.deepEqual(await page.evaluate(() => window.pictures.asked), [])
  await shot('off')
  await page.getByRole('button', { name: 'Show picture' }).last().click()
  await page.getByRole('img', { name: 'Wooden houses on the wharf at blue hour' }).waitFor()
  assert.deepEqual(await page.evaluate(() => window.pictures.asked), [
    { message: '04', picture: 0 },
  ])

  const cards = page.locator('.app-card')
  assert(await cards.evaluateAll((all) => all.every((el) => el.scrollWidth <= el.clientWidth)))

  // A bot keeps its square icon in a direct message.
  await show(['Reminders'])
  const open = (name) => page.getByRole('button', { name, exact: true })
  await openChannels(page)
  await open('Direct messages').click()
  await page.locator('.dm-item').click()
  await page.locator('.conversation-app', { hasText: 'R' }).waitFor()
  await page.getByRole('heading', { name: 'Reminders' }).waitFor()
  assert.equal(await page.locator('.app-tag').innerText(), 'APP')
  await shot('dm')
  assert.deepEqual(errors, [])
}
