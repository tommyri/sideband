import { app, post, roll } from 'sideband'

// A whole app can be one command. The server rolls, so nobody can cheat.
app({
  name: 'Dice',
  about: 'Roll dice in any channel.',
  icon: '🎲',
  posts: true,
  commands: {
    roll: {
      about: 'Roll a die',
      takes: 'how many sides, or 2d6',
      does: ({ me }, words) => {
        const [, count, sides] = /^(?:(\d+)d)?(\d+)$/.exec(words.trim()) ?? [, '1', '6']
        const dice = Math.min(10, Number(count ?? 1)), faces = Math.max(2, Number(sides))
        post([`${me.name} rolled ${dice > 1 ? `${dice}d${faces}` : `a d${faces}`}: `, ...Array.from({ length: dice }, (_, i) => [i ? ', ' : '', roll(faces)]).flat()])
      },
    },
  },
})
