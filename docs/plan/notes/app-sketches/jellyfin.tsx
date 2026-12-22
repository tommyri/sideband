// A design sketch. The "sideband" SDK does not exist yet. See ../app-platform-sketches.md
import { app, arrives, before, Button, Column, list, Members, moment, number, optional, Text, text, value, webhook } from 'sideband'
// News from outside becomes something to do together. Jellyfin sends it with jellyfin.handlebars.
app({
  name: 'Jellyfin',
  round: arrives('added'),
  data: {
    added: webhook({ id: text(), series: optional(text()), batch: text(), title: text(), season: optional(number()), episode: optional(number()) }, { once: 'id', group: 'batch', quiet: '10 minutes' }),
    starts: value(optional(moment()), { starts: undefined, change: 'anyone', lasts: 'round' }),
    going: list({}, { add: 'anyone', perMember: 1, remove: 'owner', lasts: 'round' }),
  },
  commands: { plan: { about: 'Plan a watch night', ask: { when: moment() }, does: ({ keep }, { when }) => { keep.set('starts', when); keep.add('going', {}) } } },
  on: [{ when: before('starts', '15 minutes'), post: 'Starting in 15 minutes' }],
  card: ({ added, starts, going, keep }) => {
    const first = added.all[0], episodes = added.all.filter((a) => a.episode !== undefined).length
    if (!first) return null
    return (
      <Column>
        <Text as="title">{first.title}</Text>
        {episodes > 0 && <Text as="note">{`Season ${first.season} · ${episodes} added`}</Text>}
        {starts && <Text>{`Watching ${starts.toLocaleString()}`}</Text>}
        <Members of={going.all.flatMap((g) => g.owner ?? [])} />
        {starts && going.mine.length === 0 && <Button main does={() => keep.add('going', {})}>I’m in</Button>}
      </Column>
    )
  },
})
