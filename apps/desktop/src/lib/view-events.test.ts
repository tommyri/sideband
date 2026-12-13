import { expect, it } from 'vitest'
import fixture from './fixtures/view-events.json'
import type { ViewEvent } from './generated/ViewEvent'

it('round-trips the Rust lag recovery sequence through the generated event types', () => {
  const session = {
    serverId: '[example.org]:443',
    accountId: '00000000000000000000000000',
    generation: 2,
  }
  const events = [
    {
      kind: 'server',
      stamp: { ...session, sequence: 8, views: [{ key: { kind: 'reset' }, revision: 8 }] },
    },
    {
      kind: 'server',
      stamp: {
        ...session,
        sequence: 9,
        views: [
          { key: { kind: 'conversation', channel: '00000000000000000000000001' }, revision: 9 },
        ],
      },
    },
    { kind: 'directory', revision: 4 },
  ] satisfies ViewEvent[]
  expect(JSON.parse(JSON.stringify(events))).toStrictEqual(fixture)
})
