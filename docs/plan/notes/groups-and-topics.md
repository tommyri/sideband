# Groups and topics

Approved on 25 December 2026 for [#238](https://github.com/tommyri/sideband/issues/238). The
[screens](../../design/README.md#desktop-prototypes) are approved and show what members see. This page
says what a sender adds to a post. All of it is built, in the server and in the app.

## Three things a post can carry

| Field | What it does | Who can use it |
|---|---|---|
| `id` | A second post with the same ID is ignored | Webhooks |
| `group` | Posts in the same group wait and go out as one | Webhooks |
| `topic` | Members can follow it | Webhooks and bots |

They work alone or together, with or without a [card](card-format.md). A post without a `group` goes
out at once, like today.

```json
{
  "content": "New episode of The Last Ferry: Fog signal",
  "card": [
    {"text": "The Last Ferry", "as": "title"},
    {"text": "Season 2", "as": "note"},
    {"button": "Open in Jellyfin", "link": "https://jellyfin.example.org/show/42"}
  ],
  "id": "episode-8f3a",
  "topic": {"name": "The Last Ferry"},
  "group": {
    "name": "The Last Ferry · Season 2",
    "line": "3 · Fog signal",
    "count": "new episodes"
  }
}
```

**In a group, the card describes the group and `line` describes this post.** Ten such posts become
one card for season 2, with "10 new episodes" and ten lines below it.

### `id`

Text, 1 to 100 characters. Use something that is the same if the script runs again, such as the ID
the item has where it comes from.

Sideband remembers an ID for 30 days, for that webhook only. A repeated post is not an error. The
answer is `200` with `"repeated": true` and the first message's `id`, and nothing is posted or
changed. A post that joined a group had no message ID to give, so its repeat has none either.

This is also how a script [tries again safely](../../apps/README.md#try-again-without-posting-twice)
after a lost answer. A post that was refused or failed doesn't use up its ID.

### `topic`

| Field | Meaning |
|---|---|
| `name` | What members read next to **Follow**. 1 to 80 characters, on one line. |
| `id` | Optional, 1 to 100 characters. Use it if two topics can have the same name, or if a name can change. Without it, the name is the ID. |

A topic belongs to one sender in one channel. The sender never learns who follows it. In a direct
message from a bot a topic does nothing, because every message there already alerts.

### `group`

| Field | Meaning |
|---|---|
| `name` | Names the whole group. 1 to 80 characters, on one line. |
| `id` | Optional, as for a topic. |
| `line` | This post in the list. Up to 100 characters. Without it, the first line of `content`. |
| `count` | The words after the number, in your language: `new episodes`. Up to 40 characters. Without it, `new posts`. |
| `wait` | Quiet minutes before the group goes out, 1 to 30. Without it, 10. |

- Each new post starts the wait again. The group goes out an hour after its first post at the latest.
- The card, `username`, `topic`, `count` and `wait` come from the newest post in the group.
- Lines are sorted as people count, so 2 comes before 10. Chat shows three, then up to 20, then how
  many more there are.
- A group with one post shows its card and its line, without a number.
- Without a card, Sideband uses the group's name as the title.
- Notifications, search and replies use `The Last Ferry · Season 2: 10 new episodes`, followed by the
  lines that can be shown. A group with one post uses that post's `content`.
- A post that arrives after the group has gone out starts a new one.

**Empty means left out**, as in a card. If a `name` is empty, the whole `topic` or `group` is left
out, and an empty `id` is ignored. One template can then send both films and episodes. A line that is
too long is shortened. A name that is too long, or an unknown field, is refused.

## What the sender gets back

| What happened | Answer |
|---|---|
| Posted | `200` `{"id": "MESSAGE-ID"}`, as today |
| Waiting in a group | `202` `{"waiting": 7, "postsAt": "2026-12-25T19:15:00Z"}` |
| Already sent | `200` `{"id": "MESSAGE-ID", "repeated": true}`, without `id` if it joined a group |
| Something to fix | `400` with `problems`, where `at` is for example `group.wait` |

A waiting post has no message ID yet. A script that needs one shouldn't use a group.

## For Jellyfin

The plugin sends `ItemId`, `SeasonId` and `SeriesId`, so nothing has to be made up. In a template, for
an episode:

```handlebars
"id": "{{ItemId}}",
"topic": {"name": "{{{SeriesName}}}", "id": "{{SeriesId}}"},
"group": {
  "name": "{{{SeriesName}}} · Season {{SeasonNumber}}",
  "id": "{{SeasonId}}",
  "line": "{{EpisodeNumber}} · {{{Name}}}",
  "count": "new episodes"
}
```

If the same template sends films, put `topic` and `group` inside `{{#if_equals ItemType 'Episode'}}`. For
a film the names would be "" and " · Season ", and only the first is empty.

The names were read in the plugin's
[source](https://github.com/jellyfin/jellyfin-plugin-webhook/blob/master/Jellyfin.Plugin.Webhook/Helpers/DataObjectHelpers.cs).
The template hasn't been tried in Jellyfin.

## Limits

| What | Limit |
|---|---|
| Waiting groups for one webhook | 20. One more sends the quietest group early, so no post is lost |
| Posts in one group | 1,000. Then it goes out, and the next post starts a new one |
| Topics one member can follow on a server | 500 |
| Posts in groups | 500 at once, then 5 each second |

**Posts in groups need a higher limit than today's.** A webhook can send 30 posts at once and then one
every two seconds, and the Jellyfin plugin doesn't try again. An import of 200 episodes would lose
most of them, and the card would show the wrong number. A post that only joins a group makes no
message and alerts nobody, so it can be allowed to go faster. The card itself counts as one post
under today's limit, and waits its turn instead of being dropped.

## For whoever builds it

- Store waiting posts before answering `202`. Posting a group and removing it is one transaction, so
  a restart can't lose it or post it twice. A group whose time passed while the server was down goes
  out when it starts.
- Check each post when it arrives. The sender can't be told about a mistake ten minutes later.
- Check the ID and save the post in the same transaction. Two copies at the same moment give one post.
- Decide who is alerted when the card is posted, not when the first post arrives. Someone who
  unfollowed, was muted or lost access in the meantime gets nothing.
- A followed post counts as a mention for that member. It must not mark the message as mentioning
  them for anyone else, and no answer or event may tell others who follows what.
- Revoking a webhook or deleting its channel drops what is waiting. **Post now** needs Manage server
  and is in the audit log.
- **Send a test** posts at once, with the group's line, and doesn't remember the ID. In the preview,
  **Follow** does nothing. A test alerts nobody, not even those who follow its topic.
- Groups on their way out can pile up behind today's limit. A webhook never has more than 50 stored. A
  post that would start another gets `429`.
- **Follow** is at the bottom of a card, or in a box of its own below plain text. When a bot posts
  several times in a row about one topic, plain text shares the row of the last post.
- When a followed topic won't alert, the row says why: the server is muted, the channel is set to
  **None** or **Do not disturb** is on.
- The number and lines are also in the plain text, for notifications, search and replies.

## Why it looks like this

- **The card is about the group from the start.** The alternative is two cards in every post, one for
  itself and one for the group. That doubles every template, and the first of them is almost never seen.
- **The sender names the group.** Sideband could guess from equal titles, but a wrong guess would merge
  posts that don't belong together.
- **`count` is words, not a rule for plurals.** Sideband has no way to know every language's plurals. A
  group with one post skips the number, so it never says "1 new episodes".
- **Bots don't have `id` or `group`.** A bot is a program that keeps running. It can wait and count by
  itself, and `nonce` already stops a repeated message.

## Not in this version

Changing a card after it is posted, daily or weekly summaries, following from a message without a
topic, and telling the sender how many people follow.
