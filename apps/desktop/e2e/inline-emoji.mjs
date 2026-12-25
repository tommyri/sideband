import assert from 'node:assert/strict'
import { connectRoom } from './connected-room.mjs'

// The tests exercise browser editing. Clipboard events carry an isolated
// DataTransfer so they leave the person running the suite's clipboard alone.
export async function checkInlineEmoji(page, url, openGeneral, withCustomEmoji) {
  await page.addInitScript(connectRoom, { roomName: 'Green Room', startInVoice: false })
  await page.addInitScript(withCustomEmoji)
  await page.addInitScript(() => {
    const base = window.__TAURI_INTERNALS__.invoke
    window.__TAURI_INTERNALS__.invoke = async (command, args, options) => {
      if (command === 'chat_action' && args.action.kind === 'edit') {
        window.savedEdit = args.action
        if (window.slowSave) await new Promise((resolve) => (window.finishSave = resolve))
        window.storedEdit = args.action
        return
      }
      const value = await base(command, args, options)
      if (command === 'chat_snapshot') {
        value.messages[0].authorId = 'jules'
        if (window.storedEdit) {
          const { content, selections } = window.storedEdit
          Object.assign(value.messages[0], { content, emojiRefs: selections, editedAt: 7 })
        }
      }
      return value
    }
  })
  await page.goto(url)
  await openGeneral(page)
  const editor = page.getByRole('textbox', { name: 'Message', exact: true })
  await page.locator('.chat-draft[contenteditable="plaintext-only"]').waitFor()
  const images = editor.locator('img')
  const keyboard = page.keyboard
  const source = () =>
    editor.evaluate((field) => Array.from(field.childNodes, (n) => n.alt ?? n.textContent).join(''))
  const paste = async (text) =>
    editor.evaluate((field, text) => {
      const clipboardData = new DataTransfer()
      clipboardData.setData('text/plain', text)
      clipboardData.setData('text/html', '<img src="https://example.invalid/never-load">')
      field.dispatchEvent(
        new ClipboardEvent('paste', { bubbles: true, cancelable: true, clipboardData }),
      )
    }, text)
  const copy = (type) =>
    editor.evaluate((field, type) => {
      const clipboardData = new DataTransfer()
      field.dispatchEvent(
        new ClipboardEvent(type, { bubbles: true, cancelable: true, clipboardData }),
      )
      return clipboardData.getData('text/plain')
    }, type)
  const selectAll = () => keyboard.press('ControlOrMeta+a')
  const clear = async () => {
    await selectAll()
    await keyboard.press('Backspace')
  }
  const undo = () => keyboard.press('ControlOrMeta+z')
  await editor.focus()
  await keyboard.type('Final mix :TapeLoop:')
  assert.equal(await images.count(), 1)
  assert.equal(await images.first().getAttribute('alt'), ':TapeLoop:')
  assert.equal(await images.first().evaluate((img) => img.getBoundingClientRect().height), 22)
  assert.match(await editor.ariaSnapshot(), /:TapeLoop:/)
  assert.equal(await editor.getAttribute('spellcheck'), 'true')
  if (process.env.EMOJI_SHOT)
    await page.screenshot({
      path: `${process.env.EMOJI_SHOT}/draft-${page.viewportSize().width}.png`,
    })

  await keyboard.press('ArrowLeft')
  await keyboard.type('my ')
  assert.equal(await source(), 'Final mix my :TapeLoop:')
  await keyboard.press('ArrowRight')
  await keyboard.press('Backspace')
  assert.equal(await source(), 'Final mix my ')
  await undo()
  assert.equal(await source(), 'Final mix my :TapeLoop:')
  await keyboard.press('ControlOrMeta+Shift+z')
  assert.equal(await source(), 'Final mix my ')
  await undo()
  await keyboard.press('Shift+ArrowLeft')
  assert.equal(await copy('copy'), ':TapeLoop:')
  assert.equal(await copy('cut'), ':TapeLoop:')
  assert.equal(await source(), 'Final mix my ')
  await undo()
  assert.equal(await copy('copy'), ':TapeLoop:')
  await keyboard.press('ControlOrMeta+e')
  assert.equal(await source(), 'Final mix my `:TapeLoop:`')
  assert.equal(await images.count(), 0)
  assert.equal(await copy('copy'), ':TapeLoop:')
  await undo()
  assert.equal(await images.count(), 1)
  assert.equal(await copy('copy'), ':TapeLoop:')
  await keyboard.press('ArrowLeft')
  await keyboard.press('Delete')
  assert.equal(await source(), 'Final mix my ')

  await clear()
  await keyboard.type(':tape')
  await page.getByRole('option', { name: /:tapeloop:/ }).waitFor()
  await keyboard.press('Tab')
  assert.equal(await source(), ':tapeloop: ')
  assert.equal(await images.count(), 1)
  await keyboard.type('mix')
  await keyboard.press('Shift+Enter')
  await keyboard.type('line two')
  assert.equal(await source(), ':tapeloop: mix\nline two')
  await selectAll()
  assert.equal(await copy('copy'), ':tapeloop: mix\nline two')

  const text = '🎧 :TapeLoop: :lgtm: :unknown: :tada:\n`:lgtm:`\n\n~~~\n:tapeloop:\n~~~'
  await paste(text)
  assert.equal(await source(), text)
  assert.equal(await images.count(), 2)
  assert.ok(await images.evaluateAll((imgs) => imgs.every((i) => i.src.startsWith('data:image/'))))
  await selectAll()
  assert.equal(await copy('cut'), text)
  assert.equal(await source(), '')
  await paste(text)
  await keyboard.press('Enter')
  await page.waitForFunction(() => window.compactCall.messagesSent.length === 1)
  const sent = await page.evaluate(() => window.compactCall.messagesSent[0])
  assert.equal(sent.content, text)
  assert.equal(sent.emojiSelections[0].start, 3)
  assert.equal(sent.emojiSelections[0].emojiId, 'e-tapeloop')
  await keyboard.press('ArrowUp')
  await page.getByText('Editing message').waitFor()
  assert.equal(await images.count(), 1)

  await page.evaluate(() => (window.slowSave = true))
  await keyboard.type('!')
  await keyboard.press('Enter')
  await page.waitForFunction(() => window.finishSave)
  assert.equal(
    await page.evaluate(() => window.savedEdit.content),
    'line one\nline two :tapeloop: end!',
  )
  // Text typed during a slow save keeps the edit open, with the caret in place.
  await keyboard.type(' or t')
  await keyboard.press('ArrowLeft')
  await page.evaluate(() => {
    window.slowSave = false
    window.finishSave()
  })
  await page.getByRole('button', { name: 'Save edit' }).waitFor()
  await keyboard.type('no')
  assert.equal(await source(), 'line one\nline two :tapeloop: end! or not')
  await keyboard.press('Enter')
  await page.getByText('Editing message').waitFor({ state: 'detached' })
  const next = await page.evaluate(() => window.savedEdit)
  assert.equal(next.content, 'line one\nline two :tapeloop: end! or not')
  assert.equal(next.revision, 7)

  await editor.focus()
  await keyboard.type('Soundcheck at 8')
  await keyboard.press('ArrowLeft')
  await keyboard.press('ArrowLeft')
  await keyboard.press('ArrowLeft')
  await keyboard.press('ArrowLeft')
  await keyboard.press('ArrowLeft')
  await page.getByRole('button', { name: 'Emoji', exact: true }).click()
  await page
    .getByRole('gridcell', { name: /^:tapeloop:/ })
    .first()
    .click()
  assert.equal(await source(), 'Soundcheck :tapeloop: at 8')
  assert.equal(await images.count(), 1)
  await keyboard.press('Backspace')
  assert.equal(await source(), 'Soundcheck  at 8')
  await undo()
  assert.equal(await source(), 'Soundcheck :tapeloop: at 8')

  const button = (name) => page.getByRole('button', { name, exact: true })
  if (page.viewportSize().width <= 900) await button('Channels').press('Enter')
  await button('Welcome').press('Enter')
  await openGeneral(page)
  await images.first().waitFor()
  assert.equal(await source(), 'Soundcheck :tapeloop: at 8')
  await page.evaluate(() =>
    window.emitEmojiChange({ kind: 'deleted', emoji: { id: 'e-tapeloop' } }),
  )
  await images.first().waitFor({ state: 'detached' })
  assert.equal(await source(), 'Soundcheck :tapeloop: at 8')
}
