//! Pinned HTTPS search, with result visibility checked against the current client state.
use crate::{Client, Error, http::read_bounded};
use serde::{Deserialize, Serialize};
use ss_core::Id;
/// Search request. Dates are UTC milliseconds, exclusive bounds.
#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchRequest {
    /// Literal words, not an FTS expression.
    pub q: String,
    /// Conversation ULID or all visible conversations.
    pub channel: Option<String>,
    /// Author ULID.
    pub from: Option<String>,
    /// Strictly older timestamp.
    pub before: Option<i64>,
    /// Strictly newer timestamp.
    pub after: Option<i64>,
    /// `link`, `file` or `image`.
    pub has: Option<String>,
}
/// Search result text. Excerpt markers are interpreted as text, never HTML.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    /// Message ULID.
    pub id: String,
    /// Conversation ULID.
    pub channel_id: String,
    /// Author ULID for account posts.
    pub author_id: Option<String>,
    /// Display name.
    pub author_name: String,
    /// Milliseconds represented as decimal text.
    pub created_at: String,
    /// U+0001 and U+0002 delimit matches inside a plain-text excerpt.
    pub excerpt: String,
    /// The message's reactions as this member sees them, from servers
    /// advertising `reactions`; empty otherwise.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reactions: Vec<SearchReaction>,
    #[serde(default, skip_serializing)]
    next_reactions: Option<String>,
}
/// One emoji's reactions on a search hit (`Message.reactions` in JSON).
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchReaction {
    /// `{unicode}` or `{customId}`, exactly one.
    pub emoji: SearchReactionEmoji,
    /// Members who reacted with it.
    pub count: u32,
    /// Whether this member is one of them.
    #[serde(default)]
    pub me: bool,
}
/// A reaction's emoji: one Unicode emoji, or a custom emoji ID and fallback name.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchReactionEmoji {
    /// The Unicode emoji.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unicode: Option<String>,
    /// The custom emoji's name, without colons.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<String>,
    /// Stable custom identity and fallback name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_id: Option<ss_proto::v1::CustomReaction>,
}
/// Detached search capability; networking never holds the desktop clients mutex.
pub struct SearchSession {
    session: crate::http::HttpSession,
    store: crate::StateStore,
    generation: u64,
}
impl Client {
    /// Capture the authenticated connection and current visibility store.
    pub fn search_session(
        &self,
    ) -> impl std::future::Future<Output = Result<SearchSession, Error>> {
        let generation = self.store.read().generation;
        std::future::ready(self.http_session().map(|session| SearchSession {
            generation,
            store: self.state(),
            session,
        }))
    }
    /// Search current visible conversations.
    pub async fn search_messages(&self, query: &SearchRequest) -> Result<Vec<SearchHit>, Error> {
        self.search_session().await?.search_messages(query).await
    }
}
impl SearchSession {
    /// Read two authorized text-channel excerpts without opening a conversation or advancing read cursors.
    pub async fn recent_channels(&self) -> Result<Vec<SearchHit>, Error> {
        let url = self
            .session
            .base
            .join("api/v1/recent-channels")
            .expect("static URL");
        let reply = self
            .session
            .http
            .get(url)
            .bearer_auth(&self.session.token)
            .timeout(std::time::Duration::from_secs(10))
            .send()
            .await?;
        let body = read_bounded(reply, 16 * 1024).await?;
        let rows: Vec<SearchHit> = serde_json::from_slice(&body)?;
        if rows.len() > 2 {
            return Err(Error::Protocol("oversized channel overview"));
        }
        self.visible_hits(rows, true)
    }

    /// Search current visible conversations. Results are not persisted in the message cache.
    pub async fn search_messages(&self, query: &SearchRequest) -> Result<Vec<SearchHit>, Error> {
        let session = &self.session;
        let mut url = session.base.join("api/v1/search").expect("static URL");
        {
            let mut args = url.query_pairs_mut();
            args.append_pair("q", &query.q).append_pair("limit", "50");
            for (key, value) in [
                ("channel", query.channel.as_ref()),
                ("from", query.from.as_ref()),
                ("has", query.has.as_ref()),
            ] {
                if let Some(value) = value {
                    args.append_pair(key, value);
                }
            }
            if let Some(value) = query.before {
                args.append_pair("before", &value.to_string());
            }
            if let Some(value) = query.after {
                args.append_pair("after", &value.to_string());
            }
        }
        let reply = session
            .http
            .get(url)
            .bearer_auth(&session.token)
            .timeout(std::time::Duration::from_secs(10))
            .send()
            .await?;
        if reply.status().as_u16() == 400 {
            return Err(Error::Protocol(
                "Use 1 to 16 search words (at most 256 characters) and valid filters",
            ));
        }
        // 1 MiB, as a history page: hits carry their reactions (up to 100
        // summaries each), which can use up to 700 KiB for 50 hits.
        let body = read_bounded(reply, 1024 * 1024).await?;
        let mut rows: Vec<SearchHit> = serde_json::from_slice(&body)?;
        if rows.len() > 50 {
            return Err(Error::Protocol("oversized search page"));
        }
        for hit in &mut rows {
            if let Some(cursor) = hit.next_reactions.take() {
                let channel: Id = hit
                    .channel_id
                    .parse()
                    .map_err(|_| Error::Protocol("invalid channel"))?;
                let message: Id = hit
                    .id
                    .parse()
                    .map_err(|_| Error::Protocol("invalid message"))?;
                let url = session
                    .base
                    .join(&format!(
                        "api/v1/channels/{channel}/messages/{message}/reaction-summaries"
                    ))
                    .map_err(|_| Error::Protocol("invalid summary URL"))?;
                crate::history::read_overflow(
                    &session.http,
                    url.as_str(),
                    &session.token,
                    cursor,
                    &mut hit.reactions,
                )
                .await?;
            }
        }
        self.visible_hits(rows, false)
    }

    fn visible_hits(&self, rows: Vec<SearchHit>, text_only: bool) -> Result<Vec<SearchHit>, Error> {
        let state = self.store.read();
        if state.generation != self.generation
            || state.connection != crate::ConnectionState::Connected
        {
            return Err(Error::Disconnected);
        }
        let mut result = Vec::new();
        for row in rows {
            let _ = row
                .id
                .parse::<Id>()
                .map_err(|_| Error::Protocol("invalid search message"))?;
            let channel = row
                .channel_id
                .parse::<Id>()
                .map_err(|_| Error::Protocol("invalid search channel"))?;
            if let Some(author) = &row.author_id {
                let _ = author
                    .parse::<Id>()
                    .map_err(|_| Error::Protocol("invalid search author"))?;
            }
            let stamp = row
                .created_at
                .parse::<i64>()
                .map_err(|_| Error::Protocol("invalid search date"))?;
            if !(-8_640_000_000_000_000..=8_640_000_000_000_000).contains(&stamp) {
                return Err(Error::Protocol("invalid search date"));
            }
            if text_only
                && (!state
                    .channels
                    .get(&channel)
                    .is_some_and(|c| c.kind == i32::from(crate::v1::ChannelKind::Text))
                    || crate::authority::ChatRights::of(&state, channel).is_none())
            {
                continue;
            }
            if crate::authority::visible_conversation(&state, channel) {
                result.push(row);
            }
        }
        Ok(result)
    }
}
