# Forms

Describe what you want to know. Sideband makes the form, and you get the answer
when it's sent.

```tsx view
<Form
  ask={{ name: text({ max: 60 }), kind: choice('Starter', 'Main', 'Dessert'), spicy: yesNo() }}
  labels={{ name: 'What’s it called?' }}
  send="Suggest it"
  does={(answer) => keep.add('dishes', { name: answer.name })}
/>
```

While someone is typing, nothing is saved or sent to anyone. Your app gets the values when they
press the button.

## What people get

| You ask for | They get |
|---|---|
| `text({ max: 60 })` | One line |
| `text()`, or more than 160 characters | A box with several lines |
| `number()` | A box that takes only numbers |
| `yesNo()` | A tick box |
| `choice(…)` with up to four | Buttons to choose between |
| `choice(…)` with more | A menu |
| `moment()` | A date and a time |
| `member()` | A menu of everyone |
| `members()` | A tick box for each |
| `many({ … })` | Rows, with a button for one more |
| `optional(…)` | The same, but it can be left empty |

`ink()` can't be asked for in a form. Let people [draw in a
scene](scenes.md#drawing-with-a-pen) instead.

The button waits until numbers, times and choices are filled in. A text can be
sent empty, so check it if that matters.

## Everything a form takes

| | |
|---|---|
| `ask` | What to ask for. You can use the same shape as in your list |
| `send` | What the button says |
| `does` | Gets the answer |
| `starts` | What's already filled in |
| `labels` | Better names for the fields. `firstName` becomes “First name” if you don't say |
| `says` | A line next to the button |
| `check` | Looks at the answer while someone types |
| `read` | [Fills in the form from a picture](#read-a-picture) |

If the server refuses, the form stays with everything in it, and says why. It also
stays filled in after it's sent. If people send many, give it a `key` that changes,
and a new, empty form takes its place: `<Form key={dishes.mine.length} …>`, next to
something else in a `Column`.

## Check before sending

`check` runs while people type. The button waits until it says `ok`:

```tsx view
<Form
  ask={{ name: text({ max: 60 }) }}
  send="Suggest it"
  check={({ name }) =>
    dishes.all.some((d) => d.name.toLowerCase() === name.trim().toLowerCase())
      ? { ok: false, says: 'Someone already suggested that.' }
      : { ok: name.trim() !== '', says: '' }}
  does={(dish) => keep.add('dishes', dish)}
/>
```

This helps people. It doesn't protect anything. For that, use [rules](rules.md).

## Read a picture

People often have the answer in a screenshot. Let them paste it, and turn the
words into values:

```tsx view
<Form
  ask={{ points: number({ min: 0 }) }}
  read={{
    says: 'Paste your screenshot',
    does: (pictures) => {
      const line = pictures.flat().find((l) => /^\d+ points$/.test(l.text))
      return line ? { points: parseInt(line.text) } : {}
    },
  }}
  send="Share"
  does={({ points }) => keep.set('score', points)}
/>
```

Each picture becomes a list of lines, `{ text, x, y }`, so you can tell what was
next to what. The reading happens on the member's own computer. Your app gets the
words and never the picture. People can correct everything before they send.

## One thing that takes effect at once

`Field` is a single control without a button, good for settings:

```tsx view
<Field label="Votes open at" for={moment()} value={closes} does={(time) => keep.set('closes', time)} />
```

| | |
|---|---|
| `label` | What it's called |
| `for` | What kind of value |
| `value` | What it is now |
| `does` | Gets the new value |

Text and numbers are saved when someone presses Enter or leaves the box. The rest
is saved at once.
