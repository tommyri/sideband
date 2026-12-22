// A design sketch. The "sideband" SDK does not exist yet. See ../app-platform-sketches.md
import { app, Button, Circle, Column, every, moment, Path, Scene, Text, useNow, value } from 'sideband'
// A pet that gets hungry even while everyone is asleep. Nothing runs: hunger is just time.
app({
  name: 'Bjarne',
  data: { fed: value(moment(), { starts: new Date(0), change: 'anyone' }) },
  line: ({ fed }) => (Date.now() - +fed > 864e5 ? 'Bjarne is hungry' : 'Bjarne is happy'),
  on: [{ when: every({ day: '18:00' }), post: 'Has anyone fed Bjarne today?' }],
  room: ({ fed, keep }) => {
    const hours = (+useNow('minute') - +fed) / 36e5, happy = Math.max(-1, 1 - hours / 12)
    return (
      <Column>
        <Scene title="Bjarne" says={happy > 0 ? 'Bjarne is smiling' : 'Bjarne looks sad'} x={[0, 200]} y={[0, 200]} color="#8ecae6">
          <Circle x={100} y={100} r={70} fill="#a47148" moves="ambient" />
          <Circle x={75} y={85} r={7} fill="#000" /><Circle x={125} y={85} r={7} fill="#000" />
          <Path d={`M70 125 Q100 ${125 + happy * 25} 130 125`} line="#000" thick={4} moves="emphasis" />
        </Scene>
        <Text as="note">{hours > 1e4 ? 'Never fed' : `Fed ${Math.round(hours)} hours ago`}</Text>
        <Button main does={() => keep.set('fed', new Date())}>Feed Bjarne</Button>
      </Column>
    )
  },
})
