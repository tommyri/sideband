import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { MemberView } from '../../lib/generated/MemberView'
import { MemberRow } from './MemberRow'

const member: MemberView = {
  id: 'alex',
  username: 'alex',
  displayName: 'Alexandra Lindström',
  otherRoles: [],
  roleName: 'Admin',
  roleColor: null,
  rolePosition: 0,
  presence: 'do not disturb',
  activity: 'Playing Minecraft',
  canKick: false,
  canBan: false,
  canTimeout: false,
  canMute: false,
  canMove: true,
  volume: 100,
  localMuted: false,
  bot: false,
  deleted: false,
}

beforeEach(() => {
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe() {}
      disconnect() {}
    },
  )
})

afterEach(() => {
  cleanup()
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

it('keeps focus on the participant and dismisses the card before Channels', () => {
  const onMenu = vi.fn()
  const onKeyDown = vi.fn()
  render(
    <aside onKeyDown={onKeyDown}>
      <MemberRow member={member} server="test" onMenu={onMenu} />
      <MemberRow
        member={{ ...member, id: 'b', displayName: 'Bea', username: 'bea' }}
        server="test"
        onMenu={onMenu}
      />
    </aside>,
  )
  const alex = screen.getByRole('button', { name: /Alexandra/ })
  const bea = screen.getByRole('button', { name: /Bea/ })
  act(() => alex.focus())
  const card = screen.getByRole('tooltip')
  expect(card).toHaveTextContent('Alexandra Lindström')
  expect(card).toHaveTextContent('@alex')
  expect(card).toHaveTextContent('Admin · Do not disturb')
  expect(card).toHaveTextContent('Playing Minecraft')
  expect(alex).toHaveAttribute('aria-describedby', card.id)
  expect(alex).toHaveFocus()
  fireEvent.keyDown(alex, { key: 'Escape' })
  expect(screen.queryByRole('tooltip')).toBeNull()
  expect(onKeyDown).not.toHaveBeenCalled()
  expect(alex).toHaveFocus()
  fireEvent.keyDown(alex, { key: 'Escape' })
  expect(onKeyDown).toHaveBeenCalledOnce()
  fireEvent.mouseEnter(bea)
  expect(screen.getByRole('tooltip')).toHaveTextContent('@bea')
  expect(alex).toHaveFocus()
  fireEvent.mouseLeave(bea)
  expect(screen.queryByRole('tooltip')).toBeNull()
  fireEvent.mouseEnter(alex)
  fireEvent.contextMenu(alex)
  expect(onMenu).toHaveBeenCalledWith(member.id)
  expect(screen.queryByRole('tooltip')).toBeNull()
})

it('fits a scaled window, stays above the dock and avoids native video', () => {
  vi.stubGlobal('innerWidth', 608)
  vi.stubGlobal('innerHeight', 480)
  const { container } = render(
    <aside className="live-channels">
      <div className="live-channel-scroll">
        <MemberRow member={member} server="test" onMenu={vi.fn()} />
      </div>
    </aside>,
  )
  const panel = screen.getByRole('complementary')
  const list = panel.firstElementChild!
  const button = screen.getByRole('button')
  const sidebar = vi
    .spyOn(panel, 'getBoundingClientRect')
    .mockReturnValue(new DOMRect(66, 0, 264, 480))
  vi.spyOn(list, 'getBoundingClientRect').mockReturnValue(new DOMRect(66, 60, 264, 243))
  const row = vi
    .spyOn(button, 'getBoundingClientRect')
    .mockReturnValue(new DOMRect(88, 260, 234, 34))
  vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockReturnValue(120)
  fireEvent.mouseEnter(button)
  const card = screen.getByRole('tooltip')
  expect(container.contains(card)).toBe(false)
  expect(card.style.left).toBe('340px')
  expect(card.style.width).toBe('256px')
  expect(card.style.top).toBe('183px')

  const picture = document.createElement('div')
  picture.dataset.picture = 'stream'
  container.append(picture)
  const video = vi
    .spyOn(picture, 'getBoundingClientRect')
    .mockReturnValue(new DOMRect(330, 175, 278, 300))
  fireEvent.resize(window)
  expect(card.style.top).toBe('45px')
  video.mockReturnValue(new DOMRect(330, 0, 278, 480))
  fireEvent.resize(window)
  expect(card.style.left).toBe('64px')
  expect(card.style.top).toBe('130px')
  picture.remove()
  sidebar.mockReturnValue(new DOMRect(344, 0, 264, 480))
  fireEvent.resize(window)
  expect(card.style.left).toBe('60px')
  row.mockReturnValue(new DOMRect(88, 8, 234, 34))
  fireEvent.scroll(list)
  expect(card).not.toBeVisible()
})
