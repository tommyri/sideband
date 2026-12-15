import assert from 'node:assert/strict'
import { fixture, local } from '../src/features/diagnostics/fixture.ts'

export async function checkDiagnostics(page, url, capture = async () => {}) {
  const errors = []
  page.on('pageerror', (error) => errors.push(error.message))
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
      window.reading = { snapshot, local }
      window.__TAURI_INTERNALS__ = {
        metadata: { currentWindow: { label: 'diagnostics' } },
        invoke: async (command, args) => {
          if (command === 'diagnostics_snapshot') return structuredClone(window.reading)
          if (command === 'test_build_identity')
            return { version: '0.1.3', channel: 'Alpha', commit: '9a509b0' }
          if (command === 'open_diagnostics_folder') window.folder = args.folder
          if (command === 'export_test_report') window.data = args.files
          if (command === 'audio_environment') return { preferences: {}, devices: [] }
          if (command === 'input_snapshot') return { running: true, events: [] }
        },
      }
    },
    { fixture, local },
  )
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
