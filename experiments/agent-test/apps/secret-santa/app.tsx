import {
  app, at, Button, choice, Column, Form, list, member, Members, moment, personal, Row, Sheet, Table, Text, text,
  useNow, useState, value, yesNo, type Look, type Member,
} from 'sideband'

// HOW THE DRAW STAYS SECRET
//
// Everyone who joins puts a slip (their name and wish) in one of three hats.
// To draw, the server shuffles each hat and deals its slips only to people from
// the OTHER hats. So nobody can draw themselves, and since the server deals
// unseen, not even the one who presses the button learns who got what.
//
// A dealt slip belongs to the one who buys: owner = who gives, `who` = who gets.

const HATS = ['red', 'green', 'gold'] as const
type Hat = (typeof HATS)[number]

const WISH = text({ max: 500 })

const hat = () => list({ who: member(), wish: WISH }, {
  perMember: 1,
  see: { owner: true, everyone: at('revealAt') },
  shows: 'count',
  change: { only: 'organiser' }, // who may shuffle and deal
  closes: at('drawnAt'), // nobody joins, leaves or draws again afterwards
})

const data = {
  organiser: value(member(), { starts: null, change: { only: 'organiser' }, closes: at('drawnAt') }),
  drawnAt: value(moment(), { starts: null, change: { only: 'organiser' }, closes: at('drawnAt') }),
  // Locked by the draw, so not even the organiser can open it early.
  revealAt: value(moment(), { starts: null, change: { only: 'organiser' }, closes: at('drawnAt') }),
  // A draw that was cancelled still opens on Christmas Eve, so it has to say what it is.
  cancelled: value(yesNo(), { starts: false, change: { only: 'organiser' } }),
  // Who is in. Which hat they chose is told only to the organiser's app, which needs it to deal.
  joined: list({ hat: choice(...HATS), to: member() }, {
    perMember: 1,
    see: { listed: 'to' },
    shows: 'who',
    change: 'nobody',
    closes: at('drawnAt'),
  }),
  red: hat(),
  green: hat(),
  gold: hat(),
  // Your slip goes to someone else in the draw. This is your own copy.
  myWish: personal(WISH, { starts: '' }),
}
type Santa = Look<typeof data>

const MONTHS = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December']
const two = (n: number) => String(n).padStart(2, '0')
function when(time: number) {
  const d = new Date(time)
  return `${d.getDate()} ${MONTHS[d.getMonth()]} ${d.getFullYear()} at ${two(d.getHours())}:${two(d.getMinutes())}`
}

/** The next 24 December at 18:00, on the clock of the one who draws. */
function nextChristmasEve(now: number) {
  const year = new Date(now).getFullYear()
  const eve = new Date(year, 11, 24, 18).getTime()
  return eve > now ? eve : new Date(year + 1, 11, 24, 18).getTime()
}

/** Every drawn slip this member may see. Their own until Christmas Eve, then all. */
const slips = (look: Santa) => HATS.flatMap((h) => look[h].all).filter((s) => s.owner && s.who)
/** The server decides when it's time: until then, nobody gets more than one slip. */
const isOpen = (look: Santa) => look.drawnAt !== null && !look.cancelled && slips(look).length > 1

/** The hat with the fewest slips, not counting your own. */
function emptiest(look: Santa): Hat {
  const left = (h: Hat) => look[h].count - look[h].mine.length
  const least = Math.min(...HATS.map(left))
  const equal = HATS.filter((h) => left(h) === least)
  return equal[Math.floor(Math.random() * equal.length)]!
}

function mix<T>(things: T[]): T[] {
  const out = [...things]
  for (let i = out.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1))
    ;[out[i], out[j]] = [out[j]!, out[i]!]
  }
  return out
}

/** Who gets a slip from which hat, never their own. Or what is in the way. */
function plan(look: Santa): { deal: Record<Hat, Member[]> } | { wait: string } {
  const { joined, members } = look
  if (joined.count < 3) return { wait: 'At least three people have to join first.' }
  if (joined.all.length < joined.count) return { wait: 'Something is out of step. Start over to fix it.' }

  const gone = joined.all.some((j) => !members.some((m) => m.id === j.owner?.id))
  if (gone) return { wait: 'Someone who joined has left the server. Start over, so nobody buys for an empty chair.' }

  const people = (h: Hat) => mix(joined.all.filter((j) => j.hat === h).map((j) => j.owner!))
  const R = people('red'), G = people('green'), Y = people('gold')
  if (R.length !== look.red.count || G.length !== look.green.count || Y.length !== look.gold.count) {
    return { wait: 'Something is out of step. Start over to fix it.' }
  }

  // Every slip has to leave its hat, so no hat can hold more than half of them.
  const r = R.length, g = G.length, y = Y.length
  const full = [R, G, Y].find((p) => p.length * 2 > r + g + y)
  if (full) return { wait: `The hats are uneven. Ask ${full[0]!.name} to press “Change my wish” and save it again.` }

  // So many red slips go to the green people. The other numbers follow from it.
  const low = Math.max(0, g - y, r - y), high = Math.min(r, g, r + g - y)
  const redToGreen = low + Math.floor(Math.random() * (high - low + 1))
  const goldToRed = y - (g - redToGreen)
  const redToGold = r - redToGreen
  return {
    deal: {
      red: [...G.slice(0, redToGreen), ...Y.slice(0, redToGold)],
      green: [...R.slice(goldToRed), ...Y.slice(redToGold)],
      gold: [...G.slice(redToGreen), ...R.slice(0, goldToRed)],
    },
  }
}

