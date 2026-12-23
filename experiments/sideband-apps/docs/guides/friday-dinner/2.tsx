import { app, Button, Column, Form, list, Row, Text, text } from 'sideband'

const data = {
  dishes: list({ name: text({ max: 60 }) }),
  votes: list({ dish: text() }, { perMember: 1 }),
}

app({
  name: 'Friday dinner',
  icon: '🍲',
  data,

  room: ({ dishes, votes, keep }) => {
    const mine = votes.mine[0]
    return (
      <Column>
        <Text as="title">What do we cook on Friday?</Text>
        {dishes.all.map((dish) => (
          <Row key={dish.id}>
            <Button
              main={mine?.dish === dish.id}
              does={() => mine ? keep.edit('votes', mine.id, { dish: dish.id }) : keep.add('votes', { dish: dish.id })}
            >
              {dish.name}
            </Button>
            <Text as="note">Votes: {votes.all.filter((v) => v.dish === dish.id).length}</Text>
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
