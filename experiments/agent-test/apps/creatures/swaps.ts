import type { Member, Thing } from 'sideband'
import { creatureOf } from './creatures'

// Who has what. It isn't kept anywhere, because it follows from three lists that
// nobody can change afterwards: the packs that were opened, the swaps people have
// offered, and the answers they got. That's also what makes a swap safe. An offer
// belongs to the one who made it and an answer to the one who gave it, and the
// server decides whose they are. So nobody can say yes for somebody else.

export type Pack = Thing<{ day: number; luck: number }>
export type Offer = Thing<{ give: string; want: string; to: Member | null }>
export type Answer = Thing<{ offer: string; yes: boolean }>
export interface Pet { id: string; kind: number; holder: string; day: number; finder: Member }
/** `gone`: one of the two creatures was swapped with someone else first. */
export type State = 'open' | 'done' | 'no' | 'withdrawn' | 'gone'
export interface Deal { id: string; from: Member; to: Member; give: Pet; want: Pet; state: State; at: number }

export function workOut(packs: Pack[], offers: Offer[], answers: Answer[]) {
  const pets = new Map<string, Pet>()
  for (const p of packs) if (p.owner) pets.set(p.id, { id: p.id, kind: creatureOf(p.luck), holder: p.owner.id, day: p.day, finder: p.owner })

  const deals = new Map<string, Deal>()
  /** The deals each creature is part of. */
  const about = new Map<string, Deal[]>()
  for (const o of offers) {
    const give = pets.get(o.give), want = pets.get(o.want)
    if (!o.owner || !o.to || !give || !want || o.owner.id === o.to.id) continue
    const deal: Deal = { id: o.id, from: o.owner, to: o.to, give, want, state: 'open', at: o.at }
    deals.set(o.id, deal)
    for (const pet of [give, want]) about.set(pet.id, [...(about.get(pet.id) ?? []), deal])
  }

  // Oldest first, so everybody's computer arrives at the same result.
  for (const a of answers) {
    const deal = deals.get(a.offer)
    if (!deal || !a.owner || deal.state !== 'open') continue
    if (a.owner.id === deal.from.id && !a.yes) { deal.state = 'withdrawn'; deal.at = a.at }
    if (a.owner.id !== deal.to.id) continue
    deal.at = a.at
    if (!a.yes) { deal.state = 'no'; continue }
    if (deal.give.holder !== deal.from.id || deal.want.holder !== deal.to.id) { deal.state = 'gone'; continue }
    deal.state = 'done'
    deal.give.holder = deal.to.id
    deal.want.holder = deal.from.id
    // Other offers for these two are over for good, also if they come back one day.
    for (const pet of [deal.give, deal.want]) for (const other of about.get(pet.id) ?? []) if (other.state === 'open' && other.at <= a.at) other.state = 'gone'
  }
  // An offer for something that wasn't theirs to begin with.
  for (const d of deals.values()) if (d.state === 'open' && (d.give.holder !== d.from.id || d.want.holder !== d.to.id)) d.state = 'gone'
  return { pets: [...pets.values()], deals: [...deals.values()] }
}
