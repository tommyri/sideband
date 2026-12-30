import { openChannels } from './channels.mjs'
import { liveSettings } from './live-settings.mjs'
import { chooseTool } from './administration.mjs'
import { openDock } from './dock.mjs'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { connectRoom } from './connected-room.mjs'

function installWelcome(coverImage) {
  const initial = {
    accent: 'lilac',
    greeting: 'Hey **{{username}}**, bring a rough mix to {{server_name}} or just listen in.',
    cover: { id: 'image', alt: 'A lakeside radio studio and its antenna at sunset.' },
    announcement: {
      title: 'Winter sample swap',
      body: 'Record **one sound** from your neighborhood. Trade it for a sound from someone else.',
    },
    shortcuts: ['general', 'voice'],
    sections: {
      event: {
        kind: 'event',
        startsAtMs: Date.UTC(2026, 11, 18, 19),
        zone: 'Europe/Oslo',
        title: 'Friday listening session',
        description: 'Bring a track in progress for a group listen.',
      },
      guide: {
        kind: 'text',
        body: '## First night here?\n- Post a short clip in general.\n- Tell us what you’d like feedback on.',
      },
      resources: {
        kind: 'resources',
        buttons: [
          { label: 'Studio handbook', url: 'https://nightshift.example/handbook' },
          { label: 'Community radio', url: 'https://nightshift.example/radio' },
        ],
      },
    },
    order: ['introduction', 'event', 'announcement', 'guide', 'shortcuts', 'resources'],
  }
  const empty = {
    accent: 'mint',
    greeting: '',
    cover: null,
    announcement: null,
    shortcuts: [],
    sections: {},
    order: ['introduction', 'announcement', 'shortcuts'],
  }
  let current = {
    revision: '1',
    page: initial,
    author: 'Mina',
    coverImage,
    change: null,
    fieldChanges: [],
  }
  const publish = (page, actorName) => {
    const change = { actorName, actorUsername: actorName.toLowerCase(), changedAtMs: Date.now() }
    current = {
      ...current,
      page,
      revision: String(Number(current.revision) + 1),
      change,
      fieldChanges: [{ ...change, field: 'greeting' }],
      coverImage: page.cover ? coverImage : null,
    }
    window.emitRoomEvent('welcomePageChanged')
  }
  window.otherEditor = (greeting) => publish({ ...current.page, greeting }, 'Owen')
  window.welcomeRequest = (update) => {
    if (update) {
      if (update.revision !== current.revision) throw { code: 'conflict' }
      publish(update.action === 'reset' ? empty : update.page, 'Alex')
    }
    return structuredClone(current)
  }
}

