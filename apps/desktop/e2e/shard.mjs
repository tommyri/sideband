// CI runs this suite on several machines at once. TEST_SHARD=2/4 registers
// every fourth top-level test, starting with the second. Without it, all run.
// A suite made with describe() counts as one test and stays together.
import * as node from 'node:test'

export function shard(value) {
  if (!value) return () => true
  const [, index, total] = /^([1-9]\d*)\/([1-9]\d*)$/.exec(value)?.map(Number) ?? []
  if (!(index <= total)) throw new Error(`TEST_SHARD must look like 2/4, not ${value}`)
  let seen = 0
  return () => seen++ % total === index - 1
}

const mine = shard(process.env.TEST_SHARD)
export const test = (...args) => (mine() ? node.test(...args) : undefined)
export const describe = (...args) => (mine() ? node.describe(...args) : undefined)
