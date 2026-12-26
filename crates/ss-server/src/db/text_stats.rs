//! Counts of one member's own text activity, for their stats. Worked out from
//! the stored messages and reactions when asked; nothing is kept for it.
use super::{Error, db, search::visibility_json};
use futures::TryStreamExt;
use serde::Serialize;
use sqlx::{Connection, SqliteConnection};
use ss_core::{ChannelKind, Id};
use std::{collections::BTreeMap, ops::Range};

/// Small enough to sort into local days in every time zone.
const QUARTER_HOUR: i64 = 15 * 60 * 1000;

/// Which counts. Times are Unix milliseconds.
pub struct Query<'a> {
    /// The member asking.
    pub user: Id,
    /// When it happened, not when the message it is about was written.
    pub time: Range<i64>,
    /// Channels they can see now. What others did elsewhere is left out.
    pub visible: &'a [Id],
}

/// Everything a member did in a time range, and what others did in return.
/// Deleted messages do not count.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextStats {
    /// By channel.
    pub rooms: BTreeMap<Id, Room>,
    /// Members they replied to.
    pub replied_to: BTreeMap<Id, u32>,
    /// Members who replied to them.
    pub replied_by: BTreeMap<Id, u32>,
    /// Reactions to the messages of others.
    pub given: Reactions,
    /// Reactions by others to their messages.
    pub received: Reactions,
    /// Their messages with the most reactions, most first.
    pub top: Vec<Top>,
}

/// Messages in one channel.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Room {
    /// What kind of channel.
    pub kind: RoomKind,
    /// The other member of a direct conversation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub person: Option<Id>,
    /// By quarter hour, numbered from 1970.
    pub quarters: BTreeMap<i64, Counts>,
}

/// Whether others on the server could read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RoomKind {
    /// A channel of the server.
    Channel,
    /// A direct conversation.
    Direct,
    /// A group conversation.
    Group,
}

/// Messages, words, replies, files, links and GIFs, in that order.
pub type Counts = [u32; 6];

/// Reactions by emoji and by the other member.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Reactions {
    /// By stored emoji key.
    pub emoji: BTreeMap<String, Emoji>,
    /// Posts from webhooks have nobody here.
    pub people: BTreeMap<Id, u32>,
}

/// One emoji.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Emoji {
    /// How often.
    pub count: u32,
    /// The name of a custom emoji.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// One message, never its text.
#[derive(Debug, PartialEq, Eq, Serialize, sqlx::FromRow)]
pub struct Top {
    /// The channel.
    pub room: Id,
    /// The message.
    pub id: Id,
    /// Reactions by others, whenever they came.
    pub reactions: u32,
}

/// Words and links in a message. A mention or a custom emoji is not a word.
fn words_and_links(content: &str) -> (u32, u32) {
    let (mut words, mut links) = (0, 0);
    for token in content.split_whitespace() {
        let lower = token.to_ascii_lowercase();
        let emoji = token.len() > 2 && token.starts_with(':') && token.ends_with(':');
        let mention = token.starts_with("<@");
        if lower.contains("https://") || lower.contains("http://") {
            links += 1;
        } else if !emoji && !mention && token.contains(char::is_alphanumeric) {
            words += 1;
        }
    }
    (words, links)
}

#[derive(sqlx::FromRow)]
struct Own {
    channel_id: Id,
    kind: i64,
    created_at: i64,
    content: String,
    gif: bool,
    reply: bool,
    replied_to: Option<Id>,
    files: u32,
}

/// Count everything for one member, from one moment of the database.
pub async fn count(conn: &mut SqliteConnection, query: &Query<'_>) -> Result<TextStats, Error> {
    let mut tx = db(conn.begin().await)?;
    let mut stats = TextStats::default();
    own_messages(&mut tx, query, &mut stats).await?;
    stats.given = given(&mut tx, query).await?;
    let visible = visibility_json(query.visible)?;
    stats.received = received(&mut tx, query, &visible).await?;
    stats.replied_by = replied_by(&mut tx, query, &visible).await?;
    stats.top = top(&mut tx, query, &visible).await?;
    Ok(stats)
}

