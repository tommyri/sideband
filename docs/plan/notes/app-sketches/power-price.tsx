// A design sketch. The "sideband" SDK does not exist yet. See ../app-platform-sketches.md
import { app, Box, chart, Column, Path, Scene, Text, web } from 'sideband'
// Reads a web address on a schedule. The server fetches it, so there is no program to run.
interface Power { hours: { price: number; from: string }[] }
app({
  name: 'Power price',
  data: { price: web<Power>({ address: 'https://prices.example.com/today', every: '1 hour', key: 'Price service key' }) },
  line: ({ price }) => { const now = price.data?.hours[new Date().getHours()]; return now ? `${now.price.toFixed(2)} per kWh` : 'No price yet' },
  room: ({ price }) => {
    const hours = price.data?.hours ?? [], top = Math.max(1, ...hours.map((h) => h.price))
    return (
      <Column>
        <Scene title="Today" says={`Highest ${top.toFixed(2)}`} x={[0, 24]} y={[top, 0]}>
          {hours.map((h, i) => <Box key={h.from} x={i} w={0.8} h={h.price} fill={h.price > top * 0.8 ? '#e76f51' : '#2a9d8f'} says={`${h.from}: ${h.price}`} />)}
          <Path d={chart(hours.map((h, i) => [i, h.price] as const), 24, top)} line="#fff" />
        </Scene>
        {price.failed && <Text as="note">Couldn’t update. Showing the last known prices.</Text>}
      </Column>
    )
  },
})
