# Building this Sideband app

`app.tsx` is the whole app. Everything you can use is in
`node_modules/sideband/sideband.d.ts`: search upwards from this folder and read
it first. It is short, and there is nothing else.

- **Data** goes in `data`. The server keeps it and enforces the rules in it.
  Never hide something in the drawing code: what a member must not see needs a
  `see` rule, so that it is never sent to them.
- **Views** (`line`, `card`, `room`) are functions from data to a picture.
  Change things only when someone presses something, through `keep`.
- **No** network, timers, DOM, HTML, CSS or npm packages that need them.
  Movement comes from `moves`, `useFrame` and `useNow`.
- **Chance** that matters to others comes from `roll()`, `shuffle` and `deal`,
  which the server draws. `Math.random()` is only for looks.
- **Look:** a `Scene` is yours to design freely. Buttons, forms and tables are
  Sideband's. Use the named colors for text on Sideband's background, so it
  works in light and dark. Everything pressable in a scene needs `says`.
- Views are drawn again often. Use the same `key`s each time so things travel.
- `size` is the space you have. It can be 320 or 1600 pixels wide.

## See if it works

From this folder:

- `node ../../sideband.mjs check .` finds mistakes in types and rules.
- `node ../../sideband.mjs play .` shows the first picture as text. With a
  `play.mjs` here, it uses the app as four people against Sideband's real rules.
  Write one, and don't say you're done before it passes:

```js
import assert from 'node:assert/strict'

// Every exported function gets a new, empty app. `you` is Alex, who manages the server.
export async function answersStaySecret({ you, mina, owen, until }) {
  console.log(mina.sees())                 // the screen as text, with [buttons]
  await mina.press('Join')
  await mina.fill({ words: 'my answer' })  // fills in the form and sends it
  assert(!JSON.stringify(owen.gets()).includes('my answer')) // what Owen's computer was sent
  await assert.rejects(owen.cheat((keep, { data }) => keep.add('answers', { words: 'twice' })))
  await until('2026-12-24T18:00')          // it starts on 23 December 2026 at 12:00
}
```

Try what a person would: the same thing twice, someone who isn't allowed to, a
new day, and `cheat` for someone who goes around your buttons. The rest of what
people can do is in the kit's `docs/testing.md`.

`play` can't show how it looks or how a pen feels. Say so, and let the person look
in Sideband. `dev` shows it there, but it never ends, so leave that to them.
