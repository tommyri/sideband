import { Circle, Path, type Color } from 'sideband'
// The sea is ordinary drawing code. Sideband knows nothing about oceans.

type Point = [number, number]
const shape = (points: Point[]) => 'M' + points.map(([x, y]) => `${x.toFixed(1)} ${y.toFixed(1)}`).join('L') + 'Z'
const block = (x: number, y: number, w: number, h: number) => `M${x} ${y}h${w}v${h}h${-w}Z`
const mix = (a: string, b: string, t: number) =>
  [0, 2, 4].map((i) => Math.round(parseInt(a.slice(i, i + 2), 16) * (1 - t) + parseInt(b.slice(i, i + 2), 16) * t).toString(16).padStart(2, '0')).join('')
const ramp = (stops: string[], t: number): Color => {
  const at = Math.min(Math.max(t, 0), 0.9999) * (stops.length - 1)
  return `#${mix(stops[Math.floor(at)]!, stops[Math.floor(at) + 1]!, at % 1)}`
}
const swell = (w: number, y: number, bottom: number, phase: number, height: number) => {
  const n = Math.max(24, Math.round(w / 14)), top: Point[] = []
  for (let i = 0; i <= n; i++) top.push([(w * i) / n, y + height * Math.sin((i * w) / n / 58 + phase) + height * 0.5 * Math.sin((i * w) / n / 23)])
  return shape([...top, [w, bottom], [0, bottom]])
}
/** The same numbers every time, so nothing jumps when the view is drawn again. */
const dice = (seed: number) => () => ((seed = (seed * 48271) % 2147483647) / 2147483647)

const WATER = ['3f9ea6', '277f93', '1b607d', '174866', '12324d', '0d2238', '0a1828']

export function Sea({ w, h, surface, evening }: { w: number; h: number; surface: number; evening?: boolean }) {
  const sky = evening ? ['26304f', '7a5673', 'e68b78'] : ['7db9cf', 'b9d9d6', 'fbe3bd']
  const deep = h - surface, big = h > 300, layers = big ? 15 : 7, floor = h * 0.055
  const roll = dice(214), between = (a: number, b: number) => a + roll() * (b - a)
  const times = (n: number) => Array.from({ length: n }, (_, i) => i)
  return [
    times(9).map((i) => <Path key={`sky${i}`} d={block(0, (surface * i) / 9, w, surface / 9 + 12)} fill={ramp(sky, i / 8)} />),
    <Circle key="sun" x={w * 0.61} y={surface * (evening ? 0.9 : 0.6)} r={surface * 0.23} fill="#ffdf9f" />,
    <Path key="islands" fill={evening ? '#594770' : '#6f9fae'} d={shape([[0, surface * 0.8], [w * 0.09, surface * 0.62], [w * 0.2, surface * 0.86], [w * 0.3, surface * 0.78], [w * 0.42, surface + 6], [0, surface + 6]])} />,
    times(layers).map((i) => <Path key={`water${i}`} d={swell(w, surface + (deep * i) / layers, h, i * 1.7, i ? 5 : 2.5)} fill={ramp(WATER, i / layers)} />),
    big && [[0.16, 60], [0.44, 96], [0.71, 70]].map(([x, spread], i) => (
      <Path key={`light${i}`} fade={0.06} fill="#d8fff2" d={shape([[w * x!, surface + 5], [w * x! + 26, surface + 5], [w * x! + 26 - spread!, surface + deep * 0.52], [w * x! - 40 - spread!, surface + deep * 0.52]])} />
    )),
    <Path key="reef" d={swell(w, h - floor * 1.7, h, 2, floor * 0.42)} fill="#0e2236" />,
    <Path key="floor" d={swell(w, h - floor, h, 0.6, floor * 0.25)} fill="#081320" />,
    big && times(9).map((i) => {
      const x = between(12, w - 12), top = between(38, 96)
      const stem = times(8).map((j): Point => [x + 5 * Math.sin(j / 1.7), h - 18 - (top * j) / 7])
      const back = stem.map(([a, b], j): Point => [a + 3.5 * (1 - j / 8), b]).reverse()
      return <Path key={`kelp${i}`} d={shape([...stem, ...back])} fill="#123a42" />
    }),
    big && times(26).map((i) => {
      const x = between(20, w - 20), y = between(surface + deep * 0.68, h - 60), s = between(0.7, 1.25)
      const body: Point[] = [[0, 2], [4, 0], [9, 1], [13, 5], [12, 8], [10, 5], [5, 4]]
      return <Path key={`krill${i}`} fade={0.45} fill="#f29a86" d={shape(body.map(([a, b]): Point => [x + a * s, y + b * s]))} />
    }),
    big && times(16).map((i) => <Circle key={`bubble${i}`} x={between(20, w - 20)} y={between(surface + 30, h - 100)} r={between(1, 2.8)} fill="#d8fff2" fade={0.22} />),
  ]
}

/** Dark water that hides everything below it. */
export const Murk = ({ w, h, top }: { w: number; h: number; top: number }) =>
  Array.from({ length: 7 }, (_, i) => <Path key={`murk${i}`} fade={0.42} fill="#0a1828" d={swell(w, top + i * (h > 640 ? 20 : 11), h, i * 2.1, 6)} />)
