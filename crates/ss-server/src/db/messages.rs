//! `messages` and `message_mentions` rows.
//!
//! Pages return non-deleted messages in ascending id order. [`page_before`]
//! takes the newest `limit` rows strictly older than the cursor. [`page_around`]
//! keeps the anchor when it is visible and fills with neighbors, at most half
//! of the spare slots older than the anchor. A missing anchor returns the
//! `limit` nearest visible ids, preferring the older id when the distances match.

use std::collections::VecDeque;

use sqlx::{Connection, SqliteConnection};
use ss_core::{Id, Timestamp};
use ss_proto::v1::{CardPart, PostGroup};

use super::{
    Error,
    convert::{changed, stamp, stamp_opt},
    db,
    emoji_refs::{self, Binding},
    model::{About, AppPost, Message},
};

/// Fields stored on insert. The repository sets the id and `created_at` and
/// writes mentions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewMessage {
    /// Channel.
    pub channel_id: Id,
    /// Author. Empty when a webhook posts alone.
    pub author_id: Option<Id>,
    /// Webhook, when one posted the message.
    pub webhook_id: Option<Id>,
    /// Name shown for a webhook post.
    pub webhook_name: Option<String>,
    /// Body.
    pub content: String,
    /// Replied-to message.
    pub reply_to: Option<Id>,
    /// Mentioned users. Duplicates are ignored.
    pub mentions: Vec<Id>,
    /// Authorized `@everyone` ping.
    pub mentions_everyone: bool,
}

const BY_ID: &str = "SELECT id, channel_id, author_id, webhook_id, webhook_name, is_test, content, gif_id, card, reply_to, mentions_everyone, topic_id, post_group, about, app_post, created_at, edited_at, deleted_at FROM messages WHERE id = ?";
const NEWEST: &str = "SELECT id, channel_id, author_id, webhook_id, webhook_name, is_test, content, gif_id, card, reply_to, mentions_everyone, topic_id, post_group, about, app_post, created_at, edited_at, deleted_at FROM messages WHERE channel_id = ? AND deleted_at IS NULL ORDER BY id DESC LIMIT ?";
const OLDER: &str = "SELECT id, channel_id, author_id, webhook_id, webhook_name, is_test, content, gif_id, card, reply_to, mentions_everyone, topic_id, post_group, about, app_post, created_at, edited_at, deleted_at FROM messages WHERE channel_id = ? AND id < ? AND deleted_at IS NULL ORDER BY id DESC LIMIT ?";
const NEWER: &str = "SELECT id, channel_id, author_id, webhook_id, webhook_name, is_test, content, gif_id, card, reply_to, mentions_everyone, topic_id, post_group, about, app_post, created_at, edited_at, deleted_at FROM messages WHERE channel_id = ? AND id > ? AND deleted_at IS NULL ORDER BY id ASC LIMIT ?";

/// Looks up each unread message's own mention: `message_mentions` and
/// `message_followers` are indexed by message first, so finding a user's
/// mentions would read the whole table. A followed post counts as a mention.
const UNREAD: &str = "SELECT COUNT(*), COALESCE(SUM(mentions_everyone != 0
         OR EXISTS (SELECT 1 FROM message_mentions WHERE message_id = messages.id AND user_id = ?1)
         OR EXISTS (SELECT 1 FROM message_followers WHERE message_id = messages.id AND user_id = ?1)), 0)
     FROM messages
     WHERE channel_id = ?2 AND deleted_at IS NULL AND id > ?3
       AND (author_id IS NULL OR author_id != ?1)";

/// What a message can carry besides [`NewMessage`].
#[derive(Default)]
pub(crate) struct Extras<'a> {
    /// The sender and their nonce, for a retry after a reconnect.
    pub nonce: Option<(Id, &'a str)>,
    pub selected: Option<&'a [Binding]>,
    pub gif_id: Option<&'a str>,
    /// Must have passed [`crate::cards`].
    pub card: &'a [CardPart],
}

/// Inserts a message and its mentions.
pub async fn insert(conn: &mut SqliteConnection, message: NewMessage) -> Result<Message, Error> {
    let mut tx = db(conn.begin().await)?;
    let stored = insert_rows(&mut tx, message, Timestamp::now(), Extras::default()).await?;
    db(tx.commit().await)?;
    crate::observe::record_message();
    Ok(stored)
}

/// [`insert`] with a chosen id, for fixtures. The id decides the message's
/// place in its channel, so the server itself never picks one this way.
pub async fn insert_with_id(
    conn: &mut SqliteConnection,
    id: Id,
    message: NewMessage,
) -> Result<Message, Error> {
    let mut tx = db(conn.begin().await)?;
    let stored = write_rows(&mut tx, id, message, Timestamp::now(), Extras::default()).await?;
    db(tx.commit().await)?;
    crate::observe::record_message();
    Ok(stored)
}

/// Writes the message, its card, emoji references, mentions and nonce, with
/// an id that sorts after every message saved before it. The caller
/// owns the transaction, links any files in it, and calls
/// [`crate::observe::record_message`] once it has committed.
///
/// `tx` must be on the one write connection, held until the commit: that is
/// what makes the order of ids the order of saves.
pub(crate) async fn insert_rows(
    tx: &mut SqliteConnection,
    message: NewMessage,
    now: Timestamp,
    extras: Extras<'_>,
) -> Result<Message, Error> {
    let id = next_id(tx, now).await?;
    write_rows(tx, id, message, now, extras).await
}

