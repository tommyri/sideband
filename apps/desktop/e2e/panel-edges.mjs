import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'

// Needs a browser started without --hide-scrollbars.
export async function checkPanelEdges(page, url) {
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    extraRooms: Array.from({ length: 40 }, (_, i) => ({ id: `r${i}`, kind: 2, name: `room-${i}` })),
  })
  await page.goto(url)
  const divider = page.getByRole('separator', { name: 'Channels width' })
  await divider.waitFor()
  const list = page.locator('.live-channel-scroll')
  const opacity = () => divider.evaluate((el) => getComputedStyle(el, '::after').opacity)
  const shows = async (value) => {
    await page.waitForFunction(
      ([el, value]) => getComputedStyle(el, '::after').opacity === value,
      [await divider.elementHandle(), value],
    )
  }
  const drag = async (x, y, toX, toY) => {
    await page.mouse.move(x, y)
    await page.mouse.down()
    await page.mouse.move(toX, toY, { steps: 4 })
    await page.mouse.up()
  }
  const width = () => page.locator('.live-channels').evaluate((el) => el.offsetWidth)

  // The slim scrollbar keeps its own space and can be dragged by its pill.
  assert.equal(await list.evaluate((el) => el.offsetWidth - el.clientWidth), 10)
  assert.equal(await opacity(), '0', 'hidden until the pointer is there')
  const box = await list.boundingBox()
  const edge = box.x + box.width
  const before = await width()
  await drag(edge - 6, box.y + 60, edge - 6, box.y + 160)
  await page.waitForFunction(() => document.querySelector('.live-channel-scroll').scrollTop > 0)
  assert.equal(await width(), before, 'the scrollbar does not resize the panel')

  // The edge resizes the panel, and shows its handle for pointer and keyboard.
  await page.mouse.move(edge, box.y + 200)
  await shows('1')
  await drag(edge, box.y + 200, edge + 60, box.y + 200)
  assert.equal(await width(), before + 60)
  // Focus left by the pointer does not keep the handle in view.
  await page.mouse.move(edge + 300, box.y + 200)
  await shows('0')
  await divider.press('ArrowLeft')
  await shows('1')
  assert.equal(await width(), before + 50)
}
