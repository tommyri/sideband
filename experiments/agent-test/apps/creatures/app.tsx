import { app, Box, Button, Circle, Float, Group, Label, list, member, number, Path, Person, roll, Row, Scene, Text, text, useState, yesNo, type Color, type Member, type Node } from 'sideband'
import { Art, CREATURES, OUTCOMES, Packet, RARITIES, Stars } from './creatures'
import { workOut, type Deal, type Pet } from './swaps'

/** As many as Sideband allows in one list. */
const MOST = 5000

// Everything lasts, and nobody can change or remove anything afterwards.
// Who has which creature follows from these three: see swaps.ts.
const data = {
  // One a day for each member. The server draws `luck`.
  packs: list({ day: number(), luck: number({ min: 1 }) }, { once: 'day', change: 'nobody', remove: 'nobody', lasts: 'forever', limit: MOST }),
  // “I give this one if I get that one.” Both are ids of packs.
  offers: list({ give: text({ max: 80 }), want: text({ max: 80 }), to: member() }, { change: 'nobody', remove: 'nobody', lasts: 'forever', limit: MOST }),
  // Yes or no from the one who was asked. A no from the one who offered takes the offer back.
  answers: list({ offer: text({ max: 80 }), yes: yesNo() }, { once: 'offer', change: 'nobody', remove: 'nobody', lasts: 'forever', limit: MOST }),
}

const DARK = '#12332a', CREAM = '#fffaf0', LEAF = '#2f7a5e', SHADE = '#1f5a45'
const clip = (s: string, most: number) => (s.length > most ? `${s.slice(0, most - 1).trimEnd()}…` : s)
const nameOf = (kind: number) => CREATURES[kind]!.name
const kindsOf = (pets: Pet[]) => new Set(pets.map((p) => p.kind)).size

const Meadow = ({ w, h }: { w: number; h: number }) => {
  const y = h * 0.62, hill = (top: number, bend: number) => `M${-w} ${top} Q${-w * 0.25} ${top - bend} ${w * 0.4} ${top} T${w * 2} ${top - bend * 0.4} V${h * 3} H${-w}Z`
  return [
    <Circle key="sun" x={w * 0.84} y={h * 0.2} r={46} fill="#ffe08a" />,
    [[0.14, 0.24, 1], [0.7, 0.32, 0.7], [0.36, 0.14, 0.55]].map(([x, t, s]) => (
      <Path key={`cloud${x}`} x={w * x!} y={h * t!} scale={s} d="M-60 16 A20 20 0 0 1 -44 -14 A30 30 0 0 1 10 -24 A24 24 0 0 1 50 -8 A16 16 0 0 1 56 16Z" fill="#e9f8f4" />
    )),
    <Path key="far" d={hill(y - 40, 70)} fill="#8ccb9b" />,
    <Path key="mid" d={hill(y + 14, -50)} fill="#5fae80" />,
    <Path key="near" d={hill(y + 84, 44)} fill={LEAF} />,
  ]
}

/** A creature on its sticker. `count` 0 is a shadow of what's missing. */
function Tile({ kind, count, known, x, y, w, h, tag, says, does }: {
  kind: number; count: number; known: boolean; x: number; y: number; w: number; h: number; tag?: boolean; says: string; does?: () => void
}) {
  const { rarity } = CREATURES[kind]!, look = RARITIES[rarity], scale = Math.min(w / 116, (h - 30) / 112)
  return (
    <Group x={x} y={y} says={says} does={does}>
      <Box x={0} y={0} w={w} h={h} round={12} fill={count ? look.tile : SHADE} line={count && rarity === 'Legendary' ? '#e39a1f' : undefined} thick={3} />
      <Art of={kind} x={w / 2} y={(h - 12) / 2} scale={scale} shadow={count ? undefined : '#17453a'} />
      {!count && !known && <Label x={w / 2} y={(h - 12) / 2} align="center" size={22} bold color="#8fc7ad">?</Label>}
      <Label x={w / 2} y={h - 11} align="center" size={w < 90 ? 10.5 : 13} bold color={count ? DARK : '#a9d6c0'}>{known ? nameOf(kind) : 'Not found yet'}</Label>
      {count > 1 && <Box x={w - 31} y={5} w={26} h={18} round={9} fill={DARK} />}
      {count > 1 && <Label x={w - 18} y={14} align="center" size={11} bold color="#ffffff">{`×${count}`}</Label>}
      {tag && <Circle x={13} y={13} r={6} fill="#f0604f" />}
    </Group>
  )
}

