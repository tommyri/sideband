import { create } from 'zustand'
import { invokeBridge, isTauri } from '../../lib/tauri'

export const themes = ['dark', 'light', 'system'] as const
export const sizes = [90, 100, 110, 125] as const
export const clocks = ['12-hour', '24-hour', 'system'] as const
export const spacings = ['comfortable', 'compact'] as const
export type ClockFormat = (typeof clocks)[number]
export interface DisplayPreferences {
  theme: (typeof themes)[number]
  size: (typeof sizes)[number]
  clock: ClockFormat
  spacing: (typeof spacings)[number]
  autoMedia: boolean
  autoplayGifs: boolean
  linkPreviews: boolean
}

const storageKey = 'sideband.display.v1'

export function readDisplay(): DisplayPreferences {
  let saved: Partial<DisplayPreferences> = {}
  try {
    saved = JSON.parse(localStorage.getItem(storageKey) ?? '{}') ?? {}
  } catch {
    // Storage may be unavailable. In-memory display choices still work.
  }
  return {
    theme: themes.find((value) => value === saved.theme) ?? 'dark',
    size: sizes.find((value) => value === saved.size) ?? 100,
    clock: clocks.find((value) => value === saved.clock) ?? '24-hour',
    spacing: spacings.find((value) => value === saved.spacing) ?? 'comfortable',
    autoMedia: saved.autoMedia !== false,
    autoplayGifs: saved.autoplayGifs !== false,
    linkPreviews: saved.linkPreviews !== false,
  }
}

export const useDisplay = create<DisplayPreferences>(readDisplay)

// Install once, before mounting React. The native window starts hidden so the
// first visible frame, including the title bar, uses the saved appearance.
export function installDisplay() {
  const system = window.matchMedia('(prefers-color-scheme: dark)')
  const root = document.documentElement
  function applyTheme() {
    const { theme } = useDisplay.getState()
    const resolved = theme === 'system' ? (system.matches ? 'dark' : 'light') : theme
    root.dataset.theme = resolved
    document
      .querySelector('meta[name="theme-color"]')
      ?.setAttribute('content', resolved === 'light' ? '#ebece9' : '#0d1116')
  }

  function apply(next: DisplayPreferences, previous?: DisplayPreferences) {
    if (next.theme !== previous?.theme) {
      if (previous?.theme === 'system') system.removeEventListener('change', applyTheme)
      if (next.theme === 'system') system.addEventListener('change', applyTheme)
      applyTheme()
    }
    root.dataset.spacing = next.spacing
    if (isTauri() && (next.size !== previous?.size || next.theme !== previous?.theme)) {
      void invokeBridge('apply_display', {
        theme: next.theme === 'system' ? null : next.theme,
        size: next.size,
        reveal: !previous,
      }).catch((error) => console.error('Could not apply window appearance', error))
    }
  }

  apply(useDisplay.getState())
  // Keep open secondary windows in sync without writing their changes back.
  function sync(event: StorageEvent) {
    if (event.key === storageKey || event.key === null) useDisplay.setState(readDisplay())
  }
  window.addEventListener('storage', sync)
  const unsubscribe = useDisplay.subscribe((next, previous) => {
    apply(next, previous)
    try {
      const value = JSON.stringify(next)
      if (localStorage.getItem(storageKey) !== value) localStorage.setItem(storageKey, value)
    } catch {
      // A full or read-only store should not block an accessibility change.
    }
  })
  return () => {
    unsubscribe()
    window.removeEventListener('storage', sync)
    system.removeEventListener('change', applyTheme)
  }
}