// ───────────── Parts

const Wish = ({ words }: { words: string }) => (
  <Column>{words.split('\n').filter((l) => l.trim()).map((l, i) => <Text key={i}>{l}</Text>)}</Column>
)

function WishForm({ look, done }: { look: Santa; done?: () => void }) {
  const { me, organiser, joined, keep } = look
  const seat = joined.mine[0]
  const mine = HATS.flatMap((h) => look[h].mine.map((s) => ({ h, s })))[0]
  return (
    <Form
      ask={{ wish: WISH }}
      labels={{ wish: 'What do you wish for?' }}
      starts={{ wish: mine?.s.wish ?? '' }}
      says="Only the one who draws you sees this. On Christmas Eve, everyone does."
      check={({ wish }) => ({ ok: wish.trim() !== '', says: '' })}
      send={seat ? 'Save my wish' : 'Join'}
      does={({ wish }) => {
        const into = emptiest(look), words = wish.trim()
        if (mine) keep.remove(mine.h, mine.s.id)
        if (seat) keep.remove('joined', seat.id)
        keep.add('joined', { hat: into, to: organiser! })
        keep.add(into, { who: me, wish: words })
        keep.set('myWish', words)
        done?.()
      }}
    />
  )
}

/** Before the draw: join, change your mind, or draw the names. */
function Joining({ look }: { look: Santa }) {
  const { me, members, organiser, joined, keep } = look
  const [asking, setAsking] = useState<'' | 'wish' | 'draw'>('')
  const seat = joined.mine[0]
  const mine = HATS.flatMap((h) => look[h].mine.map((s) => ({ h, s })))[0]
  const inCharge = organiser?.id === me.id
  const ready = inCharge ? plan(look) : null
  const eve = nextChristmasEve(useNow('minute').getTime())

  return (
    <Column>
      <Text as="note">
        {inCharge ? 'You draw the names when everyone is in.' : `${organiser?.name} draws the names when everyone is in.`}
      </Text>

      <Text as="strong">{joined.count === 0 ? 'Nobody has joined yet' : `${joined.count} in so far`}</Text>
      {joined.count > 0 && <Text>{joined.who.map((m) => m.name).join(', ')}</Text>}

      {seat ? (
        <Column>
          <Text as="strong">You’re in. Your wish:</Text>
          <Wish words={mine?.s.wish ?? ''} />
          <Row>
            <Button does={() => setAsking('wish')}>Change my wish</Button>
            <Button does={() => {
              if (mine) keep.remove(mine.h, mine.s.id)
              keep.remove('joined', seat.id)
              keep.set('myWish', '')
            }}>Leave</Button>
          </Row>
        </Column>
      ) : <WishForm look={look} />}

      {ready && (
        <Column>
          <Text as="strong">When everyone is in</Text>
          <Row>
            <Button main={'deal' in ready} off={!('deal' in ready)} does={() => setAsking('draw')}>Draw names</Button>
            {'wait' in ready && <Text as="note">{ready.wait}</Text>}
          </Row>
        </Column>
      )}
      {(inCharge || !members.some((m) => m.id === organiser?.id)) && <StartOver look={look} />}

      {asking === 'wish' && (
        <Sheet title="Change my wish" close={() => setAsking('')}>
          <WishForm look={look} done={() => setAsking('')} />
        </Sheet>
      )}
      {asking === 'draw' && ready && (
        <Sheet title={`Draw names for ${joined.count} people?`} close={() => setAsking('')}
          says="After this, nobody can join, leave or change a wish.">
          <Text>{joined.who.map((m) => m.name).join(', ')}</Text>
          <Text>{`Everyone sees who had whom on ${when(eve)}. Nobody can open it before that, and the time can’t be changed.`}</Text>
          {joined.count === 3 && <Text color="amber">With only three people, each of you can work out the rest.</Text>}
          {'wait' in ready && <Text color="coral">{ready.wait}</Text>}
          <Row>
            <Button main off={!('deal' in ready)} does={() => {
              if (!('deal' in ready)) return
              for (const h of HATS) {
                if (!ready.deal[h].length) continue
                keep.shuffle(h, { again: true })
                keep.deal(h, ready.deal[h], 1)
              }
              keep.set('revealAt', nextChristmasEve(Date.now()))
              // A moment ahead, so that this press itself isn't too late.
              keep.set('drawnAt', Date.now() + 5000)
              setAsking('')
            }}>Draw names</Button>
            <Button does={() => setAsking('')}>Not yet</Button>
          </Row>
        </Sheet>
      )}
    </Column>
  )
}

