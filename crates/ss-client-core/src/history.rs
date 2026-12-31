//! Pinned HTTPS pagination and protobuf-JSON decoding.
use crate::{
    Client, ClientEvent, Error, ServerAddr,
    connection::DEADLINE,
    state::{Fetch, id},
};
use base64::Engine;
use serde::Deserialize;
use ss_core::Id;
use ss_proto::v1;

const MAX_PAGE_BYTES: usize = 4 * 1024 * 1024;
impl Client {
    /// Fetch 50 messages older than `before`, or the newest page when None.
    /// Redirects and environment proxies are disabled. HTTP and QUIC must
    /// use the same trust policy (the same leaf only in pinned mode).
    /// Pages are retained until reconnect.
    /// Rows reflect live changes received during the request. A deleted
    /// message is absent even when it was present in the HTTPS response.
    pub async fn load_older(
        &self,
        channel: Id,
        before: Option<Id>,
    ) -> Result<Vec<v1::Message>, Error> {
        self.load_page(channel, Fetch::Before(before)).await
    }

    /// Fetch the 50 messages after `after`, toward the newest: how a host
    /// closes the gap below a message it jumped to.
    pub async fn load_newer(&self, channel: Id, after: Id) -> Result<Vec<v1::Message>, Error> {
        self.load_page(channel, Fetch::After(after)).await
    }

    /// Load the authorized history window around a reply/link target over verified HTTPS.
    pub async fn load_around(&self, channel: Id, around: Id) -> Result<Vec<v1::Message>, Error> {
        self.load_page(channel, Fetch::Around(around)).await
    }

    /// Retry a stale session, resync, expired reaction cursor or overflow
    /// of the bounded live changes, up to [`PAGE_ATTEMPTS`] times in all.
    async fn load_page(&self, channel: Id, fetch: Fetch) -> Result<Vec<v1::Message>, Error> {
        retry_stale(PAGE_ATTEMPTS, || self.load_page_once(channel, fetch)).await
    }

    async fn load_page_once(&self, channel: Id, fetch: Fetch) -> Result<Vec<v1::Message>, Error> {
        let ticket = self.store.ticket(channel)?;
        let session = self.auth.read().clone().ok_or(Error::Disconnected)?;
        let (before, after, around) = match fetch {
            Fetch::Before(before) => (before, None, None),
            Fetch::After(after) => (None, Some(after), None),
            Fetch::Around(around) => (None, None, Some(around)),
        };
        let page = fetch_page(
            &self.address,
            session.trust,
            &session.http_token,
            channel,
            before,
            after,
            around,
        )
        .await?;
        let messages = self
            .store
            .history(channel, ticket, fetch, page.messages, page.partial)?;
        let _ = self.events.send(ClientEvent::MessagesChanged { channel });
        Ok(messages)
    }
}

/// How many times a history page is read before a stale result is given up.
const PAGE_ATTEMPTS: usize = 3;

/// Runs `attempt` until it gives anything but `StateChanged`, at most
/// `attempts` times; the last result is returned as it is.
async fn retry_stale<T, F, Fut>(attempts: usize, mut attempt: F) -> Result<T, Error>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T, Error>>,
{
    let mut left = attempts.max(1);
    loop {
        left -= 1;
        match attempt().await {
            Err(Error::StateChanged) if left > 0 => {}
            result => return result,
        }
    }
}

/// One history page.
pub(crate) struct Page {
    /// Messages in ascending id order.
    pub(crate) messages: Vec<v1::Message>,
    /// The server cut the page short to stay within its byte budget
    /// (`x-sideband-partial-page`): fewer than a page of messages does not
    /// mean the end of the channel.
    pub(crate) partial: bool,
}

/// Response header the server sets on a page cut short by its byte budget.
const PARTIAL: &str = "x-sideband-partial-page";

pub(crate) async fn fetch_page(
    address: &ServerAddr,
    trust: ss_net::pins::TrustPolicy,
    token: &str,
    channel: Id,
    before: Option<Id>,
    after: Option<Id>,
    around: Option<Id>,
) -> Result<Page, Error> {
    History::new(address, trust, token)?
        .page(channel, before, after, around)
        .await
}

