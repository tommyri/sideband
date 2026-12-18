const key = (name: string) => 'sideband.width.' + name

export function readPanelWidth(name: string, fallback: number, min: number, max: number) {
  try {
    const width = Number(localStorage.getItem(key(name)))
    if (Number.isInteger(width) && width >= min && width <= max) return width
  } catch {
    // A read-only store should not prevent opening the workspace.
  }
  return fallback
}

export function savePanelWidth(name: string, width: number) {
  try {
    localStorage.setItem(key(name), String(width))
  } catch {
    // Retain the session choice even when local storage is unavailable.
  }
}
