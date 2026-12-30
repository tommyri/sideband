import assert from 'node:assert/strict'

/** Channels stay open beside the conversation, and fill the narrowest window. */
export async function checkSmallWindows(page, url, connectRoom) {
  const button = (name) => page.getByRole('button', { name, exact: true })
  const list = page.getByRole('complementary', { name: 'Channel tree' })
  const message = page.getByRole('textbox', { name: 'Message', exact: true })
  const composer = page.locator('.chat-composer')
  const fits = async (scene) =>
    assert.ok(
      await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth),
      `${scene} is wider than the window`,
    )
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    startInVoice: true,
    members: [
      {
        id: 'mina',
        username: 'mina',
        displayName: 'Mina',
        roleName: 'Members',
        rolePosition: 0,
        roleColor: null,
        presence: 'online',
        activity: '',
        volume: 100,
        localMuted: false,
      },
    ],
    occupants: [{ userId: 'mina', channelId: 'voice' }],
  })
  await page.setViewportSize({ width: 760, height: 600 })
  await page.goto(url)

  // Beside the conversation, without a button to open it.
  await button('Open text channel general').click()
  await message.fill('Keep this')
  assert.ok(await list.isVisible())
  assert.equal(await button('Channels').count(), 0)
  const [tree, box] = await Promise.all([list.boundingBox(), composer.boundingBox()])
  assert.ok(tree.x + tree.width <= box.x)
  await fits('Channels beside the chat')

  // It can be folded, and comes back.
  await button('Collapse Channels').click()
  await list.waitFor({ state: 'hidden' })
  assert.ok((await composer.boundingBox()).width > box.width + 150)
  await button('Channels').click()
  await list.waitFor()

  // One view fits next to Channels, so people take the place of the chat.
  await button('Show Green Room').click()
  await message.waitFor()
  await button('People in voice').click()
  await page.locator('.person-tile').first().waitFor()
  await message.waitFor({ state: 'detached' })
  await button('People in voice').click()
  await message.waitFor()
  await button('Open text channel general').click()

  // The narrowest window shows the list first.
  await page.setViewportSize({ width: 380, height: 600 })
  await page.waitForFunction(
    () => document.querySelector('.live-channels').getBoundingClientRect().right >= innerWidth - 1,
  )
  await fits('Channels alone')
  await button('Open text channel general').click()
  await message.waitFor()
  assert.equal(await message.inputValue(), 'Keep this')
  await list.waitFor({ state: 'hidden' })
  await fits('a conversation alone')
  await button('Channels').click()
  await list.waitFor()

  // Growing the window puts both back side by side.
  await page.setViewportSize({ width: 760, height: 600 })
  await button('Channels').waitFor({ state: 'hidden' })
  assert.ok((await list.isVisible()) && (await message.isVisible()))
}
