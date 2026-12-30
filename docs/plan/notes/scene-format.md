# Scene format

What an app returns to draw a picture of its own, for [#244](https://github.com/tommyri/sideband/issues/244).
The app describes shapes, and Sideband draws them. The
[design](../../design/README.md#desktop-prototypes) shows how scenes look.

**Built.** Someone with **Manage apps** can install [an app's file](app-file.md), or try one on the
[test page](#try-it). [What an app shows](app-views.md) has the other parts and the places.

## Write a scene

A scene is one part of a [view](app-views.md), beside texts, buttons, tables and more.

```js
app({
  view: ({ fed }) => [
    {
      title: 'Pip’s attic',
      says: fed ? 'Pip is asleep.' : 'Pip is hungry and the bowl is empty.',
      shows: [0, 0, 400, 300],
      color: '#3b335c',
      scene: [
        { box: [400, 80], y: 220, fill: '#7c5560' },
        { circle: 60, x: 200, y: 170, fill: '#7e6bb8' },
        {
          id: 'bowl',
          box: [70, 24],
          x: 290,
          y: 240,
          round: 8,
          fill: '#4fb3a5',
          says: 'Berry bowl',
          more: 'Feed Pip',
          does: 'feed',
        },
        { person: 'mina', id: 'mina', x: 70, y: 220, moves: 'travel' },
        { label: 'Pip', x: 200, y: 60, as: 'title' },
      ],
    },
  ],
  actions: { feed: () => [{ set: 'fed', to: true }] },
})
```

| Field      | What it is                                                                                |
| ---------- | ----------------------------------------------------------------------------------------- |
| `scene`    | The list of things to draw. The first is at the back.                                     |
| `title`    | Required. A short name for the picture.                                                   |
| `says`     | Required. What the picture shows, for those who can't see it. Sideband adds who is in it. |
| `shows`    | Required. `[left, top, width, height]`: what must always show.                            |
| `color`    | Behind everything.                                                                        |
| `fallback` | Shows instead in a Sideband that doesn't know scenes.                                     |

**You pick the measurements.** `shows` is made as large as fits. The space left over shows more of the
scene, so draw past the edges. `data` doesn't say how large the window is.

**A scene doesn't scroll.** Keep everything that matters inside `shows`. If something can grow without end,
such as a score, make the scale fit the largest one.

## The parts

| Part                     | Fields of its own                                                                                                                                                                  |
| ------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `{ circle: 20 }`         | The radius. Its place is its middle.                                                                                                                                               |
| `{ box: [80, 40] }`      | Width and height. `round` for the corners. Its place is the top left corner, and it turns around its middle.                                                                       |
| `{ path: 'M0 0L10 5Z' }` | A path as in SVG.                                                                                                                                                                  |
| `{ group: […] }`         | Parts that move, turn and grow together.                                                                                                                                           |
| `{ label: 'Hello' }`     | `as`: `strong`, `title` or `note`. `color`, `align` (`left`, `center` or `right`) and `tall`, the height in the scene. Without `tall`, the text has the same size in every window. |
| `{ person: id }`         | Someone on the server. `wide` is the width in the scene. `fallback` is their name if they have left.                                                                               |

Every part can have `id`, `x`, `y`, `turn` (degrees), `size`, `fade` (0 to 1), `moves`, `waits`, `takes` and `fallback`.
Shapes need a `fill`, a `line` or both. `thick` is the width of the line. Groups have no colour.
Colours are written as `#ffcf70`, `#fc7` or, see-through, `#ffcf7080`.

`null` and `false` are left out, so `hungry && { … }` works. Unknown fields are refused, unless the part
has a `fallback`.

### Press it, or point at it

Give a circle, box, path or group a name in `says`, and it can be pointed at. `more` is a second line. Add
`does`, and pressing it runs that action. `with` is a value for the action, as for a button.

- `about` instead of `does` opens [the app's chat](app-data.md#a-chat-behind-the-seal) to reply to something.
- Something that can be pressed must have a name.
- Something with a name can't be inside something else with a name.
- **Give it an `id`.** That is how Sideband keeps the keyboard in place when the picture changes.

### People

Sideband draws the picture, the name, and the glow of whoever talks. The app only says where.

- Pressing someone opens their profile. With `does` it runs an action instead. Then say what it does in
  `more`. A right click still opens the profile.
- Sideband moves people apart if they would hide each other or something to press.
- When it's crowded, some names wait until someone points. Yours and those of anyone talking always show.

### Movement

Give the part an `id` and say why it moves:

- `moves: 'travel'`: it goes from its old place to its new one.
- `moves: 'enter'`: it wasn't there before.

`waits` is how long it waits first, and `takes` how long it moves, both in milliseconds and at most 5,000. With
them, things can come one after another.

Only a new picture makes something move. With reduced motion, nothing travels or waits, and a dotted line shows
where it came from.

## What Sideband takes care of

- **Labels and people are always in front of shapes,** upright and in a size that can be read.
- **Words can be read in any colour.** If the contrast is too low, the label gets a plate behind it.
  With very many labels on a complicated picture, some get one anyway.
- **Labels stay inside the frame** when the window is small.
- **The keyboard reaches everything with a name:** Tab goes in, arrows move around, Enter presses, and
  Escape or Tab leaves.
- **Waiting and failing.** After 0.3 seconds a press says Sending…, and if it fails, that it can be tried
  again. The app only hears about presses.
- **A scene keeps its colours in light mode.**

## Limits

|                              | Most                                                                                                            |
| ---------------------------- | --------------------------------------------------------------------------------------------------------------- |
| Shapes in a scene            | 1,000                                                                                                           |
| Labels and people in a scene | 200                                                                                                             |
| Groups inside groups         | 20                                                                                                              |
| Numbers                      | 100,000, and the same below zero                                                                                |
| `title`, `says` of a scene   | 60 and 500 characters                                                                                           |
| `says`, `more` of a part     | 80 and 120 characters                                                                                           |
| A label                      | 200 characters                                                                                                  |
| Pictures                     | About 10 a second. Fewer if they take long to draw, so that Sideband stays smooth. Always ends with the newest. |

If the view has a mistake, the app is stopped. The reason is in the console, such as
`view[0].scene[2].fill must be a colour such as #ffcf70.`

## Try it

`pnpm dev` in `apps/desktop`, then open `http://localhost:1420/e2e/scenes.html`. It runs three very
different apps from `apps/desktop/e2e/apps` without a server: a pet, a chart of power prices and a day of
Krillion.