/// One row at a time: a month of long messages can be large.
async fn own_messages(
    conn: &mut SqliteConnection,
    query: &Query<'_>,
    stats: &mut TextStats,
) -> Result<(), Error> {
    let mut direct = Vec::new();
    {
        let mut rows = sqlx::query_as::<_, Own>(
            "SELECT m.channel_id, c.kind, m.created_at, m.content,
                    m.gif_id IS NOT NULL AS gif, m.reply_to IS NOT NULL AS reply,
                    (SELECT p.author_id FROM messages p WHERE p.id = m.reply_to) AS replied_to,
                    (SELECT COUNT(*) FROM attachments a WHERE a.message_id = m.id) AS files
             FROM channels c CROSS JOIN messages m ON m.channel_id = c.id
             WHERE m.author_id = ? AND m.created_at >= ? AND m.created_at < ?
               AND m.deleted_at IS NULL",
        )
        .bind(query.user)
        .bind(query.time.start)
        .bind(query.time.end)
        .fetch(&mut *conn);
        while let Some(row) = db(rows.try_next().await)? {
            let room = stats.rooms.entry(row.channel_id).or_insert_with(|| {
                let kind = if row.kind == ChannelKind::Dm.as_i64() {
                    direct.push(row.channel_id);
                    RoomKind::Direct
                } else if row.kind == ChannelKind::GroupDm.as_i64() {
                    RoomKind::Group
                } else {
                    RoomKind::Channel
                };
                Room {
                    kind,
                    person: None,
                    quarters: BTreeMap::new(),
                }
            });
            let counts = room
                .quarters
                .entry(row.created_at.div_euclid(QUARTER_HOUR))
                .or_default();
            let (words, links) = words_and_links(&row.content);
            let added = [1, words, row.reply.into(), row.files, links, row.gif.into()];
            for (count, added) in counts.iter_mut().zip(added) {
                *count = count.saturating_add(added);
            }
            if let Some(person) = row.replied_to.filter(|person| *person != query.user) {
                *stats.replied_to.entry(person).or_default() += 1;
            }
        }
    }
    for room in direct {
        let person: Option<Id> = db(sqlx::query_scalar(
            "SELECT user_id FROM channel_members WHERE channel_id = ? AND user_id <> ?",
        )
        .bind(room)
        .bind(query.user)
        .fetch_optional(&mut *conn)
        .await)?;
        if let Some(room) = stats.rooms.get_mut(&room) {
            room.person = person;
        }
    }
    Ok(())
}

/// Emoji, its custom name, the other member and how often.
type Grouped = (String, Option<String>, Option<Id>, u32);

fn reactions(rows: Vec<Grouped>) -> Reactions {
    let mut reactions = Reactions::default();
    for (key, name, person, count) in rows {
        let emoji = reactions.emoji.entry(key).or_default();
        emoji.count += count;
        emoji.name = emoji.name.take().max(name);
        if let Some(person) = person {
            *reactions.people.entry(person).or_default() += count;
        }
    }
    reactions
}

/// A member's reaction to their own message is no stat. The first copy of the
/// reactions is read from an index alone, and the second only where it matches.
async fn given(conn: &mut SqliteConnection, query: &Query<'_>) -> Result<Reactions, Error> {
    let rows = sqlx::query_as::<_, Grouped>(
        "SELECT r.emoji, MAX(n.custom_name), m.author_id, COUNT(*)
         FROM message_reactions r CROSS JOIN messages m ON m.id = r.message_id
         CROSS JOIN message_reactions n ON n.message_id = r.message_id
           AND n.user_id = r.user_id AND n.emoji = r.emoji
         WHERE r.user_id = ? AND r.created_at >= ? AND r.created_at < ?
           AND m.deleted_at IS NULL AND m.author_id IS NOT r.user_id
         GROUP BY r.emoji, m.author_id",
    )
    .bind(query.user)
    .bind(query.time.start)
    .bind(query.time.end)
    .fetch_all(conn)
    .await;
    Ok(reactions(db(rows)?))
}

