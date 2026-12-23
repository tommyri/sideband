import assert from 'node:assert/strict'

export async function votesStaySecretUntilItsTime({ you, mina, owen, until }) {
  await mina.fill({ name: 'Tacos' })
  await you.set('Votes open at', Date.parse('2026-12-23T18:00'))
  await mina.press('Tacos')
  await owen.press('Tacos')

  // Nothing about it on Owen's computer, except his own vote.
  assert.equal(owen.gets().data.votes.all.length, 1)

  await until('2026-12-23T18:00')
  assert.match(owen.sees(), /Votes: 2/)
}

export async function nobodyVotesTwice({ mina }) {
  await mina.fill({ name: 'Tacos' })
  await mina.press('Tacos')
  await assert.rejects(mina.cheat((keep, { data }) => keep.add('votes', { dish: data.dishes.all[0].id })))
}
