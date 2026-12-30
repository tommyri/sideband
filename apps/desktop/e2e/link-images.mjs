import { foldChannels } from './channels.mjs'
import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'

const article = 'https://visitbergen.com/bryggen'
const ferry = 'https://skyss.no/boat'

// The server's part: message cards, and normalized copies in the size asked for.
function withLinkImages() {
  const card = (url, title, description, image = {}, details = {}) => ({
    url,
    title,
    description,
    siteName: null,
    imageUrl: 'https://publisher.example/original.jpg',
    ...image,
    details: { images: 0, avatar: false, facts: [], icon: false, ...details },
  })
  const cards = {
    article: card(
      'https://visitbergen.com/bryggen',
      'A walk along the old wharf',
      'A short guide to the wooden houses of Bryggen.',
    ),
    album: card(
      'https://photos.app.goo.gl/vQ8tHarbour',
      'A weekend in Bergen',
      null,
      {},
      { images: 2, count: 26 },
    ),
    ferry: card('https://skyss.no/boat', 'Bergen to Flåm by boat', 'Timetable and boarding points'),
    map: card('https://maps.app.goo.gl/6Xv3', 'Bryggen', 'Bryggen 5, Bergen, Norway'),
    dated: card(
      'https://visitbergen.com/wharf',
      'A walk along the old wharf',
      'A short guide to the wooden houses of Bryggen.',
      {},
      { icon: true, kind: 'article', author: 'Liv Strand', published: '2026-06-12' },
    ),
    event: card(
      'https://bergenfest.no/wharf',
      'Music on the wharf',
      'Three bands by the water. Doors open an hour before.',
      {},
      {
        icon: true,
        kind: 'event',
        starts: '2027-06-12T20:00:00+02:00',
        facts: ['Bergenhus Fortress'],
      },
    ),
    apple: card(
      'https://maps.apple.com/place?name=Bryggen',
      'Bryggen',
      'Bryggen 5, Bergen, Norway',
    ),
    osm: card(
      'https://www.openstreetmap.org/node/1',
      'Bryggen',
      '60.3975, 5.3245',
      { imageUrl: null },
      { icon: true, kind: 'website' },
    ),
    code: card(
      'https://gist.github.com/livstrand/6cad3268',
      'Tide table for the harbour',
      [
        'import csv',
        'from datetime import datetime',
        '',
        'def tides(path):',
        '    """High and low water, in metres."""',
        '    with open(path) as rows:',
        '        for day, clock, metres in csv.reader(rows):',
        '            yield datetime.fromisoformat(day + clock), float(metres), "<b>" * 20',
      ].join('\n'),
      { imageUrl: null },
      { icon: true, kind: 'snippet', author: 'livstrand', facts: ['tides.py', '2 files'] },
    ),
    short: card(
      'https://tinyurl.com/old-wharf',
      'A walk along the old wharf',
      'A short guide to the wooden houses of Bryggen.',
      {},
      { icon: true, landed: 'visitbergen.com' },
    ),
    ...Object.fromEntries(
      [
        ['pdf', 'https://bergenfest.no/p', 'programme-2026.pdf', 'PDF document', 2_400_000],
        ['mp3', 'https://northpier.example/l', 'last-ferry-live.mp3', 'Audio', 8_100_000],
        ['zip', 'https://files.example.org/w', 'wharf-photos.zip', 'Zip archive', 146_000_000],
      ].map(([format, url, name, about, size]) => [
        format,
        card(
          url,
          name,
          null,
          { imageUrl: null },
          { kind: 'file', facts: [about], format: format.toUpperCase(), size },
        ),
      ]),
    ),
    clip: card('https://youtu.be/5bGjW7d37oE?t=134', 'The ridge at sunset', null),
    post: card(
      'https://bsky.app/profile/liv.example/post/3kq',
      'Liv Strand (@liv.example)',
      'First light over the harbour.',
      { imageUrl: null },
      { kind: 'article', author: 'Liv Strand', handle: '@liv.example' },
    ),
    ...Object.fromEntries(
      [
        [
          'music',
          'https://northpier.bandcamp.com/album/harbour',
          'Harbour Lights',
          'album',
          { author: 'North Pier', count: 10 },
        ],
        [
          'song',
          'https://music.youtube.com/watch?v=dQw4w9WgXcQ',
          'Last Ferry Home',
          'song',
          { author: 'North Pier' },
        ],
        [
          'mix',
          'https://www.mixcloud.com/owencole/quay/',
          'Quayside at Dusk',
          'mix',
          { author: 'Owen Cole', duration: 3734 },
        ],
        [
          'show',
          'https://podcasts.apple.com/us/podcast/id1',
          'The Quay Hour',
          'show',
          { author: 'Fjord Radio' },
        ],
        [
          'episode',
          'https://podcasts.apple.com/us/podcast/id1?i=2',
          'The last wooden boats',
          'episode',
          { author: 'The Quay Hour', duration: 1526 },
        ],
        ['channel', 'https://kick.com/quayradio', 'quayradio', 'channel', {}],
        [
          'stream',
          'https://www.twitch.tv/bergenbyboat',
          'Out past the islands',
          'stream',
          { author: 'Bergen by Boat' },
        ],
        [
          'peertube',
          'https://video.fjord.example/w/abc?start=20s',
          'Repairing a wooden boat',
          'video',
          { author: 'Jules Meyer', duration: 188 },
        ],
        ['channelpage', 'https://www.youtube.com/@nordlysfilms', 'Nordlys Films', 'channel', {}],
      ].map(([name, url, title, kind, details]) => [
        name,
        card(url, title, 'From the page', {}, { icon: true, kind, ...details }),
      ]),
    ),
    ...Object.fromEntries(
      [
        [
          'fjord',
          'https://store.steampowered.com/app/620/?l=norwegian',
          'The Silent Fjord',
          'game',
          'North Pier Games',
          'Windows, Linux',
        ],
        [
          'quay',
          'https://www.gog.com/en/game/keeper_of_the_quay',
          'Keeper of the Quay',
          'game',
          'Lantern Studio',
          'Windows, macOS',
        ],
        [
          'kart',
          'https://www.nintendo.com/us/store/products/harbour-kart/',
          'Harbour Kart',
          'game',
          null,
          'Nintendo Switch',
        ],
        [
          'boats',
          'https://steamcommunity.com/sharedfiles/filedetails/?id=104',
          'Wooden boats',
          'game-item',
          'fjordwalks',
          'Workshop',
          'The Silent Fjord',
        ],
        [
          'guide',
          'https://steamcommunity.com/sharedfiles/filedetails/?id=105',
          'Every lamp in chapter six',
          'game-item',
          'owencole',
          'Guide',
          'The Silent Fjord',
        ],
        [
          'player',
          'https://steamcommunity.com/id/julesplays',
          'julesplays',
          'game-profile',
          null,
          'Profile',
        ],
        [
          'water',
          'https://modrinth.com/mod/clear-water',
          'Clear Water',
          'game-mod',
          null,
          'Minecraft mod',
          'Fabric, NeoForge',
        ],
        [
          'seas',
          'https://modrinth.com/modpack/calm-seas',
          'Calm Seas',
          'game-mod',
          null,
          'Minecraft modpack',
          'Fabric',
        ],
        [
          'lamps',
          'https://liv-makes.itch.io/lamp-editor',
          'Lamp Editor',
          'game',
          'liv-makes',
          'Windows, macOS, Linux',
        ],
        [
          'screenshot',
          'https://steamcommunity.com/sharedfiles/filedetails/?id=106',
          'The Silent Fjord',
          'game-picture',
          'Alex',
          'Screenshot',
        ],
      ].map(([name, url, title, kind, author, ...facts]) => [
        name,
        card(
          url,
          title,
          'Sail between the islands and find out who lit the last lamp.',
          {},
          { icon: /modrinth|nintendo/.test(url), kind, author, facts },
        ),
      ]),
    ),
    feed: card(
      'https://visitbergen.com/news.rss',
      'News from Bergen',
      'What’s on along the harbour this week.',
      { imageUrl: null },
      { icon: true, kind: 'feed' },
    ),
  }
  const query = new URL(location.href).searchParams
  let shown = (query.get('links') ?? '').split(' ').filter(Boolean)
  const source = { width: Number(query.get('width') ?? 2400) }
  source.height = Math.round((source.width * Number(query.get('ratio') ?? 9)) / 16)
  let removed = false
  let later = 0
  // Any size a test holds back or fails.
  const held = new Map()
  window.failing = new Set(query.get('failing')?.split(' '))
  window.hold = (size) => {
    let release
    held.set(size, new Promise((resolve) => (release = resolve)))
    window.release = () => {
      held.delete(size)
      release()
    }
  }
  const refresh = () => window.emitRoomEvent('resynced')
  window.showLinks = (...names) => {
    shown = names
    refresh()
  }
  window.deleteMessage = () => {
    removed = true
    refresh()
  }
  window.addMessages = (count) => {
    later += count
    refresh()
  }
  function picture(slot, width, height) {
    const canvas = document.createElement('canvas')
    canvas.width = width
    canvas.height = height
    const ctx = canvas.getContext('2d')
    ctx.scale(width / 480, height / 270)
    const fill = (color, ...points) => {
      ctx.fillStyle = color
      ctx.beginPath()
      for (const [x, y] of points) ctx.lineTo(x, y)
      ctx.fill()
    }
    const [sky, hills, sea, sun] = [
      ['#b9c9c6', '#64839a', '#38788f', '#fdeeb5'],
      ['#7fb5b0', '#4b8784', '#1f5d68', '#ffe28f'],
      ['#17304b', '#23466a', '#174464', '#7fd8b4'],
    ][slot]
    fill(sky, [0, 0], [480, 0], [480, 270], [0, 270])
    ctx.fillStyle = sun
    ctx.beginPath()
    ctx.arc(310, 60, 34, 0, Math.PI * 2)
    ctx.fill()
    fill(hills, [0, 130], [90, 60], [170, 130], [260, 80], [360, 150], [430, 70], [480, 120])
    fill(hills, [0, 120], [480, 110], [480, 230], [0, 230])
    fill(sea, [0, 215], [480, 215], [480, 270], [0, 270])
    if (!slot)
      ['#d97b4c', '#e3b354', '#a4423f', '#efcf94', '#bd5342', '#e0a350'].forEach((color, i) => {
        const x = 20 + i * 74
        fill(color, [x, 215], [x, 140], [x + 34, 110], [x + 68, 140], [x + 68, 215])
        ctx.fillStyle = '#1d3853'
        for (let k = 0; k < 6; k++) ctx.fillRect(x + 12 + (k % 3) * 17, 148 + (k > 2) * 24, 9, 14)
      })
    return canvas.toDataURL('image/jpeg', 0.9).split(',')[1]
  }
  // A dark mark on nothing, which needs a plate on a dark card.
  function icon() {
    const canvas = document.createElement('canvas')
    canvas.width = canvas.height = 64
    const ctx = canvas.getContext('2d')
    ctx.fillStyle = '#101418'
    ctx.beginPath()
    ctx.arc(32, 32, 24, 0, Math.PI * 2)
    ctx.fill()
    return canvas.toDataURL('image/webp').split(',')[1]
  }
  const limits = {
    small: [320, 480],
    medium: [640, 960],
    large: [1040, 1560],
    viewer: [1600, 1200],
  }
  const bridge = window.__TAURI_INTERNALS__
  const invoke = bridge.invoke
  window.pictures = []
  window.opened = []
  bridge.invoke = async (command, args, options) => {
    if (command === 'open_chat_link') {
      window.opened.push(args.url)
      if (window.failing.has('link')) throw { code: 'open', message: 'The link didn’t open.' }
      return
    }
    if (command === 'attachment_transfer' && args.request.preview) {
      const { preview } = args.request
      window.pictures.push(preview)
      await held.get(preview.size)
      if (window.failing.has(preview.size) || window.failing.has(preview.url))
        throw { code: 'attachment_unavailable', message: 'Not found' }
      if (preview.slot === 4) return JSON.stringify({ mime: 'image/webp', data: icon() })
      const [w, h] = limits[preview.size]
      const scale = Math.min(1, w / source.width, h / source.height)
      const size = [source.width, source.height].map((n) => Math.round(n * scale))
      return JSON.stringify({ mime: 'image/jpeg', data: picture(preview.slot ?? 0, ...size) })
    }
    const value = await invoke(command, args, options)
    if (command !== 'chat_snapshot') return value
    const row = (id, content, more = {}) => ({
      ...value.messages[0],
      channelId: args.channelId,
      id,
      content,
      attachments: [],
      previews: [],
      deleted: false,
      replyTo: null,
      editedAt: null,
      createdAt: Date.now() - 60_000,
      ...more,
    })
    const previews = shown.map((name) => cards[name])
    const messages = [
      ...Array.from({ length: 12 }, (_, i) =>
        row(String(100 + i), `Where are we meeting tomorrow? ${i + 1}`),
      ),
      row(
        '200',
        removed
          ? ''
          : (query.get('text') ?? ['We can do this.', ...previews.map((p) => p.url)].join('\n\n')),
        {
          previews: removed ? [] : previews,
          deleted: removed,
          authorId: query.get('by') ?? 'mina',
          authorName: query.get('by') ?? 'Mina',
        },
      ),
      ...Array.from({ length: later }, (_, i) => row(String(300 + i), `I’m in! ${i + 1}`)),
    ]
    return { ...value, messages, lastRead: messages.at(-1).id }
  }
}

