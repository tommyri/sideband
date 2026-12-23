# Testing

An app for a group is hard to try alone. So the test room gives you a group.

While `dev` runs, your app is in the sidebar under **Making**. Open it, save your
file, and it changes at once. What people have added stays.

## Be someone else

| | |
|---|---|
| **You, Mina, Owen, Jules** | Look at the app as that person. You manage the server. The others don't |
| **Side by side** | All four at once, each with their own view |
| **Start over** | No data, and the right time again |

They follow the same rules as real members, checked by the same code as on the
server.

## Move the clock

| | |
|---|---|
| **+1 h** | An hour later |
| The moon | A minute to midnight |
| The sunrise | The next morning |

Everything that depends on time happens as it would have: rounds end, votes open,
and posts are made. Use this for every app with a `closes`, a `round` or an `on`.

## See what is really sent

**What they get** shows everything the chosen person's computer gets, and says how
much is hidden: “2 hidden things. None of it was sent.”

If you can find a secret in there, so could they. Then you need a
[`see` rule](rules.md#who-may-see-it).

On the right you also find the sidebar line and a small chat. Try commands there.

## A list to go through

- Join as three people. Does it still make sense with one? With everyone?
- Do the same thing twice, and as someone who isn't allowed to.
- Answer, look at the others, and try to change your answer.
- Go to the next morning. What's gone, and what should have been kept?
- Make the window narrow.
- Use it with only the keyboard.
- Switch Sideband between light and dark.

## Look for mistakes

```bash
node experiments/sideband-apps/sideband.mjs check my-app
```

This checks the types, builds the app and asks the same question as the server:
would you take this? `dev` does it each time you save.

When something breaks while it runs, Sideband shows the file and the line.
[What the messages mean](problems.md)

## Play it from a script

`play` uses your app as the same four people, against the same rules, without a
window. It's for things you'd rather not click through again, and for an [AI
agent](ai-agents.md) that can't see your screen.

```bash
node experiments/sideband-apps/sideband.mjs play my-app
```

Alone, it writes what Alex sees first. Put a `play.mjs` next to `app.tsx`, and it
runs every function you export, each with a new and empty app:

```js guides/friday-dinner/play.mjs
import assert from 'node:assert/strict'

export async function votesStaySecretUntilItsTime({ you, mina, owen, until }) {
  await mina.fill({ name: 'Tacos' })
  await you.set('Votes open at', Date.parse('2026-12-23T18:00'))
  await mina.press('Tacos')
  await owen.press('Tacos')

  // Nothing about it on Owen's computer, except his own vote.
  assert.equal(owen.gets().data.votes.all.length, 1)

  await until('2026-12-23T18:00')
  assert.match(owen.sees(), /Votes: 2/)
}
```

```text
✓ votesStaySecretUntilItsTime
```

`you` is Alex, who manages the server. The others are `mina`, `owen` and `jules`,
who don't. Each of them can:

| | |
|---|---|
| `mina.sees()` | The screen as text, with `[buttons]`. `sees('card')` and `sees('line')` show the others. With `Tabs`, you get all of them, each under its name |
| `mina.gets()` | Everything her computer was sent: `data`, `members`, `round` and `now` |
| `mina.can('Join')` | Is there such a button, and is it on? |
| `await mina.press('Join')` | A button, or something in a scene by its `says`. `press('Join', 1)` takes the second one, and `-1` the last |
| `await mina.fill({ name: 'Tacos' })` | Fills in the form and sends it. `fill({ … }, 1)` takes the second form, and `-1` the last. Forms in all tabs count |
| `await mina.set('Votes open at', time)` | Changes a `Field` |
| `await mina.type('dinner', 'Tacos')` | Writes the command `/dinner Tacos` |
| `await mina.draw([[10, 10], [80, 40]])` | Draws a line, where the scene has `draws` |
| `await mina.pressAt(40, 60)` | Presses the sheet, where the scene has `press` |
| `await mina.drag('Seven of hearts', 420, 80, 'pile')` | Lets it go there, on what has the `id` |
| `await mina.key('ArrowLeft')` | Presses a key |
| `await mina.visit(1)` | Goes back to round 1 with the arrows. `visit()` returns to the open one |
| `mina.resize(340, 700)` | Gives her a small window |
| `await mina.cheat((keep, { data }) => keep.add(…))` | Goes around your buttons, as someone with a changed Sideband could |

And for everyone:

| | |
|---|---|
| `await later(90)` | An hour and a half passes |
| `await until('2026-12-24T18:00')` | Time passes until then |
| `now()` | The time in the test, in milliseconds |
| `chat` | What the app has written in the channel: `{ text, card }` |

Each function starts on 23 December 2026 at 12:00, in UTC, so it gives the same answer
every day. When the server refuses something, the line stops with the reason, so
use `assert.rejects` for what shouldn't work. After every change, all views are
drawn for all four, so a view that breaks is found even if you don't look.

It can't show how something looks, or play movement. The script can't use the
network or read other files.

## With real people

- **Post in a channel** gives everyone in it a copy to try, each with pretend
  friends.
- The test version of Sideband opens a second window, **Noah**. Install the app to
  use it between two real members.