/// One pinned HTTPS client for a run of history pages, so a reconnect resync
/// reuses one TLS connection instead of a handshake per page.
pub(crate) struct History {
    http: reqwest::Client,
    base: String,
    token: String,
}

impl History {
    pub(crate) fn new(
        address: &ServerAddr,
        trust: ss_net::pins::TrustPolicy,
        token: &str,
    ) -> Result<Self, Error> {
        let http = reqwest::Client::builder()
            .use_preconfigured_tls(ss_net::client::tls_config(trust)?)
            .https_only(true)
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(DEADLINE)
            .build()?;
        let host = if address.host.contains(':') {
            format!("[{}]", address.host)
        } else {
            address.host.clone()
        };
        Ok(Self {
            http,
            base: format!("https://{host}:{}/api/v1/channels", address.https_port),
            token: token.to_owned(),
        })
    }

    /// Fetch at most 50 messages of `channel`, ascending by id.
    pub(crate) async fn page(
        &self,
        channel: Id,
        before: Option<Id>,
        after: Option<Id>,
        around: Option<Id>,
    ) -> Result<Page, Error> {
        let mut url = format!("{}/{channel}/messages", self.base);
        if let Some(around) = around {
            url.push_str("/around/");
            url.push_str(&around.to_string());
        }
        let mut request = self
            .http
            .get(url)
            .bearer_auth(&self.token)
            .query(&[("limit", "50")]);
        if let Some(before) = before {
            request = request.query(&[("before", before.to_string())]);
        }
        if let Some(after) = after {
            request = request.query(&[("after", after.to_string())]);
        }
        let response = request.send().await?;
        if response.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
            return Err(rate_limited(response.headers()));
        }
        let mut response = response.error_for_status()?;
        let partial = response
            .headers()
            .get(PARTIAL)
            .is_some_and(|value| value.as_bytes() == b"1");
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            if body.len() + chunk.len() > MAX_PAGE_BYTES {
                return Err(Error::Protocol("history page too large"));
            }
            body.extend_from_slice(&chunk);
        }
        let mut rows: Vec<Message> = serde_json::from_slice(&body)?;
        if rows.len() > 50 {
            return Err(Error::Protocol("too many history messages"));
        }
        for row in &mut rows {
            if let Some(cursor) = row.next_reactions.take() {
                let key = id(&bytes(&row.id)?)?;
                if id(&bytes(&row.channel_id)?)? != channel {
                    return Err(Error::Protocol("history belongs to another channel"));
                }
                let url = format!("{}/{channel}/messages/{key}/reaction-summaries", self.base);
                read_overflow(&self.http, &url, &self.token, cursor, &mut row.reactions).await?;
            }
        }
        Ok(Page {
            messages: decode_rows(rows, channel)?,
            partial,
        })
    }
}