/// How far the clock may have moved back with new messages still sorting
/// after the saved ones. It covers corrections, and a computer that took
/// local time for UTC.
const CLOCK_BACK_MS: i64 = 24 * 60 * 60 * 1000;

/// An id after the newest one saved, in any channel: conversations are listed
/// by their newest message. Reading it back keeps the order over a restart.
///
/// Ids dated more than [`CLOCK_BACK_MS`] ahead come from a clock that was far
/// wrong. Following them would date every new message like them, so they are
/// passed over: new messages keep their own order and sort before those.
async fn next_id(tx: &mut SqliteConnection, now: Timestamp) -> Result<Id, Error> {
    let ahead = now.as_millis().saturating_add(CLOCK_BACK_MS + 1);
    let newest = db(sqlx::query_scalar(
        "SELECT id FROM messages WHERE id < ? ORDER BY id DESC LIMIT 1",
    )
    .bind(Id::first_at(Timestamp::from_millis(ahead)))
    .fetch_optional(&mut *tx)
    .await)?;
    Ok(Id::generate_after(newest, now))
}

async fn write_rows(
    tx: &mut SqliteConnection,
    id: Id,
    message: NewMessage,
    now: Timestamp,
    extras: Extras<'_>,
) -> Result<Message, Error> {
    let Extras {
        nonce,
        selected,
        gif_id,
        card,
    } = extras;
    db(sqlx::query(
        "INSERT INTO messages
         (id, channel_id, author_id, webhook_id, webhook_name, content, gif_id, card, reply_to, created_at, mentions_everyone)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(id)
    .bind(message.channel_id)
    .bind(message.author_id)
    .bind(message.webhook_id)
    .bind(&message.webhook_name)
    .bind(&message.content)
    .bind(gif_id)
    .bind(card_json(card)?)
    .bind(message.reply_to)
    .bind(now.as_millis())
    .bind(i64::from(message.mentions_everyone))
    .execute(&mut *tx)
    .await)?;
    let refs = emoji_refs::resolve(tx, &message.content, None, selected).await?;
    emoji_refs::save(tx, id, &refs).await?;
    replace_mentions(tx, id, &message.mentions).await?;
    if let Some((user_id, nonce)) = nonce {
        remember_nonce(tx, user_id, nonce, id, now).await?;
    }
    get(tx, id).await?.ok_or(Error::NotFound)
}

/// Marks a webhook post as a manager's test, in the transaction that wrote it.
pub(crate) async fn mark_test(
    tx: &mut SqliteConnection,
    message: &mut Message,
) -> Result<(), Error> {
    db(sqlx::query("UPDATE messages SET is_test = 1 WHERE id = ?")
        .bind(message.id)
        .execute(&mut *tx)
        .await)?;
    message.test = true;
    Ok(())
}

/// Stores what a message in the chat beside an app is about, in the
/// transaction that wrote it.
pub(crate) async fn set_about(
    tx: &mut SqliteConnection,
    message: &mut Message,
    about: About,
) -> Result<(), Error> {
    let json = serde_json::to_string(&about).map_err(|_| Error::Corrupt("message about"))?;
    db(sqlx::query("UPDATE messages SET about = ? WHERE id = ?")
        .bind(json)
        .bind(message.id)
        .execute(&mut *tx)
        .await)?;
    message.about = Some(about);
    Ok(())
}

/// Stores the app and the round that a message shows, in the transaction that
/// wrote it.
pub(crate) async fn set_app_post(
    tx: &mut SqliteConnection,
    message: &mut Message,
    post: AppPost,
) -> Result<(), Error> {
    let json = serde_json::to_string(&post).map_err(|_| Error::Corrupt("message app post"))?;
    db(sqlx::query("UPDATE messages SET app_post = ? WHERE id = ?")
        .bind(json)
        .bind(message.id)
        .execute(&mut *tx)
        .await)?;
    message.app_post = Some(post);
    Ok(())
}

/// Stores the posts a message stands for, in the transaction that wrote it.
pub(crate) async fn set_group(
    tx: &mut SqliteConnection,
    message: &mut Message,
    group: PostGroup,
) -> Result<(), Error> {
    let json = serde_json::to_string(&group).map_err(|_| Error::Corrupt("post group"))?;
    db(
        sqlx::query("UPDATE messages SET post_group = ? WHERE id = ?")
            .bind(json)
            .bind(message.id)
            .execute(&mut *tx)
            .await,
    )?;
    message.group = Some(group);
    Ok(())
}

/// Stores a message's topic and the members it alerts, in the transaction
/// that wrote it.
pub(crate) async fn set_topic(
    tx: &mut SqliteConnection,
    message: &mut Message,
    topic: Id,
    followers: &[Id],
) -> Result<(), Error> {
    db(sqlx::query("UPDATE messages SET topic_id = ? WHERE id = ?")
        .bind(topic)
        .bind(message.id)
        .execute(&mut *tx)
        .await)?;
    for user in followers {
        db(
            sqlx::query("INSERT INTO message_followers (message_id, user_id) VALUES (?, ?)")
                .bind(message.id)
                .bind(*user)
                .execute(&mut *tx)
                .await,
        )?;
    }
    message.topic_id = Some(topic);
    Ok(())
}

/// Loads a message by id, including soft-deleted rows.
pub async fn get(conn: &mut SqliteConnection, id: Id) -> Result<Option<Message>, Error> {
    let row = db(sqlx::query_as::<_, MessageRow>(BY_ID)
        .bind(id)
        .fetch_optional(&mut *conn)
        .await)?;
    Ok(row.map(MessageRow::into_message))
}

/// Returns the message previously accepted for a recent client nonce.
pub async fn get_by_nonce(
    conn: &mut SqliteConnection,
    user_id: Id,
    nonce: &str,
    not_before: Timestamp,
) -> Result<Option<Id>, Error> {
    db(sqlx::query_scalar(
        "SELECT message_id FROM message_nonces
         WHERE user_id = ? AND nonce = ? AND created_at >= ?",
    )
    .bind(user_id)
    .bind(nonce)
    .bind(not_before.as_millis())
    .fetch_optional(&mut *conn)
    .await)
}

/// Remembers a successful send for idempotent reconnect retries.
pub async fn remember_nonce(
    conn: &mut SqliteConnection,
    user_id: Id,
    nonce: &str,
    message_id: Id,
    now: Timestamp,
) -> Result<(), Error> {
    db(
        sqlx::query("DELETE FROM message_nonces WHERE created_at < ?")
            .bind(now.as_millis() - 5 * 60 * 1000)
            .execute(&mut *conn)
            .await,
    )?;
    db(sqlx::query(
        "INSERT INTO message_nonces (user_id, nonce, message_id, created_at)
         VALUES (?, ?, ?, ?)",
    )
    .bind(user_id)
    .bind(nonce)
    .bind(message_id)
    .bind(now.as_millis())
    .execute(&mut *conn)
    .await)?;
    Ok(())
}

/// Replaces the body and mentions, and sets `edited_at`.
pub async fn edit(
    conn: &mut SqliteConnection,
    id: Id,
    content: &str,
    mentions: &[Id],
    mentions_everyone: bool,
    edited_at: Timestamp,
) -> Result<Message, Error> {
    let body = Body {
        content,
        card: &[],
        mentions,
        mentions_everyone,
    };
    edit_bound(conn, id, body, edited_at, None).await
}

/// What an edit replaces. An empty `card` removes the one the message had.
pub(crate) struct Body<'a> {
    pub content: &'a str,
    /// Must have passed [`crate::cards`].
    pub card: &'a [CardPart],
    pub mentions: &'a [Id],
    pub mentions_everyone: bool,
}

