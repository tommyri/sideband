import { app, Column, Form, list, Text, text } from 'sideband'

const data = {
  dishes: list({ name: text({ max: 60 }) }),
}

app({
  name: 'Friday dinner',
  icon: '🍲',
  data,

  room: ({ dishes, keep }) => (
    <Column>
      <Text as="title">What do we cook on Friday?</Text>
      {dishes.all.map((dish) => (
        <Text key={dish.id}>{dish.name}, from {dish.owner?.name}</Text>
      ))}
      <Form
        ask={{ name: text({ max: 60 }) }}
        labels={{ name: 'A dish' }}
        send="Suggest it"
        does={(dish) => keep.add('dishes', dish)}
      />
    </Column>
  ),
})