/// A `429` as the control stream reports a quota: `RATE_LIMITED`, with the
/// wait from `Retry-After` in whole seconds (`ss-server` always sends one).
fn rate_limited(headers: &reqwest::header::HeaderMap) -> Error {
    let retry_after = headers
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<u64>().ok())
        .map(std::time::Duration::from_secs);
    Error::Server {
        code: v1::ErrorCode::RateLimited.into(),
        message: "history rate limited".to_owned(),
        retry_after,
        min_version: None,
        max_version: None,
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Overflow<T> {
    reactions: Vec<T>,
    next_reactions: Option<String>,
}

/// Follow only cursors supplied as query data, never server-supplied URLs.
pub(crate) async fn read_overflow<T: serde::de::DeserializeOwned>(
    http: &reqwest::Client,
    url: &str,
    token: &str,
    mut cursor: String,
    out: &mut Vec<T>,
) -> Result<(), Error> {
    let mut remaining = MAX_PAGE_BYTES;
    loop {
        let response = http
            .get(url)
            .bearer_auth(token)
            .query(&[("cursor", &cursor)])
            .timeout(DEADLINE)
            .send()
            .await?;
        if response.status() == reqwest::StatusCode::CONFLICT {
            return Err(Error::StateChanged);
        }
        let body = crate::http::read_bounded(response, remaining.min(65536)).await?;
        remaining -= body.len();
        let page: Overflow<T> = serde_json::from_slice(&body)?;
        if page.reactions.is_empty() || page.reactions.len() > 100 {
            return Err(Error::Protocol("invalid reaction summary page"));
        }
        out.extend(page.reactions);
        let Some(next) = page.next_reactions else {
            return Ok(());
        };
        if next == cursor {
            return Err(Error::Protocol("repeated reaction cursor"));
        }
        cursor = next;
    }
}

/// A pinned message, as it is now.
pub struct PinnedMessage {
    /// The message, without its reactions.
    pub message: v1::Message,
    /// Name of who pinned it. `None` when that account is gone.
    pub pinned_by: Option<String>,
    /// When, Unix milliseconds.
    pub pinned_at: i64,
}

/// Most messages a server lets one channel pin.
const MAX_PINS: usize = 50;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PinRow {
    message: Message,
    pinned_by: Option<String>,
    pinned_at: String,
}

impl Client {
    /// The pinned messages of a channel the member can read, the newest pin
    /// first. They are read anew each time and not kept.
    pub async fn pinned_messages(&self, channel: Id) -> Result<Vec<PinnedMessage>, Error> {
        let session = self.http_session()?;
        let generation = self.store.read().generation;
        let url = session
            .base
            .join(&format!("api/v1/channels/{channel}/pins"))
            .map_err(|_| Error::Protocol("invalid pins URL"))?;
        let response = session
            .http
            .get(url)
            .bearer_auth(&session.token)
            .timeout(DEADLINE)
            .send()
            .await?;
        let body = crate::http::read_bounded(response, MAX_PAGE_BYTES).await?;
        let pins = decode_pins(&body, channel)?;
        // Access can end, or the session change, while the list is on its way.
        let state = self.store.read();
        if state.generation != generation {
            return Err(Error::StateChanged);
        }
        if !crate::authority::visible_conversation(&state, channel) {
            return Err(Error::Protocol("this channel is no longer visible"));
        }
        Ok(pins)
    }
}

fn decode_pins(body: &[u8], channel: Id) -> Result<Vec<PinnedMessage>, Error> {
    let rows: Vec<PinRow> = serde_json::from_slice(body)?;
    if rows.len() > MAX_PINS {
        return Err(Error::Protocol("too many pinned messages"));
    }
    rows.into_iter()
        .map(|row| {
            let message = row.message.into_wire()?;
            if id(&message.channel_id)? != channel {
                return Err(Error::Protocol("pin belongs to another channel"));
            }
            let _ = id(&message.id)?;
            Ok(PinnedMessage {
                message,
                pinned_by: row.pinned_by,
                pinned_at: number(&row.pinned_at)?,
            })
        })
        .collect()
}

#[cfg(test)]
fn decode(body: &[u8], channel: Id) -> Result<Vec<v1::Message>, Error> {
    decode_rows(serde_json::from_slice(body)?, channel)
}

fn decode_rows(rows: Vec<Message>, channel: Id) -> Result<Vec<v1::Message>, Error> {
    if rows.len() > 50 {
        return Err(Error::Protocol("too many history messages"));
    }
    let mut page = Vec::with_capacity(rows.len());
    for row in rows {
        let message = row.into_wire()?;
        if id(&message.channel_id)? != channel {
            return Err(Error::Protocol("history belongs to another channel"));
        }
        let _ = id(&message.id)?;
        page.push(message);
    }
    page.sort_by(|a, b| a.id.cmp(&b.id));
    if page.windows(2).any(|pair| pair[0].id == pair[1].id) {
        return Err(Error::Protocol("duplicate history id"));
    }
    Ok(page)
}
fn bytes(value: &str) -> Result<bytes::Bytes, Error> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(value)
        .map_err(|_| Error::Protocol("invalid base64 id"))?;
    let _ = id(&bytes)?;
    Ok(bytes.into())
}
fn optional(value: Option<String>) -> Result<Option<bytes::Bytes>, Error> {
    value.map(|v| bytes(&v)).transpose()
}
fn number<T: std::str::FromStr>(value: &str) -> Result<T, Error> {
    value
        .parse()
        .map_err(|_| Error::Protocol("invalid JSON integer"))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Message {
    id: String,
    channel_id: String,
    author: Option<User>,
    content: String,
    gif_id: Option<String>,
    #[serde(default)]
    card: Vec<v1::CardPart>,
    reply_to: Option<String>,
    #[serde(default)]
    attachments: Vec<v1::Attachment>,
    #[serde(default)]
    mentions: Vec<String>,
    #[serde(default)]
    link_previews: Vec<Preview>,
    created_at: String,
    edited_at: Option<String>,
    webhook_id: Option<String>,
    webhook_name: Option<String>,
    #[serde(default)]
    test: bool,
    #[serde(default)]
    pinned: bool,
    topic: Option<v1::Topic>,
    group: Option<v1::PostGroup>,
    about: Option<About>,
    app_post: Option<AppPost>,
    #[serde(default)]
    reactions: Vec<Reaction>,
    next_reactions: Option<String>,
    #[serde(default)]
    emoji_refs: Vec<v1::EmojiRef>,
}
impl Message {
    fn into_wire(self) -> Result<v1::Message, Error> {
        for file in &self.attachments {
            let _ = id(&file.id)?;
            if file.filename.is_empty() || file.mime.is_empty() || file.size == 0 {
                return Err(Error::Protocol("invalid attachment metadata"));
            }
        }
        Ok(v1::Message {
            id: bytes(&self.id)?,
            channel_id: bytes(&self.channel_id)?,
            author: self.author.map(User::into_wire).transpose()?,
            content: self.content,
            emoji_refs: self.emoji_refs,
            gif_id: self.gif_id,
            card: self.card,
            reply_to: optional(self.reply_to)?,
            attachments: self.attachments,
            mentions: self
                .mentions
                .iter()
                .map(|v| bytes(v))
                .collect::<Result<_, _>>()?,
            link_previews: self
                .link_previews
                .into_iter()
                .map(Preview::into_wire)
                .collect(),
            created_at: number(&self.created_at)?,
            edited_at: self.edited_at.map(|v| number(&v)).transpose()?,
            webhook_id: optional(self.webhook_id)?,
            webhook_name: self.webhook_name,
            test: self.test,
            pinned: self.pinned,
            topic: self.topic,
            group: self.group,
            about: self.about.map(About::into_wire).transpose()?,
            app_post: self
                .app_post
                .map(|post| {
                    Ok::<_, Error>(v1::AppPost {
                        app_id: bytes(&post.app_id)?,
                        round: post.round,
                    })
                })
                .transpose()?,
            reactions: self
                .reactions
                .into_iter()
                .map(Reaction::into_wire)
                .collect::<Result<_, _>>()?,
        })
    }
}
/// `Message.app_post`: the app and the round that a message shows.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AppPost {
    app_id: String,
    round: String,
}

