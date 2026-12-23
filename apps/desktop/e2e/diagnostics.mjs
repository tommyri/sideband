import assert from 'node:assert/strict'
import { fixture, local } from '../src/features/diagnostics/fixture.ts'

async function setup(page) {
  await page.addInitScript(
    ({ fixture, local }) => {
      const stream = {
        track: 1,
        state: 'playing',
        backend: 'hardware',
        fps: 59.9,
        bitrate: 6200000,
        dropped: 0,
        decodeErrors: 0,
        rendition: 0,
        skewMs: 4,
        popped: false,
      }
      const snapshot = {
        ...fixture,
        sending: {
          state: 'sharing',
          source: 'Screen',
          width: 1920,
          height: 1080,
          encoder: 'Hardware encoder',
          fps: 30,
          bitrate: 4100000,
          targetBitrate: 4500000,
          renditions: '1080p · 360p',
          viewers: 2,
        },
        watching: [
          stream,
          {
            ...stream,
            track: 2,
            popped: true,
            skewMs: -6,
            bitrate: 2300000,
            rendition: 1,
            dropped: 1,
            fps: 30,
          },
        ],
      }
      snapshot.details.speakers = [{ track: 1, jitterDelayMs: 40, lost: 1, late: 0, plc: 1 }]
      snapshot.unavailable = {
        migrations: 'Transport does not report migrations',
        database: 'This app stores settings in files',
        attachments: 'Previews are held in memory',
        logs: 'No file logs on this device',
      }
      snapshot.storage.logBytes = 838861
      window.reading = { snapshot, local }
      const ago = (minutes) => Date.now() - minutes * 60000
      const event = (minutes, message) => ({ atMs: ago(minutes), atSeconds: 1, message })
      window.history12h = {
        events: [
          event(719, 'App started, version 0.1.4-alpha.8 (469fc4f6)'),
          event(534, 'Connection interrupted'),
          event(533, 'Connection restored'),
          event(42, 'Audio output failed: device not available'),
          event(41, 'Microphone open; audio output open'),
        ],
        notable: [false, true, true, true, true],
        readings: [718, 60, 1].map((minutes) => ({
          atMs: ago(minutes),
          connection: 'Connected',
          link: { rttMs: 24 },
          voice: { outputRateHz: 48000, underruns: 0 },
        })),
      }
      const callbacks = new Map()
      let handler = 0
      window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
        unregisterListener: (_, id) => callbacks.delete(id),
      }
      window.__TAURI_INTERNALS__ = {
        transformCallback: (callback) => {
          callbacks.set(++handler, callback)
          return handler
        },
        unregisterCallback: (id) => callbacks.delete(id),
        metadata: { currentWindow: { label: 'diagnostics' } },
        invoke: async (command, args) => {
          if (command === 'plugin:event|listen') {
            window.signalReport = () => {
              window.requested = true
              callbacks.get(args.handler)?.({ event: args.event, id: args.handler, payload: null })
            }
            return args.handler
          }
          if (command === 'take_problem_request') {
            const pending = window.requested
            window.requested = false
            return pending
          }
          if (command === 'finish_problem_report') window.finished = true
          if (command === 'save_problem_report') {
            if (window.save === 'denied') throw new Error('Simulated write error')
            if (window.save === 'cancelled') return false
            window.saved = args.files
            return true
          }
          if (command === 'diagnostics_history') return structuredClone(window.history12h)
          if (command === 'diagnostics_snapshot') return structuredClone(window.reading)
          if (command === 'test_build_identity')
            return { version: '0.1.3', channel: 'Alpha', commit: '9a509b0' }
          if (command === 'open_diagnostics_folder') window.folder = args.folder
          if (command === 'export_test_report') window.data = args.files
          if (command === 'audio_environment') return { preferences: {}, devices: [] }
          if (command === 'input_snapshot') return { preferences: {}, running: true, events: [] }
        },
      }
    },
    { fixture, local },
  )
}
export async function checkDiagnostics(page, url, capture = async () => {}) {
  const errors = []
  page.on('pageerror', (error) => errors.push(error.message))
  await setup(page)
  await page.goto(url + '/#diagnostics')
  const button = (name) => page.getByRole('button', { name, exact: true })
  await page.getByText('24 ms').waitFor()
  assert.equal(await page.locator('.app-shell').count(), 0)
  await capture('overview')
  for (const tab of ['Connection', 'Voice', 'Screen sharing', 'Storage', 'Logs']) {
    await button(tab).click()
    await page.getByRole('heading', { name: tab, exact: true, level: 2 }).waitFor()
    if (tab === 'Screen sharing') {
      await page.getByText('Stream 2 / Pop-out').waitFor()
      await page.getByText(/skew -6 ms/).waitFor()
    }
    if (tab === 'Storage') {
      await page.getByText(/^Events and readings from the last 12 hours/).waitFor()
      await button('Open folder').nth(1).click()
      assert.equal(await page.evaluate(() => window.folder), 'cache')
    }
    await capture(tab)
  }
  await button('Preview report').click()
  const text = await page.getByLabel('Diagnostics export preview').innerText()
  assert.equal(JSON.parse(text).finalContext.latest.watching.length, 2)
  for (const value of Object.values(local).flat()) assert.ok(!text.includes(value))
  await capture('report')
  await button('Save log bundle').click()
  await page.getByText('Saved to Downloads.').waitFor()
  await page.keyboard.press('Escape')
  await button('Preview report').waitFor()
  for (const [width, height] of [
    [760, 600],
    [608, 480],
    [480, 352],
  ]) {
    await page.setViewportSize({ width, height })
    await button('Overview').click()
    await page.evaluate(() => {
      localStorage.setItem('sideband.display.v1', JSON.stringify({ theme: 'light' }))
      window.dispatchEvent(new StorageEvent('storage', { key: 'sideband.display.v1' }))
    })
    await page.locator('html[data-theme=light]').waitFor()
    await capture('compact-' + width)
    assert.ok(
      await page
        .locator('.diagnostics')
        .evaluate(
          (el) =>
            Array.from(el.children).every((x) => x.scrollWidth <= x.clientWidth + 1) &&
            el.querySelector('footer').getBoundingClientRect().bottom <= innerHeight,
        ),
    )
  }
  await page.evaluate(() => {
    const { local, snapshot } = window.reading
    Object.assign(snapshot, {
      connection: null,
      transport: null,
      voice: null,
      details: null,
      sending: null,
      watching: [],
    })
    Object.assign(local, { sessionKey: null, host: null, room: null, serverName: null })
  })
  await page.getByText('Offline', { exact: true }).waitFor()
  assert.equal(await page.getByText('24 ms').count(), 0)
  assert.deepEqual(errors, [])
}

