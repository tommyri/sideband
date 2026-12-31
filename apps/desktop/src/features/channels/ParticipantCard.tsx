import { useEffectEvent, useLayoutEffect, useRef, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import type { MemberView } from '../../lib/generated/MemberView'
import { ActivityDetails } from '../activity/ActivityDetails'
import { ParticipantAvatar } from './ParticipantAvatar'

const gap = 10
const edge = 12
const width = 274

function position(card: HTMLElement, anchor: HTMLElement) {
  const row = anchor.getBoundingClientRect()
  const panel = anchor.closest('.live-channels')?.getBoundingClientRect() ?? row
  const scroll = anchor.closest('.live-channel-scroll')?.getBoundingClientRect()
  const bottom = Math.min(innerHeight - edge, scroll?.bottom ?? innerHeight)
  card.hidden = !!scroll && (row.bottom <= scroll.top || row.top >= scroll.bottom)
  if (card.hidden) return

  const right = innerWidth - panel.right - gap - edge
  const left = panel.left - gap - edge
  const flip = right < width && left > right
  const size = Math.min(width, Math.max(left, right))
  card.style.width = size + 'px'
  const height = card.offsetHeight
  let x = flip ? panel.left - gap - size : panel.right + gap
  const center = row.top + row.height / 2
  // Sit higher in the desktop conversation. The compact drawer has a
  // dimmed backdrop, so center its card alongside the participant.
  const raise = innerWidth > 900 && center >= gap + height && center + height / 2 <= bottom
  let y = Math.max(gap, Math.min(center - (raise ? height : height / 2), bottom - height))

  // Native video sits above the webview. Prefer a free strip beside the
  // participant, then place the card within Channels, clear of its trigger.
  const pictures = Array.from(document.querySelectorAll('[data-picture]'), (node) =>
    node.getBoundingClientRect(),
  ).filter((box) => box.right > x && box.left < x + size)
  const fits = (top: number) =>
    top >= gap &&
    top + height <= bottom &&
    pictures.every((box) => top + height + gap <= box.top || top >= box.bottom + gap)
  if (pictures.length && !fits(y)) {
    const available = pictures
      .flatMap((box) => [box.top - gap - height, box.bottom + gap])
      .filter(fits)
      .sort((a, b) => Math.abs(a - y) - Math.abs(b - y))
    if (available.length) y = available[0]!
    else {
      x = Math.max(edge, panel.right - gap - size)
      const above = row.top - gap - height
      y = above >= gap ? above : Math.max(gap, Math.min(row.bottom + gap, bottom - height))
    }
  }
  card.style.left = x + 'px'
  card.style.top = y + 'px'
}

export function ParticipantCard({
  server,
  id,
  member,
  anchor,
  dismiss,
  presence,
}: {
  server: string
  id: string
  member: MemberView
  anchor: HTMLButtonElement
  dismiss: () => void
  presence: ReactNode
}) {
  const ref = useRef<HTMLDivElement>(null)
  const hide = useEffectEvent(dismiss)
  useLayoutEffect(() => {
    const card = ref.current!
    const place = () => position(card, anchor)
    place()
    const resize = new ResizeObserver(place)
    resize.observe(card)
    resize.observe(anchor)
    const list = anchor.closest('.live-channel-scroll')
    if (list) resize.observe(list)
    const escape = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault()
        event.stopPropagation()
        hide()
      }
    }
    // Pointer and keyboard can be on different people. Show the latest only.
    const outside = (event: Event) => {
      if (event.target instanceof Node && !anchor.contains(event.target)) hide()
    }
    document.addEventListener('keydown', escape, true)
    document.addEventListener('mouseover', outside, true)
    document.addEventListener('focusin', outside, true)
    window.addEventListener('blur', hide)
    window.addEventListener('resize', place)
    document.addEventListener('scroll', place, true)
    return () => {
      resize.disconnect()
      document.removeEventListener('keydown', escape, true)
      document.removeEventListener('mouseover', outside, true)
      document.removeEventListener('focusin', outside, true)
      window.removeEventListener('blur', hide)
      window.removeEventListener('resize', place)
      document.removeEventListener('scroll', place, true)
    }
  }, [anchor])
  const name = member.displayName || member.username
  return createPortal(
    <div className="member-hover-card" role="tooltip" id={id} ref={ref}>
      <div className="member-card-avatar">
        <ParticipantAvatar
          server={server}
          avatar={member.avatarId ?? null}
          name={name}
          user={member.id}
        />
        {presence}
      </div>
      <div>
        <strong>{name}</strong>
        <div>@{member.username}</div>
      </div>
      <div className="member-card-details">
        {member.roleName} · {member.presence.charAt(0).toUpperCase() + member.presence.slice(1)}
        <ActivityDetails server={server} member={member} />
      </div>
    </div>,
    document.body,
  )
}
