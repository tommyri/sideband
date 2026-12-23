# Safety and trust

Friends run code from friends. This is what keeps that safe, and what it can't do.

## For people who use apps

**An app can't get out.** It runs alone, with nothing but plain JavaScript. It
can't use the network, read files, see your messages or reach other apps. An app
that hangs is stopped.

**An app can't pretend to be Sideband.** It stays in its own space, and what it
writes in a channel has the app's name.

**Someone chose it.** Only a member with **Manage server** can install one, after
seeing what it can do.

**A signature says who, not whether.** It shows that an update comes from the same
person as before. It doesn't show that the app is nice.

## Secrets

When a rule in [`see`](rules.md#who-may-see-it) says no, the server doesn't send
it. That's true for everyone, including moderators, administrators and the owner.
There's no button to look early.

Two honest limits:

- **Whoever runs the server** has its database. They could read what's in it, like
  they could with messages.
- **A manager can change a time** if your rule lets them. In
  [Friday dinner](guides/friday-dinner/README.md) that opens the votes early, but for
  everyone at once.

## What is checked where

The server checks what you wrote in `data`: who may add, change and see, how many,
from where and until when. It also draws every roll, shuffle and deal.

The server **doesn't** know what your code means. It doesn't know that a column
holds six discs, or that a word has to be in the dictionary. Your code checks that
on each member's computer. Someone who changed their own Sideband could get around
it.

| Good for | Not good for |
|---|---|
| Games among friends | Prizes and money |
| Votes in a group that trusts each other | Votes where someone gains from cheating |
| Keeping a surprise | Real secrets, such as passwords |

You can often move a check into the rules:

| Instead of checking in your code that… | Write |
|---|---|
| it's their turn | `add: { only: 'turn' }` |
| they've only answered once | `perMember: 1` |
| the card came from the deck | `from: 'deck'` |
| it isn't too late | `closes: at('closes')` |

Five things a changed Sideband can do today, that we want to fix before apps are
released:

- Rewrite a card in its own hand, because
  [one rule covers both](rules.md#shuffling-and-dealing).
- Add things that belong to nobody, past `perMember` and `once`. Where it counts,
  ignore things without an `owner`.
- Start a new round, also when your app doesn't show the button.
- Send a number of its own where your app sends `roll()`. The server draws honest
  rolls, but doesn't know that a field must be one.
- Look at a pile and choose who gets what, if it's someone your rules let deal.
  They can deal everything to themselves, read it, and give it away one by one.

The day your app sends is also only a number. `once: 'day'` gives one for each
day, but someone could send a day that hasn't come.

## For people who build apps

- Hide with rules, never by leaving something out of the drawing.
- Keep only what you need. Everything in `data` is on someone's server.
- Your source is in the file. Don't put anything secret there.
- Tokens and webhook addresses are passwords. They don't belong in an app, in chat
  or in a picture of your screen.
