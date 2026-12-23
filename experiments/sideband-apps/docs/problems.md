# When something goes wrong

## While you build

These come from `dev` and `check`, and are shown above your app.

| Message | What to do |
|---|---|
| This needs Node 25 or newer. | Update Node. `node --version` shows what you have |
| app.tsx has to call app({ … }) once. | The file must call `app`. Look for a mistake further up that stops it |
| Call app() once. | There are two. Only one is allowed |
| An app can only use files in its own folder, not … | Copy the file into the app's folder |
| data can’t be called “round”: Sideband uses that name. | Choose another name. The same goes for `me`, `members`, `keep` and `size` |
| submitted(answer) doesn't match anything in data. | The name is spelled differently in `data` |
| roundEnds() needs a round. | Add `round` to the app |
| Add posts: true to the app before it can write in a channel. | Add it. You use `post`, `postCard` or a post in `on` |
| every() takes a time such as every('20:00'). | Two numbers with a colon, from `'00:00'` to `'23:59'` |

These come from `play`:

| Message | What to do |
|---|---|
| … can't press “Join”. There is: … | The name is different, or it isn't there for that person now. The message lists what is |
| The form can't be sent without “…” | Numbers, times and choices must be filled in |
| It took more than a minute, so it was stopped. | A loop that never ends, in the app or in `play.mjs` |

## While it runs

| Message | What to do |
|---|---|
| Change things when someone presses something, not while drawing. | You wrote `does={keep.add(…)}`. Write `does={() => keep.add(…)}` |
| …() only works while drawing. | Use it at the top of a view or a part, not in `does` |
| Something that isn’t a component was used as one. | Often a name that isn't imported |
| The view has too many parts. | Draw less. See [limits](limits.md#drawing) |
| The app took too long, so it was stopped. | A loop that never ends, or far too much work in one picture |

## When the server says no

The member sees these. Nothing was saved.

| Message | The rule |
|---|---|
| It's not yours to change right now. | [`change` or `remove`](rules.md#who-may-do-what) |
| You can't add to this right now. | `add` |
| You've already added yours. | `perMember: 1` |
| You can only have 3 of these. | `perMember: 3` |
| You've already added that one. | `once` |
| Everything in “cards” must belong to someone, because it has a limit for each member. | `perMember` or `once`. Don't use `{ unowned: true }` there, or give something to nobody |
| This has closed. | `closes` |
| This round has closed. | It belongs to an earlier [round](rounds-and-time.md) |
| There is no such round. | A round that hasn't been |
| There's no more room here. | `limit` |
| Things only get to “table” by being moved there. | `from` |
| You can't deal from this right now. | `change`. Only managers can deal [if you don't say](rules.md#shuffling-and-dealing) |
| There aren't enough left to deal. | Shuffle with `{ again: true }`, or deal fewer |
| That isn't there any more. | Someone else was faster, or this member can't see it |
| … is outside the allowed range. | `min` or `max` |
| That text is too long. | `max` |
| This app has no more room. | It has kept [8 MB](limits.md#what-it-keeps) |

## It doesn't do what I thought

**Everyone sees the secret.** You left it out of the drawing, but there's no `see`.
Or `see` is `submitted(…)`, and you're looking as someone who has answered.

**The app says nobody has answered, but they have.** Hidden things aren't mentioned
unless you add [`shows`](rules.md#what-others-can-tell).

**The post came once and never again.** Things in `on` happen
[once in a round](rounds-and-time.md#things-that-happen-by-themselves). Add one.

**The data is gone this morning.** With `every: 'day'`, data starts empty. Use
[`lasts: 'forever'`](rounds-and-time.md#what-lasts).

**Things jump instead of gliding.** Use the same `key` each time, such as `id`. The
number in the list isn't the same thing after someone leaves.

**A list is empty right after `keep.add`.** The new data comes with the next
picture. Work with what you just added instead.

**The update is refused.** Something kept doesn't fit the new version.
[What you can change](sharing.md#update)