/** Site icons, dates, facts, linked files and short links. */
export async function checkLinkDetails(page, url, openGeneral) {
  const { width } = page.viewportSize()
  const compact = width <= 900
  const errors = []
  page.on('pageerror', (e) => errors.push(e.message))
  page.on('request', (r) => {
    if (/^https?:/.test(r.url()) && !r.url().startsWith(url + '/')) errors.push(r.url())
  })
  const theme = process.env.LINK_THEME ?? 'dark'
  await page.addInitScript((theme) => {
    const display = { theme, linkPreviews: true, clock: '24-hour' }
    localStorage.setItem('sideband.display.v1', JSON.stringify(display))
    window.copied = []
    Object.defineProperty(navigator, 'clipboard', {
      value: { writeText: async (text) => void window.copied.push(text) },
    })
  }, theme)
  await page.addInitScript(connectRoom, { roomName: 'Green Room', startInVoice: compact })
  await page.addInitScript(withLinkImages)
  const start = async (search) => {
    await page.goto(`${url}/?${new URLSearchParams(search)}`)
    await openGeneral(page)
    await foldChannels(page)
    await page.getByText('We can do this.').waitFor()
  }
  const shot = async (name) => {
    if (process.env.LINK_SHOTS)
      await page.screenshot({ path: `${process.env.LINK_SHOTS}/${name}-${theme}-${width}.png` })
  }
  const card = page.locator('.chat-link-card')
  const source = card.locator('.link-source')
  const text = async (locator) => (await locator.innerText()).replace(/\s+/g, ' ').trim()
  const icon = card.locator('.link-icon img')

  await start({ links: 'dated' })
  await icon.waitFor()
  assert.equal(await text(source), 'visitbergen.com · Liv Strand · 12 Jun 2026')
  await page.waitForFunction(
    () => document.querySelector('.link-icon').dataset.fit === 'light',
    null,
    { timeout: 5000 },
  )
  const { width: side } = await card.locator('.link-icon').boundingBox()
  assert.equal(side, 18)
  assert.deepEqual(
    (await page.evaluate(() => window.pictures)).filter((p) => p.slot === 4),
    [{ message: '200', url: 'https://visitbergen.com/wharf', slot: 4, size: 'icon' }],
  )
  await shot('details-article')

  await start({ links: 'event' })
  await card.locator('.link-thumbnail img').waitFor()
  assert.match(
    await text(card.locator('strong').nth(1)),
    /^Sat,? 12 Jun(e)? .*20:00 UTC\+2 · Bergenhus Fortress$/,
  )
  await shot('details-event')

  // Eight lines, cut at the edge of the card instead of wrapped.
  await start({ links: 'code' })
  await icon.waitFor()
  const code = card.locator('.link-code')
  const block = await code.boundingBox()
  const outer = await card.boundingBox()
  assert.equal(block.height, 8 * 18 + 24)
  assert.ok(block.x + block.width <= outer.x + outer.width - 14)
  assert.match(await code.innerText(), /^def tides\(path\):\n {4}"""High/m)
  assert.equal(await code.locator('*').count(), 0)
  await shot('details-code')

  // A map opens in Maps, so its picture is no button.
  await start({ links: 'apple' })
  await card.locator('.link-thumbnail img').waitFor()
  assert.equal(await card.getAttribute('data-layout'), 'map')
  assert.equal(await card.locator('.link-enlarge').count(), 0)
  assert.equal(
    await text(card.locator('footer')),
    'Bryggen Bryggen 5, Bergen, Norway Open in Maps ↗',
  )
  await shot('details-apple-maps')

  await start({ links: 'event code osm' })
  await card.nth(2).waitFor()
  // Beside others the first card is small too, but only in a compact window.
  const when = card.nth(0).locator(compact ? 'p' : 'strong + strong')
  assert.match(await text(when), /20:00 UTC\+2 · Bergenhus Fortress$/)
  assert.equal(await text(card.nth(1).locator('p')), 'tides.py · 2 files')
  assert.equal(await text(card.nth(2)), 'OpenStreetMap Bryggen 60.3975, 5.3245 · Open in Maps')
  for (let i = compact ? 0 : 1; i < 3; i++)
    assert.equal((await card.nth(i).boundingBox()).height, 92)
  await shot('details-three')

  // The links give way to these cards too, and every card can copy its own.
  const words = page.locator('.chat-message').filter({ has: card }).locator('.chat-rich')
  const urls = {
    apple: 'https://maps.apple.com/place?name=Bryggen',
    osm: 'https://www.openstreetmap.org/node/1',
    event: 'https://bergenfest.no/wharf',
    code: 'https://gist.github.com/livstrand/6cad3268',
  }
  for (const links of ['apple', 'osm', 'event', 'code', 'apple code osm', 'event osm apple']) {
    await start({ links })
    const names = links.split(' ')
    await card.nth(names.length - 1).waitFor()
    assert.equal(await words.innerText(), 'We can do this.')
    for (const [i, name] of names.entries()) {
      const one = card.nth(i)
      await page.mouse.move(0, 0)
      const before = await one.boundingBox()
      await one.hover()
      const tools = await one.locator('.link-tools').boundingBox()
      assert.deepEqual(await one.boundingBox(), before, name + ' keeps its size')
      // Clear of the title, the code and Open in Maps, and inside the card.
      for (const part of await one
        .locator('strong, p, .link-code, footer > :last-child')
        .filter({ visible: true })
        .all()) {
        const box = await part.evaluate((node) => {
          const range = document.createRange()
          range.selectNodeContents(node)
          const { left, right, top, bottom } = range.getBoundingClientRect()
          return { left, right, top, bottom }
        })
        const clear = box.right <= tools.x || box.top >= tools.y + tools.height - 4
        assert.ok(clear, `${name}: the buttons cover ${await part.innerText()}`)
      }
      if (names.length === 1 || i === 0) await shot(`tools-${names.join('-')}`)
      const copy = one.getByRole('button', { name: 'Copy link', exact: true })
      await copy.click()
      await copy.getByText('Copied').waitFor()
      assert.equal(await page.evaluate(() => window.copied.at(-1)), urls[name])
    }
    await card.first().hover()
    await card.first().getByRole('button', { name: 'Hide link preview' }).click()
    await page.locator('.chat-rich a', { hasText: urls[names[0]] }).waitFor()
    assert.equal(await page.locator('.chat-rich a').count(), 1)
  }

  await start({ links: 'short' })
  await icon.waitFor()
  assert.equal(await text(source), 'visitbergen.com · via tinyurl.com')
  await card.locator('.link-headline').click({ force: true })
  assert.deepEqual(await page.evaluate(() => window.opened), ['https://tinyurl.com/old-wharf'])
  await shot('details-short')

  // Nothing is requested for a file, and an icon that fails leaves the globe.
  await start({ links: 'pdf mp3 zip' })
  await card.nth(2).waitFor()
  assert.deepEqual(await page.evaluate(() => window.pictures), [])
  assert.equal(await text(card.nth(0).locator('p')), 'PDF document · 2.4 MB')
  assert.equal(await text(card.nth(2).locator('.link-file')), 'ZIP')
  for (let i = 0; i < 3; i++) {
    const tile = await card.nth(i).locator('.link-file').boundingBox()
    assert.deepEqual([tile.width, tile.height], [70, 70])
  }
  await shot('details-files')
  await start({ links: 'dated', failing: 'icon' })
  await card.locator('.link-thumbnail img').waitFor()
  await card.locator('.link-icon svg').waitFor()
  assert.equal(await icon.count(), 0)
  assert.deepEqual(errors, [])
}

/** Games from stores, and what players make and share around them. */
export async function checkGameLinks(page, url, openGeneral) {
  const { width } = page.viewportSize()
  const compact = width <= 900
  const errors = []
  page.on('pageerror', (e) => errors.push(e.message))
  page.on('request', (r) => {
    if (/^https?:/.test(r.url()) && !r.url().startsWith(url + '/')) errors.push(r.url())
  })
  const theme = process.env.LINK_THEME ?? 'dark'
  await page.addInitScript((theme) => {
    localStorage.setItem('sideband.display.v1', JSON.stringify({ theme, linkPreviews: true }))
  }, theme)
  await page.addInitScript(connectRoom, { roomName: 'Green Room', startInVoice: compact })
  await page.addInitScript(withLinkImages)
  const cards = page.locator('.chat-link-card')
  const text = async (locator) => (await locator.innerText()).replace(/\s+/g, ' ').trim()
  const start = async (links) => {
    await page.goto(`${url}/?${new URLSearchParams({ links })}`)
    await openGeneral(page)
    await foldChannels(page)
    const last = cards.nth(links.split(' ').length - 1)
    await last.locator('.link-art img').waitFor()
  }
  const shot = async (name) => {
    await page.mouse.move(0, 0)
    if (process.env.LINK_SHOTS)
      await page.screenshot({ path: `${process.env.LINK_SHOTS}/${name}-${theme}-${width}.png` })
  }

  // A single game has room for its artwork at both sizes.
  await start('fjord')
  assert.equal(await cards.getAttribute('data-layout'), 'article')
  assert.equal(
    await text(cards),
    'Steam · North Pier Games The Silent Fjord Windows, Linux Sail between the islands and find out who lit the last lamp.',
  )
  await shot('games-one')
  await cards.locator('.link-headline').click({ force: true })
  assert.deepEqual(await page.evaluate(() => window.opened), [
    'https://store.steampowered.com/app/620/?l=norwegian',
  ])

  for (const [name, links, lines, wide] of [
    [
      'games-several',
      'fjord quay kart',
      ['North Pier Games · Windows, Linux', 'Lantern Studio · Windows, macOS', 'Nintendo Switch'],
      [104, 104, 104],
    ],
    [
      'games-community',
      'boats guide player',
      [
        'fjordwalks · Workshop · The Silent Fjord',
        'owencole · Guide · The Silent Fjord',
        'Profile',
      ],
      [104, 104, 70],
    ],
    [
      'games-mods',
      'water seas lamps',
      [
        'Minecraft mod · Fabric, NeoForge',
        'Minecraft modpack · Fabric',
        'liv-makes · Windows, macOS, Linux',
      ],
      [70, 70, 104],
    ],
  ]) {
    await start(links)
    for (const [i, line] of lines.entries()) {
      const card = cards.nth(i)
      if (!i && links.startsWith('fjord') && !compact) {
        assert.equal(await card.getAttribute('data-layout'), 'article')
        continue
      }
      assert.equal(await text(card.locator('.link-caption p')), line)
      assert.equal((await card.boundingBox()).height, 92)
      assert.equal((await card.locator('.link-art').boundingBox()).width, wide[i])
    }
    await shot(name)
  }

  await start('screenshot')
  assert.equal(await cards.getAttribute('data-layout'), 'direct')
  assert.equal(await text(cards.locator('footer')), 'Steam · Screenshot · The Silent Fjord')
  await shot('games-screenshot')
  await cards.locator('.link-enlarge').click()
  await page.locator('.chat-lightbox').waitFor()
  assert.deepEqual(errors, [])
}

/** Music, podcasts, channels and videos, links left out of the text, and Copy link. */
export async function checkMediaLinks(page, url, openGeneral) {
  const { width } = page.viewportSize()
  const compact = width <= 900
  const errors = []
  page.on('pageerror', (e) => errors.push(e.message))
  page.on('request', (r) => {
    if (/^https?:/.test(r.url()) && !r.url().startsWith(url + '/')) errors.push(r.url())
  })
  const theme = process.env.LINK_THEME ?? 'dark'
  await page.addInitScript((theme) => {
    const linkPreviews = !new URL(location.href).searchParams.has('off')
    localStorage.setItem('sideband.display.v1', JSON.stringify({ theme, linkPreviews }))
    window.copied = []
    Object.defineProperty(navigator, 'clipboard', {
      value: { writeText: async (text) => void window.copied.push(text) },
    })
  }, theme)
  await page.addInitScript(connectRoom, { roomName: 'Green Room', startInVoice: compact })
  await page.addInitScript(withLinkImages)
  const cards = page.locator('.chat-link-card')
  const last = page.locator('.chat-message').filter({ has: page.locator('.chat-link-card') })
  const words = last.locator('.chat-rich')
  const start = async (search) => {
    await page.goto(`${url}/?${new URLSearchParams(search)}`)
    await openGeneral(page)
    await foldChannels(page)
    await page.getByText('Where are we meeting tomorrow? 12').waitFor()
  }
  const shot = async (name) => {
    if (process.env.LINK_SHOTS)
      await page.screenshot({ path: `${process.env.LINK_SHOTS}/${name}-${theme}-${width}.png` })
  }
  const text = async (locator) => (await locator.innerText()).replace(/\s+/g, ' ').trim()
  const button = (name, root) => root.getByRole('button', { name, exact: true })
  const opacity = (locator) => locator.evaluate((node) => getComputedStyle(node).opacity)

  // The cards of the approved rows: what each link is, and the shape of its picture.
  for (const [links, wide, lines] of [
    [
      'music song mix',
      false,
      ['North Pier · Album · 10 tracks', 'North Pier · Song', 'Owen Cole · Mix · 1:02:14'],
    ],
    ['show episode', false, ['Fjord Radio · Podcast', 'The Quay Hour · Episode · 25:26']],
    ['channel stream', true, ['Channel', 'Bergen by Boat · Stream']],
    ['peertube channelpage', true, ['Jules Meyer · 3:08', 'Channel']],
  ]) {
    // First as it arrives in an open conversation, then from history.
    for (const reloaded of [false, true]) {
      await start(reloaded ? { links } : {})
      if (!reloaded) await page.evaluate((names) => window.showLinks(...names), links.split(' '))
      for (const [i, line] of lines.entries()) {
        const card = cards.nth(i)
        await card.locator('.link-art img').waitFor()
        assert.equal(await card.getAttribute('data-layout'), 'compact')
        assert.equal(await text(card.locator('.link-caption p')), line)
        const art = await card.locator('.link-art').boundingBox()
        assert.deepEqual([art.width, art.height], [wide ? 104 : 70, 70])
      }
      assert.equal(await words.innerText(), 'We can do this.')
      assert.equal(await page.locator('.link-play').count(), 0)
    }
    await page.mouse.move(0, 0)
    await shot('media-' + links.split(' ')[0])
  }
  await start({ links: 'feed' })
  assert.equal(await text(cards.locator('.link-source')), 'visitbergen.com · Feed')
  await shot('media-feed')

  // A message that is only a link starts with its card.
  const shared = 'https://video.fjord.example/w/abc?start=20s#comments'
  await start({ links: 'peertube', text: shared, by: 'Liv' })
  await cards.locator('.link-art img').waitFor()
  assert.equal(await words.innerText(), '')
  const header = await last.locator('header').boundingBox()
  const box = await cards.boundingBox()
  const gap = box.y - header.y - header.height
  assert.ok(gap >= 0 && gap <= 12, `no gap where the link was, but ${gap} px`)

  // Copy link and Hide sit clear of each other and never open the link.
  const tools = cards.locator('.link-tools')
  await page.mouse.move(0, 0)
  assert.equal(await opacity(tools), '0')
  await cards.hover()
  assert.equal(await opacity(tools), '1')
  const copy = button('Copy link', cards)
  const hide = button('Hide link preview', cards)
  const [left, right] = [await copy.boundingBox(), await hide.boundingBox()]
  assert.deepEqual([left.width, left.height, right.width, right.height], [36, 36, 36, 36])
  assert.equal(Math.round(right.x - left.x - left.width), 4)
  await shot('copy-hover')
  await copy.click()
  await copy.getByText('Copied').waitFor()
  assert.equal(Math.round((await copy.boundingBox()).width), 88)
  assert.deepEqual(await page.evaluate(() => [window.copied, window.opened]), [[shared], []])
  await shot('copy-done')
  await copy.getByText('Copied').waitFor({ state: 'detached' })
  await page.mouse.move(0, 0)
  await button('Repairing a wooden boat', cards).focus()
  await page.keyboard.press('Tab')
  assert.ok(await copy.evaluate((node) => node === document.activeElement))
  assert.equal(await opacity(tools), '1')
  await shot('copy-focus')

  // Hiding the card writes the link out, and showing it takes the link away.
  await page.keyboard.press('Tab')
  await page.keyboard.press('Enter')
  await page.getByRole('button', { name: 'Show link preview' }).waitFor()
  await page.locator('.chat-rich a', { hasText: shared }).waitFor()
  await shot('link-hidden-card')
  await page.keyboard.press('Enter')
  await cards.waitFor()
  assert.equal(await words.innerText(), '')

  // The corner of a post and the button of an invitation make room.
  await start({ links: 'post' })
  const site = cards.locator('.link-site')
  const visibility = () => site.evaluate((node) => getComputedStyle(node).visibility)
  await page.mouse.move(0, 0)
  assert.equal(await visibility(), 'visible')
  await cards.hover()
  assert.equal(await visibility(), 'hidden')
  await shot('copy-post')
  const invite = 'https://chat.example.org/join#' + 'A'.repeat(22)
  await start({ text: 'Here’s the invite.\n' + invite })
  await page.mouse.move(0, 0)
  const view = cards.getByText('View invite', { exact: true })
  const before = await view.boundingBox()
  await cards.hover()
  assert.deepEqual(await view.boundingBox(), before)
  const corner = await cards.locator('.link-tools').boundingBox()
  assert.ok(before.y >= corner.y + corner.height, 'View invite is below the buttons')
  assert.equal(await words.innerText(), 'Here’s the invite.')
  await shot('copy-invite')
  await button('Copy link', cards).click()
  assert.deepEqual(await page.evaluate(() => window.copied), [invite])

  // A link in a sentence, without a card, or with previews off stays.
  const music = 'https://northpier.bandcamp.com/album/harbour'
  await start({ links: 'music', text: `Try ${music} tonight.\n\nhttps://quiet.example/` })
  await cards.locator('.link-art img').waitFor()
  assert.equal(await text(words), `Try ${music} tonight. https://quiet.example/`)
  await shot('link-stays')
  await start({ links: 'music', text: music, off: '' })
  await page.locator('.chat-rich a', { hasText: music }).waitFor()
  assert.equal(await cards.count(), 0)
  assert.deepEqual(errors, [])
}

export async function checkLinkImages(page, url, openGeneral) {
  const { width, height } = page.viewportSize()
  const compact = width <= 900
  const errors = []
  page.on('pageerror', (e) => errors.push(e.message))
  // Neither the app nor its viewer may ask a publisher for anything.
  page.on('request', (r) => {
    if (/^https?:/.test(r.url()) && !r.url().startsWith(url + '/')) errors.push(r.url())
  })
  const theme = process.env.LINK_THEME ?? 'dark'
  await page.addInitScript((theme) => {
    const linkPreviews = !new URL(location.href).searchParams.has('off')
    localStorage.setItem('sideband.display.v1', JSON.stringify({ theme, linkPreviews }))
  }, theme)
  const shot = async (name) => {
    if (process.env.LINK_SHOTS)
      await page.screenshot({ path: `${process.env.LINK_SHOTS}/${name}-${theme}-${width}.png` })
  }
  const button = (name, root = page) => root.getByRole('button', { name, exact: true })
  const viewer = page.getByRole('dialog', { name: 'Image viewer' })
  const image = viewer.locator('.image-viewer-stage .chat-image-tile img')
  const cards = page.locator('.chat-link-card')
  const enlarge = page.locator('.link-enlarge')
  const requests = (size) => page.evaluate((s) => window.pictures.filter((p) => p.size === s), size)
  const focused = (locator) => locator.evaluate((node) => node === document.activeElement)
  const scroll = () => page.locator('.chat-scroll').evaluate((node) => node.scrollTop)
  const natural = (width) =>
    page.waitForFunction(
      (w) => document.querySelector('.image-viewer-stage .chat-image-tile img')?.naturalWidth === w,
      width,
    )
  const composer = page.getByRole('textbox', { name: 'Message', exact: true })
  const start = async (search) => {
    await page.goto(`${url}/?${new URLSearchParams(search)}`)
    await openGeneral(page)
    await foldChannels(page)
    await page.getByText('We can do this.').waitFor()
  }
  const line = (...parts) => viewer.locator('.link-viewer-details').getByText(parts.join(''))
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    startInVoice: compact,
  })
  await page.addInitScript(withLinkImages)

  // A card that arrives while the conversation is open, then the same history
  // after a reload.
  await start({})
  assert.equal(await cards.count(), 0)
  await page.evaluate(() => window.showLinks('article'))
  for (const reloaded of [false, true]) {
    if (reloaded) await start({ links: 'article' })
    const picture = button('Enlarge image, A walk along the old wharf')
    await picture.locator('img').waitFor()
    assert.deepEqual(await requests('viewer'), [], 'asked for only when it is opened')
    const mark = picture.locator('.link-enlarge-mark')
    await page.mouse.move(0, 0)
    assert.equal(await mark.evaluate((node) => getComputedStyle(node).opacity), '0')
    await shot('one-image')
    const headline = cards.locator('.link-headline')
    const underline = () =>
      headline.evaluate((node) => getComputedStyle(node).textDecorationLine === 'underline')
    await picture.hover()
    assert.equal(await mark.evaluate((node) => getComputedStyle(node).opacity), '1')
    assert.ok(!(await underline()))
    await shot('pointer-over-image')
    await headline.hover({ force: true })
    assert.ok(await underline())
    await shot('pointer-over-text')

    // The card's copy shows at once, and the sharper one takes its place.
    const top = await scroll()
    await page.evaluate(() => window.hold('viewer'))
    await picture.click()
    await viewer.waitFor()
    assert.ok(await focused(button('Close', viewer)))
    await natural(640)
    const place = await image.boundingBox()
    await page.evaluate(() => window.release())
    await natural(1600)
    const box = await image.boundingBox()
    for (const side of ['x', 'y', 'width', 'height'])
      assert.ok(Math.abs(place[side] - box[side]) <= 1, side + ' stays')
    const fit = Math.min(width - 158, ((height - 180) * 16) / 9)
    assert.ok(Math.abs(box.width - fit) <= 2, `${box.width} fills ${fit}`)
    assert.deepEqual(await requests('viewer'), [
      { message: '200', url: article, alone: true, size: 'viewer' },
    ])
    assert.equal(await button('Next', viewer).count(), 0)
    assert.equal(await button('Save', viewer).count(), 0)
    await line('visitbergen.com/bryggen').waitFor()
    await shot('viewer-one')

    // Zoom, then Escape: the same place, with focus on the image.
    await button('Zoom in', viewer).click()
    await viewer.getByText('150%').waitFor()
    assert.ok(Math.abs((await image.boundingBox()).width - fit * 1.5) <= 3)
    await shot('viewer-zoomed')
    for (let i = 0; i < 6; i++) await page.keyboard.press('+')
    await viewer.getByText('400%').waitFor()
    assert.ok(await button('Zoom in', viewer).isDisabled())
    // The browser takes focus from a disabled button a moment later.
    await page.waitForTimeout(100)
    await page.keyboard.press('-')
    await viewer.getByText('350%').click()
    await viewer.getByText('Fit').waitFor()
    // Tab stays inside the viewer.
    for (let i = 0; i < 8; i++) {
      await page.keyboard.press('Tab')
      const behind = 'body *:not(.chat-lightbox, .chat-lightbox *)'
      assert.ok(await page.evaluate((css) => !document.activeElement.matches(css), behind))
    }
    await button('Open link', viewer).focus()
    await page.keyboard.press('Shift+Tab')
    await page.keyboard.press('Tab')
    await shot('viewer-focus')
    assert.deepEqual(await page.evaluate(() => window.opened), [])
    await button('Open link', viewer).click()
    assert.deepEqual(await page.evaluate(() => window.opened), [article])
    assert.ok(await viewer.isVisible(), 'the link opens in the browser')
    await page.keyboard.press('Escape')
    await viewer.waitFor({ state: 'detached' })
    assert.ok(await focused(picture))
    assert.equal(await scroll(), top)
    await page.mouse.move(0, 0)
    await page.keyboard.press('Shift+Tab')
    await page.keyboard.press('Tab')
    assert.ok(await focused(picture))
    await shot('keyboard-focus')

    // The rest of the card is still the link.
    await headline.click({ force: true })
    assert.deepEqual(await page.evaluate(() => window.opened), [article, article])
    assert.equal(await viewer.count(), 0)
  }

  // New messages do not move a reader who has an image open.
  const picture = button('Enlarge image, A walk along the old wharf')
  await picture.press('Enter')
  await natural(1600)
  const top = await scroll()
  await page.evaluate(() => window.addMessages(30))
  await page.waitForTimeout(300)
  assert.ok(await viewer.isVisible())
  assert.equal(await scroll(), top)
  await button('Close', viewer).click()
  await viewer.waitFor({ state: 'detached' })
  assert.ok(await focused(picture))
  assert.equal(await scroll(), top)
  await button('Jump to latest').click()
  await page.getByText('I’m in! 30', { exact: true }).waitFor()

  // Deleting the message closes the viewer. The keyboard goes to the composer.
  await start({ links: 'article' })
  await picture.click()
  await natural(1600)
  await page.evaluate(() => window.deleteMessage())
  await viewer.waitFor({ state: 'detached' })
  await page.getByText('Message deleted').waitFor()
  assert.ok(await focused(composer))
  await shot('deleted')

  // An album: the third image is the third image, whatever its badge says.
  await start({ links: 'album' })
  await enlarge.nth(2).locator('img').waitFor()
  const third = button('Enlarge image 3 of 3, A weekend in Bergen')
  await third.hover({ position: { x: 12, y: 12 } })
  await shot('album')
  await page.locator('.link-badge').click({ force: true })
  await line('3 of 3').waitFor()
  await line('photos.app.goo.gl/vQ8tHarbour').waitFor()
  await line('26 photos in the album').waitFor()
  await natural(1600)
  await shot('viewer-album-3')
  await page.keyboard.press('ArrowRight')
  await line('1 of 3').waitFor()
  await natural(1600)
  await shot('viewer-album-1')
  await button('Next', viewer).click()
  await line('2 of 3').waitFor()
  await natural(1600)
  await shot('viewer-album-2')
  await button('Previous', viewer).click()
  await page.keyboard.press('ArrowLeft')
  await line('3 of 3').waitFor()
  await page.keyboard.press('ArrowLeft')
  await page.keyboard.press('Escape')
  await viewer.waitFor({ state: 'detached' })
  assert.ok(await focused(third), 'back to the image that was opened')
  assert.deepEqual(
    (await requests('viewer')).map((p) => p.slot ?? 0),
    [2, 0, 1, 0, 2, 1],
  )

  // Several links. A map keeps its own action, and a failed image its place.
  await start({ links: 'map article ferry', failing: ferry })
  await button('Enlarge image 1 of 2, A walk along the old wharf').locator('img').waitFor()
  await button('Try again').waitFor()
  assert.equal(await enlarge.count(), 1, 'only a loaded image opens')
  await enlarge.hover()
  const small = await enlarge.locator('.link-enlarge-mark').boundingBox()
  assert.deepEqual([small.width, small.height], [28, 28])
  await shot('several-links')
  await enlarge.click()
  await line('1 of 2').waitFor()
  await natural(1600)
  await shot('viewer-links-1')
  await page.evaluate(() => window.hold('viewer'))
  await page.keyboard.press('ArrowRight')
  await line('2 of 2').waitFor()
  await viewer.getByText('Loading image…').waitFor()
  assert.ok(await button('Zoom in', viewer).isDisabled())
  await shot('viewer-loading')
  await page.evaluate(() => window.release())
  await viewer.getByText('Image unavailable').waitFor()
  await line('skyss.no/boat').waitFor()
  await shot('viewer-unavailable')
  await page.evaluate(() => window.failing.clear())
  await button('Try again', viewer).press('Enter')
  await natural(1600)
  await page.keyboard.press('+')
  await viewer.getByText('150%').waitFor()
  await page.keyboard.press('-')
  await shot('viewer-links-2')
  await page.evaluate(() => window.failing.add('link'))
  await button('Open link', viewer).click()
  await viewer.getByRole('alert').getByText('The link didn’t open.').waitFor()
  await page.keyboard.press('ArrowRight')
  await line('1 of 2').waitFor()
  assert.equal(await viewer.getByRole('alert').count(), 0)
  // Editing out the link that is shown closes the viewer.
  await page.evaluate(() => window.showLinks('map', 'ferry'))
  await viewer.waitFor({ state: 'detached' })
  assert.ok(await focused(composer))

  // Hidden cards are skipped.
  await start({ links: 'article ferry' })
  await enlarge.nth(1).locator('img').waitFor()
  await cards.first().hover()
  await button('Hide link preview', cards.first()).click()
  await button('Enlarge image, Bergen to Flåm by boat').click()
  await natural(1600)
  assert.equal(await button('Next', viewer).count(), 0)
  await page.keyboard.press('Escape')

  // The larger copy fails, or is no larger: the card's copy stays, at its own size.
  await start({ links: 'article', failing: 'viewer' })
  await picture.click()
  await page.waitForFunction(() => window.pictures.at(-1).size === 'viewer')
  const own = Math.min(640, width - 158)
  await page.waitForFunction(
    (w) => Math.abs(document.querySelector('.chat-lightbox .chat-image-tile').clientWidth - w) <= 1,
    own,
  )
  assert.equal(await viewer.getByText('Image unavailable').count(), 0)
  await start({ links: 'article', width: 400 })
  await picture.click()
  await page.waitForFunction(() => window.pictures.at(-1).size === 'viewer')
  await natural(400)
  assert.ok(Math.abs((await image.boundingBox()).width - 400) <= 1, 'never enlarged')
  await shot('viewer-small')
  await page.keyboard.press('Escape')

  // A video plays, and with previews off nothing is requested.
  await start({ links: 'clip' })
  await cards.locator('.link-thumbnail img').waitFor()
  assert.equal(await enlarge.count(), 0)
  if (!compact) assert.equal(await button('Play video').count(), 1)
  assert.deepEqual(await requests('viewer'), [])
  await start({ links: 'article album', off: '' })
  assert.equal(await cards.count(), 0)
  assert.deepEqual(await page.evaluate(() => window.pictures), [])
  assert.deepEqual(errors, [])
}
