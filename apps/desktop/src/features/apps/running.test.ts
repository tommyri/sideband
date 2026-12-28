import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { pictures } from './running'

beforeEach(() => void vi.useFakeTimers())
afterEach(() => void vi.useRealTimers())

/** `takes` is how long drawing one picture takes. */
function feed(takes = 0, answer: (data: unknown) => Promise<never[]> = async () => []) {
  const asked: unknown[] = []
  const fail = vi.fn()
  const all = pictures(
    (data) => {
      asked.push(data)
      return answer(data)
    },
    () => void vi.advanceTimersByTime(takes),
    fail,
  )
  return { ...all, asked, fail }
}

test('asks at most ten times a second, and always for the newest data', async () => {
  const app = feed()
  for (let i = 0; i < 100; i++) {
    app.want(i)
    await vi.advanceTimersByTimeAsync(10)
  }
  expect(app.asked.length).toBeGreaterThanOrEqual(9)
  expect(app.asked.length).toBeLessThanOrEqual(11)
  await vi.advanceTimersByTimeAsync(200)
  expect(app.asked.at(-1)).toBe(99)
})

test('pictures that take long to draw come less often', async () => {
  // The wait after each one. The first opens the app, and doesn't count.
  for (const [takes, wait] of [
    [50, 450],
    [200, 1000],
  ] as const) {
    const app = feed(takes)
    app.want(1)
    app.want(2)
    await vi.advanceTimersByTimeAsync(100)
    expect(app.asked).toEqual([1, 2])
    app.want(3)
    await vi.advanceTimersByTimeAsync(wait - 110)
    expect(app.asked).toEqual([1, 2])
    await vi.advanceTimersByTimeAsync(120)
    expect(app.asked).toEqual([1, 2, 3])
    app.end()
  }
})

test('pictures that are very heavy never take more than a tenth of the time', async () => {
  const app = feed(2000)
  app.want(1)
  app.want(2)
  // Also not right after opening.
  await vi.advanceTimersByTimeAsync(17_900)
  expect(app.asked).toEqual([1])
  await vi.advanceTimersByTimeAsync(200)
  expect(app.asked).toEqual([1, 2])
})

test('waits while nobody sees it, but gives the place its size first', async () => {
  const app = feed()
  app.see(false)
  app.want(1)
  await vi.advanceTimersByTimeAsync(200)
  app.want(2)
  app.want(3)
  await vi.advanceTimersByTimeAsync(1000)
  expect(app.asked).toEqual([1])
  app.see(true)
  await vi.advanceTimersByTimeAsync(0)
  expect(app.asked).toEqual([1, 3])
})

test('asks one question at a time, and nothing after the end', async () => {
  const answers: ((parts: never[]) => void)[] = []
  const app = feed(0, () => new Promise((done) => answers.push(done)))
  app.want(1)
  app.want(2)
  await vi.advanceTimersByTimeAsync(1000)
  expect(app.asked).toEqual([1])
  answers[0]!([])
  await vi.advanceTimersByTimeAsync(0)
  expect(app.asked).toEqual([1, 2])
  app.end()
  answers[1]!([])
  app.want(3)
  await vi.advanceTimersByTimeAsync(1000)
  expect(app.asked).toEqual([1, 2])
  expect(app.fail).not.toHaveBeenCalled()
})

test('says when the app failed', async () => {
  const app = feed(0, () => Promise.reject(new Error('No')))
  app.want(1)
  await vi.advanceTimersByTimeAsync(0)
  expect(app.fail).toHaveBeenCalledWith(new Error('No'))
})
