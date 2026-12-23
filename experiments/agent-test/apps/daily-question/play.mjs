import assert from 'node:assert/strict'

// Added afterwards: `sees` now names the tabs, and these tests are from before that.
const flat = (p, view) => p.sees(view).replace(/^Tab “.*”\n/gm, '').replace(/^ {2}/gm, '')
const asked = (p) => flat(p).split('\n')[1]
const answer = (p, words) => p.fill({ words }, 0)
const suggest = (p, words) => p.fill({ words }, -1) // The pile's form is always the last one.
// Counted from now(): the clock goes on from one of these functions to the next.
const midnight = (now) => Math.ceil((now + 1) / 864e5) * 864e5
const tomorrow = ({ until, now }) => until(midnight(now()) + 9 * 36e5)

export async function answersStaySecretUntilYouAnswer({ you, mina, owen }) {
  await answer(mina, 'Secret soup')
  assert(!JSON.stringify(owen.gets()).includes('Secret soup'), 'Owen was sent it')
  assert(!JSON.stringify(you.gets()).includes('Secret soup'), 'the manager was sent it')
  assert.match(flat(owen), /\(Mina\)\n1 answered\. Answer to see/)
  await answer(owen, 'Tacos')
  assert.match(flat(owen), /Mina\nSecret soup/)
  assert.match(flat(mina), /Owen\nTacos/)
  assert(!flat(you).includes('Tacos'))
}

export async function noBackDoor({ mina, owen }) {
  await answer(mina, 'Soup')
  await answer(owen, 'Tacos')
  assert(!owen.can('Answer'))
  await assert.rejects(owen.cheat((keep) => keep.add('answers', { words: 'Again' })), /already added/)
  await assert.rejects(owen.cheat((keep, { data }) => keep.edit('answers', data.answers.mine[0].id, { words: 'Soup too' })), /not yours/)
  await assert.rejects(owen.cheat((keep, { data }) => keep.remove('answers', data.answers.mine[0].id)), /not yours/)
  await assert.rejects(owen.cheat((keep, { data }) => keep.edit('streaks', data.streaks.all.find((s) => s.owner.name === 'Mina').id, { best: 99 })), /not yours/)
}

export async function emptyAnswersAreStopped({ mina }) {
  await assert.rejects(answer(mina, '   '), /can't be sent/)
  await assert.rejects(answer(mina, 'x'.repeat(501)))
  assert.equal(mina.gets().data.answers.count, 0)
}

export async function everyoneGetsTheSameQuestionAndItStaysPut({ you, mina, owen, jules, until, now }) {
  const q = asked(you)
  for (const p of [mina, owen, jules]) assert.equal(asked(p), q)
  await suggest(mina, 'Cats or dogs?')
  await suggest(owen, 'Sea or mountains?')
  for (const p of [you, mina, owen, jules]) assert.equal(asked(p), q)
  await until(midnight(now()) - 6e4)
  assert.equal(asked(you), q)
  await answer(you, 'Yes')
  for (const p of [you, mina, owen, jules]) assert.equal(asked(p), q)
}

export async function ourOwnQuestionsComeUp({ you, mina, owen, ...time }) {
  const own = ['Cats or dogs?', 'Sea or mountains?', 'Tea or coffee?']
  await suggest(mina, own[0]); await suggest(mina, own[1]); await suggest(owen, own[2])
  assert.match(flat(you), /3 from the others are waiting/)
  assert(!flat(you).includes('Cats'))
  const seen = []
  for (let n = 1; n <= 4; n++) {
    await tomorrow(time)
    seen.push(asked(you))
    if (n <= 3) assert.match(flat(you), /a question from (Mina|Owen)/)
    await answer(you, 'Hm')
  }
  assert.deepEqual(seen.slice(0, 3).sort(), [...own].sort())
  assert(!own.includes(seen[3]))
  assert.match(flat(you), /None from the others/)
}

export async function pileRules({ you, mina, owen, ...time }) {
  await suggest(mina, '  Cats or dogs?  ')
  await assert.rejects(suggest(owen, 'cats or DOGS?'), /already in the pile/)
  await assert.rejects(suggest(owen, ' '), /can't be sent/)
  await assert.rejects(you.cheat((keep, { data }) => keep.remove('questions', data.questions.all[0].id)), /not yours/)
  await assert.rejects(you.cheat((keep, { data }) => keep.edit('questions', data.questions.all[0].id, { words: 'Mine now' })), /not yours/)
  await mina.press('Take back')
  assert.equal(mina.gets().data.questions.count, 0)
  await suggest(mina, 'Cats or dogs?')
  await tomorrow(time)
  assert.equal(asked(owen), 'Cats or dogs?')
  assert(!mina.can('Take back'), 'today’s question can’t be taken back')
  // Nobody answers it, so it isn't used up.
  await tomorrow(time)
  assert.equal(asked(owen), 'Cats or dogs?')
}

export async function streaks({ you, mina, owen, ...time }) {
  const row = (name) => flat(you).split('Most days in a row')[1].match(new RegExp(`\\(${name}\\)\\n${name}\\n(\\d+) days?\\nBest: (\\d+)(.*)`))?.slice(1)
  for (let n = 0; n <= 4; n++) {
    if (n) await tomorrow(time)
    await answer(mina, 'm')
    if (n < 3) await answer(owen, 'o')
    if (n === 0 || n === 4) await answer(you, 'y')
  }
  assert.deepEqual(row('Mina'), ['5', '5', ''])
  assert.deepEqual(row('Owen'), ['0', '3', ''])
  assert.deepEqual(row('Alex'), ['1', '1', ''])
  assert.equal(row('Jules'), undefined)
  assert.match(flat(you), /Mina: 5 days/)
  // The next day it still stands, until the whole day has gone by.
  await tomorrow(time)
  assert.deepEqual(row('Mina'), ['5', '5', ' · hasn’t answered today'])
  const end = midnight(time.now())
  await time.until(end - 6e4)
  assert.equal(row('Mina')[0], '5')
  await time.until(end)
  assert.deepEqual(row('Mina'), ['0', '5', ''])
  assert.match(flat(you), /No streaks right now/)
  await answer(mina, 'back')
  assert.deepEqual(row('Mina'), ['1', '5', ''])
  await answer(owen, 'back')
  assert.match(flat(mina), /You and Owen: 1 day/)
}

export async function midnightStartsAfresh({ mina, owen, until, now }) {
  const q = asked(mina)
  await answer(mina, 'Soup')
  const end = midnight(now())
  await until(end - 6e4)
  assert.match(flat(mina, 'line'), /1 answered/)
  await until(end)
  assert.notEqual(asked(mina), q)
  assert.match(flat(mina), /^Day 2\n/)
  assert.match(flat(mina, 'line'), /waiting/)
  assert(!flat(mina).includes('Soup'))
  assert(!JSON.stringify(owen.gets()).includes('Soup'))
}

export async function noRepeatsForAMonthAndThenTheOldestAgain({ you, mina, ...time }) {
  const seen = []
  for (let n = 0; n < 62; n++) {
    if (n) await tomorrow(time)
    assert.equal(asked(mina), asked(you))
    seen.push(asked(you))
    await answer(you, 'a')
  }
  assert.equal(new Set(seen.slice(0, 30)).size, 30)
  assert.deepEqual(seen.slice(30, 60), seen.slice(0, 30))
  assert.match(flat(you), /You: 62 days/)
}