export async function checkProblemReport(page, url) {
  const errors = []
  page.on('pageerror', (error) => errors.push(error.message))
  await setup(page)
  await page.addInitScript(() => {
    Object.defineProperty(navigator, 'clipboard', {
      value: {
        writeText: async (text) => {
          if (window.refuse) throw new Error('Clipboard unavailable')
          window.copied = text
        },
      },
    })
  })
  const button = (name) => page.getByRole('button', { name, exact: true })
  const note = page.getByRole('textbox', { name: 'What happened?' })
  const include = page.getByRole('checkbox', { name: /Include my note/ })
  const preview = page.getByRole('region', { name: 'Text to copy' })
  const words = 'The stream froze when I switched to fullscreen. I could still hear everyone.'
  const capture = async (name) => {
    const size = page.viewportSize().width
    assert.ok(
      await page
        .locator('main.problem-report')
        .evaluate(
          (el) =>
            el.scrollWidth <= el.clientWidth + 1 &&
            el.querySelector('footer').getBoundingClientRect().bottom <= innerHeight + 1,
        ),
      name,
    )
    if (process.env.PROFILE_ACCESS_SHOT)
      await page.screenshot({
        path: process.env.PROFILE_ACCESS_SHOT + '/report-' + name + '-' + size + '.png',
      })
  }
  await page.goto(url + '/#diagnostics')
  await page.getByText('24 ms').waitFor()
  await button('Report a problem').click()
  await note.waitFor()
  const range = (name) => page.getByRole('radio', { name, exact: true })
  assert.ok(await range('Everything').isChecked())
  await capture('start')
  await note.fill(words)
  assert.ok(!(await include.isChecked()))
  // One Tab stop for the group, and arrows move the choice.
  await page.keyboard.press('Shift+Tab')
  await page.keyboard.press('ArrowLeft')
  await page.keyboard.press('ArrowLeft')
  assert.ok(await range('1 hour').isChecked())
  await capture('draft')
  await button('Review report').click()
  assert.ok(!(await preview.textContent()).includes('Connection interrupted'))
  assert.match(await preview.textContent(), /Audio output failed: device not available/)
  await button('Edit').click()
  await range('Everything').check()
  assert.equal(await note.inputValue(), words)
  // A disconnected session and a second request from Help must not replace the draft.
  await page.evaluate(() => {
    const { local, snapshot } = window.reading
    Object.assign(local, { sessionKey: null, host: null, serverName: null, room: null })
    Object.assign(snapshot, {
      connection: null,
      transport: null,
      voice: null,
      details: null,
      watching: [],
      sending: null,
    })
    window.signalReport()
  })
  await page.waitForFunction(
    () =>
      !window.requested &&
      document.querySelector('.diagnostics-workspace[hidden]')?.textContent.includes('Offline'),
  )
  assert.equal(await note.inputValue(), words)
  await button('Review report').click()
  const initial = await preview.textContent()
  assert.ok(!initial.includes(words))
  assert.match(initial, /24 ms/)
  await button('ZIP contents').click()
  await button('View notes.txt').click()
  assert.equal(await page.getByLabel('notes.txt preview').innerText(), 'Empty file')
  await page.keyboard.press('Escape')
  await button('Edit').click()
  await include.check()
  await button('Review report').click()
  const text = await preview.textContent()
  assert.equal(text, initial + '\nMy note\n' + words)
  await capture('review')
  await button('Copy text').click()
  await page.getByText(/Copied. Paste the report/).waitFor()
  assert.equal(await page.evaluate(() => window.copied), text)
  await page.evaluate(() => {
    window.refuse = true
  })
  await button('Copy text').click()
  await page.getByText(/Clipboard blocked/).waitFor()
  await preview.press('Control+a')
  assert.equal(await page.evaluate(() => getSelection().toString()), text)
  await button('ZIP contents').click()
  await capture('files')
  const expected = {}
  for (const filename of ['report.json', 'schema.json', 'diagnostics.log', 'notes.txt']) {
    await button('View ' + filename).click()
    expected[filename] = await page.getByLabel(filename + ' preview').textContent()
    if (filename === 'diagnostics.log') await capture('log')
    await button('Back to files').click()
    for (const value of Object.values(local).flat()) assert.ok(!expected[filename].includes(value))
    assert.equal(expected[filename].includes(words), filename === 'notes.txt')
  }
  assert.equal(expected['diagnostics.log'].split('\n').length, 8)
  assert.equal(JSON.parse(expected['report.json']).finalContext.latest.transport.rttMs, 24)
  await page.evaluate(() => {
    window.save = 'denied'
  })
  await button('Save ZIP').click()
  await page.getByText(/Couldn’t save the ZIP/).waitFor()
  await page.evaluate(() => {
    window.save = 'cancelled'
  })
  await button('Save ZIP').click()
  assert.equal(await page.evaluate(() => window.saved), undefined)
  await page.evaluate(() => {
    window.save = 'allowed'
  })
  await button('Save ZIP').click()
  await page.getByText(/ZIP saved/).waitFor()
  const saved = await page.evaluate(() =>
    Object.fromEntries(
      window.saved.map((file) => [file.name, new TextDecoder().decode(new Uint8Array(file.bytes))]),
    ),
  )
  assert.deepEqual(saved, expected)
  await button('Done').click()
  await button('Report a problem').waitFor()
  await page.evaluate(() => window.signalReport())
  await note.waitFor()
  assert.equal(await note.inputValue(), '')
  await page.getByText(/You’re offline/).waitFor()
  await capture('offline')
  await button('Discard').click()
  await page.waitForFunction(() => window.finished)
  await page.goto(url + '/?help#diagnostics/report')
  await note.waitFor()
  assert.equal(await note.inputValue(), '')
  await page.waitForFunction(() => location.hash === '#diagnostics')
  assert.deepEqual(errors, [])
}
