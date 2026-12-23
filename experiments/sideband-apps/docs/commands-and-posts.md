# Commands and posts

## Commands

A command is typed in any message box. The whole app can be one:

```tsx app
import { app, post, roll } from 'sideband'

app({
  name: 'Dice',
  icon: '🎲',
  posts: true,
  commands: {
    roll: {
      about: 'Roll a die',
      takes: 'how many sides',
      does: ({ me }, words) => {
        const sides = Math.max(2, Number(words) || 6)
        post([`${me.name} rolled `, roll(sides), ` of ${sides}`])
      },
    },
  },
})
```

| | |
|---|---|
| The name | Small letters, numbers and `-`. At most 24 characters |
| `about` | Shown while someone types |
| `takes` | An example of what comes after the name |
| `does` | Gets the same as a view, and the words after the name |

The words come as they were typed. Trim them, and expect anything.

Two apps on the same server can't have the same command.

## Posts

An app can write in a channel when it has `posts: true`. Whoever installs it
chooses the channel. The app never reads what others write.

What a member writes through your app follows the same limits as their own messages: a
timeout, slow mode and how many they can send. Moderators can see who it was. What the
app writes [by itself](rounds-and-time.md#things-that-happen-by-themselves) isn't held back by those.

| | |
|---|---|
| `post('Words')` | Writes a message as the app |
| `post(['Rolled ', roll(20)])` | The same, with a number from the server |
| `postCard('Words')` | A message with your [card](#cards) |

Where it ends up:

- From a **command**: the channel where it was typed.
- From a **button** or from [`on`](rounds-and-time.md#things-that-happen-by-themselves):
  the channel chosen when it was installed.

Someone who can't write in that channel can't make your app do it either.

A post can be at most 1,500 characters. After 20 at once, an app can post one every
three seconds.

> Posting is loud. Post when something is finished, not each time something
> happens. Use the sidebar line for that.

## Cards

`card` is a [view](views.md) inside a message. It's live, so an old message always
shows how that round ended, and buttons in it work.

```tsx part
card: ({ dishes }) => (
  <Column>
    <Text as="title">{dishes.count} ideas for dinner</Text>
    {dishes.all.slice(0, 3).map((d) => <Text key={d.id}>{d.name}</Text>)}
  </Column>
),
```

A card is at most 480 pixels wide. It belongs to the round it was posted in. If you
have a room, Sideband adds a button that opens it.

People see only what they may see, in a card as well. Two members can look at the
same message and see different things.

## Chance

`roll(6)` is a number from 1 to 6 that the server draws. It works in `keep.add`,
`keep.edit`, `keep.set` and posts. Nobody can predict it or
try again in secret. You can use it in a post or keep it:

```tsx view
<Button does={() => keep.set('score', roll(6))}>Roll</Button>
```

You don't know the number in your code. It's drawn when the change is saved, and
the next picture has it. So `roll(6) + 1` doesn't work. Keep the roll, and add one
when you draw.

Use `Math.random()` only for things that don't matter, such as where the stars are.
