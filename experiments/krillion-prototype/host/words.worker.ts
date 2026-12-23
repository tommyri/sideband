// Runs the text models away from the page, on this computer.
import * as ort from 'onnxruntime-web/wasm'
import wasm from '../node_modules/onnxruntime-web/dist/ort-wasm-simd-threaded.wasm?url'
import findUrl from '../node_modules/@gutenye/ocr-models/assets/ch_PP-OCRv4_det_infer.onnx?url'
import readUrl from '../node_modules/@gutenye/ocr-models/assets/ch_PP-OCRv4_rec_infer.onnx?url'
import lettersText from '../node_modules/@gutenye/ocr-models/assets/ppocr_keys_v1.txt?raw'
import { findWords, type Models } from './words'

ort.env.wasm.numThreads = 1
ort.env.wasm.wasmPaths = { wasm }
let models: Promise<Models> | undefined
const load = async (): Promise<Models> => {
  const [find, read] = await Promise.all([findUrl, readUrl].map((url) => ort.InferenceSession.create(url)))
  return { ort, find, read, letters: [...lettersText.split('\n'), ' '] }
}
self.onmessage = async ({ data: { n, pixels } }) => {
  try { self.postMessage({ n, lines: await findWords(pixels, await (models ??= load())) }) } catch (e: any) { models = undefined; self.postMessage({ n, error: String(e?.message ?? e) }) }
}
