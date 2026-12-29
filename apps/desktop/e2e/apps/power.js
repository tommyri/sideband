// The price of power tomorrow, as a chart. A chart is no special part: it is
// boxes, lines and words.
const [LEFT, RIGHT, TOP, BASE] = [46, 502, 26, 158]
const high = (price) => BASE - ((BASE - TOP) * price) / 180
const hour = (i) => `${String(i).padStart(2, '0')}:00`

app({
  view: ({ prices, where }) => {
    const step = (RIGHT - LEFT) / prices.length
    // The three hours in a row that cost least.
    const sum = (i) => prices[i] + prices[i + 1] + prices[i + 2]
    const best = prices.slice(2).reduce((least, _, i) => (sum(i) < sum(least) ? i : least), 0)
    const cheapest = `Cheapest from ${hour(best).slice(0, 2)} to ${hour(best + 3).slice(0, 2)}`
    if (where === 'line') return { text: cheapest }
    const most = prices.indexOf(Math.max(...prices))
    const scene = {
      title: 'Power tomorrow',
      says: `${cheapest}. Most expensive at ${hour(most)}, ${prices[most]} øre.`,
      shows: [0, 0, 518, 190],
      color: '#12343a',
      scene: [
        [0, 60, 120, 180].flatMap((price) => [
          { box: [RIGHT - LEFT, 1], x: LEFT, y: high(price), fill: '#d5f2ea', fade: 0.14 },
          { label: price, x: 38, y: high(price), as: 'note', align: 'right', color: '#b9d3d1' },
        ]),
        {
          box: [3 * step, BASE - TOP + 6],
          x: LEFT + best * step,
          y: TOP - 6,
          fill: '#8ce5cb',
          fade: 0.14,
        },
        prices.map((price, i) => ({
          id: hour(i),
          box: [step - 4, BASE - high(price)],
          round: 4,
          x: LEFT + i * step + 2,
          y: high(price),
          fill: price < 50 ? '#7fe0c0' : price < 120 ? '#ffcf70' : '#ff8f7a',
          says: `${price} øre`,
          more: hour(i),
        })),
        [0, 6, 12, 18].map((i) => ({
          label: hour(i),
          x: LEFT + i * step - 2,
          y: BASE + 16,
          as: 'note',
          align: 'left',
          color: '#b9d3d1',
        })),
      ].flat(2),
    }
    const words = [
      { text: cheapest, as: 'title' },
      { text: 'Tomorrow, in øre for each kWh.', as: 'note' },
    ]
    const week = { button: 'See the week', does: 'week' }
    if (where === 'room') return [{ row: [{ text: cheapest, as: 'strong' }, week] }, scene]
    return [scene, { row: [{ column: words }, week] }]
  },
  actions: { week: () => [] },
})
