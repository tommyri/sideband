# Your stats and the year in review

Proposed on 25 December 2026. The recorder, the first notice, the settings, sync between
computers and stats in backups are built. Text counts, the Your stats screen and the year in
review are not.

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
need to know the member's. The server stores nothing new.

The app keeps the answer for each month. It reads the current month again as it changes, and a
finished month once more a week after it ends. After that the numbers stay, even if the member
leaves the server or it shuts down. Deleted messages aren't counted if they were deleted before
that last read.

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
  and direct messages are left out unless you add them.
- Files on the computer are readable by anyone who can use that account, like
  other app data there.
- We can't say "top 1% of listeners", because that needs everyone's data. Compare people with their
  own last year instead.

## Year in review

- **Opens in mid-December** and keeps counting until New Year. It is made in the app and works offline.
- **A story in about ten scenes:** hours, your people, your week, longest night, home room, chat,
  emoji, sharing, a personality and one picture to share.
- **A personality from simple rules**, such as Night owl, Host, Listener or Last one out. The app
  shows the numbers behind it.
- **Little data is fine.** Scenes without enough behind them are skipped. Someone who joined in
  October gets "your first three months".
- **Say what is missing.** If recording began in March, the review says "since March".
- **Practice in July** with a half-year review for our own group. It tests real data with five
  months left to fix things.

A review for a whole server can come later, from chat only. Voice would need members to agree to
share theirs.

## Order of work

| Step | What | When |
|---|---|---|
| 1 | Recorder, first notice, the on/off setting and Delete my stats. Built | Before 1 January 2027 |
| 2 | Sync between computers, Delete my stats everywhere, and stats in backups. Built | With step 1 |
| 3 | Text counts from servers, including history so far | January |
| 4 | Your stats screen | Spring, after an approved FigCraft design |
| 5 | Half-year review for our group | July |
| 6 | Year in review | Design by September, ready by 1 December 2027 |

The later steps don't change what step 1 records, so the screens can be designed without hurry.

**Step 1 in the code:** record types, recorder and calculations go in `ss-client-core`, without
files or a clock of their own, so tests can run a year in a moment. The
[desktop shell](../../../apps/desktop/src-tauri/src/stats.rs) owns the files and tells the recorder what
is going on once a second. A stay that a moderator moves to another room becomes two records, and the
app joins them into one evening.

**Checks that matter:** sleep and resume, a crash during a stay, midnight, New Year and clock
changes, reconnecting, moving rooms, an open microphone in a quiet room, muting someone locally,
two computers, and deleting while another computer is offline.

## What I measured

- **Sizes** come from generated records, not real use.
- **Server cost:** with 500,000 messages over two years, counting one month for a very active member
  took about 15 ms for each question, and a full year up to 175 ms. This ran on a Mac with the real
  schema. A small VPS will be slower. The existing index on author is used.
- **Not checked:** the talking level with real microphones, and the cost of counting words and links.

## Decided

On 25 December 2026:

1. **On from the start,** with a clear notice the first time and a switch. If people have to find it,
   most will have an empty year in December.
2. **Time per person is recorded.** "Your people" is the best part. It does mean your computer keeps how
   long you spent with each friend, and how long you heard them talk.
3. **Sync comes right after the recorder,** before text counts. Text counts can be read later, but a
   lost computer takes its voice history with it.
