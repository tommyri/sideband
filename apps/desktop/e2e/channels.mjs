/** Opens Channels where it lies behind its button. Elsewhere it is already beside the conversation. */
export async function openChannels(page) {
  const toggle = page.getByRole('button', { name: 'Channels', exact: true })
  await toggle
    .or(page.getByRole('complementary', { name: 'Channel tree' }))
    .first()
    .waitFor()
  if (!(await toggle.isVisible())) return
  await toggle.press('Enter')
  // Focus moves into the list once it is open.
  await page.waitForFunction(() => document.activeElement?.closest('.live-channels'))
}

/** Gives a small window's conversation the width that Channels takes beside it. */
export async function foldChannels(page) {
  const fold = page.getByRole('button', { name: 'Collapse Channels', exact: true })
  if (page.viewportSize().width <= 900 && (await fold.isVisible())) {
    await fold.press('Enter')
    await page.waitForFunction(() => document.activeElement?.matches('.room-channels-toggle'))
  }
}
