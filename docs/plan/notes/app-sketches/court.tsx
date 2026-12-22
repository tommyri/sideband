// A design sketch. The "sideband" SDK does not exist yet. See ../app-platform-sketches.md
import { app, at, Button, choice, Column, list, member, members, moment, optional, Text, text, value } from 'sideband'
// Petty court: put a message on trial. The jury votes in secret, and only the jury sees the evidence.
app({
  name: 'Petty court',
  data: {
    charge: value(text({ max: 500 }), { starts: '', change: 'anyone' }),
    ends: value(optional(moment()), { starts: undefined, change: 'anyone' }),
    evidence: list({ words: text({ max: 500 }), jury: members() }, { add: 'anyone', see: { listed: 'jury' } }),
    votes: list({ verdict: choice('guilty', 'innocent') }, { add: 'anyone', perMember: 1, see: { owner: true, everyone: at('ends') }, shows: 'count', closes: at('ends') }),
    accused: value(optional(member()), { starts: undefined, change: 'anyone' }),
    outbursts: list({ words: text({ max: 80 }) }, { add: 'anyone', pace: '1 minute' }),
  },
  commands: {
    sue: { about: 'Put this message on trial', message: true, ask: { words: text(), who: member() }, does: ({ keep }, { words, who }) => { keep.set('charge', words); keep.set('accused', who); keep.set('ends', new Date(Date.now() + 864e5)); keep.tell(who, 'You are on trial.') } },
  },
  room: ({ charge, votes, evidence, accused, keep }) => (
    <Column>
      <Text as="title">{charge ? `${accused?.name} is on trial for: “${charge}”` : 'The court is quiet'}</Text>
      {evidence.all.map((e) => <Text key={e.id}>{e.words}</Text>)}
      <Text>{`${votes.count} votes`}</Text>
      {charge && votes.mine.length === 0 && (['guilty', 'innocent'] as const).map((verdict) => <Button key={verdict} does={() => keep.add('votes', { verdict })}>{verdict}</Button>)}
    </Column>
  ),
})
