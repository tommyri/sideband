# What an app shows

The parts an app can show, and where they show, for [#244](https://github.com/tommyri/sideband/issues/244).
The app describes its parts, and Sideband draws them. The [design](../../design/README.md#desktop-prototypes)
shows how they look.

**Built.** Someone with **Manage apps** installs [an app's file](app-file.md). To try the places without one, use
the [test page](#try-it).

## One app, several places

`view` is asked once for each place. `where` says which:

| `where`  | Where it is                                                      |
| -------- | ---------------------------------------------------------------- |
| `line`   | Below the app's name in the channel list. [One text](#the-line). |
| `card`   | In a message in chat. At most 520 wide.                          |
| `beside` | The panel beside chat. It follows the member between channels.   |
| `room`   | The app's own room, with all the space there is.                 |

```js
app({
  view: ({ where, hungry, log }) => {
    if (where === 'line') return { text: hungry ? 'Hungry' : 'Full and happy', waits: hungry }
    const feed = { button: 'Feed Pip', does: 'feed', main: hungry }
    if (where === 'card') return [{ text: 'Pip', as: 'title' }, feed]
    return [
      {
        tabs: [
          { tab: 'Attic', parts: [{ text: 'Pip', as: 'title' }] },
          {
            tab: 'Diary',
            parts: [
              {
                title: 'Latest',
                columns: ['Who', 'What', 'Berries'],
                table: log.map(({ who, what, berries }) => [{ person: who }, what, berries]),
              },
            ],
          },
        ],
        end: [feed],
      },
    ]
  },
  actions: { feed: () => [{ set: 'hungry', to: false }] },
})
```

An app doesn't have to be in every place. The author picks which. A press in one place changes all of them.

## The parts

A view is a list of these. They can be put inside each other freely.

| Part                                  | What it is                                                                                                                                                                                        |
| ------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `{ text: 'Hello' }`                   | `as`: `title`, `strong` or `note`. `dot` is the colour of a dot before it.                                                                                                                        |
| `{ button: 'Feed', does: 'feed' }`    | Runs an action. `with` is a value for it, and `main: true` gives it colour. Or `link`, an https address, or `form`, [a form](app-data.md#forms) of the app, with the `id` of an entry it changes. |
| `{ row: […] }`, `{ column: […] }`     | Beside each other, or below each other.                                                                                                                                                           |
| `{ scene: […], … }`                   | A picture of your own. See the [scene format](scene-format.md).                                                                                                                                   |
| `{ person: id }`                      | Picture and name. Pressing it opens their profile. `fallback` is their name if they have left.                                                                                                    |
| `{ earlier: 'Dive 168', says: '…' }`  | The name of the round that shows, a line below it, and arrows to [earlier ones](app-data.md#rounds).                                                                                              |
| `{ tabs: […], start: […], end: […] }` | [Tabs](#tabs).                                                                                                                                                                                    |
| `{ title: 'Latest', table: […], … }`  | [A table or a list](#tables-and-lists).                                                                                                                                                           |

A button with `opens: 'room'` goes to the app's own room. On a card, it shows the round of that card.

`null` and `false` are left out, so `hungry && { … }` works. Unknown parts and fields are refused, unless
the part has a `fallback`. That text shows instead.

### The line

One text, or nothing. `waits: true` puts a dot beside the app's name: it waits for something from this
member. Use it for that only, not for news. Longer lines are cut, because the words often come from members.

### Tabs

```js
{ tabs: [{ tab: "Attic", parts: [] }, { tab: "Diary", parts: [] }], end: [] }
```

- Give all tabs at once. **Each member picks their own**, and the app isn't told.
- `start` stands before the tabs. It's for `earlier` or a short name.
- `end` stands at the other end of the bar on every tab. It's for a short note and the most important buttons.
- Two tabs can't have the same name.
- With only one tab, the bar shows what is in `start` and `end`. A scene in it goes on when there are more tabs
  later, so things can move from one picture to the next.

### Tables and lists

```js
{ title: "Points", columns: ["Who", "Points"], table: [[{ person: "mina" }, 12]] }
```

- `title` is required, and `says` is a second line.
- A column's name can be `{ person }` instead of a text.
- A cell is a text, a number, `{ person }`, `{ text, as }`, a button, or a `column` of texts. An empty one shows “–”.
- `{ column: […], marked: true }` makes a cell stand out. Say why in words too.
- `about` on a `column` gives the cell a button that replies to it in [the app's chat](app-data.md#a-chat-behind-the-seal).
- Columns that only hold numbers stand to the right.
- **Without `columns` it's a plain list.** That fits beside chat.

## What Sideband takes care of

- **A card shows how its round is now**, also in an old message, and marks nothing as unread. It never gets
  lower while it shows, so the chat doesn't jump.
- **The panel beside chat stays** until the member closes it, also after a restart. Members and Search cover
  it for as long as they are open. In the app's own room it's away.
- **Waiting and failing.** After 0.3 seconds a press says Sending…, and if it fails, that it can be tried
  again.
- **The keyboard:** arrows go from tab to tab, and Tab goes on to what is in it.
- **Apps that can't be seen aren't asked.**

## Limits

|                             | Most                  |
| --------------------------- | --------------------- |
| Parts in a view             | 5,000                 |
| Parts inside parts          | 40                    |
| Tabs                        | 8                     |
| Columns and rows            | 8 and 200             |
| The line                    | 40 characters         |
| A button, a tab or a column | 40 characters         |
| `title`, `says` of a table  | 60 and 500 characters |

If a view has a mistake, the app is stopped. The reason is in the console, such as
`view[0].tabs[1] needs a name in tab.`

## Try it

`pnpm dev` in `apps/desktop`, then open `http://localhost:1420/e2e/places.html`. It is all of Sideband with
made-up members and the three apps from `apps/desktop/e2e/apps`: a pet, power prices and a day of Krillion.
`http://localhost:1420/e2e/install.html` is the Apps page with a made-up server.
