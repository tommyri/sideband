# Limits

Most apps never meet these.

## The app

| | |
|---|---|
| Size of the file | 4 MB |
| Name | 40 characters |
| Things in `data` | 30 |
| Commands | 20, with names of up to 24 characters |
| Things in `on` | 20 |
| Apps on a server | 50 |

## What it keeps

| | |
|---|---|
| Everything together | 8 MB on the server |
| Things in a list | 2,000, or up to 5,000 if you ask with `limit` |
| A text | 2,000 characters, or up to 20,000 if you ask with `max` |
| Rows in `many` | 100, unless you say something else with `max` |
| Points in `ink` | 2,000 |
| Members in `members` | 500 |
| Changes in one press | 200 |
| Rounds you can go back to | The last 60. Older ones are still kept, and count towards the 8 MB |

When there's no more room, the change is refused. Nothing is thrown away.

Count before you use `lasts: 'forever'`. One thing a day from each of eight members
fills a list of 5,000 in less than two years, and then nobody can add more. For a
score or a streak, keep one thing for each member and change it instead.

## Drawing

| | |
|---|---|
| Time for one answer | 3 seconds. After that the app is stopped and started again |
| Parts in one view | 20,000, in at most 60 levels |
| Size of one view | 1 MB |
| Faces in `Members` | 8 |

Stay far below this. A view with a few hundred parts feels instant.

## Posting

| | |
|---|---|
| Length of a post | 1,500 characters |
| How often | 20 at once, then one every 3 seconds |

[Limits for messages from outside](messages.md#limits) ·
[Limits for bots](bots.md#limits)

## What isn't here yet

- Apps only for yourself. An app is for the whole server.
- Sound, and members' photos in scenes.
- Seeing others move while they move. Others see a change when it's saved.
- News from the internet in an app. Use a [bot](bots.md) or a
  [message](messages.md) for now.
- Apps on Windows and Linux are meant to work the same, but have only been tried
  on macOS.