pub(crate) async fn edit_bound(
    conn: &mut SqliteConnection,
    id: Id,
    body: Body<'_>,
    edited_at: Timestamp,
    selected: Option<&[Binding]>,
) -> Result<Message, Error> {
    let content = body.content;
    let mut tx = db(conn.begin().await)?;
    let prior = get(&mut tx, id).await?.ok_or(Error::NotFound)?;
    let refs = emoji_refs::resolve(&mut tx, content, Some((id, &prior.content)), selected).await?;
    emoji_refs::clear(&mut tx, id).await?;
    emoji_refs::save(&mut tx, id, &refs).await?;
    changed(db(sqlx::query(
        "UPDATE messages SET content = ?, card = ?, edited_at = ?, mentions_everyone = ? WHERE id = ?",
    )
    .bind(content)
    .bind(card_json(body.card)?)
    .bind(edited_at.as_millis())
    .bind(i64::from(body.mentions_everyone))
    .bind(id)
    .execute(&mut *tx)
    .await)?)?;
    replace_mentions(&mut tx, id, body.mentions).await?;
    // Keep only links that survive this edit. Neither suppression nor adding a
    // new URL to an edit should initiate a network request.
    let urls = crate::previews::preview_urls(content);
    for link in super::link_previews::links(&mut tx, id).await? {
        if !urls
            .iter()
            .any(|url| super::link_previews::url_hash(url) == link.url_hash)
        {
            db(
                sqlx::query("DELETE FROM message_links WHERE message_id = ? AND url_hash = ?")
                    .bind(id)
                    .bind(link.url_hash.as_slice())
                    .execute(&mut *tx)
                    .await,
            )?;
        }
    }
    db(tx.commit().await)?;
    get(conn, id).await?.ok_or(Error::NotFound)
}

/// Sets `deleted_at` and deletes the message's reactions, in one
/// transaction. The row stays, and pages skip it.
pub async fn soft_delete(
    conn: &mut SqliteConnection,
    id: Id,
    deleted_at: Timestamp,
) -> Result<(), Error> {
    let mut tx = db(conn.begin().await)?;
    changed(db(sqlx::query(
        "UPDATE messages SET deleted_at = ? WHERE id = ?",
    )
    .bind(deleted_at.as_millis())
    .bind(id)
    .execute(&mut *tx)
    .await)?)?;
    emoji_refs::clear(&mut tx, id).await?;
    super::reactions::delete_for_message(&mut tx, id).await?;
    db(tx.commit().await)
}

