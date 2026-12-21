import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'

export async function checkNavigation(page, url, member, openGeneral) {
  const { width } = page.viewportSize()
  const compact = width <= 900
  const capture = async (name) => {
    if (process.env.CHANNEL_SHOTS)
      await page.screenshot({ path: `${process.env.CHANNEL_SHOTS}/${name}-${width}.png` })
  }
  const pair = {
    id: 'one',
    kind: 4,
    name: '',
    memberIds: ['mina', 'jules'],
    lastActivity: Date.now(),
    unread: true,
    unreadCount: 2,
    mentions: 0,
  }
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    permissions: { canManageChannels: true },
    members: [member('mina', 'Mina'), member('jules', 'Jules'), member('owen', 'Owen')],
    occupants: [{ userId: 'mina', channelId: 'voice' }],
    managedRooms: ['maps', 'backstage'],
    extraRooms: [
      { id: 'games', kind: 1, name: 'Game night' },
      { id: 'maps', kind: 2, parentId: 'games', name: 'maps' },
      { id: 'backstage', parentId: 'games', name: 'Backstage' },
      { id: 'shared', kind: 1, name: 'Shared' },
      { id: 'music', kind: 2, parentId: 'shared', name: 'music' },
    ],
    directMessages: [
      pair,
      {
        ...pair,
        id: 'crew',
        kind: 5,
        name: 'Raid crew',
        memberIds: [...pair.memberIds, 'owen'],
        lastActivity: Date.now() - 60000,
        unreadCount: 1,
      },
    ],
  })
  await page.goto(url)
  await openGeneral(page)
  const button = (name) => page.getByRole('button', { name, exact: true })
  const message = page.getByRole('textbox', { name: 'Message', exact: true })
  await message.fill('Save this draft')
  if (compact) await button('Channels').click()
  const inbox = button('Direct messages')
  assert.equal(await inbox.innerText(), 'Direct messages\n3')
  await inbox.click()
  await button('New direct message').waitFor()
  await capture('inbox')
  const search = page.getByRole('searchbox', { name: 'Search conversations' })
  await search.fill('owen')
  assert.equal(await page.locator('.dm-item').count(), 1)
  await search.fill('mina')
  const mina = button('Open direct message Mina, 2 unread messages')
  await mina.press('Enter')
  await message.waitFor()
  await capture('thread')
  if (compact) {
    await button('Back').click()
    await page.waitForFunction(() => document.activeElement?.classList.contains('dm-item'))
    await button('Channels').click()
  }
  assert.equal(await search.inputValue(), 'mina')
  await button('Open text channel general').click()
  await page.getByText('Save this draft').waitFor()
  if (compact) await button('Channels').click()
  const maps = button('Open text channel maps')
  const shared = page.locator('.live-category').filter({ hasText: 'Shared' })
  const games = page.locator('.live-category').filter({ hasText: 'Game night' })
  // Keep the drop point outside the sidebar's edge autoscroll zone.
  await shared.evaluate((row) => row.scrollIntoView({ block: 'center' }))
  await maps.dragTo(shared)
  await page.waitForFunction(() => window.channelMoves?.length === 1)
  await capture('dropped')
  await shared.dragTo(games, { targetPosition: { x: 30, y: 3 } })
  await page.waitForFunction(() => window.channelMoves?.length === 2)
  assert.deepEqual(await page.evaluate(() => window.channelMoves), [
    { kind: 'move', channel: 'maps', parentId: 'shared', position: 0 },
    { kind: 'move', channel: 'shared', parentId: null, position: 2 },
  ])
  assert.deepEqual(await page.evaluate(() => window.memberActions), [])
  assert.equal(await page.evaluate(() => window.compactCall.leaves), 0)
  await capture('category')
}