async function checkWelcomeControls(page, dialog) {
  const small = page.viewportSize().width === 608
  const button = (name) => page.getByRole('button', { name, exact: true })
  const greeting = dialog.getByLabel('Greeting', { exact: true })
  const height = () => greeting.evaluate((el) => el.offsetHeight)
  const selection = () => greeting.evaluate((el) => [el.selectionStart, el.selectionEnd])
  // Exercise both ends of a long draft before testing formatting and resizing.
  await greeting.fill('')
  await page.keyboard.insertText('One more track.\n\n'.repeat(40))
  await greeting.press('End')
  await page.keyboard.type('Final track')
  const caretVisible = (atEnd) =>
    greeting.evaluate(async (el, end) => {
      await new Promise(requestAnimationFrame)
      const css = getComputedStyle(el)
      // Text can be fully visible while the browser scrolls the padding and leading away.
      const leading = (parseFloat(css.lineHeight) - parseFloat(css.fontSize)) / 2
      if (!end) return el.selectionEnd === 0 && el.scrollTop <= parseFloat(css.paddingTop) + leading
      const bottom = el.scrollHeight - parseFloat(css.paddingBottom) - leading
      return (
        el.selectionStart === el.value.length &&
        el.scrollTop > 0 &&
        el.scrollTop + el.clientHeight >= bottom
      )
    }, atEnd)
  assert.ok(await caretVisible(true))
  await greeting.selectText()
  await greeting.press('ArrowLeft')
  assert.ok(await caretVisible(false))
  const draft = 'Good evening!\n\nBring a rough mix or just listen in.'
  await greeting.fill(draft)
  assert.ok(await greeting.evaluate((el) => el.scrollHeight <= el.clientHeight))
  await greeting.evaluate((el) => el.setSelectionRange(5, 12))
  assert.equal(await height(), 120)
  assert.ok(await dialog.getByRole('tablist').evaluate((el) => el.scrollWidth <= el.clientWidth))
  assert.equal(await dialog.getByRole('toolbar').evaluate((el) => el.offsetHeight), small ? 76 : 40)

  await button('Expand').press('Enter')
  assert.equal(await height(), small ? 216 : 240)
  assert.ok(
    await button('Collapse').evaluate(
      (el) => el.scrollHeight <= el.clientHeight && el.scrollWidth <= el.clientWidth,
    ),
  )
  const footer = dialog.locator('.welcome-editor > footer')
  const pinned = await footer.boundingBox()
  await dialog.getByLabel('Alt text').scrollIntoViewIfNeeded()
  assert.deepEqual(await footer.boundingBox(), pinned)
  assert.ok(pinned.y + pinned.height <= page.viewportSize().height)
  await button('Preview').click()
  await page.locator('.welcome-preview').getByText('Bring a rough mix or just listen in.').waitFor()
  await button('Back to editor').click()
  assert.equal(await greeting.inputValue(), draft)
  assert.deepEqual(await selection(), [5, 12])
  await button('Collapse').press('Space')
  assert.equal(await height(), 120)

  const grip = dialog.locator('.greeting-grip')
  await grip.scrollIntoViewIfNeeded()
  const { x, y } = await grip.boundingBox()
  await page.mouse.move(x + 12, y + 12)
  await page.mouse.down()
  await page.mouse.move(x + 12, y + 62, { steps: 4 })
  await page.mouse.up()
  assert.equal(await height(), 170)
  assert.deepEqual(await selection(), [5, 12])
  await button('Collapse').click()

  await button('Emoji').click()
  const picker = page.locator('.welcome-emoji .emoji-picker')
  const search = picker.getByLabel('Search emoji')
  assert.ok(
    await search.evaluate(
      (el) =>
        document.activeElement === el &&
        getComputedStyle(el).outlineStyle === 'none' &&
        el.offsetHeight <= el.parentElement.clientHeight,
    ),
  )
  const tabs = picker.getByRole('tab')
  assert.equal(await tabs.count(), small ? 9 : 8) // Recent appears after the first insertion.
  assert.ok(
    await tabs.evaluateAll((items) =>
      items.every(
        (el) =>
          el.offsetTop === items[0].offsetTop &&
          el.offsetWidth === 32 &&
          el.parentElement.scrollWidth <= el.parentElement.clientWidth,
      ),
    ),
  )
  await tabs.first().press('ArrowRight')
  assert.ok(await tabs.nth(1).evaluate((el) => el === document.activeElement))
  await tabs.nth(1).press('Enter')
  assert.equal(await tabs.nth(1).getAttribute('aria-selected'), 'true')
  await search.fill('smile')
  await picker.getByRole('button', { name: 'Clear search' }).click()
  await search.press('Escape')
  await picker.waitFor({ state: 'detached' })
  assert.ok(await greeting.evaluate((el) => document.activeElement === el))
  assert.deepEqual(await selection(), [5, 12])

  await button('Emoji').click()
  await picker.locator('.emoji-cell').first().click()
  await picker.waitFor({ state: 'detached' })
  assert.equal(await greeting.inputValue(), draft.replace('evening', '😀'))
  assert.deepEqual(await selection(), [7, 7])
  assert.ok(await greeting.evaluate((el) => document.activeElement === el))
}

