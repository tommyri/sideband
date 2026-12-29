// Clicking outside a dialog closes it, everywhere in Sideband. It does what
// Escape does, so a dialog that is busy or asks first still is and does.
import { useEffect } from 'react'

/** Fields with something to lose. What is typed to search isn't. */
const TYPED =
  'textarea, input:not([type="search"], [inputmode="search"], [type="checkbox"], [type="radio"], [type="range"], [type="file"])'

export function useOutsideClick() {
  useEffect(() => {
    // What stood in each field before anyone typed.
    const before = new WeakMap<Element, string>()
    let pressed: EventTarget | null = null

    const focus = ({ target }: FocusEvent) => {
      if (target instanceof Element && target.matches(TYPED) && !before.has(target))
        before.set(target, (target as HTMLInputElement).value)
    }
    const typed = (dialog: Element) =>
      [...dialog.querySelectorAll<HTMLInputElement>(TYPED)].some(
        (field) => before.has(field) && before.get(field) !== field.value,
      )
    // The space around a modal dialog belongs to the dialog itself.
    const outside = (event: MouseEvent) => {
      const { target, clientX: x, clientY: y } = event
      if (!(target instanceof HTMLDialogElement) || !target.open) return null
      const { left, right, top, bottom } = target.getBoundingClientRect()
      return x < left || x > right || y < top || y > bottom ? target : null
    }
    const press = (event: PointerEvent) => {
      const dialog = outside(event)
      // The first click only closes a menu. Selecting text can end out here, so
      // it counts where the press began.
      pressed = dialog?.querySelector('[role="menu"]') ? null : dialog
    }
    const click = (event: MouseEvent) => {
      const dialog = outside(event)
      if (!dialog || dialog !== pressed) return
      pressed = null
      // Settings asks about changes itself.
      if (!dialog.hasAttribute('data-asks') && typed(dialog)) return
      if (dialog.dispatchEvent(new Event('cancel', { cancelable: true }))) dialog.close()
    }
    document.addEventListener('focusin', focus, true)
    document.addEventListener('pointerdown', press, true)
    document.addEventListener('click', click, true)
    return () => {
      document.removeEventListener('focusin', focus, true)
      document.removeEventListener('pointerdown', press, true)
      document.removeEventListener('click', click, true)
    }
  }, [])
}
