// A design sketch. The "sideband" SDK does not exist yet. See ../app-platform-sketches.md
import { app, Button, Circle, Column, moment, number, optional, personal, play, Scene, Text, useNow, voice } from 'sideband'
// Only for me: a focus timer beside chat that pauses the moment a friend joins voice.
app({
  name: 'Focus',
  for: 'me',
  data: { until: personal(optional(moment()), { starts: undefined }), done: personal(number(), { starts: 0 }), voice: voice() },
  beside: ({ until, done, voice, keep }) => {
    const left = until ? Math.max(0, (+until - +useNow('second')) / 1000) : 0
    if (until && left === 0) play('bell.wav')
    return (
      <Column>
        <Scene title="Focus" says={`${Math.ceil(left / 60)} minutes left`} x={[-50, 50]} y={[-50, 50]}><Circle r={45 * (left / 1500)} fill="#e63946" /></Scene>
        <Text>{voice.here.length > 0 ? `${voice.here[0]?.name} is in voice` : `${done} sessions`}</Text>
        <Button main does={() => keep.set('until', new Date(Date.now() + 15e5))}>Start 25 minutes</Button>
      </Column>
    )
  },
})