/** After the draw: one name and one wish. */
function Drawn({ look }: { look: Santa }) {
  const { me, organiser, joined, revealAt, myWish } = look
  const [shown, setShown] = useState(false)
  const mine = slips(look).find((s) => s.owner?.id === me.id)
  return (
    <Column>
      <Text as="note">{`${joined.count} people are in. Everyone sees who had whom on ${when(revealAt ?? 0)}.`}</Text>
      {!mine ? <Text>The names are drawn, and you’re not in this one.</Text>
        : !shown ? (
          <Column>
            <Text>The names are drawn. Make sure nobody is looking at your screen.</Text>
            <Row><Button main does={() => setShown(true)}>Show who I’m buying for</Button></Row>
          </Column>
        ) : (
          <Column>
            <Text>You’re buying for</Text>
            <Row><Members of={[mine.who!]} /><Text as="big">{mine.who!.name}</Text></Row>
            <Text as="strong">Their wish</Text>
            <Wish words={mine.wish} />
            <Row><Button does={() => setShown(false)}>Hide it</Button></Row>
          </Column>
        )}
      {mine && myWish !== '' && <Text as="note">{`You wished for: ${myWish}`}</Text>}
      {organiser?.id === me.id && <StartOver look={look} />}
    </Column>
  )
}

function StartOver({ look }: { look: Santa }) {
  const [sure, setSure] = useState(false)
  if (!sure) return <Row><Button does={() => setSure(true)}>Start over</Button></Row>
  return (
    <Column>
      <Text color="coral">
        {look.drawnAt === null
          ? 'Start over? Everyone has to join again.'
          : 'Cancel this draw? Everyone has to join again and gets a new name. Some may have bought something already.'}
      </Text>
      <Row>
        <Button does={() => {
          if (look.drawnAt !== null) look.keep.set('cancelled', true)
          look.keep.newRound()
          setSure(false)
        }}>Yes, start over</Button>
        <Button does={() => setSure(false)}>No, keep it</Button>
      </Row>
    </Column>
  )
}

const Pairs = ({ look }: { look: Santa }) => (
  <Table
    heads={[<Text as="strong">Gave</Text>, <Text as="strong">To</Text>, <Text as="strong">Their wish</Text>]}
    rows={slips(look)
      .sort((a, b) => a.owner!.name.localeCompare(b.owner!.name))
      .map((s) => [<Text>{s.owner!.name}</Text>, <Text>{s.who!.name}</Text>, <Text>{s.wish}</Text>])}
  />
)

function Revealed({ look }: { look: Santa }) {
  const [sure, setSure] = useState(false)
  return (
    <Column>
      <Text as="big">Merry Christmas!</Text>
      <Text>This is who had whom.</Text>
      <Pairs look={look} />
      {!look.round.closed && (sure ? (
        <Row>
          <Text>Start the next one? You can still find this one with the arrows at the top.</Text>
          <Button does={() => { look.keep.newRound(); setSure(false) }}>Start the next one</Button>
          <Button does={() => setSure(false)}>Not yet</Button>
        </Row>
      ) : <Row><Button does={() => setSure(true)}>Next year’s Secret Santa</Button></Row>)}
    </Column>
  )
}

// ───────────── The app

app({
  name: 'Secret Santa',
  about: 'Join with a wish, draw names in secret, and see who had whom on Christmas Eve.',
  icon: '🎅',
  data,
  round: { every: 'manual', name: 'Secret Santa {n}' },
  posts: true,
  on: [{ when: at('revealAt'), post: 'It’s Christmas Eve! This is who had whom.', card: true }],

  line: (look) => (
    <Text as="note">
      {isOpen(look) ? 'See who had whom'
        : look.drawnAt !== null ? 'The names are drawn'
        : look.organiser ? `${look.joined.count} in so far`
        : 'Not started'}
    </Text>
  ),

  card: (look) => (
    <Column>
      <Text as="title">Secret Santa</Text>
      {isOpen(look) ? <Pairs look={look} />
        : <Text>{look.cancelled ? 'This draw was cancelled.' : look.drawnAt !== null ? 'The names are drawn.' : `${look.joined.count} in so far.`}</Text>}
    </Column>
  ),

  room: (look) => {
    const { organiser, drawnAt, round, me, keep } = look
    return (
      <Column>
        <Text as="title">Secret Santa</Text>
        {isOpen(look) ? <Revealed key="open" look={look} />
          : round.closed ? <Text key="closed">This one was cancelled. Use the arrows at the top to go to the newest.</Text>
          : drawnAt !== null ? <Drawn key="drawn" look={look} />
          : organiser ? <Joining key="joining" look={look} />
          : (
            <Column key="start">
              <Text>Everyone writes a wish, and each of you secretly buys for one other person.</Text>
              <Text as="note">Whoever starts it is the one who can draw the names. They won’t see who got whom.</Text>
              <Row><Button main does={() => keep.set('organiser', me)}>Start it, and I’ll draw the names</Button></Row>
            </Column>
          )}
      </Column>
    )
  },
})
