# Two tests of the app plan

23 December 2026 · Behind the changes to [the Apps plan](../07-sideband-apps.md) that day.

We built a throwaway version of Sideband Apps and asked two questions. The test code
isn't on `main`. Everything ran on one Mac. **Windows and Linux are not tested.**

## Can a coding agent build an app from our docs alone?

**Yes.** Four agents got one ordinary request each, the docs and the kit, and no example
apps. All four built what was asked. We then played each app as four people against
the real rules. None has been used by a real group.

| App | Time | What went wrong |
|---|---|---|
| Collect and swap creatures | 6 to 8 minutes | A changed Sideband can choose its creature, open packs for other days and fill the list so nobody gets more |
| Secret Santa | 6 to 8 minutes | With a changed Sideband, the organiser can read every wish and choose every pair. A cancelled draw still posts on Christmas Eve |
| Draw and guess | 6 to 8 minutes | The one who draws must confirm a right guess. A changed Sideband can give itself points between turns |
| A daily question, with streaks | About 3 minutes | A changed Sideband can fake its own streak. Someone technical can work out tomorrow's question |

The first three agents each wrote their own fake server to test with. We then added a
command that plays an app as four people. The fourth agent used it, wrote nine tests
and didn't get stuck. It was a different app, so the times can't be compared directly.

**What we learned**

- Good docs and commands are enough. They are part of the product, not an extra.
- The agents knew about most of the cheating and wrote it down. They couldn't prevent
  it, because the rules had no way to say it. That is ours to fix.
- Nobody could see anything that the rules said was hidden. The holes are in what
  people can *change*.

### What would have closed each hole

On paper. None of this is built.

| Hole | What the server must do |
|---|---|
| Choosing your own creature or dice roll | Draw the number itself, in a field that nobody can fill in |
| Opening packs for other days | Stamp the day itself |
| Filling a list so nobody gets more | One a day, by the server's day, and a limit for each member |
| Reading wishes and choosing pairs | Deal so that nobody gets their own, without showing the pile to whoever starts it |
| Confirming a right guess yourself | Compare the guess with the secret |
| Points between turns | Let nobody in while the turn is empty |
| Taking back your half of a trade | Swap both things at once, when both have said yes |
| Faking a streak | Count who took part in each round |
| Knowing tomorrow's question | Pick it when the day starts |
| A cancelled draw that posts | Stop the posts of a cancelled round |

## Can Sideband show a web page that anyone wrote?

**Yes on this Mac, but only in a view of its own, with the network cut and Sideband
ready to kill it.** A hostile page tried about 50 ways out.

| | Inside Sideband's own page | In a view of its own |
|---|---|---|
| Reaching the network | A name lookup got out, which can carry a secret | Nothing got out |
| A page that never stops working | **All of Sideband stands still** | Sideband doesn't notice |
| A page that takes 1 GB of memory | Taken from Sideband | Its own process, gone when closed |

- The usual page rules don't stop everything. WebRTC and early connections had to be
  switched off with private macOS settings.
- Closing a stuck view doesn't stop it. Its process has to be killed.
- There is no memory limit. Sideband has to measure.
- It was fast: 20,000 spinning cubes at 55 to 60 pictures a second, after a first click.
  Before the click, the system holds it to 30.
- Showing several views in one window is still marked as unfinished in Tauri 2.12.7.
  We didn't test keyboard focus, resizing, screen readers or Sideband's menus on top.
