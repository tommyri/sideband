import {
  Fragment,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
  type Ref,
  type ComponentProps,
} from 'react'
import { createPortal } from 'react-dom'

interface MenuAction {
  label: string
  icon?: ReactNode
  onSelect: () => void
  hidden?: boolean
  disabled?: boolean
  divider?: boolean
  /** Consecutive actions with the same group share a labelled section. */
  group?: string
}

function sections(actions: MenuAction[]) {
  const list: { group?: string; actions: MenuAction[] }[] = []
  for (const action of actions.filter((item) => !item.hidden)) {
    const last = list.at(-1)
    if (last && last.group === action.group) last.actions.push(action)
    else list.push({ group: action.group, actions: [action] })
  }
  return list
}

function enabledItems(menu: HTMLElement) {
  return Array.from(menu.querySelectorAll<HTMLButtonElement>('button:enabled'))
}

export function ActionMenu({
  label,
  triggerId,
  triggerProps,
  labelFromContents,
  menuClassName,
  onContextAction,
  className,
  children,
  actions,
  disabled,
  ref,
  title = label,
  onActivate,
  returnFocus = (button) => button.focus({ preventScroll: true }),
}: {
  label: string
  triggerId?: string
  triggerProps?: Pick<
    ComponentProps<'button'>,
    'aria-current' | 'aria-describedby' | 'onDoubleClick'
  >
  /** Preserve the accessible name of a rich trigger such as a member row. */
  labelFromContents?: boolean
  menuClassName?: string
  onContextAction?: () => void
  /** Tooltip for the trigger. Defaults to the label. */
  title?: string
  /**
   * Makes this a context menu: a click runs this action instead, and the menu
   * opens on right-click, Shift+F10 or the Menu key.
   */
  onActivate?: () => void
  className: string
  children: ReactNode
  actions: MenuAction[]
  disabled?: boolean
  ref?: Ref<HTMLButtonElement>
  returnFocus?: (button: HTMLButtonElement) => void
}) {
  const id = useId()
  const contextMenu = !!onActivate
  const [anchor, setAnchor] = useState<HTMLButtonElement | null>(null)
  const openAtEnd = useRef(false)
  const panel = useRef<HTMLDivElement>(null)

  useLayoutEffect(() => {
    const menu = panel.current
    if (!anchor || !menu) return
    const place = () => {
      const rect = anchor.getBoundingClientRect()
      const { offsetWidth: width, offsetHeight: height } = menu
      // A context menu opens beside its trigger; a menu button opens below it.
      const below = rect.bottom + 4
      const bounds = contextMenu && anchor.closest('[data-menu-boundary]')?.getBoundingClientRect()
      const top = bounds
        ? Math.min(rect.top - height / 2 + rect.height / 2, bounds.bottom - height - 8)
        : contextMenu
          ? rect.top
          : below + height <= window.innerHeight - 8
            ? below
            : rect.top - 4 - height
      const left = bounds ? rect.right - 22 : contextMenu ? rect.right + 6 : rect.left
      menu.style.top = `${Math.max(8, Math.min(top, window.innerHeight - height - 8))}px`
      menu.style.left = `${Math.max(8, Math.min(left, window.innerWidth - width - 8))}px`
    }
    place()
    enabledItems(menu)
      .at(openAtEnd.current ? -1 : 0)
      ?.focus({ preventScroll: true })
    const outside = (event: Event) => {
      if (
        event.target instanceof Node &&
        !anchor.contains(event.target) &&
        !menu.contains(event.target)
      )
        setAnchor(null)
    }
    window.addEventListener('resize', place)
    document.addEventListener('scroll', place, true)
    document.addEventListener('pointerdown', outside, true)
    document.addEventListener('focusin', outside)
    return () => {
      window.removeEventListener('resize', place)
      document.removeEventListener('scroll', place, true)
      document.removeEventListener('pointerdown', outside, true)
      document.removeEventListener('focusin', outside)
    }
  }, [anchor, contextMenu])

  return (
    <>
      <button
        {...triggerProps}
        ref={ref}
        id={triggerId}
        type="button"
        disabled={disabled}
        className={className}
        aria-label={labelFromContents ? undefined : label}
        title={title}
        aria-haspopup="menu"
        aria-expanded={!!anchor}
        aria-controls={anchor ? id : undefined}
        onClick={(event) => {
          openAtEnd.current = false
          if (onActivate) {
            setAnchor(null)
            onActivate()
            return
          }
          if (anchor) returnFocus(anchor)
          setAnchor(anchor ? null : event.currentTarget)
        }}
        onContextMenu={
          (onActivate || onContextAction) &&
          ((event) => {
            event.preventDefault()
            openAtEnd.current = false
            event.currentTarget.focus({ preventScroll: true })
            if (onContextAction) {
              setAnchor(null)
              onContextAction()
              return
            }
            setAnchor(event.currentTarget)
          })
        }
        onKeyDown={(event) => {
          if (
            onActivate &&
            (event.key === 'ContextMenu' || (event.shiftKey && event.key === 'F10'))
          ) {
            event.preventDefault()
            event.stopPropagation()
            openAtEnd.current = false
            setAnchor(event.currentTarget)
            return
          }
          if (event.key === 'Enter' || event.key === ' ') {
            // Let the button activate without also triggering a voice shortcut.
            event.stopPropagation()
            return
          }
          if (event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return
          if (onActivate || (event.key !== 'ArrowDown' && event.key !== 'ArrowUp')) return
          event.preventDefault()
          event.stopPropagation()
          openAtEnd.current = event.key === 'ArrowUp'
          setAnchor(event.currentTarget)
        }}
      >
        {children}
      </button>
      {anchor &&
        createPortal(
          <div
            className={menuClassName ? 'action-menu ' + menuClassName : 'action-menu'}
            role="menu"
            aria-label={label}
            ref={panel}
            id={id}
            onKeyDown={(event) => {
              event.stopPropagation()
              if (event.key === 'Tab') {
                // Resume the normal tab order at the trigger, outside the portal.
                anchor.focus({ preventScroll: true })
                setAnchor(null)
                return
              }
              if (event.key === 'Escape') {
                event.preventDefault()
                setAnchor(null)
                returnFocus(anchor)
                return
              }
              const items = enabledItems(event.currentTarget)
              const index = items.indexOf(document.activeElement as HTMLButtonElement)
              let next: number
              switch (event.key) {
                case 'Home':
                  next = 0
                  break
                case 'End':
                  next = items.length - 1
                  break
                case 'ArrowDown':
                  next = (index + 1) % items.length
                  break
                case 'ArrowUp':
                  next = (index + items.length - 1) % items.length
                  break
                default:
                  return
              }
              event.preventDefault()
              items[next]?.focus()
            }}
          >
            {sections(actions).map((section, index) => {
              const items = section.actions.map((action) => (
                <button
                  type="button"
                  role="menuitem"
                  tabIndex={-1}
                  key={action.label}
                  disabled={action.disabled}
                  className={action.divider ? 'menu-divider' : undefined}
                  onClick={() => {
                    setAnchor(null)
                    returnFocus(anchor)
                    action.onSelect()
                  }}
                >
                  {action.icon}
                  {action.label}
                </button>
              ))
              if (!section.group) return <Fragment key={`actions-${index}`}>{items}</Fragment>
              return (
                <div
                  role="group"
                  aria-label={section.group}
                  key={section.group}
                  className={index > 0 ? 'menu-group menu-divider' : 'menu-group'}
                >
                  <div className="menu-heading" aria-hidden="true">
                    {section.group}
                  </div>
                  {items}
                </div>
              )
            })}
          </div>,
          anchor.closest('dialog[open], .app-shell') ?? document.body,
        )}
    </>
  )
}
