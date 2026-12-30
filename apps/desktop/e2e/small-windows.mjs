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

/** The key reminder leaves the room's name readable in the narrowest voice bar. */
export async function checkNarrowKeyReminder(page, url, connectRoom) {
  const button = (name) => page.getByRole('button', { name, exact: true })
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    startInVoice: true,
    talkKey: '',
  })
  await page.setViewportSize({ width: 380, height: 600 })
  await page.goto(url)
  await button('Later').click()
  const bar = page.locator('.voice-bar')
  const setup = bar.getByRole('button', { name: 'Set up key', exact: true })
  const [key, name, leave, dock] = await Promise.all(
    [
      setup,
      bar.locator('.call-identity'),
      button('Leave voice'),
      page.locator('.voice-dock').first(),
    ].map((part) => part.boundingBox()),
  )
  assert.ok(key.y + key.height <= name.y, 'Set up key is above the room name')
  assert.ok(name.width >= 90, `the room name has ${name.width} px`)
  assert.ok(leave.x + leave.width <= 380 && leave.y + leave.height <= 600)
  assert.ok(dock.y + dock.height <= key.y, 'the account controls stay above the reminder')
  await button('Open text channel general').click()
  const composer = await page.locator('.chat-composer').boundingBox()
  assert.ok(composer.y + composer.height <= key.y, 'the message box stays above the reminder')
  await setup.click()
  await page.getByRole('dialog', { name: 'Settings', exact: true }).waitFor()
}

/** The header's buttons keep the same gap at every width, also with chat beside the people. */
export async function checkHeaderGaps(page, url, connectRoom) {
  const button = (name) => page.getByRole('button', { name, exact: true })
  await page.addInitScript(connectRoom, { roomName: 'Green Room', startInVoice: true })
  await page.setViewportSize({ width: 1440, height: 700 })
  await page.goto(url)
  await button('Show Green Room').click()
  const check = async (state) => {
    for (const width of [1440, 1200, 1100, 1000, 901, 900, 760, 601]) {
      await page.setViewportSize({ width, height: 700 })
      await page.waitForTimeout(50)
      const gaps = await page.evaluate(() => {
        const buttons = [
          ...document.querySelectorAll('.conversation-toolbar button:not(.jump-composer)'),
        ]
          .filter((button) => button.checkVisibility())
          .map((button) => button.getBoundingClientRect())
          .sort((a, b) => a.left - b.left)
        return buttons.slice(1).map((box, i) => Math.round(box.left - buttons[i].right))
      })
      assert.ok(gaps.length >= 1, `${state} at ${width}: ${gaps}`)
      assert.ok(
        gaps.every((gap) => gap >= 6),
        `${state} at ${width}: gaps of ${gaps}`,
      )
    }
    await page.setViewportSize({ width: 1440, height: 700 })
  }
  await check('room chat')
  await button('People in voice').click()
  await check('people')
  await button('Room chat').click()
  await button('Close room chat').waitFor()
  await check('people and chat')
}
