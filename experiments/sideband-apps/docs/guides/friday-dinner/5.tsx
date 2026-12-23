import { app, at, Button, Column, Field, Form, list, Members, moment, post, Row, Text, text, useNow, value, type Look } from 'sideband'

const data = {
  dishes: list({ name: text({ max: 60 }) }, { lasts: 'forever' }),
  closes: value(moment(), { starts: null, change: 'manager' }),
  votes: list({ dish: text() }, {
    perMember: 1,
    see: { owner: true, everyone: at('closes') },
    shows: 'who',
    closes: at('closes'),
  }),
}

/** The dishes with the most votes. More than one when it's a tie. */
function winners({ dishes, votes }: Look<typeof data>) {
  const count = (id: string) => votes.all.filter((v) => v.dish === id).length
  const most = Math.max(0, ...dishes.all.map((d) => count(d.id)))
  return most ? dishes.all.filter((d) => count(d.id) === most) : []
}

app({
  name: 'Friday dinner',
  icon: '🍲',
  data,
  round: { every: 'manual', name: 'Dinner {n}' },
  posts: true,
  on: [{ when: at('closes'), post: 'The votes are open!', card: true, unlessEmpty: 'votes' }],

  commands: {
    dinner: {
      about: 'Suggest a dish',
      takes: 'tacos',
      does: ({ keep, me }, words) => {
        const name = words.trim()
        if (!name) return
        keep.add('dishes', { name })
        post(`${me.name} suggests ${name} for dinner`)
      },
    },
  },

  card: (look) => {
    const best = winners(look)
    return (
      <Column>
        <Text as="big">{best.map((d) => d.name).join(' or ')}</Text>
        <Text as="note">{best.length > 1 ? 'It’s a tie. Someone has to decide.' : `${look.votes.count} voted`}</Text>
      </Column>
    )
  },

  room: ({ dishes, votes, closes, round, keep }) => {
    const mine = votes.mine[0]
    const now = useNow('minute').getTime()
    const over = closes !== null && now >= closes
    return (
      <Column>
        <Text as="title">{round.name}: what do we cook?</Text>
        <Field label="Votes open at" for={moment()} value={closes} does={(time) => keep.set('closes', time)} />
        <Row>
          <Members of={votes.who} />
          <Text as="note">{votes.count} have voted</Text>
          {over && <Button does={() => keep.newRound()}>Plan the next one</Button>}
        </Row>
        {dishes.all.map((dish) => (
          <Row key={dish.id}>
            <Button
              main={mine?.dish === dish.id}
              off={over}
              does={() => mine ? keep.edit('votes', mine.id, { dish: dish.id }) : keep.add('votes', { dish: dish.id })}
            >
              {dish.name}
            </Button>
            {over && <Text as="note">Votes: {votes.all.filter((v) => v.dish === dish.id).length}</Text>}
          </Row>
        ))}
        <Form
          ask={{ name: text({ max: 60 }) }}
          labels={{ name: 'A dish' }}
          send="Suggest it"
          does={(dish) => keep.add('dishes', dish)}
        />
      </Column>
    )
  },
})
