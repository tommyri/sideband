# Can an AI agent build a Sideband app from the docs alone?

Tested 23 December 2026. Three agents got one ordinary request each, our docs and the kit. They got no example apps and none of our own test tools. Afterwards each app was played by four people against the real rules, and then attacked the way a changed Sideband could. None of them has run in the full Sideband app.

**Answer: yes. All three built what was asked, in 6 to 8 minutes and with no errors from `check`.** What went wrong afterwards was mostly ours, not theirs.

| App | Works | Went wrong |
| --- | --- | --- |
| [Creatures](apps/creatures): a pack a day, collect, swap | Packs, collections and swaps. Nobody can say yes for someone else | **No second pack, ever** (our bug 1, now fixed: the same app works). A changed Sideband can choose its creature, open packs for other days, and fill the book so nobody gets more |
| [Secret Santa](apps/secret-santa) | Nobody draws themselves. Pairs stay hidden until 18:00 on Christmas Eve, and nobody can move the time | A cancelled draw still posts on Christmas Eve (our gap 2). A changed Sideband lets **the organiser** read all wishes and choose all pairs before the draw |
| [Sketch](apps/sketch): draw and guess | Turns, guesses and score. The word is never sent to the others | The one who draws has to confirm a right guess. A changed Sideband can give itself points between turns |

The agents warned about nearly all of the cheating themselves. Secret Santa's was described as milder than it is.

Pictures from the first round: [Creatures](pictures/creatures.jpg), [Secret Santa](pictures/secret-santa.jpg), [Sketch](pictures/sketch.jpg).

## What to fix, most important first

**1, 2, 3 and 6 were fixed the same evening.** 4 and 5 change the rules and belong in the plan.

1. **Fixed. Bug: `every: 'day'` never reached day 2** unless the app also set `on`. The docs showed it without, twice. Sideband now counts from the day the app was installed.
2. **Fixed. A way to play an app from the command line.** All three agents wrote their own fake server from the docs, which took most of their time and couldn't find bug 1. There is now a `play` command. It shows screens as text, not as pictures.
3. **Fixed. `new` never ended.** It went on as `dev`, so an agent waited forever. All three found `--only` by reading the source. `new` now finishes and shows the `dev` command.
4. **Rules that the server should offer**, because apps can't make them safe alone:
   - a number that must be drawn by the server (`roll` can be replaced by any number)
   - one a day, by the server's clock
   - deal so that nobody gets their own, without anyone seeing the cards first
   - compare a guess with a secret, without sending the secret
   - agree on a trade
   - `{ only: … }` lets anyone in while the value is empty. That's how Sketch's points can be faked
5. **Timed posts in a round that was cancelled** should be possible to stop.
6. **Fixed. Questions the docs didn't answer:** whether changes in one press happen in order, whether `closes` works on a value, what a closed round still does, whether `deal` follows `perMember` (it doesn't), how tall a scene is in a column, whether a form empties after sending, and what is left of someone who has gone. `data.md` and `sideband.d.ts` also disagreed on `member()`.

## Second round: a new agent, after the fixes

It was asked for [a daily question](apps/daily-question): everyone answers, nobody sees the others' answers first, people add their own questions, and streaks are counted. Same rules as before: only the docs and the kit.

**It was done in about 3 minutes, and nothing hung.** It wrote no fake server. It ran `check` twice and `play` five times, and its nine tests also pass on the final rules. They cover secret answers, a changed Sideband, midnight and 62 days in a row. ([Picture](pictures/daily-question.jpg))

It found more for us:

- **Fixed:** the clock in `play` went on from one test to the next, although the docs said it didn't. This cost it the most time.
- **Fixed:** a script couldn't go back to an old round. Now there is `visit`.
- **Fixed in the docs:** what happens to old rounds, when a list fills up, and that someone who never answers never sees the answers.
- **For the plan: pick one from a list each day.** The server can't, so the app works it out from the day number. Someone technical could work out tomorrow's question.
- **For the plan: streaks can be faked** by a changed Sideband. That's the same as gap 4.

A security review of our own code the same evening found that someone could get past a rule by naming another round, or by moving something into a list that was closed. Both are fixed, with tests.

## Run it

```bash
node experiments/agent-test/play.mjs
```

```bash
node experiments/sideband-apps/sideband.mjs play experiments/agent-test/apps/daily-question
```

It needs `cargo build -p ss-apps --bins` first.
