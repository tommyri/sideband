import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'

// Mina has a full-size picture, Owen one from before they were kept at 512 px.
function pictures() {
  const base = window.__TAURI_INTERNALS__.invoke
  const draw = (side) => {
    const canvas = document.createElement('canvas')
    canvas.width = canvas.height = side
    const context = canvas.getContext('2d')
    const shape = (color, points) => {
      context.fillStyle = color
      context.beginPath()
      for (const [x, y] of points) context.lineTo((x * side) / 100, (y * side) / 100)
      context.fill()
    }
    const ground = [
      [100, 100],
      [0, 100],
    ]
    shape('#a5e0c9', [[0, 0], [100, 0], ...ground])
    shape('#468e81', [[0, 59], [29, 26], [50, 54], [65, 43], [100, 60], ...ground])
    shape('#194945', [[0, 71], [36, 51], [57, 66], [84, 46], [100, 57], ...ground])
    return canvas.toDataURL('image/jpeg')
  }
  const sides = { mina: 512, owen: 128 }
  window.pictureLoads = 0
  window.__TAURI_INTERNALS__.invoke = async (command, args, options) => {
    if (command === 'load_member_photo') {
      window.pictureLoads++
      return draw(sides[args.memberId])
    }
    const result = await base(command, args, options)
    if (command === 'get_server_view')
      for (const person of result.members) if (sides[person.id]) person.avatarId = person.id
    return result
  }
}

export async function checkMemberPicture(page, url, member, openGeneral) {
  const { width, height } = page.viewportSize()
  const compact = width <= 900
  const capture = async (name) => {
    if (process.env.PICTURE_SHOTS)
      await page.screenshot({ path: `${process.env.PICTURE_SHOTS}/${name}-${width}.png` })
  }
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    members: [member('mina', 'Mina'), member('owen', 'Owen'), member('jules', 'Jules')],
  })
  await page.addInitScript(pictures)
  await page.goto(url)
  await openGeneral(page)
  const button = (name) => page.getByRole('button', { name, exact: true })
  const card = page.locator('.member-menu')
  const openCard = async (name) => {
    await page
      .locator('.workspace-panel')
      .getByRole('button', { name: new RegExp(name) })
      .first()
      .click()
    const profile = page.getByRole('menuitem', { name: 'View profile' })
    await card.or(profile).first().waitFor()
    if (await profile.isVisible()) await profile.click()
    await card.waitFor()
  }
  const focused = (locator) => locator.evaluate((node) => node === document.activeElement)
  await button('Members').click()

  await openCard('Mina')
  const picture = button('View Mina’s picture')
  await picture.waitFor()
  await capture('picture-card')
  await picture.hover()
  await capture('picture-hover')
  const loads = await page.evaluate(() => window.pictureLoads)
  await picture.click()
  const larger = page.getByRole('dialog', { name: 'Mina’s picture' })
  await larger.waitFor()
  const side = compact ? 440 : 512
  const box = await larger.boundingBox()
  assert.equal(box.width, side)
  assert.ok(box.height <= height - 48, 'fits in the window')
  const image = await larger.locator('img').boundingBox()
  assert.ok(Math.abs(image.width - side) <= 2 && Math.abs(image.height - image.width) < 1)
  assert.equal(await card.evaluate((node) => getComputedStyle(node).visibility), 'hidden')
  await capture('picture-larger')
  // Close is the only control, so Tab stays on it.
  await page.keyboard.press('Tab')
  assert.ok(await focused(button('Close picture')))
  await page.keyboard.press('Escape')
  await larger.waitFor({ state: 'detached' })
  // Escape goes back one step, with focus on the picture.
  assert.ok(await card.isVisible())
  assert.ok(await focused(picture))
  await page.mouse.move(1, 1)
  await capture('picture-focus')
  await page.keyboard.press('Enter')
  await button('Close picture').click()
  await larger.waitFor({ state: 'detached' })
  assert.ok(await focused(picture))
  assert.equal(await page.evaluate(() => window.pictureLoads), loads, 'uses the loaded picture')
  await button('Close member actions').click()

  await openCard('Owen')
  await button('View Owen’s picture').click()
  const older = page.getByRole('dialog', { name: 'Owen’s picture' })
  await older.waitFor()
  await page.waitForFunction(() => document.querySelector('.member-picture img').style.maxWidth)
  assert.equal((await older.locator('img').boundingBox()).width, 256)
  await capture('picture-older')
  await button('Close picture').click()
  await button('Close member actions').click()

  await openCard('Jules')
  assert.equal(await button('View Jules’s picture').count(), 0)
  assert.equal(await card.locator('.participant-avatar').textContent(), 'J')
  await capture('picture-initials')
}
