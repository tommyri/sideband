import type { Line } from './words'
let worker: Worker | undefined, count = 0
const waiting = new Map<number, { ok: (l: Line[]) => void; no: (e: Error) => void }>()

/** The words in a picture. The picture never leaves this window. */
export async function readPicture(file: Blob): Promise<Line[]> {
  if (!worker) {
    worker = new Worker(new URL('./words.worker.ts', import.meta.url), { type: 'module' })
    worker.onmessage = ({ data }) => { const w = waiting.get(data.n); waiting.delete(data.n); if (data.error) w?.no(new Error(data.error)); else w?.ok(data.lines) }
    worker.onerror = (e) => { for (const w of waiting.values()) w.no(new Error(e.message || 'The reader stopped.')); waiting.clear(); worker = undefined }
  }
  const image = await createImageBitmap(file), canvas = document.createElement('canvas')
  canvas.width = image.width; canvas.height = image.height
  const pen = canvas.getContext('2d', { willReadFrequently: true })!
  pen.drawImage(image, 0, 0)
  const { data, width, height } = pen.getImageData(0, 0, image.width, image.height)
  return new Promise((ok, no) => { waiting.set(++count, { ok, no }); worker!.postMessage({ n: count, pixels: { data, width, height } }, [data.buffer]) })
}
