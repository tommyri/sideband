# Sharing and updating

An app is one file that ends in `.sideband`. There's no store and nothing to host.
You share it like a picture.

## Share

Press **Post in a channel** in the test room. Or make the file, and send it any way
you like:

```bash
node experiments/sideband-apps/sideband.mjs pack my-app
```

In a channel, the file becomes a card with three choices:

| | |
|---|---|
| **Try it** | Opens the app with pretend friends. Nothing is installed |
| **Install…** | Adds it to the server, for everyone |
| **Remix** | Gives you a copy of the code to change |

Nothing from a posted file runs until someone presses **Try it**.

## Install

Needs **Manage server**. Sideband first says what the app can do:

> **It can** keep shared data on this server: dishes, votes · hide some of it until
> its own rules open it · write messages in one channel you choose · add /dinner
>
> **It can't** read your messages, files or voice, use the internet, or see
> anything outside itself.

That list comes from your `data`, `posts` and `commands`. You don't write it, and
you can't leave anything out.

The server keeps its own copy, so the app still works if the message is deleted.

## Update

Install a newer file of the same app. Everyone gets it at once, and what it has
kept stays. If the new version can do something more, Sideband says so first.

An update is accepted when:

- it's **signed by you**. The first time you make an app, a key is made for you. It
  shows that a new version comes from the same person as the old one.
- it can **read what is kept**.

| You change | What happens |
|---|---|
| Views, words and commands | Always fine |
| A new list or value | Starts empty |
| A new field in a list | Make it `optional(…)`, because old things don't have it |
| A field is gone | It's removed from what is kept |
| A field gets another kind, or a tighter limit | Refused if something kept doesn't fit |

Someone who manages the server can **go back to the version before**, one step.

> Look after your key. In the test version it's `author.json` in
> `experiments/sideband-apps/.local`. Without it you can't update apps you've
> already shared. Don't give it to anyone.

## Remix

The file has the source in it, so anyone can see how your app works and make their
own. A remix is a new app with a new name in the system. It can never replace yours.

So don't put anything secret in your code. The file also has the `README.md`,
`package.json` and `AGENTS.md` from the app's folder.

## Remove

**Remove from this server** in the app's menu takes it away for everyone, with
everything it has kept. This can't be undone.
