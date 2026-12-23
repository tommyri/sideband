# Creatures

Open one pack a day, collect all 24 creatures, and swap with each other.

- **Pack**: one creature a day. A new pack is ready at midnight, server time.
  Missed days don't add up.
- **Collections**: everybody's creatures. Press one to see how rare it is and who
  has it, and to ask for a swap.
- **Swaps**: offers to you and from you. Creatures change hands only when the
  other one presses **Swap**. After that it can't be undone, except by swapping back.

| | Creatures | Chance in a pack |
|---|---|---|
| Common | 10 | 58% |
| Uncommon | 7 | 26.6% |
| Rare | 4 | 12.8% |
| Legendary | 3 | 2.6%, about one in 38 |

## If you change it

- `creatures.tsx` has the creatures and how they're drawn. Add new ones **at the
  end** and never reorder them or change a `share`: people keep a number, and it
  has to keep meaning the same creature.
- `swaps.ts` works out who has what, from packs, offers and answers that nobody
  can change. Changing it can change what people own.
- There is room for 5,000 packs, 5,000 offers and 5,000 answers. Eight people who
  open one every day fill the packs in about 20 months. Before that, add a second
  list in an update. Nothing is lost when it's full, but no more packs open.