/** Two arrows: this for that. */
const Trade = ({ x, y, color = DARK }: { x: number; y: number; color?: Color }) =>
  <Path x={x} y={y} d="M-11 -5 H9 M4 -10 L10 -5 L4 0 M11 6 H-9 M-4 1 L-10 6 L-4 11" line={color} thick={2.5} />

/** Something on top, in the middle. What's under it can't be reached until it closes. */
const Panel = ({ w, h, tall, close, children }: { w: number; h: number; tall: number; close: () => void; children?: Node }) => (
  <Group x={0} y={0}>
    <Box x={-w} y={-h} w={w * 3} h={h * 3} fill="#0c241d" fade={0.8} says="Close" does={close} />
    <Group x={w / 2} y={(h - tall) / 2} moves="enter" takes={0.2}>
      <Box x={-165} y={0} w={330} h={tall} round={22} fill={CREAM} />
      {children}
    </Group>
  </Group>
)

type Page = 'pack' | 'all' | 'swaps' | 'give'

app({
  name: 'Creatures',
  about: 'Open one pack a day, collect them all, and swap with each other.',
  icon: '🐾',
  data,
  round: { every: 'day', name: 'Day {n}' },

  line: ({ packs, offers, answers, me, members, round }) => {
    const { pets, deals } = workOut(packs.all, offers.all, answers.all)
    const asked = deals.filter((d) => d.state === 'open' && d.to.id === me.id && members.some((m) => m.id === d.from.id)).length
    if (asked) return <Text as="note" color="coral">{asked === 1 ? 'Someone wants to swap' : `${asked} swaps for you`}</Text>
    if (!packs.mine.some((p) => p.day === round.today)) return <Text as="note" color="mint">Your pack is ready</Text>
    return <Text as="note">{`You have ${kindsOf(pets.filter((p) => p.holder === me.id))} of ${CREATURES.length}`}</Text>
  },

  room: ({ packs, offers, answers, me, members, round, size, keep }) => {
    const [page, setPage] = useState<Page>('pack')
    const [who, setWho] = useState(me.id)
    const [from, setFrom] = useState(0)
    const [open, setOpen] = useState<number | null>(null)
    const [goal, setGoal] = useState<{ want: string; to: Member } | null>(null)
    const [giving, setGiving] = useState<number | null>(null)
    const [sheet, setSheet] = useState(0)

    // ---------- What everybody has
    const { pets, deals } = workOut(packs.all, offers.all, answers.all)
    const here = (m: Member) => members.some((x) => x.id === m.id)
    const has = (id: string, kind?: number) => pets.filter((p) => p.holder === id && (kind === undefined || p.kind === kind))
    const people = [me, ...members.filter((m) => m.id !== me.id)]
    const found = new Set(pets.map((p) => p.kind))
    const asked = deals.filter((d) => d.state === 'open' && d.to.id === me.id && here(d.from))
    const sent = deals.filter((d) => d.state === 'open' && d.from.id === me.id && here(d.to))
    const live = !round.closed
    /** One of several of the same kind: rather one that isn't in an offer already. */
    const spare = (id: string, kind: number) => {
      const all = has(id, kind), busy = new Set(deals.filter((d) => d.state === 'open').flatMap((d) => [d.give.id, d.want.id]))
      return all.find((p) => !busy.has(p.id)) ?? all[0]
    }
    const call = (m: Member) => (m.id === me.id ? 'You' : clip(m.name, 14))
    const go = (to: Page) => { setPage(to); setOpen(null); setGoal(null); setGiving(null); setSheet(0) }

    // ---------- Measurements: the sheet has the shape of the window
    const narrow = size.w > 0 && size.w < 760
    const zoom = Math.min(1.5, Math.max(0.4, Math.min((size.w || 900) / (narrow ? 360 : 900), (size.h || 640) / 640)))
    const w = (size.w || 900) / zoom, h = (size.h || 640) / zoom, mid = w / 2

    // ---------- Today's pack
    const packPage = () => {
      const mine = pets.find((p) => p.finder.id === me.id && p.day === round.number)
      const others = pets.filter((p) => p.day === round.number && p.finder.id !== me.id).reverse()
      const fits = narrow ? 4 : 8, shown = others.slice(0, fits), step = narrow ? 84 : 100
      const y = 100 + (h - 300) * 0.42, k = Math.min(1.4, (h - 300) / 340)
      const same = mine ? pets.filter((p) => p.finder.id === me.id && p.kind === mine.kind && p.day <= mine.day).length : 0
      const full = packs.count >= MOST
      const openIt = () => keep.add('packs', { day: round.today, luck: roll(OUTCOMES) })
      const kind = mine && CREATURES[mine.kind]!
      return [
        <Meadow key="meadow" w={w} h={h} />,
        !mine && live && !full && (
          <Group key="packet" x={mid} y={y} scale={k * 0.92} turn={-4} says="Open your pack" does={openIt}><Packet /></Group>
        ),
        !mine && live && !full && <Float key="open" x={mid} y={y + 176 * k}><Button main does={openIt}>Open your pack</Button></Float>,
        !mine && (!live || full) && (
          <Label key="none" x={mid} y={y} align="center" size={20} bold color={DARK}>{live ? 'The book is full: no more packs' : 'You didn’t open a pack this day'}</Label>
        ),
        mine && kind && (
          <Group key={mine.id} x={mid} y={y - 24 * k} scale={k}>
            <Path d={RAYS} fill="#fff6cf" fade={kind.rarity === 'Common' ? 0.45 : 0.9} moves="enter" takes={0.5} />
            <Circle x={0} y={0} r={96} fill={RARITIES[kind.rarity].tile} moves="enter" takes={0.4} />
            <Group x={0} y={0} moves="enter" takes={0.5} after={0.4}><Art of={mine.kind} x={0} y={0} scale={1.6} /></Group>
            <Group x={0} y={0} moves="enter" takes={0.5} after={0.8}>
              <Box x={-150} y={104} w={300} h={104} round={18} fill={CREAM} />
              <Stars of={kind.rarity} x={0} y={121} />
              <Label x={0} y={144} align="center" size={25} bold color={DARK}>{kind.name}</Label>
              <Label x={0} y={168} align="center" size={13} color={DARK}>{kind.about}</Label>
              <Label x={0} y={190} align="center" size={13} bold color={RARITIES[kind.rarity].color}>{`${kind.rarity} · ${same === 1 ? 'the first you’ve found' : `number ${same} you’ve found`}`}</Label>
            </Group>
          </Group>
        ),
        mine && live && <Label key="next" x={mid} y={h - 152} align="center" size={14} bold color="#ffffff">Your next pack comes at midnight</Label>,
        <Label key="others" x={mid} y={h - 122} align="center" size={13} color="#d8f0e2">
          {others.length ? `${live ? 'Also found today' : 'Also found that day'}${others.length > fits ? ` (${others.length - fits} more)` : ''}` : live ? 'Nobody else has opened theirs yet' : 'Nobody else found anything'}
        </Label>,
        shown.map((p, i) => {
          const x = mid + (i - (shown.length - 1) / 2) * step
          return (
            <Group key={p.id} x={x} y={h - 66} moves="travel">
              <Box x={-36} y={-40} w={72} h={72} round={16} fill={RARITIES[CREATURES[p.kind]!.rarity].tile} says={`${p.finder.name} found ${nameOf(p.kind)}`} />
              <Art of={p.kind} x={0} y={-4} scale={0.56} />
              <Label x={0} y={45} align="center" size={12} bold color="#ffffff">{clip(p.finder.name, 11)}</Label>
            </Group>
          )
        }),
      ]
    }

    /** Stickers in rows, from `top` to `end`. */
    const grid = (kinds: number[], top: number, end: number, tile: (kind: number) => { count: number; tag?: boolean; says: string; does?: () => void }) => {
      const across = narrow ? 4 : 8, rows = CREATURES.length / across, gap = narrow ? 6 : 10, side = narrow ? 10 : 24
      const tw = Math.min(150, (w - side * 2 - gap * (across - 1)) / across), th = Math.min(tw * 1.35, (end - top - gap * (rows - 1)) / rows)
      const left = mid - (tw * across + gap * (across - 1)) / 2
      return kinds.map((kind, i) => (
        <Tile key={kind} kind={kind} known={found.has(kind)} x={left + (i % across) * (tw + gap)} y={top + Math.floor(i / across) * (th + gap)} w={tw} h={th} {...tile(kind)} />
      ))
    }

    // ---------- Everybody's collection
    const allPage = () => {
      const fits = narrow ? 4 : 8, start = from < people.length ? from : 0, row = people.slice(start, start + fits), step = narrow ? 66 : 88
      const more = people.length > fits, centre = more && narrow ? mid - 34 : mid
      const owner = people.find((m) => m.id === who) ?? me, theirs = has(owner.id), n = kindsOf(theirs)
      const end = centre + (row.length / 2) * step
      return [
        row.map((m, i) => {
          const x = centre + (i - (row.length - 1) / 2) * step, chosen = m.id === owner.id
          return (
            <Group key={m.id} x={x} y={92} says={`${m.id === me.id ? 'Your' : `${m.name}’s`} collection`} does={chosen || open !== null ? undefined : () => setWho(m.id)}>
              <Box x={-step / 2 + 3} y={-27} w={step - 6} h={70} round={16} fill={chosen ? CREAM : LEAF} />
              <Person member={m} x={0} y={0} size={40} />
              <Label x={0} y={32} align="center" size={12} bold color={chosen ? DARK : '#ffffff'}>{m.id === me.id ? 'You' : clip(m.name, narrow ? 8 : 11)}</Label>
            </Group>
          )
        }),
        more && open === null && <Float key="more" x={end + 34} y={92}><Button does={() => setFrom(start + fits < people.length ? start + fits : 0)}>More</Button></Float>,
        <Label key="sum" x={mid} y={156} align="center" size={17} bold color="#ffffff">
          {`${owner.id === me.id ? 'You have' : `${clip(owner.name, 16)} has`} ${n} of ${CREATURES.length}${theirs.length > n ? `, and ${theirs.length - n} extra` : ''}`}
        </Label>,
        grid(CREATURES.map((_, i) => i), 176, h - 14, (kind) => {
          const count = theirs.filter((p) => p.kind === kind).length, { rarity } = CREATURES[kind]!
          return { count, says: found.has(kind) ? `${nameOf(kind)}, ${rarity.toLowerCase()}, ${count || 'none'} here` : `A ${rarity.toLowerCase()} creature nobody has found yet`, does: open === null ? () => setOpen(kind) : undefined }
        }),
        open !== null && about(open, owner),
      ]
    }

    /** One creature up close, and who to swap with to get it. */
    const about = (kind: number, owner: Member) => {
      const c = CREATURES[kind]!, known = found.has(kind)
      const holders = people.filter((m) => has(m.id, kind).length), others = [...holders].filter((m) => m.id !== me.id).sort((a, b) => Number(b.id === owner.id) - Number(a.id === owner.id))
      const mine = has(me.id).length > 0
      const said = holders.slice(0, 3).map((m) => `${m.id === me.id ? 'You' : clip(m.name, 9)}${has(m.id, kind).length > 1 ? ` ×${has(m.id, kind).length}` : ''}`).join(', ')
      return (
        <Panel key="about" w={w} h={h} tall={430} close={() => setOpen(null)}>
          <Circle x={0} y={112} r={84} fill={known ? RARITIES[c.rarity].tile : '#dfe9e2'} />
          <Art of={kind} x={0} y={112} scale={1.4} shadow={known ? undefined : '#9db8aa'} />
          <Stars of={c.rarity} x={0} y={214} scale={1.2} />
          <Label x={0} y={242} align="center" size={26} bold color={DARK}>{known ? c.name : 'Who’s this?'}</Label>
          <Label x={0} y={267} align="center" size={14} bold color={RARITIES[c.rarity].color}>{`${c.rarity} · ${(c.share / OUTCOMES * 100).toFixed(1)}% of packs`}</Label>
          <Label x={0} y={290} align="center" size={14} color={DARK}>{known ? c.about : 'Nobody has found it yet.'}</Label>
          {holders.length > 0 && <Label x={0} y={316} align="center" size={13} color={DARK}>{`Who has it: ${said}${holders.length > 3 ? ` and ${holders.length - 3} more` : ''}`}</Label>}
          {live && others.length > 0 && !mine && <Label x={0} y={342} align="center" size={13} color={DARK}>Open a pack first, then you can swap.</Label>}
          <Float x={0} y={384}>
            <Row>
              {live && mine && others.slice(0, narrow ? 1 : 2).map((m, i) => (
                <Button key={m.id} main={i === 0} does={() => { const pet = spare(m.id, kind); if (pet) { go('give'); setGoal({ want: pet.id, to: m }) } }}>{`Swap with ${clip(m.name, 9)}`}</Button>
              ))}
              <Button does={() => setOpen(null)}>Close</Button>
            </Row>
          </Float>
        </Panel>
      )
    }

    // ---------- Choosing what to give for it
    const givePage = () => {
      const want = pets.find((p) => p.id === goal?.want)
      if (!goal || !want || want.holder !== goal.to.id) {
        return [
          <Label key="late" x={mid} y={h / 2 - 30} align="center" size={18} bold color="#ffffff">That one has just been swapped away</Label>,
          <Float key="back" x={mid} y={h / 2 + 20}><Button main does={() => go('all')}>Back to the collections</Button></Float>,
        ]
      }
      const to = goal.to, kinds = [...new Set(has(me.id).map((p) => p.kind))].filter((k) => k !== want.kind).sort((a, b) => a - b)
      const news = kinds.some((k) => !has(to.id, k).length)
      return [
        <Label key="ask" x={mid} y={84} align="center" size={narrow ? 16 : 20} bold color="#ffffff">{`What will you give ${clip(to.name, 12)}`}</Label>,
        <Label key="for" x={mid} y={108} align="center" size={narrow ? 16 : 20} bold color="#ffffff">{`for ${nameOf(want.kind)}?`}</Label>,
        <Label key="tip" x={mid} y={134} align="center" size={13} color="#d8f0e2">{!kinds.length ? `You only have ${nameOf(want.kind)} yourself. Open more packs first.` : news ? `A red dot: ${clip(to.name, 12)} doesn’t have it yet` : `${clip(to.name, 12)} has all of these already`}</Label>,
        grid(kinds, 152, h - 62, (kind) => ({
          count: has(me.id, kind).length, tag: !has(to.id, kind).length, does: giving === null ? () => setGiving(kind) : undefined,
          says: `Give ${nameOf(kind)}. You have ${has(me.id, kind).length}${has(to.id, kind).length ? '' : `, ${to.name} has none`}`,
        })),
        giving === null && <Float key="stop" x={mid} y={h - 32}><Button does={() => go('all')}>Never mind</Button></Float>,
        giving !== null && confirm(giving, want, to),
      ]
    }

    const confirm = (kind: number, want: Pet, to: Member) => {
      const give = spare(me.id, kind), again = sent.some((d) => d.to.id === to.id && d.give.kind === kind && d.want.kind === want.kind)
      return (
        <Panel key="confirm" w={w} h={h} tall={310} close={() => setGiving(null)}>
          <Label x={0} y={36} align="center" size={20} bold color={DARK}>Offer this swap?</Label>
          {[[-84, kind, 'You give'], [84, want.kind, 'You get']].map(([x, k, words]) => (
            <Group key={String(words)} x={x as number} y={0}>
              <Label x={0} y={66} align="center" size={12} color={DARK}>{words as string}</Label>
              <Box x={-54} y={80} w={108} h={108} round={18} fill={RARITIES[CREATURES[k as number]!.rarity].tile} />
              <Art of={k as number} x={0} y={134} scale={0.9} />
              <Label x={0} y={204} align="center" size={14} bold color={DARK}>{nameOf(k as number)}</Label>
            </Group>
          ))}
          <Trade x={0} y={134} />
          <Label x={0} y={236} align="center" size={13} color={DARK}>
            {again ? 'You’ve already offered this.' : has(me.id, kind).length === 1 ? `It’s your only one. ${clip(to.name, 12)} has to say yes.` : `Nothing happens until ${clip(to.name, 12)} says yes.`}
          </Label>
          <Float x={0} y={272}>
            <Row>
              <Button main off={again || !give} does={() => { if (give) { keep.add('offers', { give: give.id, want: want.id, to }); go('swaps') } }}>Send the offer</Button>
              <Button does={() => setGiving(null)}>Back</Button>
            </Row>
          </Float>
        </Panel>
      )
    }

    // ---------- Offers and what came of them
    const swapsPage = () => {
      const past = deals.filter((d) => d.state === 'done' || (d.state !== 'open' && d.state !== 'withdrawn' && [d.from.id, d.to.id].includes(me.id))).sort((a, b) => b.at - a.at).slice(0, 20)
      const rows = [...asked, ...sent, ...past], tall = narrow ? 142 : 96, wide = Math.min(w - 20, 720), left = mid - wide / 2
      const fits = Math.max(1, Math.floor((h - 76 - 58) / (tall + 8))), sheets = Math.ceil(rows.length / fits), at = Math.min(sheet, Math.max(0, sheets - 1))
      const words = (d: Deal): [string, string] => {
        const toMe = d.to.id === me.id, only = has(me.id, d.want.kind).length === 1
        if (d.state === 'open') return toMe ? [`${clip(d.from.name, 14)} asks`, only ? `It’s your only ${nameOf(d.want.kind)}` : 'Do you want to swap?'] : [`You asked ${clip(d.to.name, 14)}`, 'Waiting for an answer']
        if (d.state === 'done') return [`${call(d.from)} and ${d.to.id === me.id ? 'you' : clip(d.to.name, 14)}`, 'Swapped']
        if (d.state === 'no') return [toMe ? `${clip(d.from.name, 14)} asked` : `You asked ${clip(d.to.name, 14)}`, toMe ? 'You said no' : 'No thanks, this time']
        return [toMe ? `${clip(d.from.name, 14)} asked` : `You asked ${clip(d.to.name, 14)}`, 'Too late: one was swapped away']
      }
      return [
        !rows.length && [
          <Art key="lonely" of={9} x={mid} y={h / 2 - 90} scale={1.3} />,
          <Label key="none" x={mid} y={h / 2} align="center" size={20} bold color="#ffffff">No swaps yet</Label>,
          <Label key="how" x={mid} y={h / 2 + 28} align="center" size={14} color="#d8f0e2">Press a creature a friend has to ask for it.</Label>,
          <Float key="look" x={mid} y={h / 2 + 70}><Button main does={() => go('all')}>Look at the collections</Button></Float>,
        ],
        rows.slice(at * fits, (at + 1) * fits).map((d, i) => {
          // What the one who's looking gets is on the left.
          const flip = d.to.id !== me.id, first = flip ? d.want : d.give, second = flip ? d.give : d.want
          const part = d.from.id === me.id || d.to.id === me.id, [title, note] = words(d), isOpen = d.state === 'open', quiet = !isOpen && d.state !== 'done'
          return (
            <Group key={d.id} x={left} y={72 + i * (tall + 8)} moves="travel" fade={quiet ? 0.7 : 1}>
              <Box x={0} y={0} w={wide} h={tall} round={18} fill={isOpen ? CREAM : '#d3e8da'} />
              {[first, second].map((p, n) => (
                <Group key={p.id} x={48 + n * 112} y={42}>
                  <Box x={-34} y={-34} w={68} h={68} round={14} fill={RARITIES[CREATURES[p.kind]!.rarity].tile} says={nameOf(p.kind)} />
                  <Art of={p.kind} x={0} y={-5} scale={0.5} />
                  <Label x={0} y={26} align="center" size={10.5} bold color={DARK}>{nameOf(p.kind)}</Label>
                  {part && <Label x={0} y={44} align="center" size={10.5} color={DARK}>{n ? (isOpen ? 'you give' : quiet ? '' : 'you gave') : isOpen ? 'you get' : quiet ? '' : 'you got'}</Label>}
                </Group>
              ))}
              <Trade x={104} y={42} />
              <Label x={208} y={32} size={narrow ? 12.5 : 16} bold color={DARK}>{clip(title, narrow ? 19 : 34)}</Label>
              <Label x={208} y={53} size={narrow ? 10.5 : 13} color={DARK}>{clip(note, narrow ? 24 : 40)}</Label>
              {isOpen && live && (
                <Float x={narrow ? wide / 2 : wide - (flip ? 74 : 104)} y={narrow ? 114 : tall / 2}>
                  {flip ? <Button does={() => keep.add('answers', { offer: d.id, yes: false })}>Take it back</Button> : (
                    <Row>
                      <Button main does={() => keep.add('answers', { offer: d.id, yes: true })}>Swap</Button>
                      <Button does={() => keep.add('answers', { offer: d.id, yes: false })}>No thanks</Button>
                    </Row>
                  )}
                </Float>
              )}
            </Group>
          )
        }),
        sheets > 1 && (
          <Float key="sheets" x={mid} y={h - 30}>
            <Row>
              <Button off={at === 0} does={() => setSheet(at - 1)}>Newer</Button>
              <Button off={at === sheets - 1} does={() => setSheet(at + 1)}>Older</Button>
            </Row>
          </Float>
        ),
      ]
    }

    const covered = open !== null || giving !== null
    const says = page === 'pack' ? 'Today’s pack, and what the others found.' : page === 'swaps' ? `${asked.length} offers for you and ${sent.length} from you.` : page === 'give' ? 'Choose what to give.' : 'Everybody’s collection.'
    return (
      <Scene title="Creatures" says={says} w={w} h={h} color={page === 'pack' ? '#a9dfe0' : LEAF}>
        {page === 'pack' ? packPage() : page === 'all' ? allPage() : page === 'give' ? givePage() : swapsPage()}
        {!covered && (
          <Float x={mid} y={34}>
            <Row>
              <Button main={page === 'pack'} does={() => go('pack')}>Pack</Button>
              <Button main={page === 'all'} does={() => go('all')}>Collections</Button>
              <Button main={page === 'swaps'} does={() => go('swaps')}>{asked.length ? `Swaps (${asked.length})` : 'Swaps'}</Button>
            </Row>
          </Float>
        )}
      </Scene>
    )
  },
})

/** Light behind a new creature. */
const RAYS = Array.from({ length: 12 }, (_, i) => {
  const a = i * Math.PI / 6, at = (turn: number) => `${(190 * Math.sin(a + turn)).toFixed(1)} ${(-190 * Math.cos(a + turn)).toFixed(1)}`
  return `M0 0 L${at(-0.12)} L${at(0.12)}Z`
}).join(' ')
