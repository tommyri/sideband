// A design sketch. The "sideband" SDK does not exist yet. See ../app-platform-sketches.md
import { app, Button, Column, Form, list, Row, Text, text } from 'sideband'
// A wall of things friends have said. The most basic shared list.
const quote = { said: text({ max: 200 }), by: text({ max: 40 }) }
app({
  name: 'Overheard',
  data: { quotes: list(quote, { add: 'anyone', remove: 'owner' }), hearts: list({ quote: text() }, { add: 'anyone', once: 'quote' }) },
  commands: { quote: { about: 'Save something someone said', ask: quote, does: ({ keep }, input) => keep.add('quotes', input) } },
  room: ({ quotes, hearts, keep }) => (
    <Column>
      <Form ask={quote} send="Add" does={(q) => keep.add('quotes', q)} />
      {quotes.all.map((q) => (
        <Row key={q.id}>
          <Text>{`“${q.said}”, ${q.by}`}</Text>
          <Button does={() => keep.add('hearts', { quote: q.id })}>{`♥ ${hearts.all.filter((h) => h.quote === q.id).length}`}</Button>
        </Row>
      ))}
    </Column>
  ),
})