/// [`soft_delete`] for every message in `channel`. Messages that are already
/// deleted keep their time.
pub(super) async fn soft_delete_all(
    conn: &mut SqliteConnection,
    channel: Id,
    deleted_at: Timestamp,
) -> Result<(), Error> {
    let mut tx = db(conn.begin().await)?;
    db(sqlx::query(
        "UPDATE messages SET deleted_at = ? WHERE channel_id = ? AND deleted_at IS NULL",
    )
    .bind(deleted_at.as_millis())
    .bind(channel)
    .execute(&mut *tx)
    .await)?;
    emoji_refs::clear_channel(&mut tx, channel).await?;
    super::reactions::delete_for_channel(&mut tx, channel).await?;
    db(tx.commit().await)
}

/// Visible messages after `after` that `user` did not write, and how many of
/// them ping `user`, by mention or by a topic they followed when it was
/// posted: `(messages, mentions)`. `Id::nil()` counts from the
/// channel's first message.
pub async fn unread(
    conn: &mut SqliteConnection,
    channel_id: Id,
    user_id: Id,
    after: Id,
) -> Result<(u32, u32), Error> {
    let (messages, mentions): (i64, i64) = db(sqlx::query_as(UNREAD)
        .bind(user_id)
        .bind(channel_id)
        .bind(after)
        .fetch_one(&mut *conn)
        .await)?;
    let count = |n: i64| u32::try_from(n).unwrap_or(u32::MAX);
    Ok((count(messages), count(mentions)))
}

