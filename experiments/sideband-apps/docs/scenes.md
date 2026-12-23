# Scenes

A scene is an empty sheet. Shapes, words, people and movement go where you say,
and it can look like anything.

```tsx view
<Scene title="Moon" says="A moon over the water." w={400} h={240} color="#122938">
  <Circle x={300} y={70} r={34} fill="#ffcf70" />
  <Path d="M0 180 Q100 165 200 180 T400 180 V240 H0Z" fill="#1d4557" />
  <Label x={24} y={36} size={20} bold color="#ffffff">Good evening</Label>
</Scene>
```

## The sheet

`x` goes right and `y` goes down, from the top left corner. With `w` and `h` you
choose your own measurements, and Sideband scales the scene to fit. Without them,
one unit is one pixel and you work from [`size`](views.md#what-a-view-gets).

Alone in a view, a scene fills it. In a `Column` or `Row` it's as wide as there is
room for, and as tall as `w` and `h` make it then, but never less than 176 pixels.
Without `w` and `h`, it takes the height that's left.

| | |
|---|---|
| `title`, `says` | What the picture is, and what it shows. For people who can't see it. Required |
| `w`, `h` | Your measurements |
| `color` | The background |
| `press` | `(x, y)` when someone presses the sheet |
| `draws`, `ink` | [Drawing with a pen](#drawing-with-a-pen) |
| `keys` | [The keyboard](#keys) |

What comes last is drawn on top.

A window can be wider or taller than your scene. What you draw outside the
measurements still shows there, so let backgrounds go on well past the edges.

## Shapes

| Part | Its own settings |
|---|---|
| `Box` | `w`, `h`, `round`. `x` and `y` are its top left corner |
| `Circle` | `r`. `x` and `y` are its middle |
| `Path` | `d`: an SVG path, or a list of points that becomes a smooth line |
| `Group` | Holds others, and moves them together |

All but `Group` take `fill`, `line` and `thick`. With only a `line`, the inside
stays empty.

You don't have to write a path by hand. Draw it in any program that saves SVG, and
copy what's in `d`.

## Words and people

`Label` writes words: `size` (14 if you don't say, from 6 to 200), `bold`, `color`,
and `align` for what `x` means: `'left'`, `'center'` or `'right'`. `y` is the
middle of the line. A label doesn't wrap, so use one for each line.

`Person` draws a member, so everyone looks like themselves:

```tsx view
<Scene title="Us" says="Everyone here." w={600} h={200}>
  {members.map((m, i) => (
    <Person key={m.id} member={m} x={80 + i * 140} y={80} size={56} notes={['Ready', 'since noon']} />
  ))}
</Scene>
```

| | |
|---|---|
| `member` | Who |
| `size` | 48 if you don't say, from 12 to 160 |
| `notes` | Lines under the name. The first stands out. Leave it out to show only the face |
| `faded` | Someone who isn't taking part right now |

You have a coral ring around yourself. Members' own photos aren't shown in scenes
yet.

## Controls in a scene

`Float` puts ordinary [controls](controls.md) in a scene. `x` and `y` are its
middle. They keep their normal size when the scene is scaled.

```tsx view
<Scene title="Start" says="Ready to start." w={600} h={300}>
  <Float x={300} y={240}><Button main>Start</Button></Float>
</Scene>
```

## Place and movement settings

Every shape, `Group`, `Label` and `Person` takes these:

| | |
|---|---|
| `x`, `y` | Where |
| `turn` | Degrees. A box turns around its middle, the others around `x` and `y` |
| `scale` | 1 is normal |
| `fade` | From 0, gone, to 1, solid |
| `moves` | `'travel'` glides to its new place. `'enter'` appears softly |
| `takes`, `after` | How many seconds, and how many to wait first |

## Press and drag

All of them except `Label` can be pressed and dragged:

```tsx view
<Scene title="Table" says="A card and a pile." w={600} h={300}>
  <Box id="pile" x={400} y={60} w={120} h={170} round={12} line="#ffffff" />
  <Box x={80} y={60} w={120} h={170} round={12} fill="#faf7f0" says="Seven of hearts"
    does={() => post('Seven!')}
    drops={(x, y, on) => { if (on === 'pile') post('Played a seven') }} />
</Scene>
```

| | |
|---|---|
| `does` | When it's pressed. Works with Enter and Space too |
| `says` | What it is, for hovering and for screen readers. Needed if it can be pressed |
| `drops` | `(x, y, on)` when it's let go. `on` is the `id` of what it landed on |
| `id` | Lets other things land here |

What's on top is what's pressed, also when it can't be pressed itself. Only a
`Label` lets the press through.

Dragging needs a mouse or a finger. Always offer a way to do the same by pressing.

To make a part of a drawing easy to press, put a see-through box on top:
`fill="#ffffff00"`.

## Movement

Most movement is one word. Give a thing the same `key` as before and a new place:

```tsx view
<Scene title="Seats" says="Who is here." w={600} h={200}>
  {seats.all.map((seat, i) => seat.owner && (
    <Person key={seat.id} member={seat.owner} x={(600 / (seats.count + 1)) * (i + 1)} y={90} moves="travel" />
  ))}
</Scene>
```

Someone who has asked their computer for less movement gets none. It just is where
it should be.

### Frame by frame

For something that never stands still, `useFrame` runs before each picture. You get
the seconds since the last one:

```tsx body
const [turn, setTurn] = useState(0)
useFrame((seconds) => setTurn((t) => t + seconds * 40), seats.count > 0)
return (
  <Scene title="Windmill" says="It turns while someone is here." w={300} h={300}>
    <Group x={150} y={150} turn={turn}>
      {[0, 90, 180, 270].map((a) => <Box key={a} x={-6} y={0} w={12} h={110} round={6} turn={a} fill="mint" />)}
    </Group>
  </Scene>
)
```

The second part says when it runs. Stop when nothing moves, to save everyone's
battery. Unlike `moves`, this isn't turned off for people who want less movement,
so keep it calm.

## Drawing with a pen

`draws` gets a line when someone lifts the pen, and `ink` is its colour:

```tsx view
<Scene title="Paper" says={`${strokes.count} strokes.`} w={800} h={500} ink="#ff766d"
  draws={(line) => keep.add('strokes', { line })}>
  {strokes.all.map((s) => <Path key={s.id} d={s.line} line="#ff766d" thick={6} says={s.owner?.name} />)}
</Scene>
```

A line can go outside the sheet, and a tap gives one single point. Pressing
something that can be pressed doesn't start a line. While someone draws, the line is
6 thick, whatever you draw afterwards.

Others see the line when it's finished, not while it's drawn. The example **Doodle**
is this idea with colours and undo.

## Keys

`keys` gets a key when it goes down and when it comes up, while the scene is
chosen:

```tsx body
const [x, setX] = useState(150)
return (
  <Scene title="Boat" says="Move the boat with the arrow keys." w={300} h={120} color="#12424f"
    keys={(key, down) => { if (down) setX((now) => now + (key === 'ArrowRight' ? 10 : key === 'ArrowLeft' ? -10 : 0)) }}>
    <Path x={x} y={70} d="M-24 0 H24 L14 14 H-14Z" fill="#faf7f0" moves="travel" takes={0.1} />
  </Scene>
)
```

The names are the ones browsers use: `'ArrowLeft'`, `' '`, `'a'`. Tab always moves
on, so people can get out. Never make keys the only way.