/// `Message.about`: the entry of an app that a message in its chat is about.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct About {
    list: String,
    entry_id: String,
    row: Option<u32>,
}
impl About {
    fn into_wire(self) -> Result<v1::AppEntryRef, Error> {
        Ok(v1::AppEntryRef {
            list: self.list,
            entry_id: bytes(&self.entry_id)?,
            row: self.row,
        })
    }
}
/// `Message.reactions`: one emoji, its count and whether this member is one
/// of them.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Reaction {
    emoji: ReactionEmoji,
    count: u32,
    #[serde(default)]
    me: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReactionEmoji {
    unicode: Option<String>,
    custom: Option<String>,
    custom_id: Option<v1::CustomReaction>,
}
impl Reaction {
    pub(crate) fn into_wire(self) -> Result<v1::ReactionSummary, Error> {
        use v1::reaction_emoji::Kind;
        let kind = match (self.emoji.unicode, self.emoji.custom, self.emoji.custom_id) {
            (None, None, Some(custom)) if custom.id.len() == 16 => Kind::CustomId(custom),
            (Some(text), None, None) => Kind::Unicode(text),
            _ => return Err(Error::Protocol("invalid reaction emoji")),
        };
        if self.count == 0 {
            return Err(Error::Protocol("empty reaction"));
        }
        Ok(v1::ReactionSummary {
            emoji: Some(v1::ReactionEmoji { kind: Some(kind) }),
            count: self.count,
            me: self.me,
        })
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct User {
    id: String,
    username: String,
    display_name: String,
    avatar_attachment_id: Option<String>,
    kind: String,
    #[serde(default)]
    deleted: bool,
}
impl User {
    fn into_wire(self) -> Result<v1::User, Error> {
        Ok(v1::User {
            deleted: self.deleted,
            id: bytes(&self.id)?,
            username: self.username,
            display_name: self.display_name,
            avatar_attachment_id: optional(self.avatar_attachment_id)?,
            kind: match self.kind.as_str() {
                "USER_KIND_USER" => v1::UserKind::User,
                "USER_KIND_BOT" => v1::UserKind::Bot,
                _ => return Err(Error::Protocol("invalid user kind")),
            }
            .into(),
        })
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Preview {
    url: String,
    title: Option<String>,
    description: Option<String>,
    image_url: Option<String>,
    site_name: Option<String>,
    details: Option<v1::LinkDetails>,
}
impl Preview {
    fn into_wire(self) -> v1::LinkPreview {
        v1::LinkPreview {
            url: self.url,
            title: self.title,
            description: self.description,
            image_url: self.image_url,
            site_name: self.site_name,
            details: self.details,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::header::{HeaderMap, HeaderValue, RETRY_AFTER};

    #[tokio::test]
    async fn a_stale_page_is_read_again_a_few_times() {
        // Stale twice, then read: the host sees the page.
        let mut calls = 0;
        let page = retry_stale(PAGE_ATTEMPTS, || {
            calls += 1;
            let result = if calls < 3 {
                Err(Error::StateChanged)
            } else {
                Ok(calls)
            };
            async move { result }
        })
        .await;
        assert!(matches!(page, Ok(3)));
        // Stale every time: given up after the last attempt.
        let mut calls = 0;
        let page: Result<(), _> = retry_stale(PAGE_ATTEMPTS, || {
            calls += 1;
            async { Err(Error::StateChanged) }
        })
        .await;
        assert!(matches!(page, Err(Error::StateChanged)));
        assert_eq!(calls, PAGE_ATTEMPTS);
        // Other errors are not retried.
        let mut calls = 0;
        let page: Result<(), _> = retry_stale(PAGE_ATTEMPTS, || {
            calls += 1;
            async { Err(Error::Disconnected) }
        })
        .await;
        assert!(matches!(page, Err(Error::Disconnected)));
        assert_eq!(calls, 1);
    }

    #[test]
    fn retired_files_still_need_valid_attachment_metadata() {
        let channel = Id::generate();
        let b64 = |id: Id| base64::engine::general_purpose::STANDARD.encode(id.as_bytes());
        let mut page = serde_json::json!([{
            "id": b64(Id::generate()), "channelId": b64(channel), "content": "", "createdAt": "1",
            "attachments": [{
                "id": b64(Id::generate()), "filename": "a.txt", "mime": "text/plain",
                "size": "6", "state": "ATTACHMENT_STATE_REMOVED",
            }],
        }]);
        let parsed = decode(page.to_string().as_bytes(), channel).unwrap();
        assert_eq!(
            parsed[0].attachments[0].state(),
            v1::AttachmentState::Removed
        );
        page[0]["attachments"][0]["id"] = serde_json::json!("AQ==");
        assert!(decode(page.to_string().as_bytes(), channel).is_err());
        page[0]["attachments"][0]["id"] = serde_json::json!(b64(Id::generate()));
        page[0]["attachments"][0]["size"] = serde_json::json!("0");
        assert!(decode(page.to_string().as_bytes(), channel).is_err());
    }

    #[test]
    fn history_json_carries_reactions_and_refuses_malformed_ones() {
        let channel = Id::generate();
        let b64 = |id: Id| base64::engine::general_purpose::STANDARD.encode(id.as_bytes());
        let row = |reactions: &str| {
            format!(
                r#"[{{"id":"{}","channelId":"{}","content":":parrot:","createdAt":"1"{reactions}}}]"#,
                b64(Id::generate()),
                b64(channel)
            )
        };
        let page = decode(
            row(r#","emojiRefs":[{"byteLen":8,"emojiId":"AQEBAQEBAQEBAQEBAQEBAQ=="}],"reactions":[{"emoji":{"unicode":"👍"},"count":2,"me":true},{"emoji":{"customId":{"id":"AQEBAQEBAQEBAQEBAQEBAQ==","name":"parrot"}},"count":1}]"#)
                .as_bytes(),
            channel,
        )
        .unwrap();
        let reactions = &page[0].reactions;
        assert_eq!(reactions.len(), 2);
        assert_eq!((reactions[0].count, reactions[0].me), (2, true));
        let Some(v1::reaction_emoji::Kind::CustomId(custom)) =
            &reactions[1].emoji.as_ref().unwrap().kind
        else {
            panic!()
        };
        assert_eq!(custom.name, "parrot");
        assert_eq!(page[0].emoji_refs[0].emoji_id.as_ref(), Some(&custom.id));
        assert_eq!(page[0].emoji_refs[0].start_byte, 0);
        assert!(!reactions[1].me);
        // An older server sends none.
        assert_eq!(
            decode(row("").as_bytes(), channel).unwrap()[0].reactions,
            []
        );
        for bad in [
            r#","reactions":[{"emoji":{},"count":1}]"#,
            r#","reactions":[{"emoji":{"custom":"party"},"count":1}]"#,
            r#","reactions":[{"emoji":{"customId":{"id":"AQ==","name":"party"}},"count":1}]"#,
            r#","reactions":[{"emoji":{"unicode":"👍","custom":"x"},"count":1}]"#,
            r#","reactions":[{"emoji":{"unicode":"👍"},"count":0}]"#,
        ] {
            assert!(decode(row(bad).as_bytes(), channel).is_err(), "{bad}");
        }
    }

    #[test]
    fn history_json_carries_a_card_and_survives_a_newer_part() {
        let channel = Id::generate();
        let b64 = |id: Id| base64::engine::general_purpose::STANDARD.encode(id.as_bytes());
        let page = serde_json::json!([{
            "id": b64(Id::generate()), "channelId": b64(channel), "content": "x", "createdAt": "1",
            "card": [
                {"text": "Film night", "as": "title"},
                {"row": [{"button": "Vote", "link": "https://films.example/"}]},
                {"poll": ["a", "b"], "fallback": "a or b?"},
            ],
        }]);
        let card = &decode(page.to_string().as_bytes(), channel).unwrap()[0].card;
        assert_eq!(card[0].r#as.as_deref(), Some("title"));
        assert_eq!(card[1].row[0].button.as_deref(), Some("Vote"));
        assert_eq!(card[2].fallback.as_deref(), Some("a or b?"));
    }

    #[test]
    fn a_429_carries_the_stated_wait() {
        let wait = |value: Option<&'static str>| {
            let mut headers = HeaderMap::new();
            if let Some(value) = value {
                headers.insert(RETRY_AFTER, HeaderValue::from_static(value));
            }
            match rate_limited(&headers) {
                Error::Server {
                    code, retry_after, ..
                } => {
                    assert_eq!(code, i32::from(v1::ErrorCode::RateLimited));
                    retry_after
                }
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(wait(Some("3")), Some(std::time::Duration::from_secs(3)));
        assert_eq!(wait(None), None);
        // The HTTP-date form is not used by `ss-server`; no wait is read.
        assert_eq!(wait(Some("Wed, 21 Oct 2015 07:28:00 GMT")), None);
    }
}
