export type Fit = 'light' | 'dark' | 'small'

/** The plate that makes a see-through picture readable, from its RGBA pixels. */
export function plate(pixels: ArrayLike<number>): 'light' | 'dark' | undefined {
  let clear = 0
  let opacity = 0
  let brightness = 0
  for (let i = 0; i < pixels.length; i += 4) {
    const [r = 0, g = 0, b = 0, a = 0] = [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
    if (a < 128) clear++
    opacity += a
    brightness += a * (0.2126 * r + 0.7152 * g + 0.0722 * b)
  }
  // Rounded corners don't make a photo a logo.
  if (clear * 200 < pixels.length || !opacity) return
  return brightness / opacity < 128 ? 'light' : 'dark'
}

/** How a loaded thumbnail is shown, when it shouldn't fill its place on the card. */
export function fit(image: HTMLImageElement, transparent: boolean): Fit | undefined {
  if (transparent) {
    const canvas = document.createElement('canvas')
    canvas.width = canvas.height = 64
    const context = canvas.getContext('2d')
    context?.drawImage(image, 0, 0, 64, 64)
    const found = context && plate(context.getImageData(0, 0, 64, 64).data)
    if (found) return found
  }
  // Filling the card would make it more than twice its size.
  if (image.naturalWidth * 2 < image.clientWidth) return 'small'
}
