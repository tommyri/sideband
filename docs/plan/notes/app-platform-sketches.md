# Twelve small apps on paper

22 December 2026 · Design sketches for
[the app direction](app-platform-direction.md). No SDK exists yet, and every
name here can change.

The first version of this page had three apps, all our own ideas. The kit they
led to had special parts for cards, seats and daily rounds, and no way to keep a
plain shared list. This version starts from general parts instead.

| App | Lines | What it tries |
|---|---|---|
| [Quotes](app-sketches/quotes.tsx) | 20 | The plainest shared list, with hearts and a command |
| [Drawing wall](app-sketches/draw.tsx) | 19 | Free drawing, and seeing each other's pens |
| [Flappy fish](app-sketches/arcade.tsx) | 32 | A game with frames, keys and sound, and shared scores |
| [Tier list](app-sketches/tiers.tsx) | 18 | Dragging things together |
| [Pet](app-sketches/pet.tsx) | 23 | Something that ages while everyone is asleep |
| [Tabletop](app-sketches/tabletop.tsx) | 23 | A map, fair dice and the game master's secrets |
| [Power price](app-sketches/power-price.tsx) | 21 | Data from a web address, drawn as a chart |
| [Focus timer](app-sketches/focus.tsx) | 19 | An app only for you, beside chat |
| [Petty court](app-sketches/court.tsx) | 25 | A message put on trial, a jury and secret votes |
| [Jellyfin](app-sketches/jellyfin.tsx) and its [template](app-sketches/jellyfin.handlebars) | 27 | News from outside that becomes a plan |
| [Krillion](app-sketches/krillion.tsx) | 67 | A sealed daily result, read from pictures |
| [Crazy Eights](app-sketches/cards.tsx), using a [card package](app-sketches/card-kit.tsx) | 31 + 15 | A card game with no card features in Sideband |

[The SDK they share](app-sketches/sideband.d.ts) is about 140 lines of descriptions.

## What we learned

- **General parts are smaller.** Krillion went from about 220 lines to 67 and Crazy Eights
  from about 120 to 46, with its package. They also do a little less than before.
  Krillion has no recap picture or sealed chat, and Crazy Eights lets you sit down
  mid-game and doesn't refill an empty deck.
- **Special things can be ordinary code.** The card package is 15 lines that anyone could have
  written and shared. Turns are one shared value that says whose turn it is.
- **One set of rules covers all shared data.** Who can add, change, remove and
  see, when it opens and closes, and how often. The same rules serve a
  quote wall and a card game.
- **Nothing has to run at night.** The pet's hunger is worked out from the time it was
  last fed. The server only posts at set times.
- **Keep the rules strict by default.** The first draft let a player invent a card, and
  told everyone how many secrets existed. Now a pile can only be filled from
  the deck, and hidden things aren't counted unless the author asks.

## Who checks what

App code doesn't run on the server, so there are two kinds of rule.

| Rule | Example | Who checks it |
|---|---|---|
| **Promises about data** | It's your turn. It's your card. The answers are still sealed | The server. A changed app can't break these |
| **The rules of the game** | Only a heart or an 8 can be played | Every member's device |

Someone with a modified client could play a card that doesn't fit, or save a
score they didn't earn. Other devices can flag the card, but not the score. That suits
friends. It doesn't suit prizes or strangers, and the guide must say so.

[Some ideas need more than this](app-platform-ideas.md#trusted-rules).

Everyone in a round must use the same version of an app, so an update waits for
the next round.

## What we ran

| Check | Result |
|---|---|
| Type-check all twelve against the shared SDK | Passes |
| Open all twelve | They open. Jellyfin is empty until news arrives |
| Main actions in nine apps | Work. The pet, power price and focus timer were only opened |
| Fake dice, a second heart, an invented card, another player's card | All refused |
| Krillion's reader on two real screenshots | Score 175 and all seven rounds correct |
| Sealed dives, the jury's evidence, the game master's notes | Not in what others receive |
| 60 card games with two to four players | No hidden card seen in 3,479 moves. 58 games finished, and two reached the 600-move limit |
| Up to 400 moving shapes from an isolated app | 60 pictures a second on one Mac |

**What this doesn't prove.** The engine was a small throwaway with no real server,
network or clock, so daily rounds and closing times weren't tried. Nothing was
drawn on screen except the moving shapes. Nobody but us has used these parts.

## Lessons from the three real cases

- **Krillion needs a review step.** Recognized text has small mistakes. A total that
  doesn't add up catches a missing screenshot without knowing the game.
- **Jellyfin may need only a template.** Its webhook plugin can
  [post a custom one](https://github.com/jellyfin/jellyfin-plugin-webhook/blob/master/Jellyfin.Plugin.Webhook/Destinations/Generic/GenericClient.cs).
  Posters sit at private addresses that Sideband won't fetch from, so they need
  a helper. A failed send isn't tried again.
- **Cards need new identities after every shuffle.** Otherwise someone could
  recognize one.

## Decisions this raises

1. **Can a shared dive be corrected?** We suggest words yes, points no, marked
   as edited.
2. **What happens when a player leaves mid-game?** We suggest that their cards stay
   hidden and theirs until the round ends.
3. **Is a text-only Jellyfin card good enough at first?** We suggest yes.