export async function checkWelcomePage(t, browser, viewport, url) {
  const compact = viewport.width === 760
  const page = await browser.newPage({
    viewport,
    timezoneId: compact ? 'America/New_York' : 'Europe/Oslo',
  })
  t.after(() => page.close())
  page.setDefaultTimeout(4500)
  const errors = []
  page.on('pageerror', (e) => errors.push(e.message))
  const capture = async (name) => {
    const dir = process.env.WELCOME_SCREENSHOTS
    if (dir)
      await page.screenshot({ path: dir + '/welcome-' + viewport.width + '-' + name + '.png' })
  }
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    startInVoice: false,
    profileName: 'Alex',
    recent: [],
    connectedIdentity: { username: 'alex', displayName: 'Alex Morgan', profileId: 'primary' },
    extraRooms: [{ id: 'backstage', name: 'Backstage' }],
    permissions: { canManageServer: true },
  })
  const cover = process.env.WELCOME_COVER
    ? readFileSync(process.env.WELCOME_COVER).toString('base64')
    : 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII='
  await page.addInitScript(installWelcome, 'data:image/png;base64,' + cover)
  await page.addInitScript(liveSettings)
  await page.goto(url)
  const button = (name, root = page) => root.getByRole('button', { name, exact: true })
  const member = page.locator('.welcome-content').first()
  await member.getByText('alex', { exact: true }).waitFor()
  assert.match(await member.locator('.welcome-event time').innerText(), compact ? /14:00/ : /20:00/)
  await page.evaluate(() => document.fonts.ready)
  await capture('member')
  assert.deepEqual(await member.locator('.welcome-actions button').allTextContents(), [
    'Open #general',
    'Green Room chat',
  ])
  assert.equal(await member.locator('.welcome-buttons ~ .welcome-overview').count(), 1)
  await member.getByText('Say hello in #general.').waitFor()
  assert.equal(await button('Green Room chat', member).count(), 1)
  assert.equal(await button('Open #general', member).count(), 1)
  const startup = button('Startup settings')
  await startup.click()
  const preferred = page.getByRole('button', { name: /Connect to Night Shift Start on Welcome as/ })
  assert.equal(await preferred.getAttribute('aria-pressed'), 'false')
  await preferred.press('Space')
  assert.equal(await preferred.getAttribute('aria-pressed'), 'true')
  await page.keyboard.press('Escape')
  assert.equal(await page.getByRole('heading', { name: 'Welcome', exact: true }).count(), 1)
  assert.equal(await page.evaluate(() => window.rejoinRequest), undefined)
  await page.evaluate(() => window.setRoomAccess('general', false))
  await button('Open #general', member).waitFor({ state: 'detached' })
  await page.evaluate(() => window.setRoomAccess('general', true))
  await button('Open #general', member).waitFor()
  await startup.click()
  assert.equal(await preferred.getAttribute('aria-pressed'), 'true')
  await page.keyboard.press('Escape')
  await button('Green Room chat', member.locator('.welcome-actions')).click()
  await page.getByRole('heading', { name: 'Green Room', exact: true }).waitFor()
  assert.equal(await page.evaluate(() => window.rejoinRequest), undefined)
  await openChannels(page)
  await button('Welcome').click()
  await member.waitFor()
  await startup.click()
  assert.equal(await preferred.getAttribute('aria-pressed'), 'true')
  await page.keyboard.press('Escape')
  await (await openDock(page)).click()
  await button('Server administration').click()
  await chooseTool(page, 'Welcome page')
  const dialog = page.getByRole('dialog', { name: 'Welcome page', exact: true })
  const greeting = dialog.locator('.welcome-editor textarea')
  await greeting.waitFor()
  const original = await greeting.inputValue()
  const originalCover = await page.evaluate(() => window.welcomeRequest().page.cover)
  const alt = dialog.getByLabel('Alt text')
  assert.equal(await alt.inputValue(), originalCover.alt)
  await checkWelcomeControls(page, dialog)
  if (compact) {
    await page.setViewportSize({ width: 608, height: 480 })
    await checkWelcomeControls(page, dialog)
    await page.setViewportSize(viewport)
  }
  await greeting.fill('abc')
  await greeting.selectText()
  await button('Bold').press('Enter')
  assert.equal(await greeting.inputValue(), '**abc**')
  assert.ok(
    await greeting.evaluate(
      (el) => document.activeElement === el && el.selectionStart === 2 && el.selectionEnd === 5,
    ),
  )
  await greeting.press('Control+b')
  await greeting.press('Control+i')
  assert.equal(await greeting.inputValue(), '*abc*')
  await greeting.press('Control+i')
  await greeting.press('Control+e')
  assert.equal(await greeting.inputValue(), '`abc`')
  await greeting.selectText()
  await button('Personalize').click()
  await page.getByRole('menuitem', { name: /Member username/ }).press('Enter')
  assert.equal(await greeting.inputValue(), '{{username}}')
  await button('Link').click()
  const link = page.getByRole('dialog', { name: 'Insert link' })
  await link.getByLabel('Link text').fill('https://example.org/' + 'x'.repeat(1000))
  await link.getByLabel('Address').fill('file:///test')
  assert.ok(await button('Insert link').isDisabled())
  await link.getByLabel('Address').fill('https://example.org/' + 'x'.repeat(1000))
  await button('Insert link').click()
  await button('Preview').click()
  const long = page.locator('.welcome-preview .welcome-content')
  await long.waitFor()
  assert.ok(await long.evaluate((el) => el.scrollWidth <= el.clientWidth))
  await button('Back to editor').click()
  await greeting.fill(original)
  await greeting.press('Control+End')
  await greeting.press('Space')
  await capture('editor')
  await greeting.press('Control+b')
  await page.keyboard.type('Tonight')
  assert.match(await greeting.inputValue(), /\*\*Tonight\*\*$/)
  await dialog.getByRole('tab', { name: 'Layout' }).click()
  const layout = dialog.locator('.welcome-body')
  assert.ok(await layout.evaluate((el) => el.scrollWidth <= el.clientWidth))
  if (compact) {
    const footer = dialog.locator('.welcome-editor > footer')
    const pinned = await footer.boundingBox()
    await button('Edit Resources').scrollIntoViewIfNeeded()
    assert.deepEqual(await footer.boundingBox(), pinned)
  } else assert.ok(await layout.evaluate((el) => el.scrollHeight <= el.clientHeight))
  await capture('layout')
  for (const color of ['Mint', 'Sand', 'Lilac', 'Sky']) {
    await button(color).click()
    assert.equal(await button(color).getAttribute('aria-pressed'), 'true')
  }
  await button('Edit Event').click()
  const event = page.getByRole('dialog', { name: 'Event', exact: true })
  await event.getByLabel('Date').fill('2026-03-29')
  await event.getByLabel('Time', { exact: true }).fill('02:30')
  assert.ok(await button('Apply to draft').isDisabled())
  await event.getByLabel('Time', { exact: true }).fill('03:30')
  assert.ok(await button('Apply to draft').isEnabled())
  await button('Cancel').click()
  await button('Edit Resources').click()
  await page.getByLabel('Address', { exact: true }).first().fill('file:///test')
  assert.ok(await button('Apply to draft').isDisabled())
  await button('Cancel').click()
  await button('Add section').click()
  await page.getByRole('button', { name: /^Text Use Markdown/ }).click()
  const text = page.getByRole('dialog', { name: 'Text section' })
  await text.getByRole('textbox').fill('## Additional guide')
  await button('Apply to draft').click()
  await dialog.getByText('Additional guide', { exact: true }).waitFor()
  await button('Edit Text').last().click()
  await button('Remove section').click()
  await button('Move Introduction down').press('Enter')
  await button('Preview').click()
  const preview = page.getByRole('dialog', { name: 'Preview' })
  await preview.getByText('Tonight').waitFor()
  assert.equal(await preview.locator('.welcome-cover').getAttribute('alt'), originalCover.alt)
  assert.ok(await button('Green Room chat', preview).isDisabled())
  assert.ok(await button('Open #general', preview).isDisabled())
  assert.equal(await preview.locator('.welcome-startup').count(), 0)
  assert.ok(await button('Studio handbook', preview).isDisabled())
  assert.equal(
    await preview.locator('article > :first-child').getAttribute('class'),
    'welcome-event',
  )
  await capture('preview')
  await button('Back to editor').click()
  await page.evaluate(() => window.otherEditor('Remote'))
  await button('Review changes').click()
  const review = page.getByRole('dialog', { name: 'Review Welcome changes' })
  await review.getByText(/Owen \(@owen\)/).waitFor()
  await capture('review')
  assert.ok(await button('Apply choices').isDisabled())
  await review.getByRole('radio', { name: /Mine .*Tonight/ }).check()
  await page.evaluate(() => window.otherEditor('Second remote edit'))
  await review.getByText('Server · Second remote edit', { exact: true }).waitFor()
  assert.ok(await button('Apply choices').isDisabled())
  await review.getByRole('radio', { name: /Mine .*Tonight/ }).check()
  await button('Apply choices').click()
  assert.equal(
    await page.evaluate(() => window.welcomeRequest().page.greeting),
    'Second remote edit',
  )
  await button('Publish').click()
  await member.getByText('Tonight').waitFor()
  const saved = await page.evaluate(() => window.welcomeRequest().page)
  assert.deepEqual(saved.cover, originalCover)
  assert.equal(await member.locator('.welcome-cover').getAttribute('alt'), originalCover.alt)
  assert.equal(saved.accent, 'sky')
  assert.equal(saved.order[0], 'event')
  // An admin deletes the event while another has its editor open.
  await button('Edit Event').click()
  await event.getByLabel('Title').fill('Local session')
  await page.evaluate(() => {
    const { revision, page } = window.welcomeRequest()
    delete page.sections.event
    page.order = page.order.filter((id) => id !== 'event')
    window.welcomeRequest({ action: 'publish', revision, page })
  })
  await button('Apply to draft').click()
  await button('Review changes').click()
  assert.ok(await button('Apply choices').isDisabled())
  await review
    .getByRole('group', { name: 'Event · Local session' })
    .getByRole('radio', { name: /^Mine/ })
    .check()
  await button('Apply choices').click()
  await dialog.getByText('Local session', { exact: true }).waitFor()
  await button('Publish').click()
  await member.getByText('Local session').waitFor()
  const restored = await page.evaluate(() => window.welcomeRequest().page)
  assert.equal(restored.order.filter((id) => id === 'event').length, 1)
  assert.equal(restored.sections.event.title, 'Local session')

  await button('Reset to default', dialog).click()
  await button('Cancel').click()
  await button('Reset to default', dialog).click()
  await button('Reset to default', page.getByRole('dialog', { name: 'Reset to default?' })).click()
  await dialog.getByText('Default restored').waitFor()
  await member.waitFor({ state: 'detached' })
  await button('Preview').click()
  await preview.getByRole('heading', { name: 'Welcome to Night Shift' }).waitFor()
  await button('Back to editor').click()
  await page.evaluate(() => window.otherEditor('Clean refresh'))
  await page.waitForFunction(
    () => document.querySelector('.welcome-editor textarea')?.value === 'Clean refresh',
  )
  const image = dialog.locator('.welcome-editor input[type=file]')
  await image.setInputFiles({
    name: 'large.png',
    mimeType: 'image/png',
    buffer: Buffer.alloc(2 * 1024 * 1024 + 1),
  })
  await dialog.getByText(/This image is too large/).waitFor()
  assert.equal(await greeting.inputValue(), 'Clean refresh')
  const zone = dialog.locator('.cover-drop')
  const drop = async (count, event = 'drop') => {
    await zone.evaluate(
      (el, { data, count, event }) => {
        const dataTransfer = new DataTransfer()
        for (let i = 0; i < count; i++) {
          const bytes = Uint8Array.from(atob(data), (c) => c.charCodeAt(0))
          dataTransfer.items.add(new File([bytes], 'lake.png', { type: 'image/png' }))
        }
        el.dispatchEvent(new DragEvent(event, { bubbles: true, cancelable: true, dataTransfer }))
      },
      { data: cover, count, event },
    )
  }
  await drop(1, 'dragover')
  await zone.getByText('Drop to add').waitFor()
  await drop(1, 'dragleave')
  await zone.getByText('Drop an image here').waitFor()
  await drop(1)
  await alt.waitFor()
  assert.equal(await alt.inputValue(), '')
  await alt.fill('   ')
  await button('Preview').click()
  assert.equal(await preview.locator('.welcome-cover').getAttribute('alt'), '')
  await button('Back to editor').click()
  await alt.fill('First image')
  await drop(2)
  await dialog.getByText(/Drop one image/).waitFor()
  assert.equal(await alt.inputValue(), 'First image')
  await drop(1, 'dragover')
  await zone.getByText('Drop to replace').waitFor()
  await drop(1)
  await page.waitForFunction(
    () =>
      document.querySelector('.welcome-editor input[placeholder="Describe what the image shows"]')
        ?.value === '',
  )
  await alt.fill('Evening at the lake')
  const tooWide = await page.evaluate(() => {
    const canvas = document.createElement('canvas')
    canvas.width = 4097
    canvas.height = 1
    return canvas.toDataURL().split(',')[1]
  })
  await image.setInputFiles({
    name: 'wide.png',
    mimeType: 'image/png',
    buffer: Buffer.from(tooWide, 'base64'),
  })
  await dialog.getByText(/4096 by 4096/).waitFor()
  assert.equal(await alt.inputValue(), 'Evening at the lake')
  assert.equal(
    await dialog.locator('.cover-tools img').getAttribute('src'),
    'data:image/png;base64,' + cover,
  )
  await page.evaluate(() => {
    const { invoke } = window.__TAURI_INTERNALS__
    window.__TAURI_INTERNALS__.invoke = (command, args) => {
      if (command === 'upload_server_icon') return Promise.reject({ message: 'Upload failed' })
      return invoke(command, args)
    }
  })
  await button('Publish').click()
  await dialog.getByText('Upload failed').waitFor()
  assert.equal(await alt.inputValue(), 'Evening at the lake')
  assert.equal(await page.evaluate(() => window.welcomeRequest().page.cover), null)
  assert.deepEqual(errors, [])
  assert.equal(await page.evaluate(() => window.rejoinRequest), undefined)
}
