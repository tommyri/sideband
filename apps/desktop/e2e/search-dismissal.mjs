import assert from 'node:assert/strict'

export async function checkSearchDismissal(page, openGeneral) {
  // Ensure the conversation can scroll, and control when a pending search completes.
  await page.evaluate(() => {
    const bridge = window.__TAURI_INTERNALS__
    const invoke = bridge.invoke
    bridge.invoke = async (command, ...args) => {
      if (command === 'search_messages') {
        await new Promise((resolve) => {
          window.finishSearch = resolve
        })
      }
      const value = await invoke(command, ...args)
      if (command === 'chat_snapshot') {
        const [first] = value.messages
        // A short list of tall messages fits the virtualizer's measurement window.
        const history = Array.from({ length: 8 }, (_, i) => ({
          ...first,
          id: 'history-' + i,
          content: 'Soundcheck ' + i + '\n\nWho can bring a microphone?\n\nPlease reply here.',
        }))
        value.messages.unshift(...history)
      }
      return value
    }
  })
  await openGeneral(page)
  const button = (name) => page.getByRole('button', { name, exact: true })
  const search = button('Search messages')
  const close = button('Close search')
  const words = page.getByLabel('Search words')
  const input = page.getByRole('textbox', { name: 'Message', exact: true })
  const history = page.getByLabel('Message history')
  const draft = 'I can bring the recorder.'
  await input.fill(draft)
  await history.getByText('I can bring the spare batteries.').waitFor()
  const top = await history.evaluate((list) => {
    list.scrollTop = (list.scrollHeight - list.clientHeight) / 2
    return list.scrollTop
  })
  assert.ok(top > 0)
  async function assertClosed() {
    await close.waitFor({ state: 'hidden' })
    assert.equal(await search.getAttribute('aria-expanded'), 'false')
    assert.ok(await search.evaluate((el) => el === document.activeElement))
    assert.ok(await page.getByRole('heading', { name: 'general', exact: true }).isVisible())
    assert.equal(await input.inputValue(), draft)
    assert.equal(await history.evaluate((list) => list.scrollTop), top)
  }

  // Exercise both the icon and the padding of the button with real pointer clicks.
  await search.click()
  await close.click()
  await assertClosed()
  await search.click()
  await words.fill('recorder')
  await button('Search filters').click()
  await page.getByRole('combobox', { name: 'Channel' }).selectOption('general')
  await button('Search').click()
  await page.getByText('Searching…', { exact: true }).waitFor()
  await close.click({ position: { x: 3, y: 18 } })
  await assertClosed()
  await page.evaluate(() => {
    window.finishSearch()
    return new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)))
  })
  await assertClosed()

  await search.click()
  await button('Jump to message by Mina').waitFor()
  assert.equal(await words.inputValue(), 'recorder')
  await close.click({ position: { x: 35, y: 18 } })
  await assertClosed()
  await search.press('Enter')
  await page.keyboard.press('Shift+Tab')
  await page.keyboard.press('Shift+Tab')
  assert.ok(await close.evaluate((el) => el === document.activeElement))
  await page.keyboard.press('Enter')
  await assertClosed()
  await search.press('Enter')
  await words.press('Escape')
  await assertClosed()
}
