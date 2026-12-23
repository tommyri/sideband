import { Box, Circle, Group, Path, type Color } from 'sideband'

// Every creature there is: how rare it is, and how it's drawn.

export type Rarity = 'Common' | 'Uncommon' | 'Rare' | 'Legendary'
export const RARITIES: Record<Rarity, { stars: number; color: Color; tile: Color }> = {
  Common: { stars: 1, color: '#5d6f69', tile: '#f6f1e4' },
  Uncommon: { stars: 2, color: '#1d7a5c', tile: '#d9f2e4' },
  Rare: { stars: 3, color: '#2f5fb8', tile: '#d8e6fb' },
  Legendary: { stars: 4, color: '#9a5a00', tile: '#ffe7ad' },
}

// ---------- A small set of brushes. The middle of a creature is 0, 0 and it is about 100 wide.
interface Stroke { d?: string; r?: number; x: number; y: number; turn?: number; fill?: Color; line?: Color; thick?: number; face?: boolean }
const INK = '#22302d'
const dot = (x: number, y: number, r: number, fill: Color): Stroke => ({ x, y, r, fill })
const oval = (x: number, y: number, rx: number, ry: number, fill: Color, turn = 0): Stroke =>
  ({ x, y, turn, fill, d: `M${-rx} 0 A${rx} ${ry} 0 1 0 ${rx} 0 A${rx} ${ry} 0 1 0 ${-rx} 0Z` })
const cut = (d: string, fill: Color): Stroke => ({ x: 0, y: 0, d, fill })
const pen = (d: string, line: Color, thick = 3): Stroke => ({ x: 0, y: 0, d, line, thick })
/** Details that a shadow doesn't show. */
const face = (...s: Stroke[]): Stroke[] => s.map((one) => ({ ...one, face: true }))
const eyes = (x: number, y: number, gap: number, r = 5) =>
  face(...[-gap, gap].flatMap((g) => [dot(x + g, y, r, INK), dot(x + g + r * 0.35, y - r * 0.35, r * 0.38, '#ffffff')]))
const smile = (x: number, y: number, w = 7) => face(pen(`M${x - w} ${y} Q${x} ${y + w} ${x + w} ${y}`, INK, 2.5))
const cheeks = (x: number, y: number, gap: number, fill: Color = '#ff9d8f') => face(oval(x - gap, y, 5, 3.5, fill), oval(x + gap, y, 5, 3.5, fill))

export interface Creature { name: string; rarity: Rarity; share: number; about: string; art: Stroke[] }

/**
 * A pack holds a number from 1 to 1,000, and each creature has a `share` of those
 * numbers, in this order. People keep the number, so NEVER reorder this list,
 * remove anything or change a share: creatures people own would turn into others.
 * To add creatures, put them at the end. OUTCOMES then grows by itself, and
 * everything that was found before stays what it is.
 */
