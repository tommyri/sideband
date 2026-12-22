// A design sketch. The "sideband" SDK does not exist yet. See ../app-platform-sketches.md
import { Box, Group, Label, type Keep, type List, type Member } from 'sideband'
// Not part of Sideband. An ordinary package, built from the public pieces, that anyone could have written.
export interface Card { suit: string; rank: string }
export const deck: Card[] = ['♥', '♠', '♦', '♣'].flatMap((suit) => ['A', '2', '3', '4', '5', '6', '7', '8', '9', '10', 'J', 'Q', 'K'].map((rank) => ({ suit, rank })))
export const left = (cards: List<Card>) => cards.hidden.filter((c) => !c.owner).length
export const held = (cards: List<Card>, by: Member) => [...cards.hidden, ...cards.mine].filter((c) => c.owner?.id === by.id).length
export const after = (players: Member[], now: Member) => players[(players.findIndex((p) => p.id === now.id) + 1) % players.length]!
export const deal = (keep: Keep<any>, key: string, to: Member[], each: number) => { keep.shuffle(key); keep.deal(key, to, each) }
export const Face = ({ card, x, y, turn, does }: { card: Card; x: number; y: number; turn?: number; does?: () => void }) => (
  <Group x={x} y={y} turn={turn} says={`${card.rank} ${card.suit}`} does={does} moves="travel">
    <Box w={70} h={100} round={8} fill="#fff" line="#ccc" />
    <Label x={35} y={50} color={'♥♦'.includes(card.suit) ? '#c1121f' : '#111'} bold>{`${card.rank}${card.suit}`}</Label>
  </Group>
)
