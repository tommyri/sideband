# Your stats and the year in review

Proposed on 25 December 2026. The recorder, the first notice, the settings, sync between
computers, stats in backups, text counts, the Your stats screen, the half-year review and the
year in review are built. Nobody has used either review with a real half or whole year yet.

Members get stats about their own time in Sideband all year, and a year in review in
December 2027.

## The short version

- **Each app records its own voice and screen sharing.** Nobody else has that data today, and a
  server never gets it in readable form.
- **Servers count text when asked.** Messages and reactions are already stored there, so the app
  asks for counts about its own member. This also covers history from before the feature.
- **The app puts it together.** Only the app knows that one person is on several servers.
- **We store facts and work out stats later.** A stat we think of in November 2027 can still cover
  the whole year, if the fact behind it was recorded.
- **The recorder has to ship first.** Voice time that isn't recorded is gone. To cover all of 2027,
  the recorder must be in people's hands by 1 January. The screens can wait.

## Why not store it all on the server

A profile has a different key on every server, and servers can't tell that two memberships belong
to the same person ([profile sign-in](../../protocol/profile-identity.md#keys-and-trust)). A total
across servers can therefore only be made in the app.

| Option | Problem |
|---|---|
| Every server records everything | No total across servers. Every host gets a log of who spends evenings with whom. Leaving a server loses the year. |
| A central Sideband service | Links a person's servers together, and breaks self-hosting. |
| The app records everything, text included | Misses reactions received while offline, and all history so far. |
| **App records voice, server counts text** | Two sources to join. Each stat has exactly one source, so nothing is counted twice. |

## What we record

### In the app

One record per stay in a voice room, saved every minute and when it ends:

| Fact | Notes |
|---|---|
| Server, room, start time, UTC offset | The offset keeps "03:40 in the morning" right after a trip or a clock change |
| Length, time with others, time alone | From a clock that ignores sleep |
| Time talking, number of turns, longest turn | See [what counts as talking](#what-counts-as-talking) |
| Time muted, time deafened | |
| Most people in the room at once | |
| First to arrive, last to leave | |
| For each person: time together, time as just the two of you, time heard, time talking at once | User ID on that server |

One record per screen share: start, length, screen or window, most viewers at once.
One record per share watched: start, length and who shared it.

Names of servers, rooms and people are saved beside the records, so a year still reads well after
someone leaves.

**Never recorded:** sound, message text, window titles, what was on a shared screen, or anything
from a room the member isn't in.

### From each server

`GET /api/v1/me/text-stats?from=&to=` answers about the caller only, for at most 32 days:

- messages, words, replies, files, links and GIFs per room and quarter of an hour
- who the member replied to, and who replied to them
- reactions given and received, by emoji and by person
- the IDs of the five messages with the most reactions, never their text

Quarter hours let the app sort counts into local days in every time zone, so the server doesn't
need to know the member's. The server stores nothing new, and counts for one member at a time.

- **The member's own messages count in every room.** What others did counts only in rooms the member
  can see now, so an answer never tells about a room they have lost.
- **Not counted:** deleted messages, and reactions to your own messages from yourself. Links,
  mentions and custom emoji aren't words. Languages without spaces get too few words.
- **An older server** doesn't know the question. The app skips it without a message.

The app asks for one UTC month at a time, newest first, back to when the member joined and at most
ten years. It keeps each answer in that month's file. It asks about the current month again at most
every six hours, about a finished month once when it has ended, and once more a week later. After
that the numbers stay, even if the member leaves the server or it shuts down. Messages deleted
before that last read aren't counted.
One answer is enough for all of a member's computers that sync.

Nothing is asked before the notice that mentions messages has been on screen, or while recording is
off. Turning recording on again also counts what was written in between, since the server still has
it. **Delete my stats** is different: nothing from before it is asked for again. The messages
themselves stay.

### What counts as talking

The app's speaking indicator can't be used. With an open microphone it is on the whole time, and
with push-to-talk it is on while the key is held.

[The meter](../../../crates/ss-client-core/src/voice/speech.rs) counts 10 ms steps in the audio graph
where the gate is open **and** the level is at least -40 dBFS, where voice activation opens by
default. The same rule applies to the member and to everyone they hear. A pause shorter than a second
is part of the turn, and a sound shorter than 0.3 seconds is not a turn. Someone the member has muted
isn't heard, and nobody is while the member is deafened. The level still needs a check with real
microphones, open mic most of all.

These counters live in the audio graph and are read once a second. The 40 ms loop in
[voice.rs](../../../apps/desktop/src-tauri/src/voice.rs) skips a turn whenever another operation
is running, so counting there would lose time.

## The stats

Everything here follows from the facts above.

### On the Your stats screen

The screen shows one month or one year across all servers. It opens from Home and from Settings →
Privacy. It has the voice stats, your people with the time that was just the two of you, last one
out, your week, home room, best streak, chat and screen sharing. For now it leaves out talking at
once, new faces, long time no see, weeks in a row and the earliest morning. The facts for them are
recorded, so they can come later.

How the numbers are made:

- **A day runs from 06:00 to 06:00.** A night then stays in one piece, also across the end of a month.
  The first hours of 1 January belong to New Year's Eve and so to the old year.
- **One evening** can have breaks of up to an hour.
- **More or less than last month** is only said when all of that month was recorded. A month that is
  still going on never gets "less than".
- **Under a minute** is left out, and so is every part without anything in it.
- **Reactions and replies** are counted by calendar month in UTC, because servers give them for the
  month as a whole. Messages follow your own days.
- **People are counted on each server.** Sideband can't tell that a member of two servers is one
  person.
- **A damaged month** is named on the screen where it is missing.

### Voice

- **Hours with friends.** The headline number. Time alone in a room is shown separately and never
  adds to it, so leaving Sideband open overnight wins nothing.
- **Talker or listener.** Your share of the talking.
- **Longest speech.** Your longest turn without a pause.
- **Longest night.** The longest evening, with who was there and when it ended.
- **Fullest room.** The most people at once, and when.

### People

- **Your people.** Who you spent the most time with, by month as well as for the year.
- **Just the two of you.** Who you had the most one-to-one time with.
- **Talking at once.** Who you interrupt, and who interrupts you. Shown as a pair.
- **Night opener, last one out.** How often you started the evening or turned off the lights.
- **New faces.** People you talked with for the first time this year.
- **Long time no see.** Someone you used to talk with and haven't lately. Private, and only in the
  app, since it can be a nice nudge or a sore point.

### Time and place

- **Your week.** A map of weekday by hour.
- **Home room.** Your most used room, and how that changed.
- **Latest night, earliest morning.**
- **Best streak.** Days in a row, and weeks in a row. Weeks are kinder to people with a job.
- **The day everything happened.** Your busiest day, across voice and chat.

### Chat

- **Messages and words.** With a comparison, such as pages in a book.
- **Signature emoji.** Most used in reactions, custom ones included.
- **Most loved message.** Opened from the server when shown. If it has been deleted, it is left out.
- **Your biggest fan.** Who reacts to you most, and whom you react to most.
- **Reply buddy.**

### Screen sharing

- **Hours shared and watched.**
- **Biggest audience.**
- **Favourite channel.** Whose shares you watched most.

### Later, when the feature exists

Games played ([#192](https://github.com/tommyri/sideband/issues/192)), soundboard clips
([#195](https://github.com/tommyri/sideband/issues/195)) and
[shared activities](../07-sideband-apps.md). Each adds its own kind of record.

## Where it is stored

### On the computer

Each local profile has its own `stats` folder with one JSON file per month. Files are replaced safely, like other
[desktop files](../../../apps/desktop/src-tauri/src/safe_write.rs). No database is needed.
Removing a local profile removes its stats folder too. The first profile has no folder of its own, so
that needs its own step.

The stay in progress is saved in the month's file once a minute, and each save replaces the one
before. After a crash it simply ends at the last save, so at most a minute is lost. A stay that goes on
into a new month, or after a break of ten minutes or more, continues in a new record.

| Made-up use | One month | One year, compressed |
|---|---|---|
| 2 stays a day, 4 people each | 42 KiB | 0.1 MiB |
| 5 stays a day, 8 people each | 158 KiB | 0.4 MiB |
| 15 stays a day, 15 people each | 736 KiB | 1.7 MiB |

### Between a member's computers

Use the member's own [sync servers](../../protocol/profile-identity.md#membership-sync), with
separate storage. The profile copy holds 512 KiB at most and is read every 15 seconds, so
stats don't belong in it.

- **A part is one computer's month.** Only that computer adds to it, so two computers never edit
  the same part. Putting them together is just collecting the parts. For the same part, the higher
  revision wins.
- **Parts are compressed, padded to 4 KiB steps and encrypted** with a key made from the membership
  root, for this purpose only. The part's name is hashed. The server can see how many parts there
  are, roughly how big they are and when they change.
- **Finished months are sent once.** The current month is sent at most every ten minutes while it
  changes.
- **Any of the member's computers can send any part.** A new sync server then gets the full history,
  also from a computer that is gone.
- **Limits:** 512 KiB for each part and 8 MiB for each member.

The format, the routes and the merge rules are in [Stats](../../protocol/profile-identity.md#stats).

**Without a sync server**, stats stay on that computer, and Settings says so. Profile backups carry
the stats of every computer.

### Two computers at once

Text is counted by the server, so it can't be counted twice. A server gives a member one voice seat,
but someone could sit in voice on two servers from two computers. Records have a start and a length,
so the app counts overlapping time once in totals.

## Control and privacy

- **Settings → Privacy → Record my stats.** Each profile on each computer has its own switch.
- **A notice says it once**, for each profile on each computer. Nothing is recorded before it is on
  screen. It comes after joining a server, never during setup, and never when recording is off.
  Dismiss and opening Privacy both end it for good. After quitting without either, it shows again.
  It comes back only if Sideband starts recording something new or handles stats differently.
- **Delete my stats** removes them here and on the sync servers, and leaves a "nothing before this
  time" mark in the profile copy. A computer that was offline then deletes its own records too.
  Saved backup files keep theirs, and the dialog says so.
- **Nobody else sees your stats.** Hosts get no page for it, and there are no leaderboards. Apps
  and bots have no access.
- **Sharing is a picture you choose to post.** It is made on your computer. Other people's names
  and room names are left out unless you add them. Direct and group conversations are never named.
- Files on the computer are readable by anyone who can use that account, like
  other app data there.
- We can't say "top 1% of listeners", because that needs everyone's data. Compare people with their
  own last year instead.

## Year in review

The whole year, told as one train ride at night: January snow on the first scene, New Year on the
last. The small train gets further with every scene. It is made in the app and works offline. The
first one covers 2027.

- **When.** It opens on 15 December at 06:00 local time and keeps counting until New Year's Eve is
  over. Until then it says that it is still counting. Home shows the way in until February, or
  until **Watch** or **Not now**, which is saved for each profile on each computer. After that it
  stays on its year in Your stats, with **First half** beside it for the half-year review.
- **Scenes:** first scene, time with friends, your people, your days, longest night, home station,
  talking, chat, emoji, screen sharing, what you are, and everything in short.
- **Enough for a scene:** the same limits as the [half-year review](#half-year-review). Your days
  need 10 days with friends, and talking needs an hour of your own talk. With fewer than three
  scenes between the first and the last, there is no review.
- **Someone new** gets only their own months, such as "Your first three months".
- **What you are** follows the same rules over the whole year. If the half-year review said
  something else, the scene mentions it.
- **From 2028,** the review says how much more time with friends there was than the year before.
  It does so only when all of that year was recorded and there was more. Members are never
  compared with each other.
- **Make a picture** gives a square picture to save or copy. It is drawn on the computer, and
  Sideband never posts it. The member's own name and photo are on it at first. Names of friends and
  rooms are off every time until the member turns them on. Without them, it shows how many friends
  there were and how long the longest night was. Direct and group conversations are never named.

A review for a whole server can come later, from chat only. Voice would need members to agree to
share theirs.

## Half-year review

January to June 2027, told as one night over the city from Your stats: dusk on the first scene,
sunrise on the last. Everyone with enough stats gets it. It is worked out on their computer and
works offline.

- **When.** It opens on 1 July at 06:00 local time, when June's last night is over. Home shows the
  way in until August, or until **Watch** or **Not now**, which is saved for each profile on each
  computer. After that it stays on the 2027 page in Your stats.
- **Scenes:** first scene, time with friends, your people, your week, longest night, home room,
  chat, emoji, screen sharing, what you are, and everything in short.
- **Enough for a scene:** 3 hours with friends for time and week, 1 hour for people, night, room and
  screen sharing, 50 messages for chat, and 10 of one emoji. With fewer than three scenes between
  the first and the last, there is no review.
- **Someone new** gets only their own months, such as "Your first two months".
- **Mistakes** are reported with **Report a problem** on the last scene. The report never includes
  stats.

What you are comes from the strongest of these. A second one is mentioned too. If none fits, the
scene is left out. The rules about voice need 10 hours with friends on 10 evenings.

| Name | Rule |
|---|---|
| Night owl | A quarter of the time with friends between 00:00 and 06:00 |
| Early bird | A quarter of it between 06:00 and 12:00 |
| Host | First to arrive on 3 of 10 evenings |
| Last one out | Last to leave on 3 of 10 evenings |
| Storyteller | Talks 1.5 times a fair share. In a room of four, that share is a quarter |
| Listener | Talks half a fair share or less |
| Showrunner | At least 5 hours of screen sharing, and a fifth of the time with friends |
| Regular | There on 6 of 10 days since recording began |
| Wordsmith | At least 500 messages, and less than 10 hours with friends |

These limits are guesses until July. Check them against our own group before the year in review.

## Order of work

| Step | What | When |
|---|---|---|
| 1 | Recorder, first notice, the on/off setting and Delete my stats. Built | Before 1 January 2027 |
| 2 | Sync between computers, Delete my stats everywhere, and stats in backups. Built | With step 1 |
| 3 | Text counts from servers, including history so far. Built | January |
| 4 | Your stats screen. Built | Spring, after an approved FigCraft design |
| 5 | Half-year review. Built, and opens on 1 July 2027 | July |
| 6 | Year in review. Built, and opens on 15 December 2027 | Ready by 1 December 2027 |

The later steps don't change what step 1 records, so the screens can be designed without hurry.

**In the code:** record types and the recorder are in `ss-client-core`, without
files or a clock of their own, so tests can run a year in a moment. The
[desktop shell](../../../apps/desktop/src-tauri/src/stats.rs) owns the files and tells the recorder what
is going on once a second. A stay that a moderator moves to another room becomes two records, and the
app joins them into one evening. The
[calculations](../../../apps/desktop/src-tauri/src/stats/summary.rs) are in the shell too, next to the types that the
screen gets. They also have no files or clock of their own.

**Checks that matter:** sleep and resume, a crash during a stay, midnight, New Year and clock
changes, reconnecting, moving rooms, an open microphone in a quiet room, muting someone locally,
two computers, and deleting while another computer is offline.

## What I measured

- **Sizes** come from generated records, not real use.
- **Server cost:** with 500,000 messages over two years, counting one month for a very active member
  took about 0.2 seconds in all, words and links included. Most of it goes to reactions. This ran on
  a Mac with the real schema and no new index. A small VPS will be slower.
- **Opening the screen:** three years with 8 long stays a day and five busy servers took about 1.2
  seconds in an unoptimized build on a Mac. Real use is far below that.
- **Not checked:** the talking level with real microphones, and text counts on a real server with
  years of messages.

## Decided

On 25 December 2026:

1. **On from the start,** with a clear notice the first time and a switch. If people have to find it,
   most will have an empty year in December.
2. **Time per person is recorded.** "Your people" is the best part. It does mean your computer keeps how
   long you spent with each friend, and how long you heard them talk.
3. **Sync comes right after the recorder,** before text counts. Text counts can be read later, but a
   lost computer takes its voice history with it.
