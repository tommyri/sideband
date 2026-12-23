# Working with an AI agent

An app is one file with a small, typed toolbox, so AI agents are good at them.
You describe, it writes, and you see the result in Sideband as it saves.

1. Make an app, and keep `dev` running while you work:

   ```bash
   node experiments/sideband-apps/sideband.mjs new my-idea
   ```

   ```bash
   node experiments/sideband-apps/sideband.mjs dev my-idea
   ```

2. Open the app's folder in your agent. It has an `AGENTS.md` that explains the
   rules of the kit and where the types are.
3. Say what you want, and who may see what:

   > Build an app where each of us guesses how many beans are in the jar. Nobody
   > sees the others' guesses before they've guessed. When everyone has, show who
   > was closest. Follow AGENTS.md, and play it as several people before you say
   > it's done.

4. The agent can [play the app](testing.md#play-it-from-a-script) as four people,
   and try to cheat. It can't see how it looks. Open the [test room](testing.md)
   and do that yourself.

## What to look at yourself

An agent can make something that looks right and isn't. Look at three things:

- **The rules.** Read `data` aloud. Is something secret hidden with `see`, or only
  left out of the drawing? **What they get** in the test room gives the answer.
- **The back door.** Can someone answer, look and change their answer?
- **Real people.** One person, nobody, eight people, a narrow window.

The agent works on your computer with your rights. The app doesn't, but the agent
does, so treat it as you usually would.