async fn received(
    conn: &mut SqliteConnection,
    query: &Query<'_>,
    visible: &str,
) -> Result<Reactions, Error> {
    let rows = sqlx::query_as::<_, Grouped>(
        "SELECT r.emoji, MAX(n.custom_name), r.user_id, COUNT(*)
         FROM channels c CROSS JOIN messages m ON m.channel_id = c.id
         CROSS JOIN message_reactions r ON r.message_id = m.id
         CROSS JOIN message_reactions n ON n.message_id = r.message_id
           AND n.user_id = r.user_id AND n.emoji = r.emoji
         WHERE m.author_id = ?1 AND r.created_at >= ?2 AND r.created_at < ?3
           AND r.user_id <> ?1 AND m.deleted_at IS NULL
           AND hex(c.id) IN (SELECT value FROM json_each(?4))
         GROUP BY r.emoji, r.user_id",
    )
    .bind(query.user)
    .bind(query.time.start)
    .bind(query.time.end)
    .bind(visible)
    .fetch_all(conn)
    .await;
    Ok(reactions(db(rows)?))
}

async fn replied_by(
    conn: &mut SqliteConnection,
    query: &Query<'_>,
    visible: &str,
) -> Result<BTreeMap<Id, u32>, Error> {
    let rows: Result<Vec<(Id, u32)>, _> = sqlx::query_as(
        "SELECT m.author_id, COUNT(*)
         FROM messages m JOIN messages mine ON mine.id = m.reply_to
         WHERE m.created_at >= ?2 AND m.created_at < ?3 AND m.deleted_at IS NULL
           AND m.author_id IS NOT NULL AND m.author_id <> ?1 AND mine.author_id = ?1
           AND hex(m.channel_id) IN (SELECT value FROM json_each(?4))
         GROUP BY m.author_id",
    )
    .bind(query.user)
    .bind(query.time.start)
    .bind(query.time.end)
    .bind(visible)
    .fetch_all(conn)
    .await;
    Ok(db(rows)?.into_iter().collect())
}

