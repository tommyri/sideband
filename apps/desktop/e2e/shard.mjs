// CI runs this suite on several machines at once. TEST_SHARD=2/4 registers
// every fourth top-level test, starting with the second. Without it, all run.
// A suite made with describe() counts as one test and stays together.
import * as node from 'node:test'

export function split(value, runner = node) {
  const [, index, total] = /^([1-9]\d*)\/([1-9]\d*)$/.exec(value || '1/1')?.map(Number) ?? []
  if (!(index <= total)) throw new Error(`TEST_SHARD must look like 2/4, not ${value}`)
  let seen = 0
  let inSuite = false
  // Tests inside a suite must not count: only the machine that runs the suite
  // sees them, and every machine has to count the same.
  const mine = () => inSuite || seen++ % total === index - 1
  return {
    test: (...args) => (mine() ? runner.test(...args) : undefined),
    describe(name, body) {
      if (!mine()) return
      return runner.describe(name, () => {
        const outer = inSuite
        inSuite = true
        try {
          body()
        } finally {
          inSuite = outer
        }
      })
    },
  }
}

export const { test, describe } = split(process.env.TEST_SHARD)