export const CREATURES: Creature[] = [
  // ---------- Common: 10 × 58
  { name: 'Mossbun', rarity: 'Common', share: 58, about: 'Naps so long that things grow on it.', art: [
    oval(-14, -30, 8, 22, '#5c9a52', -10), oval(14, -30, 8, 22, '#5c9a52', 10), ...face(oval(-14, -29, 4, 15, '#f3b6a8', -10), oval(14, -29, 4, 15, '#f3b6a8', 10)),
    oval(0, 12, 36, 32, '#76b565'), ...face(oval(0, 24, 20, 17, '#cfe5b4'), oval(-24, -2, 7, 4, '#5c9a52', -30), oval(25, 2, 6, 4, '#5c9a52', 30)),
    oval(-16, 43, 12, 6, '#5c9a52'), oval(16, 43, 12, 6, '#5c9a52'), ...eyes(0, 4, 14), ...smile(0, 12, 5), ...cheeks(0, 13, 23) ] },
  { name: 'Puddlepip', rarity: 'Common', share: 58, about: 'Turns up after rain. Leaves when it’s dry.', art: [
    oval(-14, 43, 11, 5, '#2f7fb0'), oval(14, 43, 11, 5, '#2f7fb0'), cut('M0 -46 C8 -26 36 -8 36 14 A36 30 0 0 1 -36 14 C-36 -8 -8 -26 0 -46Z', '#58b4de'),
    ...face(oval(-20, 2, 5, 11, '#b9e4f5', 25), oval(0, 30, 18, 9, '#8fd2ee')), ...eyes(0, 10, 13, 6), ...smile(0, 19, 6), ...cheeks(0, 20, 22) ] },
  { name: 'Toastail', rarity: 'Common', share: 58, about: 'Its tail is warm. Nobody knows why.', art: [
    cut('M14 40 C52 44 54 4 40 -12 C30 -26 12 -18 18 -4 C24 4 32 0 30 -6 C40 8 34 24 14 24Z', '#b86b34'), oval(-6, 22, 23, 24, '#d98a48'),
    cut('M-32 -16 L-28 -42 L-14 -28Z M20 -16 L16 -42 L2 -28Z', '#b86b34'), oval(-6, -12, 26, 21, '#d98a48'), ...face(oval(-6, 28, 13, 15, '#f8dfb8'), oval(-6, -5, 15, 10, '#f8dfb8')),
    oval(-18, 44, 10, 5, '#b86b34'), oval(6, 44, 10, 5, '#b86b34'), ...eyes(-6, -14, 11), ...face(oval(-6, -7, 3.5, 2.5, INK)), ...smile(-6, -4, 4) ] },
  { name: 'Nubbin', rarity: 'Common', share: 58, about: 'Says it’s not a potato. Is a potato.', art: [
    pen('M2 -28 Q0 -38 4 -44', '#5c9a52', 4), oval(-6, -43, 10, 5, '#76b565', 20), oval(14, -44, 10, 5, '#8bc873', -20),
    cut('M-26 -20 C-10 -36 22 -32 31 -8 C40 16 30 42 2 43 C-28 44 -40 24 -36 4 C-35 -8 -33 -14 -26 -20Z', '#c79b62'), oval(-14, 45, 8, 4, '#a67b45'), oval(16, 44, 8, 4, '#a67b45'),
    ...face(oval(-22, 22, 4, 2.5, '#a67b45', 20), oval(22, 24, 3, 2, '#a67b45'), oval(16, -18, 4, 2.5, '#a67b45', 20)), ...eyes(-1, 2, 12), ...smile(-1, 12, 6), ...cheeks(-1, 12, 21, '#e88f74') ] },
  { name: 'Fernip', rarity: 'Common', share: 58, about: 'Has eaten your houseplant. Is sorry.', art: [
    ...[38, 22, 6].flatMap((x, i) => [oval(x, 40, 4, 6, '#4b7f35'), dot(x, 24 - i * 2, 15 + i * 2, i % 2 ? '#a5d15a' : '#83bb45')]),
    pen('M-26 -20 Q-30 -36 -40 -38 M-10 -21 Q-8 -36 2 -40', '#4b7f35', 3), dot(-40, -38, 4, '#ffb35a'), dot(2, -40, 4, '#ffb35a'),
    dot(-18, 4, 26, '#a5d15a'), oval(-24, 40, 5, 6, '#4b7f35'), oval(-8, 40, 5, 6, '#4b7f35'), ...eyes(-19, 0, 10, 5.5), ...smile(-19, 10, 6), ...cheeks(-19, 10, 18) ] },
  { name: 'Snorkle', rarity: 'Common', share: 58, about: 'Late to everything, happy to be there.', art: [
    pen('M-32 6 L-38 -20 M-22 6 L-20 -22', '#e2b98f', 5), dot(-38, -22, 7, '#e2b98f'), dot(-20, -24, 7, '#e2b98f'), ...eyes(-29, -23, 9, 4),
    cut('M-44 14 C-46 -4 -16 -4 -14 12 L-10 26 L44 32 Q50 42 40 43 L-28 43 Q-42 42 -44 14Z', '#e2b98f'), dot(12, 6, 29, '#c65f7b'),
    ...face(pen('M12 6 q5 -6 9 1 q3 10 -9 12 q-16 0 -17 -14 q1 -18 19 -19 q20 2 21 21', '#f5b3c0', 5)), ...smile(-31, 15, 5) ] },
  { name: 'Bumblum', rarity: 'Common', share: 58, about: 'Too round to fly. Flies.', art: [
    oval(-14, -28, 13, 20, '#d4eef2', -28), oval(16, -28, 13, 20, '#d4eef2', 28), cut('M34 6 L48 12 L34 20Z', INK), oval(0, 12, 38, 29, '#ffca45'),
    ...face(cut('M4 -17 Q15 12 4 41 L14 39 Q26 12 14 -15Z M24 -11 Q33 12 24 35 L31 29 Q41 12 31 -5Z', '#4a3a2a')), ...eyes(-16, 8, 9, 5), ...smile(-16, 17, 5), ...cheeks(-16, 18, 15),
    pen('M-22 -14 Q-28 -28 -36 -26 M-10 -17 Q-10 -30 -2 -32', INK, 2.5) ] },
  { name: 'Wobblet', rarity: 'Common', share: 58, about: 'Cannot be hurried, or held.', art: [
    pen('M-22 8 q-8 12 0 20 q6 8 -2 16 M-7 8 q-7 14 0 22 q5 8 0 16 M8 8 q8 12 0 22 q-5 8 1 16 M23 8 q8 12 1 20 q-6 8 2 14', '#c78be0', 6),
    cut('M-37 10 C-40 -54 40 -54 37 10 Q28 18 18 10 Q9 18 0 10 Q-9 18 -18 10 Q-28 18 -37 10Z', '#e2b0f2'), ...face(oval(-18, -22, 6, 10, '#f8e4fd', 35)), ...eyes(0, -8, 12), ...smile(0, 0, 5), ...cheeks(0, 1, 21) ] },
  { name: 'Pebblet', rarity: 'Common', share: 58, about: 'You’ve probably stepped over one.', art: [
    oval(-22, 40, 9, 7, '#8a9b6c'), oval(20, 40, 9, 7, '#8a9b6c'), oval(-34, 12, 17, 15, '#a5b784'), cut('M-26 34 C-30 -8 -8 -30 10 -28 C36 -26 46 6 42 34Z', '#8a939c'),
    ...face(cut('M0 -14 L16 -18 L26 -4 L12 6 L-4 0Z', '#a9b2ba'), cut('M-12 14 L2 10 L8 24 L-10 28Z M20 12 L34 8 L36 24 L20 26Z', '#737c85')), ...eyes(-37, 9, 7, 4), ...smile(-37, 17, 4) ] },
  { name: 'Chirrup', rarity: 'Common', share: 58, about: 'Knows one song. It’s four hours long.', art: [
    pen('M-8 36 V46 M10 36 V46', '#d9822b', 4), cut('M26 14 L50 2 L46 24Z', '#d65f4f'), oval(0, 6, 34, 33, '#ee7a68'), cut('M-6 -26 Q-14 -44 0 -46 Q-2 -38 6 -44 Q12 -36 8 -26Z', '#d65f4f'),
    ...face(oval(-4, 18, 22, 19, '#fde3cf'), oval(22, 10, 10, 17, '#d65f4f', -15)), ...eyes(-6, -5, 13), ...face(cut('M-14 3 L2 3 L-6 13Z', '#ffb93d')) ] },
  // ---------- Uncommon: 7 × 38
  { name: 'Octopurr', rarity: 'Uncommon', share: 38, about: 'Eight arms, and still wants yours.', art: [
    pen('M-24 14 Q-46 20 -40 38 M-14 20 Q-26 34 -18 44 M0 22 V45 M14 20 Q26 34 18 44 M24 14 Q46 20 40 38', '#7b4fb5', 9),
    cut('M-30 -18 L-30 -46 L-10 -34Z M30 -18 L30 -46 L10 -34Z', '#7b4fb5'), oval(0, -6, 34, 31, '#9a6cd4'), ...eyes(0, -6, 13, 6), ...face(cut('M-3 2 H3 L0 5Z', '#ffb3c7'), pen('M-8 7 Q-4 11 0 6 Q4 11 8 7', INK, 2.5), pen('M-24 3 L-40 0 M-24 7 L-39 10 M24 3 L40 0 M24 7 L39 10', '#e5d5fa', 2)) ] },
  { name: 'Prickelina', rarity: 'Uncommon', share: 38, about: 'Loves hugs. Has never had one.', art: [
    pen('M-20 8 H-38 V-10 M20 0 H38 V-18', '#3f8f5b', 14), cut('M-22 34 V-14 A22 24 0 0 1 22 -14 V34Z', '#54ab6e'), cut('M-28 28 H28 L22 47 H-22Z', '#c8693f'),
    ...face(pen('M-12 -26 v7 M12 -26 v7 M-15 16 v7 M15 16 v7 M0 18 v6', '#cdebc4', 2.5)), ...[0, 72, 144, 216, 288].map((a) => dot(8 * Math.sin(a * Math.PI / 180), -40 - 8 * Math.cos(a * Math.PI / 180), 6, '#ff8fb0')), dot(0, -40, 4.5, '#ffd45e'),
    ...eyes(0, -6, 10), ...smile(0, 3, 6), ...cheeks(0, 4, 16) ] },
  { name: 'Glowgub', rarity: 'Uncommon', share: 38, about: 'Afraid of the dark. Brings a lamp.', art: [
    pen('M-4 -24 Q-10 -48 -32 -40', '#2c5871', 4), dot(-34, -36, 13, '#fff3b0'), dot(-34, -36, 8, '#ffd84d'), cut('M26 8 L48 -12 Q42 8 48 30Z', '#2c5871'), oval(0, 10, 36, 30, '#3d7b99'), cut('M-4 -18 Q12 -36 24 -14Z', '#2c5871'),
    ...face(cut('M-34 16 Q-14 38 8 20 Q-12 24 -34 16Z', '#173441'), cut('M-26 19 l4 8 l4 -6Z M-14 22 l4 7 l4 -7Z M-2 22 l3 5 l4 -7Z', '#ffffff')), ...face(dot(-14, 2, 9, '#ffffff'), dot(-16, 3, 5, INK), oval(20, 14, 6, 10, '#2c5871', -20)) ] },
  { name: 'Hootle', rarity: 'Uncommon', share: 38, about: 'Wide awake. Has questions.', art: [
    cut('M-32 -14 L-34 -44 L-10 -32Z M32 -14 L34 -44 L10 -32Z', '#6d4c35'), oval(0, 8, 34, 37, '#8a6345'), oval(-32, 14, 9, 23, '#6d4c35', 10), oval(32, 14, 9, 23, '#6d4c35', -10), oval(-11, 45, 8, 4, '#f0a63a'), oval(11, 45, 8, 4, '#f0a63a'),
    ...face(oval(0, 26, 20, 17, '#e9cfa6'), pen('M-10 22 q5 5 10 0 q5 5 10 0 M-5 31 q5 5 10 0', '#a77c55', 2.5), dot(-14, -9, 15, '#f7e8cb'), dot(14, -9, 15, '#f7e8cb'), dot(-13, -9, 9, '#ffb93d'), dot(13, -9, 9, '#ffb93d')), ...eyes(0, -9, 13, 5.5), ...face(cut('M-5 -2 H5 L0 9Z', '#e08a2a')) ] },
  { name: 'Mushroo', rarity: 'Uncommon', share: 38, about: 'Appears in rings. Won’t discuss it.', art: [
    oval(-11, 44, 9, 5, '#cdb592'), oval(11, 44, 9, 5, '#cdb592'), cut('M-20 0 H20 Q26 42 0 42 Q-26 42 -20 0Z', '#f4e6cc'), cut('M-44 4 C-44 -56 44 -56 44 4 Q0 14 -44 4Z', '#d8453f'),
    ...face(oval(-20, -18, 9, 8, '#fff4e4'), oval(8, -30, 8, 6, '#fff4e4'), oval(26, -10, 7, 6, '#fff4e4'), oval(0, -8, 5, 4, '#fff4e4')), ...eyes(0, 20, 9), ...smile(0, 28, 5), ...cheeks(0, 28, 15) ] },
  { name: 'Quillow', rarity: 'Uncommon', share: 38, about: 'A pillow with opinions.', art: [
    cut('M-22 38 L-24 14 L-34 -2 L-20 -4 L-24 -24 L-8 -16 L-2 -38 L10 -20 L26 -34 L28 -14 L46 -18 L40 2 L50 10 L42 20 L48 34 L34 38Z', '#5b5470'), cut('M-46 22 C-36 0 -10 -4 0 12 C10 28 2 42 -14 42 C-30 42 -38 32 -46 22Z', '#f2d5b3'),
    ...face(pen('M4 -14 l3 -9 M20 -6 l6 -9 M30 12 l9 -4 M16 12 l6 -7', '#8a82a3', 3)), oval(-12, 44, 8, 4, '#d3ad83'), oval(24, 42, 8, 5, '#d3ad83'), dot(-46, 21, 5, INK), ...eyes(-21, 15, 8, 4.5), ...smile(-26, 26, 6), ...cheeks(-14, 27, 6) ] },
  { name: 'Batterby', rarity: 'Uncommon', share: 38, about: 'Hangs around. Upside down, mostly.', art: [
    cut('M-14 -4 C-26 -32 -44 -28 -50 -20 Q-42 -12 -48 6 Q-38 2 -34 16 Q-26 8 -14 22Z M14 -4 C26 -32 44 -28 50 -20 Q42 -12 48 6 Q38 2 34 16 Q26 8 14 22Z', '#40507e'), cut('M-20 -14 L-22 -42 L-4 -28Z M20 -14 L22 -42 L4 -28Z', '#5a6ca3'), oval(0, 6, 25, 29, '#5a6ca3'), oval(-8, 37, 5, 6, '#40507e'), oval(8, 37, 5, 6, '#40507e'),
    ...face(oval(0, 18, 14, 14, '#aab6dc')), ...eyes(0, -5, 10, 6), ...smile(0, 5, 6), ...face(cut('M-5 7 l2 6 l3 -5Z M5 7 l-2 6 l-3 -5Z', '#ffffff')), ...cheeks(0, 4, 18) ] },
  // ---------- Rare: 4 × 32
  { name: 'Frostag', rarity: 'Rare', share: 32, about: 'Where it walks, it snows a little.', art: [
    pen('M-12 -18 Q-20 -30 -32 -34 M-20 -28 L-20 -46 M-26 -32 L-42 -44 M12 -18 Q20 -30 32 -34 M20 -28 L20 -46 M26 -32 L42 -44', '#8fd8f2', 5), oval(-30, -8, 12, 6, '#9fb9d6', 20), oval(30, -8, 12, 6, '#9fb9d6', -20),
    cut('M-22 -10 C-20 -26 20 -26 22 -10 C24 10 14 28 0 30 C-14 28 -24 10 -22 -10Z', '#c3d8ec'), cut('M-26 46 C-26 26 -14 22 0 26 C14 22 26 26 26 46Z', '#9fb9d6'), ...face(cut('M-14 26 L-7 38 L0 28 L7 38 L14 26 Q0 32 -14 26Z', '#ffffff'), oval(0, 16, 10, 9, '#ffffff'), oval(0, 12, 5, 4, '#3a5f8a'), pen('M0 -20 V-10 M-5 -17 L5 -12 M5 -17 L-5 -12', '#ffffff', 2)), ...eyes(0, -2, 12), ...cheeks(0, 8, 16, '#a8b8f0') ] },
  { name: 'Emberkit', rarity: 'Rare', share: 32, about: 'Purrs like a campfire.', art: [
    cut('M22 36 C52 34 50 6 38 -10 C40 4 30 4 32 -14 C18 2 34 14 20 24Z', '#ffb33d'), oval(0, 26, 22, 20, '#e8532f'), cut('M-32 -4 L-30 -40 L-12 -26 Q-6 -46 2 -48 Q0 -36 12 -26 L30 -40 L32 -4Z', '#e8532f'), oval(0, -4, 32, 24, '#f26b3a'), oval(-12, 44, 9, 5, '#c23d20'), oval(12, 44, 9, 5, '#c23d20'),
    ...face(cut('M-6 -26 Q-8 -36 2 -42 Q0 -34 7 -26 Q0 -20 -6 -26Z', '#ffd45e'), cut('M-26 -14 L-26 -30 L-16 -22Z M26 -14 L26 -30 L16 -22Z', '#ffd45e'), oval(0, 30, 11, 12, '#ffd45e')), ...eyes(0, -5, 14, 6), ...face(cut('M-3 3 H3 L0 6Z', '#7c1f10'), pen('M-7 8 Q-3 12 0 7 Q3 12 7 8', INK, 2.5)), ...cheeks(0, 5, 23, '#ffc27a') ] },
  { name: 'Stormoth', rarity: 'Rare', share: 32, about: 'Count the seconds after it flaps.', art: [
    cut('M-6 -10 C-20 -46 -50 -40 -48 -16 C-47 2 -28 8 -8 6Z M6 -10 C20 -46 50 -40 48 -16 C47 2 28 8 8 6Z', '#3f4f9e'), cut('M-6 4 C-34 6 -40 30 -26 40 C-14 44 -6 26 -4 14Z M6 4 C34 6 40 30 26 40 C14 44 6 26 4 14Z', '#5b70cf'),
    ...face(cut('M-32 -30 L-22 -18 L-29 -16 L-18 -2 L-36 -14 L-29 -17Z M32 -30 L22 -18 L29 -16 L18 -2 L36 -14 L29 -17Z', '#ffe14d'), dot(-22, 26, 5, '#ffe14d'), dot(22, 26, 5, '#ffe14d')), pen('M-5 -24 Q-10 -42 -22 -46 M5 -24 Q10 -42 22 -46', '#c9d1f7', 4), oval(0, 12, 11, 27, '#e7eafc'), dot(0, -14, 15, '#f7f8ff'), ...face(pen('M-9 12 Q0 17 9 12 M-9 22 Q0 27 9 22', '#a9b5ea', 3)), ...eyes(0, -14, 7, 4.5), ...smile(0, -7, 4) ] },
  { name: 'Crystoad', rarity: 'Rare', share: 32, about: 'Grew a jewel. Won’t stop mentioning it.', art: [
    cut('M-16 -14 L-22 -34 L-12 -46 L-2 -32 L-4 -12Z', '#ff8fd0'), cut('M-4 -12 L-2 -38 L8 -50 L18 -36 L14 -12Z', '#f35fb5'), cut('M12 -12 L20 -30 L30 -34 L32 -20 L24 -8Z', '#ffb5e2'), oval(-34, 34, 14, 10, '#2f8f86', -15), oval(34, 34, 14, 10, '#2f8f86', 15), oval(0, 18, 40, 26, '#45b3a6'), dot(-22, -8, 12, '#45b3a6'), dot(22, -8, 12, '#45b3a6'),
    ...face(oval(0, 30, 26, 12, '#c9f0e2'), cut('M-12 -46 L-12 -16 L-20 -33Z M8 -50 L8 -14 L-1 -37Z', '#ffd9f0'), dot(-22, -9, 8, '#ffffff'), dot(22, -9, 8, '#ffffff')), ...eyes(0, -8, 21, 5), ...face(pen('M-22 12 Q0 26 22 12', INK, 3)), ...cheeks(0, 14, 30) ] },
  // ---------- Legendary: 10, 10 and 6
  { name: 'Moonwhale', rarity: 'Legendary', share: 10, about: 'Swims the sky when nobody is looking.', art: [
    cut('M32 6 C34 -10 28 -20 22 -26 Q36 -28 40 -16 Q46 -28 52 -22 Q50 -4 42 10Z', '#38408f'), cut('M-48 8 C-48 -20 -20 -28 2 -20 C20 -14 30 -2 42 0 C42 26 18 40 -10 38 C-34 36 -48 26 -48 8Z', '#4a55b8'), oval(-4, 36, 9, 14, '#38408f', 35), cut('M-14 -48 A14 14 0 1 0 0 -28 A11 11 0 1 1 -14 -48Z', '#ffe28a'),
    ...face(cut('M-47 14 C-30 24 -4 26 18 26 C4 38 -10 38 -14 38 C-34 36 -46 26 -47 14Z', '#c8d2ff'), pen('M-36 24 Q-20 30 -4 30 M-28 31 Q-18 34 -8 34', '#97a4ea', 2), ...[[-6, -8], [10, 2], [22, 8], [-20, -14], [4, 14]].map(([x, y]) => dot(x!, y!, 2, '#ffe28a')), dot(-28, 4, 5, INK), dot(-26.5, 2.5, 2, '#ffffff'), pen('M-42 13 Q-36 18 -30 14', INK, 2.5)) ] },
  { name: 'Solmane', rarity: 'Legendary', share: 10, about: 'Morning starts when it wakes up.', art: [
    cut(Array.from({ length: 24 }, (_, i) => { const a = i * Math.PI / 12, r = i % 2 ? 36 : 50; return `${i ? 'L' : 'M'}${(r * Math.sin(a)).toFixed(1)} ${(-r * Math.cos(a)).toFixed(1)}` }).join(' ') + 'Z', '#ff9d2e'), dot(0, 0, 36, '#ffc93d'), dot(-19, -20, 8, '#f0a83a'), dot(19, -20, 8, '#f0a83a'), oval(0, 2, 26, 24, '#ffe6a3'),
    ...face(oval(0, 11, 12, 9, '#fff8e3'), cut('M-5 4 H5 L0 9Z', '#a34a12'), pen('M-7 13 Q-3 17 0 12 Q3 17 7 13', INK, 2.5), pen('M0 -20 V-12 M-7 -18 L-4 -12 M7 -18 L4 -12', '#ff9d2e', 3)), ...eyes(0, -3, 12, 5), ...cheeks(0, 7, 19) ] },
  { name: 'Old Fjordwyrm', rarity: 'Legendary', share: 6, about: 'Older than the map. Likes biscuits.', art: [
    pen('M-26 -20 C-26 44 2 50 6 22 C10 -8 34 -4 34 22 C34 38 44 40 48 28', '#1f8f82', 17), cut('M4 6 L10 -14 L18 -2Z M22 -4 L34 -18 L36 2Z M-16 8 L-6 0 L-14 -8Z M-16 26 L-4 20 L-13 12Z', '#ffb93d'), cut('M-20 -36 L-8 -50 L-10 -30Z M-32 -38 L-28 -52 L-20 -36Z', '#ffb93d'), cut('M-50 -16 C-50 -26 -38 -40 -24 -38 C-10 -36 -10 -14 -20 -8 C-32 -4 -50 -4 -50 -16Z', '#2bb3a3'),
    ...face(pen('M-26 0 C-24 32 -4 38 0 22 M12 14 Q18 2 26 14', '#a8ecd9', 4), pen('M-46 -12 Q-36 -7 -27 -12', INK, 2.5), dot(-46, -20, 1.8, INK), dot(-29, -25, 5.5, '#ffffff'), dot(-30, -24, 3.4, INK), pen('M-36 -33 L-24 -31', '#176b61', 3), pen('M-42 -8 Q-44 4 -50 4 M-34 -6 Q-34 8 -40 10', '#e8fbf5', 3)) ] },
]

