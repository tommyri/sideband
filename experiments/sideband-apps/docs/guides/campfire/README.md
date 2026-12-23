# Light a campfire

Your first app. It's a fire that everyone in the group can sit down by, so you
can see who's around. You'll have something on screen after one step, and
something your friends can use after two.

**You'll learn** how to draw, how to keep something for the whole group, and how
to give people buttons.
**You need** [the kit](../../README.md#get-ready) and about half an hour.

## 1. Light the fire

Make a new app:

```bash
node experiments/sideband-apps/sideband.mjs new campfire
```

Then show it in Sideband. This keeps running, so that Sideband follows what you
save:

```bash
node experiments/sideband-apps/sideband.mjs dev campfire
```

It appears in Sideband's sidebar under **Making**. Open it, and keep the window
where you can see it. Then open `app.tsx` from the folder the command named and
replace everything in it with this:

```tsx guides/campfire/1
import { app, Box, Circle, Path, Scene } from 'sideband'

app({
  name: 'Campfire',
  icon: '🔥',

  room: () => (
    <Scene title="Campfire" says="A fire by the water." w={760} h={860} color="#122938">
      <Path d="M-1000 700 Q380 460 1760 700 V1400 H-1000Z" fill="#0a1a23" />
      <Circle x={380} y={590} r={170} fill="#ffcf70" fade={0.12} />
      <Path d="M334 632 C318 578 350 556 370 494 C380 536 402 534 404 518 C444 556 446 602 426 632Z" fill="#ff766d" />
      <Path d="M356 632 C346 600 364 580 380 548 C392 574 416 598 402 632Z" fill="#ffcf70" />
      <Box x={320} y={628} w={120} h={14} round={7} fill="#6b432c" />
    </Scene>
  ),
})
```

Save. The fire is there.

- `app({ … })` describes the whole app. Only the name is required.
- `room` is the middle of the window. It returns a picture, and Sideband draws it.
- A `Scene` is a picture you design yourself. It is 760 wide and 860 tall in your
  own measurements, and Sideband scales it to fit.
- The ground starts at -1000 and ends at 1760, far outside the picture. A window can
  be wider than your scene, so let backgrounds go on past the edges.
- `says` describes the picture for people who can't see it.

**Try it.** Change `#ff766d` to `#86dac3` and save. Now it's a green fire.

> The finished app has mountains, water and cabins as well. That's only more
> shapes, so they live in [`fjord.tsx`](fjord.tsx). Copy that file next to
> `app.tsx` if you want them. If not, leave out the two lines that say `Fjord`
> in the next step.

## 2. Let your friends sit down

A fire is nicer with people. For that, the app has to remember who sat down.
Add this above `app({`:

```tsx guides/campfire/2
const data = {
  seats: list({ doing: text() }, { perMember: 1 }),
}
```

`data` is what Sideband keeps for the group. This is a list of seats, and each
seat has some words about what you're doing. `perMember: 1` gives everyone one
seat. The server makes sure of that, so your app doesn't have to.

Hand it to the app, and use it in the room:

```tsx guides/campfire/2
app({
  name: 'Campfire',
  icon: '🔥',
  data,

  room: ({ seats, keep }) => (
    <Scene title="Campfire" says={`${seats.count} by the fire.`} w={760} h={860} color="#122938">
      <Fjord />
…
      {seats.all.map((seat, i) => seat.owner && (
        <Person key={seat.id} member={seat.owner}
          notes={[seat.doing]} x={170 + i * 210} y={664} />
      ))}
      {!seats.mine.length && <Float x={380} y={800}>
        <Button does={() => keep.add('seats',
          { doing: 'Just here' })}>Sit down</Button>
      </Float>}
    </Scene>
  ),
})
```

And bring in the new names at the top:

```tsx guides/campfire/2
import { app, Box, Button, Circle, Float, list, Path, Person, Scene, text } from 'sideband'
import { Fjord } from './fjord'
```

- `seats.all` is every seat. `seats.mine` is yours. Each seat has an `owner`,
  the member who added it.
- `Person` draws someone from the group. You only say where.
- `Float` puts ordinary controls inside a scene.
- `keep.add` adds a seat. Everyone's fire is drawn again right after.

**Try it.** Press **Sit down**. Then press **Mina** above the picture and sit
down as Mina. Mina, Owen and Jules are pretend friends who live in the test
room. **Side by side** shows all four at once.

You now have a shared app. You wrote no server, and nothing about sending or
receiving.

## 3. Show it in the sidebar

Nobody should have to open the app to see if someone's there. `line` is a short
line under the app's name:

```tsx guides/campfire/3
  line: ({ seats }) => (
    <Text as="note">{seats.count ? `${seats.count} by the fire` : 'The fire is lit'}</Text>
  ),
```

Add `Text` to the names at the top. In the test room, look under **In the
sidebar** on the right.

## 4. Say what you're up to, and leave

Give people a few plans to choose from. Put them above `app({`, and let the
words be at most 40 letters while you're there:

```tsx guides/campfire/4
const data = {
  seats: list({ doing: text({ max: 40 }) }, { perMember: 1 }),
}

const PLANS = ['Just here', 'Up for a game', 'Making tea']
```

The buttons now do one of two things. If you have a seat, they change it. If not,
they add one:

```tsx guides/campfire/4
        <Float x={380} y={800}>
          <Row>
            {PLANS.map((doing) => (
              <Button key={doing} main={mine?.doing === doing}
                does={() => mine ? keep.edit('seats', mine.id, { doing }) : keep.add('seats', { doing })}>
                {doing}
              </Button>
            ))}
            {mine && <Button does={() => keep.remove('seats', mine.id)}>Leave</Button>}
          </Row>
        </Float>
```

`mine` and `space` are worked out before the picture, so `room` needs curly
brackets and a `return`:

```tsx guides/campfire/4
  room: ({ seats, keep }) => {
    const mine = seats.mine[0]
    const space = 760 / (seats.count + 1)
    return (
```

With fixed places, the fourth friend would sit outside the picture. Share the
space instead, and let people glide to their new place:

```tsx guides/campfire/4
        {seats.all.map((seat, i) => seat.owner && (
          <Person key={seat.id} member={seat.owner} notes={[seat.doing]}
            x={space * (i + 1)} y={664} moves="travel" />
        ))}
```

`moves="travel"` is the whole animation. The `key` tells Sideband that it's still
the same person. [The finished file](4.tsx) has everything in place.

**Try it.** Seat all four and let Mina leave. The others move together.

> Can Owen change Mina's plan? No. Only the owner can change or remove what they
> added, unless you say otherwise. The server checks, not your buttons.

## 5. Give it to your friends

Two buttons at the top of the test room:

- **Post in a channel** shares the app as a file. Anyone can press **Try it** and
  sit down with pretend friends of their own. Nothing is installed.
- **Install…** adds it to the server for everyone. You need the **Manage server**
  permission. Sideband first shows what the app can do, in plain words.

Changed something later? Install again. Everyone gets the new version, and the
seats stay.

## What next

- Let people write their own plan with a [form](../../forms.md).
- Make the fire flicker with [`useFrame`](../../scenes.md#movement).
- Build [Friday dinner](../friday-dinner/README.md), where votes stay secret
  until it's time.
