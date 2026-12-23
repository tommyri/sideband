# PROTOTYPE: Krillion in Sideband

Throwaway code that answers one question: **is this how Sideband Apps should work?**
It is not product code, and the look follows a design draft that has not been approved.

Run it from this folder, then open <http://localhost:5199>:

```bash
pnpm install && pnpm dev
```

It should run on any system with Node and pnpm. It only listens on this computer.

## What to try

1. Open **#krillion** before you have dived. You see who has, but not how deep.
2. **Add my dive**: paste, drop or choose your two screenshots, check the rounds, share.
3. **Catch**, then press someone's answer to talk about it.
4. In the yellow test room: see it as Noah, let Noah dive, jump to midnight, go back to an earlier dive.
5. **What I received** shows everything the server sent to that member.
6. Change `app/krillion.tsx` and save. The window updates. Break it, and the last working version stays.

**Use today's real date** starts an empty day for your real dive. It assumes dive 160 was on 22 December 2026.

## What is where

| Folder | What it is |
|---|---|
| `app/` | The Krillion app. Everything Krillion is here, and it only uses the `sideband` SDK. |
| `sdk/` | The SDK an app author sees (`sideband.d.ts`), and the isolated place the app runs in. |
| `host/` | Sideband's side: checks what the app returns and draws it. |
| `host/words.ts` | Reads the text in screenshots with small bundled models (PaddleOCR), the same on every system. |
| `server/` | A pretend server. It keeps the seals and sends each member only what they may see. |

## What is pretend

- The friends, their answers, the chat and the rest of the window. It runs in a browser, not in the desktop app.
- There is no sign-in. `?as=noah` is trusted, so the seals hold between members but not against someone who changes the address.
- The test room and the sample dives know the name `dives`. The rules and the drawing do not.

## What building it changed in the SDK

Not yet carried into `docs/plan`. The sketch there was too small for a good Krillion.

- `Form` needs `read` (words from pictures), `check` (live advice) and a refused change must leave the form open.
- `Tabs` needs a place for a button, and `Table` needs a marked column and cells you can press.
- A sealed chat (`chat: { opensWith }`) and a way to start a message about something (`discuss`).
- `shows: 'who'` as well as a count, or the morning view cannot show who has dived.
- A view must know its `size`, and movement should only play for changes you are there to see.
- `round` needs a name and a number, so Sideband can offer earlier rounds.
- Reading text in pictures must not depend on the operating system. Bundled models do it inside the window, at about 30 MB
  (15 MB runtime, 15 MB models). Checked on a Mac in Chromium and WebKit, not yet on Windows or Linux.
  This model does not know æ, ø or å, so the real feature needs a Latin-alphabet one.
