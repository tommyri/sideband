# Controls

Sideband draws these, so they look right everywhere and work with a keyboard and
a screen reader. You decide what they say and do, not their size or font.

[Column and Row](#column-and-row) · [Text](#text) · [Button](#button) ·
[Members](#members) · [Tabs](#tabs) · [Table and Cell](#table-and-cell) ·
[Sheet](#sheet) · [Colours](#colours)

For things to fill in, see [Forms](forms.md). To design freely, see
[Scenes](scenes.md).

## Column and Row

`Column` puts things under each other, `Row` side by side. A row wraps when there
isn't room. Put them inside each other as you like.

```tsx view
<Column>
  <Text as="title">Tonight</Text>
  <Row>
    <Button main>I’m in</Button>
    <Button>Not tonight</Button>
  </Row>
</Column>
```

## Text

```tsx view
<Text as="note" color="mint">All set</Text>
```

| | |
|---|---|
| `as` | `'title'`, `'strong'`, `'body'` (if you don't say), `'note'` for something small and quiet, `'big'` for a result |
| `color` | [A colour](#colours) |

It holds words and numbers only. There is no Markdown.

## Button

```tsx view
<Button main off={!!seats.mine.length} does={() => keep.add('seats', { doing: 'Here' })}>
  Sit down
</Button>
```

| | |
|---|---|
| `does` | What happens |
| `main` | Stands out. Use it for one button at a time, or to show what's chosen |
| `off` | Can't be pressed now |
| `link` | Opens an `https://` page in the browser instead |

A button without `does` or `link` can't be pressed.

## Members

Faces in a row, at most eight.

```tsx view
<Members of={seats.who} />
```

## Tabs

One view at a time. The names are the keys, and the first is shown first. `end` is
a place for a button.

```tsx view
<Tabs end={<Button>Help</Button>}>
  {{
    Today: <Text>Soup</Text>,
    'All dishes': <Column>{dishes.all.map((d) => <Text key={d.id}>{d.name}</Text>)}</Column>,
  }}
</Tabs>
```

With only one tab, no switch is shown.

## Table and Cell

```tsx view
<Table
  heads={members.map((m) => <Text as="strong">{m.name}</Text>)}
  mine={members.findIndex((m) => m.id === me.id)}
  rows={[
    { title: 'A fish', cells: members.map(() => <Cell marked>Cod</Cell>) },
    { title: 'A country', cells: members.map(() => <Text>Norway</Text>) },
  ]}
/>
```

| | |
|---|---|
| `heads` | What's at the top of each column |
| `rows` | Each row is a list of cells, or `{ title, cells }` with a line of its own above |
| `mine` | The number of the column that stands out, counted from 0 |

`Cell` can stand out with `marked`, or be pressed with `does`. Then give it `says`
as well. A wide table scrolls sideways.

## Sheet

A window on top of your app, for one thing at a time. You decide when it's there:

```tsx body
const [adding, setAdding] = useState(false)
return [
  <Button key="open" does={() => setAdding(true)}>Suggest a dish</Button>,
  adding && (
    <Sheet key="sheet" title="Suggest a dish" says="Anything goes." close={() => setAdding(false)}>
      <Form ask={{ name: text({ max: 60 }) }} send="Suggest it" does={(d) => { keep.add('dishes', d); setAdding(false) }} />
    </Sheet>
  ),
]
```

`close` runs when someone presses the cross, Escape or outside it. A sheet stays
inside your app and never covers Sideband.

## Colours

Write `'#ff766d'`, or one of Sideband's own, which follow light and dark:

| For words | For accents | For surfaces |
|---|---|---|
| `text`, `secondary`, `muted` | `coral`, `mint`, `amber` | `panel`, `raised`, `border` |

On Sideband's own background, use the names. A fixed colour that's easy to read in
dark can disappear in light. In a [scene](scenes.md) with a background of its own,
use what you like.
