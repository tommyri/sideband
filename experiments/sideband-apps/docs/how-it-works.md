# How it works

An app is one file that answers three questions:

1. What should Sideband **keep** for the group?
2. **Who** may see and change it?
3. What does it **look like**?

Sideband does the rest: storing, sending, checking and drawing.

```tsx app
import { app, Button, Column, Text, value, number } from 'sideband'

const data = {
  cups: value(number({ min: 0 }), { starts: 0 }),   // what to keep
}

app({
  name: 'Tea counter',
  icon: '🫖',
  data,
  room: ({ cups, keep }) => (                       // what it looks like
    <Column>
      <Text as="big">{cups}</Text>
      <Button does={() => keep.more('cups', 1)}>One more cup</Button>
    </Column>
  ),
})
```

## What happens when someone presses a button

1. Mina presses **One more cup**. Your function runs on **Mina's computer** and
   asks for a change: one more in `cups`.
2. Sideband sends the change to the **server**. The server checks your rules. May
   Mina do this, and is it still allowed right now?
3. If yes, the server saves it. If not, nothing is saved, and Mina sees why.
4. The server works out what **each member** may see now, and sends them that.
5. Your view runs again on everyone's computer, with the new data.

You never write steps 2 to 5.

## Where things run

| | On each member's computer | On the server |
|---|---|---|
| Your code | Yes, alone in its own small space | Never |
| Drawing | Sideband draws what your code describes | – |
| Your data | What this member may see | Everything |
| Your rules | – | Checked on every change |
| `on`: things that happen by themselves | – | Yes, also when everyone is offline |
| Dice, shuffling and dealing | – | Yes |

Because your code doesn't run on the server, you have nothing to host, and an app
can't harm the server. It also means that the server knows only the rules you wrote in
`data`. [What that means for games](safety.md#what-is-checked-where).

## A view is a picture of the data

`room`, `line` and `card` are functions. They get the data and return a
picture. Sideband runs them again when something changes, often many times.

So a view shouldn't *do* anything. It only describes. Changes belong in what
people press:

```tsx view
<Button does={() => keep.add('dishes', { name: 'Tacos' })}>Tacos</Button>
```

If you know React, this is familiar: components, keys and `useState` work the way
you expect. There is no HTML, CSS or `useEffect`.

## Why there are no web pages

Apps are made from parts that Sideband draws. A button in your app is Sideband's
button. It follows light and dark, works with a keyboard and a screen reader, and
keeps working when Sideband changes.

When you want something that looks like nothing else, use a [scene](scenes.md).
That's an empty sheet where you decide everything.

## What an app can't do

It can't read messages, files or voice, use the internet, open files, or see
other apps. It can't even ask. If you need the outside world, use a
[bot](bots.md) or a [message](messages.md).
