// Pretend friends. The prompts are from dive 160.
export const members = [
  { id: 'mina', name: 'Mina' },
  { id: 'owen', name: 'Owen' },
  { id: 'jules', name: 'Jules' },
  { id: 'you', name: 'Alex' },
  { id: 'noah', name: 'Noah' },
]
export const prompts = [
  'Name a dessert with a one-word name', 'Name a fictional couple', 'Name a publicly traded company', 'Name a living bird smaller than a chicken',
  'Name a TV show where the main character is a teenager', 'Name something that has layers', 'Name one of the world’s 100 most populous cities',
]
type Round = [string, number]
const dive160: Record<string, Round[]> = {
  mina: [['Pavlova', 30], ['Shrek and Fiona', 30], ['Adyen', 85], ['Robin', 30], ['Skam', 85], ['Onion', 10], ['Lagos', 30]],
  owen: [['Brownie', 10], ['Jason and Lucia', 30], ['Apple', 10], ['Sparrow', 30], ['Euphoria', 30], ['Lasagna', 10], ['Tokyo', 10]],
  jules: [['Clafoutis', 85], ['Wall-E and Eve', 30], ['Nel', 85], ['Wryneck', 100], ['Daria', 30], ['Sediment', 85], ['Dhaka', 30]],
  noah: [['Tiramisu', 10], ['Ross and Rachel', 30], ['Spotify', 30], ['Wren', 30], ['Heartstopper', 30], ['Plywood', 100], ['Delhi', 10]],
}
const TIERS = [10, 10, 30, 30, 30, 85, 85, 100]
/** A friend's dive. Later days have the member's own prompts and made-up answers. */
export function sampleDive(who: string, number: number, known: string[]) {
  let seed = number * 31 + who.length * 7 + who.charCodeAt(0)
  const roll = () => ((seed = (seed * 48271) % 2147483647) / 2147483647)
  const rounds = number === 160 && dive160[who]
    ? dive160[who]!.map(([answer, points], i) => ({ prompt: prompts[i]!, answer, points }))
    : Array.from({ length: 7 }, (_, i) => ({ prompt: known[i] || `Prompt ${i + 1}`, answer: `Pretend answer ${i + 1}`, points: TIERS[Math.floor(roll() * TIERS.length)]! }))
  return { dive: number, score: rounds.reduce((s, r) => s + r.points, 0), rounds }
}
export const answersChat = [
  { who: 'mina', at: '08:14', text: '85 for Skam. I’ll take it.', about: 4 },
  { who: 'owen', at: '08:42', text: 'I said Apple. We don’t talk about it.' },
  { who: 'jules', at: '11:07', text: 'There it is! One in a krillion.', about: 3 },
  { who: 'mina', at: '11:09', text: 'What even is a wryneck?' },
]
export const general = [
  { who: 'owen', at: '21:30', text: 'Anyone up for a round later?' },
  { who: 'mina', at: '21:41', text: 'Give me ten minutes.' },
]
/** The words in two real screenshots, for trying the form without any at hand. */
const line = (x: number, y: number, text: string) => ({ x, y, text })
const log: [string, string, string, number][] = [
  ['NAME A DESSERT WITH A ONE-WORD NAME', '', 'No answer', 0], ['NAME A FICTIONAL COUPLE', 'Jason and Lucia', '1,204 other players chose this', 30],
  ['NAME A PUBLICLY TRADED COMPANY', 'Zaptec', '30 other players chose this', 85], ['NAME A LIVING BIRD SMALLER THAN A CHICKEN', 'Sparrow', '76,745 other players chose this', 30],
  ['NAME A TV SHOW WHERE THE MAIN CHARACTER IS A TEENAGER 11,000+', 'Hannah Montana', '11,749 other players chose this', 10], ['NAME SOMETHING THAT HAS LAYERS', 'Lasagna', '58,909 other players chose this', 10],
  ['NAME ONE OF THE WORLD’S 100 MOST POPULOUS CITIES', 'Tokyo', '60,315 other players chose this', 10],
]
export const samplePictures = (number: number) => [
  [line(0.7, 0.03, `DIVE #${number} COMPLETE`), line(0.03, 0.11, '175'), line(0.26, 0.17, '-1,750m')],
  log.flatMap(([prompt, answer, others, points], i) => { const y = 0.05 + i * 0.137; return [line(0.14, y, prompt), ...(answer ? [line(0.14, y + 0.03, answer)] : []), line(0.14, y + 0.07, others), line(0.91, y + 0.03, String(points))] }),
]
