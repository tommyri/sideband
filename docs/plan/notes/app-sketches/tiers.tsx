// A design sketch. The "sideband" SDK does not exist yet. See ../app-platform-sketches.md
import { app, Box, choice, Group, Label, list, member, Scene, text, value } from 'sideband'
// Drag things into tiers together and argue about it in voice.
const TIERS = ['S', 'A', 'B', 'C'] as const
app({
  name: 'Tier list',
  data: { things: list({ name: text({ max: 24 }), tier: choice(...TIERS, 'none') }, { add: 'anyone', change: 'anyone', remove: 'anyone' }), host: value(member(), { starts: { id: '', name: '' }, change: 'manager' }) },
  commands: { rank: { about: 'Add something to rank', ask: { name: text({ max: 24 }) }, does: ({ keep }, { name }) => keep.add('things', { name, tier: 'none' }) } },
  room: ({ things, keep }) => (
    <Scene title="Tier list" says={TIERS.map((t) => `${t}: ${things.all.filter((x) => x.tier === t).map((x) => x.name).join(', ') || 'empty'}`).join('. ')} x={[0, 1000]} y={[0, 600]}>
      {TIERS.map((t, i) => <Group key={t} id={t} y={i * 110}><Box w={1000} h={100} fill={['#ff7f7f', '#ffbf7f', '#ffff7f', '#7fff7f'][i]} fade={0.3} /><Label x={30} y={50} bold>{t}</Label></Group>)}
      {things.all.map((x) => {
        const row = TIERS.indexOf(x.tier as 'S'), n = things.all.filter((o) => o.tier === x.tier).indexOf(x)
        return <Group key={x.id} x={90 + n * 130} y={(row < 0 ? 4.4 : row) * 110 + 20} moves="travel" says={x.name} drag="free" drops={(_, on) => keep.edit('things', x.id, { tier: (on ?? 'none') as 'S' })}><Box w={120} h={60} round={8} fill="#222" /><Label x={60} y={30} color="#fff">{x.name}</Label></Group>
      })}
    </Scene>
  ),
})
