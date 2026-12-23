# Vote on Friday's dinner

Everyone suggests dishes and votes. Nobody sees the votes until it's time, and
then the answer turns up in the chat by itself.

**You'll learn** forms, secrets that the server keeps, time, posting and rounds.
**You need** [the kit](../../README.md#get-ready) and about 45 minutes. It helps
to have done [Campfire](../campfire/README.md) first.

## 1. Collect dishes

```bash
node experiments/sideband-apps/sideband.mjs new friday-dinner
```

```bash
node experiments/sideband-apps/sideband.mjs dev friday-dinner
```

Replace what's in `app.tsx`:

```tsx guides/friday-dinner/1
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
```

This room has no scene. `Column`, `Text` and `Form` are Sideband's own controls,
so they already look right in light and dark.

A `Form` asks for a shape, just like a list keeps one. Give it text and you get a
text box. Give it a number and you get a number box.

**Try it.** Suggest something as Mina, and something else as Owen.

## 2. Vote

A vote points at a dish. Everyone has one:

```tsx guides/friday-dinner/2
  votes: list({ dish: text() }, { perMember: 1 }),
```

Turn each dish into a button. Pressing another dish moves your vote:

```tsx guides/friday-dinner/2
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
```

It works, but it's boring. The first two votes decide, and the rest follow. Let's
fix that.

## 3. Keep the votes secret until it's time

```tsx guides/friday-dinner/3
  closes: value(moment(), { starts: null, change: 'manager' }),
  votes: list({ dish: text() }, {
    perMember: 1,
    see: { owner: true, everyone: at('closes') },
    shows: 'who',
    closes: at('closes'),
  }),
```

This is the most important part of the guide, so take it slowly:

- `closes` is one `value` for the whole group: a time. Only someone who manages
  the server can change it.
- `see` says who may see a vote: its owner, and everyone once `closes` has passed.
- `shows: 'who'` lets people see **who** has voted, but not what. Without it, the
  app wouldn't know that anything is hidden at all.
- The last line stops voting at the same moment.

The secret isn't hidden by your drawing code. The server doesn't send the votes,
so there's nothing to find on anyone's computer.

Now show it. Add a time to choose, the faces of those who have voted, and count
only when it's over:

```tsx guides/friday-dinner/3
    const mine = votes.mine[0]
    const now = useNow('minute').getTime()
    const over = closes !== null && now >= closes
```

```tsx guides/friday-dinner/3
        <Field label="Votes open at" for={moment()} value={closes} does={(time) => keep.set('closes', time)} />
        <Row>
          <Members of={votes.who} />
          <Text as="note">{votes.count} have voted</Text>
        </Row>
```

```tsx guides/friday-dinner/3
              off={over}
```

```tsx guides/friday-dinner/3
            {over && <Text as="note">Votes: {votes.all.filter((v) => v.dish === dish.id).length}</Text>}
```

`useNow('minute')` gives the time, and draws the room again every minute.

**Try it.** As yourself, choose a time half an hour from now. Vote as Mina and as
Owen, then go back to being yourself. Look under **What you get** on the right:
“2 hidden things. None of it was sent.” Now press **+1 h**. The votes are open.

> You can move the time and open the votes early, because you manage the server.
> They then open for everyone at once. Nobody can look alone.

## 4. Post the answer

Let the app write in a channel. When it's installed, someone chooses which one.

```tsx guides/friday-dinner/4
  posts: true,
  on: [{ when: at('closes'), post: 'The votes are open!', card: true, unlessEmpty: 'votes' }],
```

`on` happens on the server, so the post arrives even if everyone's computer is
off. `unlessEmpty` keeps it quiet if nobody voted.

`card` is what the message shows. It's a view, just like `room`:

```tsx guides/friday-dinner/4
  card: (look) => {
    const best = winners(look)
    return (
      <Column>
        <Text as="big">{best.map((d) => d.name).join(' or ')}</Text>
        <Text as="note">{best.length > 1 ? 'It’s a tie. Someone has to decide.' : `${look.votes.count} voted`}</Text>
      </Column>
    )
  },
```

The counting is an ordinary function above `app({`:

```tsx guides/friday-dinner/4
/** The dishes with the most votes. More than one when it's a tie. */
function winners({ dishes, votes }: Look<typeof data>) {
  const count = (id: string) => votes.all.filter((v) => v.dish === id).length
  const most = Math.max(0, ...dishes.all.map((d) => count(d.id)))
  return most ? dishes.all.filter((d) => count(d.id) === most) : []
}
```

**Try it.** Press **Start over**, suggest, choose a time, vote, and press **+1 h**.
The post appears under **In chat**.

## 5. Do it again next week

A rule in `on` happens once. Next Friday nothing would be posted, and last week's
votes would still be there. That's what rounds are for:

```tsx guides/friday-dinner/5
  round: { every: 'manual', name: 'Dinner {n}' },
```

Every round starts with empty data and rules that haven't happened yet. The
dishes are worth keeping, so they last:

```tsx guides/friday-dinner/5
  dishes: list({ name: text({ max: 60 }) }, { lasts: 'forever' }),
```

Give people a button for the next one. Old dinners stay, and the arrows at the
top of the app go back to them.

```tsx guides/friday-dinner/5
          {over && <Button does={() => keep.newRound()}>Plan the next one</Button>}
```

Last, ideas come when you're in the chat, not in the app. Add a command:

```tsx guides/friday-dinner/5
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
```

Now `/dinner lasagne` works in every message box. The answer lands in the channel
where it was typed. [Here is the finished file.](5.tsx)

## What next

- Close every Friday at six by itself, with [`every('18:00')` and `set`](../../rounds-and-time.md#things-that-happen-by-themselves).
- Read [all the rules](../../rules.md). There aren't many.
- Build [Four in a row](../four-in-a-row/README.md), where people take turns.
