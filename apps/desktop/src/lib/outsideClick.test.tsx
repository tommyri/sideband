import '@testing-library/jest-dom/vitest'
import { cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { useOutsideClick } from './outsideClick'

const cancel = vi.fn((event: React.SyntheticEvent) => event.preventDefault())
function Page({ asks = false, menu = false }) {
  useOutsideClick()
  return (
    <dialog open data-asks={asks || undefined} onCancel={cancel}>
      <textarea aria-label="Note" />
      <input type="search" />
      <input type="range" aria-label="Volume" />
      {menu && <div role="menu" />}
    </dialog>
  )
}
const click = (x: number, y = 50) => {
  const at = { clientX: x, clientY: y }
  fireEvent.pointerDown(screen.getByRole('dialog'), at)
  fireEvent.click(screen.getByRole('dialog'), at)
}
const type = (field: HTMLElement, value: string) => {
  field.focus()
  fireEvent.change(field, { target: { value } })
}

beforeEach(() => {
  vi.spyOn(HTMLDialogElement.prototype, 'getBoundingClientRect').mockReturnValue(
    new DOMRect(100, 0, 200, 100),
  )
})
afterEach(() => {
  cleanup()
  vi.restoreAllMocks()
  cancel.mockClear()
})

it('does what Escape does, only for a click outside', () => {
  render(<Page />)
  click(150)
  expect(cancel).not.toHaveBeenCalled()
  click(20)
  expect(cancel).toHaveBeenCalledTimes(1)
  // The dialog decided to stay.
  expect(screen.getByRole('dialog')).toBeInTheDocument()
  // It began inside, as when selecting text.
  fireEvent.pointerDown(screen.getByRole('textbox'), { clientX: 150, clientY: 50 })
  fireEvent.click(screen.getByRole('dialog'), { clientX: 20, clientY: 50 })
  expect(cancel).toHaveBeenCalledTimes(1)
})

it('keeps what someone typed, until it is as before', () => {
  render(<Page />)
  type(screen.getByRole('searchbox'), 'mina')
  type(screen.getByRole('slider'), '20')
  const note = screen.getByRole('textbox')
  type(note, 'Bring snacks')
  click(20)
  expect(cancel).not.toHaveBeenCalled()
  type(note, '')
  click(20)
  expect(cancel).toHaveBeenCalledTimes(1)
})

it('leaves it to a dialog that asks about changes itself', () => {
  render(<Page asks />)
  type(screen.getByRole('textbox'), 'Bring snacks')
  click(20)
  expect(cancel).toHaveBeenCalledTimes(1)
})

it('only closes an open menu first', () => {
  render(<Page menu />)
  click(20)
  expect(cancel).not.toHaveBeenCalled()
})
