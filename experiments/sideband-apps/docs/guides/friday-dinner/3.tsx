import { app, at, Button, Column, Field, Form, list, Members, moment, Row, Text, text, useNow, value } from 'sideband'

const data = {
  dishes: list({ name: text({ max: 60 }) }),
  closes: value(moment(), { starts: null, change: 'manager' }),
  votes: list({ dish: text() }, {
    perMember: 1,
    see: { owner: true, everyone: at('closes') },
    shows: 'who',
    closes: at('closes'),
  }),
}

app({
  name: 'Friday dinner',
  icon: '🍲',
  data,

  room: ({ dishes, votes, closes, keep }) => {
    const mine = votes.mine[0]
    const now = useNow('minute').getTime()
    const over = closes !== null && now >= closes
    return (
      <Column>
        <Text as="title">What do we cook on Friday?</Text>
        <Field label="Votes open at" for={moment()} value={closes} does={(time) => keep.set('closes', time)} />
        <Row>
          <Members of={votes.who} />
          <Text as="note">{votes.count} have voted</Text>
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