async fn top(
    conn: &mut SqliteConnection,
    query: &Query<'_>,
    visible: &str,
) -> Result<Vec<Top>, Error> {
    db(sqlx::query_as(
        "SELECT m.channel_id AS room, m.id, COUNT(*) AS reactions
         FROM channels c CROSS JOIN messages m ON m.channel_id = c.id
         CROSS JOIN message_reactions r ON r.message_id = m.id
         WHERE m.author_id = ?1 AND m.created_at >= ?2 AND m.created_at < ?3
           AND m.deleted_at IS NULL AND r.user_id <> ?1
           AND hex(c.id) IN (SELECT value FROM json_each(?4))
         GROUP BY m.id ORDER BY reactions DESC, m.id LIMIT 5",
    )
    .bind(query.user)
    .bind(query.time.start)
    .bind(query.time.end)
    .bind(visible)
    .fetch_all(conn)
    .await)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::testing::{id, pool, text_channel, user};

    const HOUR: i64 = 4 * QUARTER_HOUR;

    async fn channel(conn: &mut SqliteConnection, n: u8, kind: ChannelKind, members: &[Id]) -> Id {
        text_channel(conn, n, members[0]).await;
        sqlx::query("UPDATE channels SET kind = ? WHERE id = ?")
            .bind(kind.as_i64())
            .bind(id(n))
            .execute(&mut *conn)
            .await
            .unwrap();
        for member in members {
            sqlx::query("INSERT INTO channel_members (channel_id, user_id) VALUES (?, ?)")
                .bind(id(n))
                .bind(member)
                .execute(&mut *conn)
                .await
                .unwrap();
        }
        id(n)
    }

    struct Post<'a> {
        n: u8,
        room: Id,
        author: Option<Id>,
        at: i64,
        text: &'a str,
        reply: Option<u8>,
    }

    async fn post(conn: &mut SqliteConnection, post: Post<'_>) {
        sqlx::query(
            "INSERT INTO messages (id, channel_id, author_id, content, reply_to, created_at)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(id(post.n))
        .bind(post.room)
        .bind(post.author)
        .bind(post.text)
        .bind(post.reply.map(id))
        .bind(post.at)
        .execute(conn)
        .await
        .unwrap();
    }

    async fn react(conn: &mut SqliteConnection, message: u8, user: Id, emoji: &str, at: i64) {
        crate::db::reactions::insert(conn, id(message), user, emoji, at)
            .await
            .unwrap();
    }

    async fn stats(conn: &mut SqliteConnection, user: Id, visible: &[Id]) -> TextStats {
        let time = HOUR..10 * HOUR;
        count(
            conn,
            &Query {
                user,
                time,
                visible,
            },
        )
        .await
        .unwrap()
    }

    #[test]
    fn only_words_are_words() {
        for (text, expected) in [
            ("See you at 8, ok?", (5, 0)),
            ("  \n", (0, 0)),
            (
                "\u{1f389} - :party_cat: <@01ARZ3NDEKTSV4RRFFQ69G5FAV>",
                (0, 0),
            ),
            ("look (HTTPS://example.org/a) http://b.example", (1, 2)),
            ("så gøy: ja", (3, 0)),
        ] {
            assert_eq!(words_and_links(text), expected, "{text}");
        }
    }

    #[tokio::test]
    async fn own_messages_are_counted_by_room_and_quarter() {
        let pool = pool().await;
        let mut conn = pool.write().await;
        let (me, mina) = (user(&mut conn, 1).await.id, user(&mut conn, 2).await.id);
        let general = text_channel(&mut conn, 10, me).await.id;
        let direct = channel(&mut conn, 11, ChannelKind::Dm, &[me, mina]).await;
        let group = channel(&mut conn, 12, ChannelKind::GroupDm, &[me, mina]).await;
        let own = |n, room, at, text, reply| Post {
            n,
            room,
            author: Some(me),
            at,
            text,
            reply,
        };
        post(&mut conn, own(20, general, HOUR - 1, "too early", None)).await;
        post(&mut conn, own(21, general, HOUR, "first one", None)).await;
        let hers = Post {
            author: Some(mina),
            ..own(22, general, HOUR, "hers", None)
        };
        post(&mut conn, hers).await;
        post(&mut conn, own(23, general, HOUR + 5, "yes", Some(22))).await;
        // Replying to yourself is a reply, but not to anybody.
        let at = HOUR + QUARTER_HOUR;
        post(
            &mut conn,
            own(24, general, at, "https://a.example", Some(23)),
        )
        .await;
        post(&mut conn, own(25, direct, at, "hi", None)).await;
        post(&mut conn, own(26, group, at, "hi all", None)).await;
        post(&mut conn, own(27, general, at, "a mistake", None)).await;
        post(&mut conn, own(28, general, 10 * HOUR, "too late", None)).await;
        sqlx::query("UPDATE messages SET deleted_at = 1 WHERE id = ?")
            .bind(id(27))
            .execute(&mut *conn)
            .await
            .unwrap();
        sqlx::query("UPDATE messages SET gif_id = 'abc' WHERE id = ?")
            .bind(id(26))
            .execute(&mut *conn)
            .await
            .unwrap();
        for n in [40, 41] {
            sqlx::query(
                "INSERT INTO attachments (id, uploader_id, message_id, filename, mime, size,
                 sha256, storage_path, created_at) VALUES (?, ?, ?, 'a', 'a/b', 1, zeroblob(32), 'a', 1)",
            )
            .bind(id(n))
            .bind(me)
            .bind(id(25))
            .execute(&mut *conn)
            .await
            .unwrap();
        }

        // What a member wrote counts, also where they can no longer look.
        let stats = stats(&mut conn, me, &[]).await;
        let first = HOUR / QUARTER_HOUR;
        assert_eq!(
            stats.rooms[&general].quarters,
            [(first, [2, 3, 1, 0, 0, 0]), (first + 1, [1, 0, 1, 0, 1, 0])].into()
        );
        let quarter = |counts| [(first + 1, counts)].into();
        let expected = Room {
            kind: RoomKind::Direct,
            person: Some(mina),
            quarters: quarter([1, 1, 0, 2, 0, 0]),
        };
        assert_eq!(stats.rooms[&direct], expected);
        assert_eq!(stats.rooms[&group].kind, RoomKind::Group);
        assert_eq!(stats.rooms[&group].quarters, quarter([1, 2, 0, 0, 0, 1]));
        assert_eq!(stats.rooms.len(), 3);
        assert_eq!(stats.replied_to, [(mina, 1)].into());
    }

    #[tokio::test]
    async fn others_only_count_where_the_member_can_see_them() {
        let pool = pool().await;
        let mut conn = pool.write().await;
        let (me, mina) = (user(&mut conn, 1).await.id, user(&mut conn, 2).await.id);
        let owen = user(&mut conn, 3).await.id;
        let general = text_channel(&mut conn, 10, me).await.id;
        let hidden = text_channel(&mut conn, 11, me).await.id;
        for (n, room, author, at, reply) in [
            // Written long before the time that is asked about.
            (20, general, Some(me), 1, None),
            (21, hidden, Some(me), 2 * HOUR, None),
            (22, general, Some(me), 2 * HOUR, None),
            (23, general, Some(mina), 3 * HOUR, Some(20)),
            (24, hidden, Some(owen), 3 * HOUR, Some(21)),
            (25, general, None, 3 * HOUR, Some(22)),
            (26, general, Some(me), 3 * HOUR, Some(22)),
        ] {
            let text = "x";
            let message = Post {
                n,
                room,
                author,
                at,
                text,
                reply,
            };
            post(&mut conn, message).await;
        }
        for (message, user, emoji, at) in [
            (20, mina, "👍", 4 * HOUR),
            (20, owen, "👍", 11 * HOUR),
            (21, owen, "🎉", 4 * HOUR),
            (22, mina, "👍", 4 * HOUR),
            (22, mina, "🎉", 4 * HOUR),
            (22, owen, "🎉", 11 * HOUR),
            // Their own reaction to their own message.
            (22, me, "🎉", 4 * HOUR),
            (23, me, "😀", 4 * HOUR),
            (24, me, "😀", 4 * HOUR),
            (25, me, "😀", 4 * HOUR),
            (25, me, "👍", 11 * HOUR),
        ] {
            react(&mut conn, message, user, emoji, at).await;
        }
        let of = |emoji: &[(&str, u32)], people: &[(Id, u32)]| Reactions {
            emoji: emoji
                .iter()
                .map(|(key, count)| {
                    let count = *count;
                    ((*key).to_owned(), Emoji { count, name: None })
                })
                .collect(),
            people: people.iter().copied().collect(),
        };
        let seen = stats(&mut conn, me, &[general]).await;
        assert_eq!(seen.replied_by, [(mina, 1)].into());
        assert_eq!(seen.received, of(&[("👍", 2), ("🎉", 1)], &[(mina, 3)]));
        // A webhook post has emoji but nobody behind it.
        assert_eq!(seen.given, of(&[("😀", 3)], &[(mina, 1), (owen, 1)]));
        let top = |room, n, reactions| Top {
            room,
            id: id(n),
            reactions,
        };
        assert_eq!(seen.top, [top(general, 22, 3)]);

        let all = stats(&mut conn, me, &[general, hidden]).await;
        assert_eq!(all.replied_by, [(mina, 1), (owen, 1)].into());
        assert_eq!(all.top, [top(general, 22, 3), top(hidden, 21, 1)]);
        assert_eq!(
            stats(&mut conn, owen, &[]).await.received,
            Reactions::default()
        );
    }
}
