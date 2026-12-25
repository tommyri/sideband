/** Rows of windows that fit under the label of the tallest tower. */
const ROWS = 14
const MINUTE = 60_000
const minutes = [15, 30, 60, 120, 180, 240, 360, 720, 1440]
const counts = [1, 2, 4, 10, 20, 40]

/** What one window stands for, so that the tallest tower fits. */
export function windowSize(most: number, columns: number, voice: boolean, rows = ROWS) {
  const windows = rows * columns
  if (voice)
    return minutes.map((unit) => unit * MINUTE).find((unit) => most <= unit * windows) ?? most
  for (let scale = 1; ; scale *= 100)
    for (const unit of counts) if (most <= unit * scale * windows) return unit * scale
}

/** A part of a window lights the whole one. */
export const litWindows = (value: number, unit: number) => Math.ceil(value / unit)