/** How many outcomes a pack has. */
export const OUTCOMES = CREATURES.reduce((sum, c) => sum + c.share, 0)

const NUMBERS = CREATURES.flatMap((c, i) => Array.from({ length: c.share }, () => i))
/** Which creature a pack's number stands for. */
export const creatureOf = (luck: number) => NUMBERS[Math.round(luck) - 1] ?? 0

/** One creature with its middle at `x`, `y`. As a `shadow`, you only see its outline. */
export function Art({ of, x, y, scale = 1, shadow }: { of: number; x: number; y: number; scale?: number; shadow?: Color }) {
  const strokes = CREATURES[of]!.art.filter((s) => !shadow || !s.face)
  return (
    <Group x={x} y={y} scale={scale}>
      {strokes.map((s, i) => {
        const { d, r, face: _, ...rest } = s
        const paint = shadow ? { ...(rest.fill && { fill: shadow }), ...(rest.line && { line: shadow }) } : {}
        return d ? <Path key={i} {...rest} {...paint} d={d} /> : <Circle key={i} {...rest} {...paint} r={r ?? 1} />
      })}
    </Group>
  )
}

const STAR = 'M0 -6 L1.8 -2 L6 -1.7 L2.8 1.2 L3.8 5.5 L0 3.2 L-3.8 5.5 L-2.8 1.2 L-6 -1.7 L-1.8 -2Z'
/** One to four stars in a row, around `x`. */
export const Stars = ({ of, x, y, scale = 1 }: { of: Rarity; x: number; y: number; scale?: number }) =>
  Array.from({ length: RARITIES[of].stars }, (_, i) => (
    <Path key={i} x={x + (i - (RARITIES[of].stars - 1) / 2) * 13 * scale} y={y} scale={scale} d={STAR} fill={RARITIES[of].color} />
  ))

