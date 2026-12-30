import { openChannels } from './channels.mjs'
import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'

export async function checkOwnConversation(page, url, member, openGeneral) {
  const { width } = page.viewportSize()
  const compact = width <= 900
  const capture = async (name) => {
    if (process.env.CHANNEL_SHOTS)
      await page.screenshot({ path: `${process.env.CHANNEL_SHOTS}/${name}-${width}.png` })
  }
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    members: [member('mina', 'Mina'), member('jules', 'Jules'), member('owen', 'Owen')],
    directMessages: [
      {
        id: 'one',
        kind: 4,
        name: '',
        memberIds: ['mina', 'jules'],
        lastActivity: Date.now() - 60000,
        unread: false,
        unreadCount: 0,
        mentions: 0,
      },
    ],
  })
  await page.goto(url)
  await openGeneral(page)
  const button = (name) => page.getByRole('button', { name, exact: true })
  await openChannels(page)
  await button('Direct messages').click()
  // Choose yourself, listed last.
  await button('New direct message').click()
  const people = page.locator('.dm-picker label')
  assert.deepEqual(
    (await people.allTextContents()).map((name) => name.trim()),
    ['Mina @mina', 'Owen @owen', 'Jules (you) @jules'],
  )
  await people.last().click()
  await capture('own-picker')
  await button('Open conversation').click()
  // The empty conversation says who can open it, in the middle of the area.
  const empty = page.locator('.own-dm-empty')
  await empty.getByText('Only you can open this conversation on Night Shift.').waitFor()
  const [box, area] = await Promise.all([
    empty.boundingBox(),
    page.locator('.chat-scroll').boundingBox(),
  ])
  assert.ok(Math.abs(box.y + box.height / 2 - (area.y + area.height / 2)) < 2, 'centered')
  assert.equal(
    await page.locator('.chat-scroll').evaluate((e) => e.scrollHeight > e.clientHeight),
    false,
  )
  await capture('own-empty')
  // Your profile reaches the same conversation.
  await button('Members').click()
  await page.locator('.workspace-panel').getByRole('button', { name: /Jules/ }).click()
  const message = button('Message yourself')
  await message.waitFor()
  await capture('own-profile')
  await message.click()
  await message.waitFor({ state: 'detached' })
  await button('Close members').click()
  await page.getByRole('textbox', { name: 'Message', exact: true }).fill('Bring the spare shoes')
  await page.keyboard.press('Enter')
  await page.getByRole('list', { name: 'Messages' }).getByText('Bring the spare shoes').waitFor()
  assert.equal(await empty.count(), 0)
  assert.equal(await page.getByText('New messages', { exact: true }).count(), 0)
  // Opening your own profile must not leave a second inbox behind.
  assert.equal(await page.locator('.dm-list').count(), 1)
  await capture('own-notes')
  if (compact) await button('Back').click()
  await button('Open direct message Jules (you)').waitFor()
  assert.equal(await page.locator('.dm-item').count(), 2)
}