/// Mentioned users, ordered by id.
pub async fn mentions(conn: &mut SqliteConnection, id: Id) -> Result<Vec<Id>, Error> {
    db(sqlx::query_scalar(
        "SELECT user_id FROM message_mentions WHERE message_id = ? ORDER BY user_id",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await)
}

/// Newest visible message in a channel.
pub async fn latest_id(conn: &mut SqliteConnection, channel_id: Id) -> Result<Option<Id>, Error> {
    db(sqlx::query_scalar(
        "SELECT id FROM messages
         WHERE channel_id = ? AND deleted_at IS NULL
         ORDER BY id DESC
         LIMIT 1",
    )
    .bind(channel_id)
    .fetch_optional(&mut *conn)
    .await)
}

/// Newest `limit` visible messages older than `before`, in ascending id order.
///
/// `before = None` pages from the newest message. `limit = 0` is empty.
pub async fn page_before(
    conn: &mut SqliteConnection,
    channel_id: Id,
    before: Option<Id>,
    limit: u32,
) -> Result<Vec<Message>, Error> {
    if limit == 0 {
        return Ok(Vec::new());
    }
    let mut rows = if let Some(before) = before {
        older_than(conn, channel_id, before, limit).await?
    } else {
        newest(conn, channel_id, limit).await?
    };
    rows.reverse();
    Ok(rows)
}

/// Oldest `limit` visible messages strictly newer than `after`.
pub async fn page_after(
    conn: &mut SqliteConnection,
    channel_id: Id,
    after: Id,
    limit: u32,
) -> Result<Vec<Message>, Error> {
    newer_than(conn, channel_id, after, limit).await
}

/// Up to `limit` visible messages around `anchor`, in ascending id order.
///
/// See the module docs for which rows are chosen. `limit = 0` is empty.
pub async fn page_around(
    conn: &mut SqliteConnection,
    channel_id: Id,
    anchor: Id,
    limit: u32,
) -> Result<Vec<Message>, Error> {
    if limit == 0 {
        return Ok(Vec::new());
    }
    if let Some(message) = visible(conn, channel_id, anchor).await? {
        return around_present(conn, channel_id, message, limit).await;
    }
    nearest(conn, channel_id, anchor, limit).await
}

async fn replace_mentions(
    conn: &mut SqliteConnection,
    message_id: Id,
    mentions: &[Id],
) -> Result<(), Error> {
    db(
        sqlx::query("DELETE FROM message_mentions WHERE message_id = ?")
            .bind(message_id)
            .execute(&mut *conn)
            .await,
    )?;
    for user_id in mentions {
        db(sqlx::query(
            "INSERT INTO message_mentions (message_id, user_id) VALUES (?, ?)
             ON CONFLICT (message_id, user_id) DO NOTHING",
        )
        .bind(message_id)
        .bind(*user_id)
        .execute(&mut *conn)
        .await)?;
    }
    Ok(())
}

async fn visible(
    conn: &mut SqliteConnection,
    channel_id: Id,
    id: Id,
) -> Result<Option<Message>, Error> {
    Ok(get(conn, id)
        .await?
        .filter(|message| message.channel_id == channel_id && message.deleted_at.is_none()))
}

async fn newest(
    conn: &mut SqliteConnection,
    channel_id: Id,
    limit: u32,
) -> Result<Vec<Message>, Error> {
    rows(conn, NEWEST, channel_id, i64::from(limit)).await
}

async fn older_than(
    conn: &mut SqliteConnection,
    channel_id: Id,
    id: Id,
    limit: u32,
) -> Result<Vec<Message>, Error> {
    if limit == 0 {
        return Ok(Vec::new());
    }
    let found = db(sqlx::query_as::<_, MessageRow>(OLDER)
        .bind(channel_id)
        .bind(id)
        .bind(i64::from(limit))
        .fetch_all(&mut *conn)
        .await)?;
    Ok(found.into_iter().map(MessageRow::into_message).collect())
}

async fn newer_than(
    conn: &mut SqliteConnection,
    channel_id: Id,
    id: Id,
    limit: u32,
) -> Result<Vec<Message>, Error> {
    if limit == 0 {
        return Ok(Vec::new());
    }
    let found = db(sqlx::query_as::<_, MessageRow>(NEWER)
        .bind(channel_id)
        .bind(id)
        .bind(i64::from(limit))
        .fetch_all(&mut *conn)
        .await)?;
    Ok(found.into_iter().map(MessageRow::into_message).collect())
}

async fn rows(
    conn: &mut SqliteConnection,
    sql: &'static str,
    channel_id: Id,
    limit: i64,
) -> Result<Vec<Message>, Error> {
    let found = db(sqlx::query_as::<_, MessageRow>(sql)
        .bind(channel_id)
        .bind(limit)
        .fetch_all(&mut *conn)
        .await)?;
    Ok(found.into_iter().map(MessageRow::into_message).collect())
}

async fn around_present(
    conn: &mut SqliteConnection,
    channel_id: Id,
    anchor: Message,
    limit: u32,
) -> Result<Vec<Message>, Error> {
    let older_slots = (limit - 1) / 2;
    let newer_slots = limit - 1 - older_slots;
    let mut older = older_than(conn, channel_id, anchor.id, older_slots).await?;
    older.reverse();
    let mut newer = newer_than(conn, channel_id, anchor.id, newer_slots).await?;
    if len_u32(older.len()) < older_slots {
        let extra = older_slots - len_u32(older.len());
        newer = newer_than(conn, channel_id, anchor.id, newer_slots + extra).await?;
    } else if len_u32(newer.len()) < newer_slots {
        let extra = newer_slots - len_u32(newer.len());
        older = older_than(conn, channel_id, anchor.id, older_slots + extra).await?;
        older.reverse();
    }
    older.push(anchor);
    older.extend(newer);
    Ok(older)
}

async fn nearest(
    conn: &mut SqliteConnection,
    channel_id: Id,
    anchor: Id,
    limit: u32,
) -> Result<Vec<Message>, Error> {
    let older = older_than(conn, channel_id, anchor, limit).await?;
    let newer = newer_than(conn, channel_id, anchor, limit).await?;
    let mut older: VecDeque<Message> = older.into_iter().rev().collect();
    let mut newer: VecDeque<Message> = newer.into_iter().collect();
    let mut picked = Vec::new();
    while picked.len() < usize::try_from(limit).unwrap_or(usize::MAX) {
        let take_older = match (
            older.back().map(|message| message.id),
            newer.front().map(|message| message.id),
        ) {
            (None, None) => break,
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (Some(left), Some(right)) => id_distance(anchor, left) <= id_distance(anchor, right),
        };
        let Some(message) = (if take_older {
            older.pop_back()
        } else {
            newer.pop_front()
        }) else {
            break;
        };
        picked.push(message);
    }
    picked.sort_by_key(|message| message.id);
    Ok(picked)
}

fn card_json(card: &[CardPart]) -> Result<Option<String>, Error> {
    if card.is_empty() {
        return Ok(None);
    }
    serde_json::to_string(card)
        .map(Some)
        .map_err(|_| Error::Corrupt("card"))
}

/// A card that can't be read shows as the message's body, so one bad row
/// doesn't take a whole page with it.
fn card_parts(id: Id, json: &str) -> Vec<CardPart> {
    serde_json::from_str(json).unwrap_or_else(|error| {
        tracing::warn!(%error, message_id = %id, "stored card is not readable");
        Vec::new()
    })
}

fn len_u32(len: usize) -> u32 {
    u32::try_from(len).unwrap_or(u32::MAX)
}

const fn id_distance(left: Id, right: Id) -> u128 {
    u128::from_be_bytes(left.as_bytes()).abs_diff(u128::from_be_bytes(right.as_bytes()))
}

#[derive(Debug, sqlx::FromRow)]
struct MessageRow {
    id: Id,
    channel_id: Id,
    author_id: Option<Id>,
    webhook_id: Option<Id>,
    webhook_name: Option<String>,
    is_test: bool,
    content: String,
    gif_id: Option<String>,
    card: Option<String>,
    reply_to: Option<Id>,
    mentions_everyone: i64,
    topic_id: Option<Id>,
    post_group: Option<String>,
    about: Option<String>,
    app_post: Option<String>,
    created_at: i64,
    edited_at: Option<i64>,
    deleted_at: Option<i64>,
}

impl MessageRow {
    fn into_message(self) -> Message {
        Message {
            id: self.id,
            channel_id: self.channel_id,
            author_id: self.author_id,
            webhook_id: self.webhook_id,
            webhook_name: self.webhook_name,
            test: self.is_test,
            content: self.content,
            gif_id: self.gif_id,
            card: self
                .card
                .map_or_else(Vec::new, |json| card_parts(self.id, &json)),
            reply_to: self.reply_to,
            mentions_everyone: self.mentions_everyone != 0,
            topic_id: self.topic_id,
            // Like a card: one bad row must not take a whole page with it.
            group: self.post_group.and_then(|json| {
                serde_json::from_str(&json)
                    .inspect_err(|error| {
                        tracing::warn!(%error, message_id = %self.id, "stored group is not readable");
                    })
                    .ok()
            }),
            about: self.about.and_then(|json| {
                serde_json::from_str(&json)
                    .inspect_err(|error| {
                        tracing::warn!(%error, message_id = %self.id, "what a message is about is not readable");
                    })
                    .ok()
            }),
            app_post: self.app_post.and_then(|json| {
                serde_json::from_str(&json)
                    .inspect_err(|error| {
                        tracing::warn!(%error, message_id = %self.id, "the app a message shows is not readable");
                    })
                    .ok()
            }),
            created_at: stamp(self.created_at),
            edited_at: stamp_opt(self.edited_at),
            deleted_at: stamp_opt(self.deleted_at),
        }
    }
}

#[cfg(test)]
mod tests {
    use sqlx::{Connection, Row, SqliteConnection};
    use ss_core::{Id, Timestamp};

    use super::{
        Extras, NewMessage, UNREAD, edit, get, insert_rows, insert_with_id, mentions, page_after,
        page_around, page_before, soft_delete, unread,
    };
    use crate::db::{
        Error, Pool, read_states, testing,
        webhooks::{self, NewWebhook},
    };

    fn message(channel: Id, author: Id, content: &str) -> NewMessage {
        NewMessage {
            channel_id: channel,
            author_id: Some(author),
            webhook_id: None,
            webhook_name: None,
            content: content.into(),
            reply_to: None,
            mentions: Vec::new(),
            mentions_everyone: false,
        }
    }

    #[tokio::test]
    #[allow(clippy::too_many_lines, reason = "the body is the pagination table")]
    async fn pages_edits_and_soft_deletes() {
        let db = testing::pool().await;
        let mut conn = db.write().await;
        let author = testing::user(&mut conn, 1).await;
        let other = testing::user(&mut conn, 2).await;
        let channel = testing::text_channel(&mut conn, 3, author.id).await;
        let ids: Vec<Id> = [10, 20, 30, 40, 50].into_iter().map(testing::id).collect();
        for (index, id) in ids.iter().copied().enumerate() {
            let mut draft = message(channel.id, author.id, &index.to_string());
            if index == 4 {
                draft.reply_to = Some(ids[0]);
                draft.mentions = vec![other.id, other.id];
            }
            insert_with_id(&mut conn, id, draft).await.unwrap();
        }
        assert_eq!(mentions(&mut conn, ids[4]).await.unwrap(), vec![other.id]);
        let edited_at = ss_core::Timestamp::from_millis(8);
        edit(&mut conn, ids[4], "changed", &[], false, edited_at)
            .await
            .unwrap();
        assert_eq!(mentions(&mut conn, ids[4]).await.unwrap().len(), 0);
        assert_eq!(
            get(&mut conn, ids[4]).await.unwrap().unwrap().edited_at,
            Some(edited_at)
        );

        let newest = page_before(&mut conn, channel.id, None, 2).await.unwrap();
        assert_eq!(ids_of(&newest), vec![ids[3], ids[4]]);
        let before = page_before(&mut conn, channel.id, Some(ids[3]), 2)
            .await
            .unwrap();
        assert_eq!(ids_of(&before), vec![ids[1], ids[2]]);
        assert_eq!(
            page_before(&mut conn, channel.id, Some(ids[0]), 2)
                .await
                .unwrap()
                .len(),
            0
        );
        assert_eq!(
            page_before(&mut conn, channel.id, None, 0)
                .await
                .unwrap()
                .len(),
            0
        );
        assert_eq!(
            page_before(&mut conn, channel.id, None, 100)
                .await
                .unwrap()
                .len(),
            5
        );

        assert_eq!(
            ids_of(&page_around(&mut conn, channel.id, ids[2], 3).await.unwrap()),
            vec![ids[1], ids[2], ids[3]]
        );
        assert_eq!(
            ids_of(&page_around(&mut conn, channel.id, ids[0], 3).await.unwrap()),
            vec![ids[0], ids[1], ids[2]]
        );
        assert_eq!(
            ids_of(&page_around(&mut conn, channel.id, ids[4], 3).await.unwrap()),
            vec![ids[2], ids[3], ids[4]]
        );
        assert_eq!(
            ids_of(&page_around(&mut conn, channel.id, ids[2], 1).await.unwrap()),
            vec![ids[2]]
        );

        let between = testing::id(25);
        assert_eq!(
            ids_of(
                &page_around(&mut conn, channel.id, between, 2)
                    .await
                    .unwrap()
            ),
            vec![ids[1], ids[2]]
        );
        assert_eq!(
            ids_of(
                &page_around(&mut conn, channel.id, between, 1)
                    .await
                    .unwrap()
            ),
            vec![ids[1]]
        );

        soft_delete(&mut conn, ids[2], ss_core::Timestamp::from_millis(9))
            .await
            .unwrap();
        assert!(
            get(&mut conn, ids[2])
                .await
                .unwrap()
                .unwrap()
                .deleted_at
                .is_some()
        );
        let after_delete = page_around(&mut conn, channel.id, ids[2], 3).await.unwrap();
        assert!(!ids_of(&after_delete).contains(&ids[2]));
        assert!(matches!(
            insert_with_id(&mut conn, ids[0], message(channel.id, author.id, "again")).await,
            Err(Error::Conflict)
        ));
        assert!(matches!(
            insert_with_id(
                &mut conn,
                testing::id(60),
                message(testing::id(99), author.id, "missing"),
            )
            .await,
            Err(Error::ForeignKey)
        ));
    }

    /// One message per case, and whether it is unread and pings `me`.
    #[tokio::test]
    async fn unread_counts_each_kind_of_message() {
        let db = testing::pool().await;
        let mut conn = db.write().await;
        let me = testing::user(&mut conn, 1).await.id;
        let other = testing::user(&mut conn, 2).await.id;
        let channel = testing::text_channel(&mut conn, 3, other).await.id;
        let elsewhere = testing::text_channel(&mut conn, 4, other).await.id;
        let empty = testing::text_channel(&mut conn, 5, other).await.id;
        let hook = webhooks::insert(
            &mut conn,
            NewWebhook {
                id: testing::id(6),
                channel_id: channel,
                name: "hook".into(),
                token_hash: "hash".into(),
                created_by: other,
            },
        )
        .await
        .unwrap()
        .id;

        let (user, own, webhook) = (Some(other), Some(me), None);
        let (kept, deleted) = (false, true);
        // (case, author, channel, mentions, everyone, deleted, expected)
        let cases = [
            ("plain", user, channel, vec![], false, kept, (1, 0)),
            (
                "direct",
                user,
                channel,
                vec![other, me],
                false,
                kept,
                (1, 1),
            ),
            ("not me", user, channel, vec![other], false, kept, (1, 0)),
            ("everyone", user, channel, vec![], true, kept, (1, 1)),
            ("both, once", user, channel, vec![me], true, kept, (1, 1)),
            ("webhook", webhook, channel, vec![], false, kept, (1, 0)),
            (
                "webhook ping",
                webhook,
                channel,
                vec![me],
                false,
                kept,
                (1, 1),
            ),
            ("own", own, channel, vec![me], true, kept, (0, 0)),
            ("deleted", user, channel, vec![me], true, deleted, (0, 0)),
            ("elsewhere", user, elsewhere, vec![me], true, kept, (0, 0)),
        ];

        let mut before = Id::nil();
        let mut total = (0, 0);
        for (n, (case, author_id, room, mentions, everyone, delete, expected)) in (10..).zip(cases)
        {
            let new = NewMessage {
                author_id,
                webhook_id: author_id.is_none().then_some(hook),
                mentions,
                mentions_everyone: everyone,
                ..message(room, other, case)
            };
            let id = insert_with_id(&mut conn, testing::id(n), new)
                .await
                .unwrap()
                .id;
            if delete {
                soft_delete(&mut conn, id, ss_core::Timestamp::from_millis(9))
                    .await
                    .unwrap();
            }
            let counts = unread(&mut conn, channel, me, before).await.unwrap();
            assert_eq!(counts, expected, "{case}");
            before = id;
            total = (total.0 + counts.0, total.1 + counts.1);
        }
        assert_eq!(total, (7, 4));
        for (case, channel, after, expected) in [
            ("from the first message", channel, Id::nil(), total),
            ("part way", channel, testing::id(13), (3, 2)),
            ("nothing unread", channel, before, (0, 0)),
            ("no messages", empty, Id::nil(), (0, 0)),
        ] {
            let counts = unread(&mut conn, channel, me, after).await.unwrap();
            assert_eq!(counts, expected, "{case}");
        }
    }

    /// Issue 271: every lookup of a mention or follower is by message,
    /// never a read of the whole table. Only the `message_id=?` constraint is checked,
    /// so index names and the rest of `SQLite`'s wording may change.
    #[tokio::test]
    async fn unread_looks_mentions_up_by_message() {
        let db = testing::pool().await;
        let mut conn = db.write().await;
        let me = testing::user(&mut conn, 1).await.id;
        let other = testing::user(&mut conn, 2).await.id;
        let channel = testing::text_channel(&mut conn, 3, other).await.id;
        for n in 10..60 {
            let mut new = message(channel, other, "text");
            new.mentions = vec![if n % 5 == 0 { me } else { other }];
            insert_with_id(&mut conn, testing::id(n), new)
                .await
                .unwrap();
        }
        assert_eq!(
            unread(&mut conn, channel, me, Id::nil()).await.unwrap(),
            (50, 10)
        );

        let plan: Vec<String> =
            sqlx::query(sqlx::AssertSqlSafe(format!("EXPLAIN QUERY PLAN {UNREAD}")))
                .bind(me)
                .bind(channel)
                .bind(Id::nil())
                .fetch_all(&mut *conn)
                .await
                .unwrap()
                .iter()
                .map(|row| row.get("detail"))
                .collect();
        for table in ["message_mentions", "message_followers"] {
            let lookups: Vec<&String> = plan.iter().filter(|step| step.contains(table)).collect();
            assert!(!lookups.is_empty(), "no {table} lookup in {plan:?}");
            assert!(
                lookups.iter().all(|step| step.contains("message_id=?")),
                "reads {table} of other messages: {plan:?}"
            );
        }
    }

    /// Saves one message as the handlers do, with the clock at `now`.
    async fn save(conn: &mut SqliteConnection, channel: Id, author: Id, now: i64) -> Id {
        let mut tx = conn.begin().await.unwrap();
        let new = message(channel, author, "text");
        let stored = insert_rows(&mut tx, new, Timestamp::from_millis(now), Extras::default())
            .await
            .unwrap();
        tx.commit().await.unwrap();
        assert_eq!(stored.created_at.as_millis(), now);
        stored.id
    }

    async fn shown(conn: &mut SqliteConnection, channel: Id) -> Vec<Id> {
        ids_of(&page_before(conn, channel, None, 1000).await.unwrap())
    }

    const NOON: i64 = 1_800_000_000_000;
    const MINUTE: i64 = 60_000;
    const DAY: i64 = 24 * 60 * MINUTE;

    /// Issue 308. Pages, unread counts and read positions all follow.
    #[tokio::test]
    async fn messages_saved_in_one_millisecond_keep_their_order() {
        let db = testing::pool().await;
        let mut conn = db.write().await;
        let me = testing::user(&mut conn, 1).await.id;
        let other = testing::user(&mut conn, 2).await.id;
        let channel = testing::text_channel(&mut conn, 3, other).await.id;
        let mut saved = Vec::new();
        for _ in 0..200 {
            saved.push(save(&mut conn, channel, other, NOON).await);
        }
        assert_eq!(shown(&mut conn, channel).await, saved);
        for (index, id) in saved.iter().enumerate().step_by(20) {
            let older = page_before(&mut conn, channel, Some(*id), 1000).await;
            assert_eq!(ids_of(&older.unwrap()), saved[..index]);
            let newer = page_after(&mut conn, channel, *id, 1000).await.unwrap();
            assert_eq!(ids_of(&newer), saved[index + 1..]);
            let read = read_states::upsert(&mut conn, me, channel, *id).await;
            assert_eq!(read.unwrap().last_read_message_id, *id);
            let left = u32::try_from(saved.len() - index - 1).unwrap();
            let counts = unread(&mut conn, channel, me, *id).await.unwrap();
            assert_eq!(counts, (left, 0));
        }
    }

    /// Conversations are listed by their newest message, so the order holds
    /// between channels too, also when the newest message was deleted.
    #[tokio::test]
    async fn the_order_holds_between_channels_and_after_a_deletion() {
        let db = testing::pool().await;
        let mut conn = db.write().await;
        let author = testing::user(&mut conn, 1).await.id;
        let one = testing::text_channel(&mut conn, 2, author).await.id;
        let two = testing::text_channel(&mut conn, 3, author).await.id;
        let mut saved = Vec::new();
        for n in 0..60 {
            let channel = if n % 2 == 0 { one } else { two };
            let id = save(&mut conn, channel, author, NOON).await;
            if n % 3 == 0 {
                soft_delete(&mut conn, id, Timestamp::from_millis(NOON))
                    .await
                    .unwrap();
            }
            saved.push(id);
        }
        assert!(saved.is_sorted(), "{saved:?}");
    }

    #[tokio::test]
    async fn the_order_holds_when_the_clock_moves_back_and_after_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.db");
        let (channel, author, mut saved);
        {
            let db = Pool::open(&path).await.unwrap();
            let mut conn = db.write().await;
            author = testing::user(&mut conn, 1).await.id;
            channel = testing::text_channel(&mut conn, 2, author).await.id;
            saved = vec![save(&mut conn, channel, author, NOON).await];
            for back in [1, 20, MINUTE, MINUTE, 60 * MINUTE, DAY - MINUTE, 5] {
                saved.push(save(&mut conn, channel, author, NOON - back).await);
            }
        }
        let db = Pool::open(&path).await.unwrap();
        let mut conn = db.write().await;
        for now in [NOON - MINUTE, NOON - 1, NOON, NOON, NOON + 1] {
            saved.push(save(&mut conn, channel, author, now).await);
        }
        assert_eq!(shown(&mut conn, channel).await, saved);
        // Ids stay with the newest time seen, however long the clock is behind.
        assert!(
            saved
                .iter()
                .all(|id| i64::try_from(id.timestamp_ms()).unwrap() <= NOON + 1)
        );
    }

    /// After a year in the future, new messages use the corrected clock at
    /// once. They keep their own order, below the ones dated ahead.
    #[tokio::test]
    async fn a_large_clock_change_leaves_no_ids_far_ahead() {
        let db = testing::pool().await;
        let mut conn = db.write().await;
        let author = testing::user(&mut conn, 1).await.id;
        let channel = testing::text_channel(&mut conn, 2, author).await.id;
        let ahead = save(&mut conn, channel, author, NOON + 365 * DAY).await;
        let mut saved = Vec::new();
        for now in [NOON, NOON, NOON, NOON - MINUTE, NOON - MINUTE, NOON] {
            saved.push(save(&mut conn, channel, author, now).await);
        }
        for id in &saved {
            let time = i64::try_from(id.timestamp_ms()).unwrap();
            assert!((NOON..NOON + 10).contains(&time), "{time}");
        }
        saved.push(ahead);
        assert_eq!(shown(&mut conn, channel).await, saved);
        // Once the clock is within a day of them, order holds for all again.
        for now in [NOON + 364 * DAY, NOON + 365 * DAY, NOON + 366 * DAY] {
            saved.push(save(&mut conn, channel, author, now).await);
        }
        assert_eq!(shown(&mut conn, channel).await, saved);
        // A clock reset to 1970 posts too.
        let reset = save(&mut conn, channel, author, 0).await;
        assert!(reset < saved[0]);
        assert!(save(&mut conn, channel, author, 0).await > reset);
    }

    fn ids_of(messages: &[super::Message]) -> Vec<Id> {
        messages.iter().map(|message| message.id).collect()
    }
}