const EDGE = Array.from({ length: 21 }, (_, i) => [-100 + i * 10, i % 2 ? 140 : 132] as const)
const FOIL = `M${EDGE.map(([x, y]) => `${x} ${-y}`).join(' L')} L${[...EDGE].reverse().map(([x, y]) => `${x} ${y}`).join(' L')}Z`

/** The unopened pack, 200 by 280, with its middle at 0, 0. */
export const Packet = () => [
  <Path key="foil" d={FOIL} fill="#f0604f" />,
  <Box key="top" x={-100} y={-126} w={200} h={20} fill="#c9402f" />,
  <Box key="low" x={-100} y={106} w={200} h={20} fill="#c9402f" />,
  <Circle key="sun" x={0} y={0} r={76} fill="#ffcf5c" />,
  <Path key="shine" d="M-88 -100 L-66 -100 L-82 100 L-88 100Z" fill="#ffffff" fade={0.25} />,
  <Path key="paw" d="M0 -8 C20 -8 36 14 30 30 C24 42 10 34 0 34 C-10 34 -24 42 -30 30 C-36 14 -20 -8 0 -8Z" fill="#8a2f3a" />,
  <Path key="toes" d={[oval(-38, -12, 10, 14, INK), oval(-14, -32, 10, 15, INK), oval(14, -32, 10, 15, INK), oval(38, -12, 10, 14, INK)]
    .map((t) => t.d!.replace(/^M(\S+) 0/, (_, left) => `M${Number(left) + t.x} ${t.y}`).replace(/ (-?\d+) 0(?= A|Z)/g, (_, right) => ` ${Number(right) + t.x} ${t.y}`)).join(' ')} fill="#8a2f3a" />,
]
