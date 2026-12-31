//! `GET /api/v1/channels/{id}/messages` and `.../around/{message_id}`.
//!
//! Bearer auth is the session token from `Welcome`. A channel the caller
//! cannot view is a 404. Pages are ascending id order, at most 100 messages,
//! each with its reactions as the caller sees them.
//!
//! A page's JSON body stays within [`PAGE_BYTES`]: when the messages asked
//! for would pass it, the page holds fewer, dropping those farthest from the
//! cursor (the oldest of a `before` page, the newest of an `after` page, the
//! farther end of an `around` page), never the last one, and the response
//! carries [`PARTIAL`] so a client knows the page did not reach the end of
//! the channel and pages on from the message at its edge.

use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use base64::Engine;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use sqlx::Connection;
use ss_core::Id;
use ss_proto::v1;

use super::member::{HttpError, caller};
use crate::{
    auth::Auth,
    db::{self, messages},
    perms::{AccessError, PermissionService},
    previews::{Size, Still},
};

/// The most bytes of JSON one history page carries: the 1 MiB of a control
/// frame, so a page stays as small as anything else a client reads.
pub const PAGE_BYTES: usize = 1024 * 1024;
/// Response header set to `1` on a page cut short by [`PAGE_BYTES`].
pub const PARTIAL: &str = "x-sideband-partial-page";

/// Which messages a page cut short keeps: the edge nearest its cursor.
#[derive(Clone, Copy)]
enum Keep {
    /// A `before` page (or the newest): its newest messages.
    Newest,
    /// An `after` page: its oldest messages.
    Oldest,
    /// An `around` page: the messages nearest this one.
    Around(Id),
}

/// Shared auth and permission snapshot.
#[derive(Clone)]
pub struct HistoryState {
    /// Session-token lookup.
    pub auth: Arc<Auth>,
    /// Channel visibility.
    pub perms: Arc<PermissionService>,
    thumbnails: Arc<crate::previews::Thumbnails>,
}

/// History routes. Mount them on the public HTTPS listener. Preview images
/// are kept in memory only.
pub fn router(auth: Arc<Auth>, perms: Arc<PermissionService>) -> Router {
    router_with(auth, perms, Arc::default())
}

pub(crate) fn router_with(
    auth: Arc<Auth>,
    perms: Arc<PermissionService>,
    thumbnails: Arc<crate::previews::Thumbnails>,
) -> Router {
    Router::new()
        .route("/api/v1/channels/{channel_id}/messages", get(page))
        .route(
            "/api/v1/channels/{channel_id}/messages/around/{message_id}",
            get(around),
        )
        .route(
            "/api/v1/channels/{channel_id}/messages/{message_id}/reaction-summaries",
            get(more_reactions),
        )
        .route(
            "/api/v1/messages/{message_id}/thumbnail",
            post(thumbnail).layer(axum::extract::DefaultBodyLimit::max(16 * 1024)),
        )
        .route(
            "/api/v1/messages/{message_id}/card/pictures/{index}",
            get(card_picture),
        )
        .with_state(HistoryState {
            auth,
            perms,
            thumbnails,
        })
}

// Keep the shared URL out of access logs. It is only a selector among
// existing message cards, never the destination of a network request.
#[derive(Default, Deserialize)]
struct ThumbnailQuery {
    #[serde(default)]
    slot: u8,
    /// The card shows only its main image, so its other photos can stand in.
    #[serde(default)]
    alone: bool,
    #[serde(default)]
    size: Size,
}

async fn thumbnail(
    Query(query): Query<ThumbnailQuery>,
    State(state): State<HistoryState>,
    Path(message_id): Path<String>,
    headers: HeaderMap,
    page: String,
) -> Result<Response, HttpError> {
    let user = caller(&state.auth, &headers).await?.user.id;
    let message = parse_id(&message_id)?;
    let images = authorized_images(&state, user, message, &page, &query).await?;
    let still = state
        .thumbnails
        .get(state.perms.pool(), &page, &images, query.size)
        .await
        .ok_or(HttpError::NotFound)?;
    // A fetch can outlive an edit, deletion, sign-out or visibility grant.
    if caller(&state.auth, &headers).await?.user.id != user
        || authorized_images(&state, user, message, &page, &query).await? != images
    {
        return Err(HttpError::NotFound);
    }
    Ok(still_response(still))
}

/// A picture in a message's card, by its place: the caller never names an
/// address. A picture that can't be shown is a 404, whatever the reason.
async fn card_picture(
    State(state): State<HistoryState>,
    Path((message_id, index)): Path<(String, String)>,
    headers: HeaderMap,
) -> Result<Response, HttpError> {
    let user = caller(&state.auth, &headers).await?.user.id;
    let message = parse_id(&message_id)?;
    let index = index
        .parse()
        .map_err(|_| HttpError::BadRequest("picture must be a number"))?;
    let image = authorized_picture(&state, user, message, index).await?;
    let still = state
        .thumbnails
        .get(
            state.perms.pool(),
            &image,
            std::slice::from_ref(&image),
            Size::default(),
        )
        .await
        .ok_or(HttpError::NotFound)?;
    // As for a thumbnail: the fetch can outlive what allowed it.
    if caller(&state.auth, &headers).await?.user.id != user
        || authorized_picture(&state, user, message, index).await? != image
    {
        return Err(HttpError::NotFound);
    }
    Ok(still_response(still))
}

pub(super) fn still_response(still: Still) -> Response {
    (
        [
            (header::CONTENT_TYPE, still.mime),
            (header::CACHE_CONTROL, "private, no-store"),
        ],
        still.bytes,
    )
        .into_response()
}

async fn authorized_picture(
    state: &HistoryState,
    user: Id,
    id: Id,
    index: usize,
) -> Result<String, HttpError> {
    let mut conn = state
        .perms
        .pool()
        .read()
        .await
        .map_err(|_| HttpError::Internal)?;
    let message = messages::get(&mut conn, id)
        .await
        .map_err(|_| HttpError::Internal)?
        .filter(|msg| msg.deleted_at.is_none())
        .ok_or(HttpError::NotFound)?;
    visible(state, user, message.channel_id)?;
    crate::cards::picture(&message.card, index)
        .map(ToOwned::to_owned)
        .ok_or(HttpError::NotFound)
}

/// The addresses to try for one picture of a current card, best first.
async fn authorized_images(
    state: &HistoryState,
    user: Id,
    id: Id,
    page: &str,
    query: &ThumbnailQuery,
) -> Result<Vec<String>, HttpError> {
    let mut conn = state
        .perms
        .pool()
        .read()
        .await
        .map_err(|_| HttpError::Internal)?;
    let mut tx = conn.begin().await.map_err(|_| HttpError::Internal)?;
    let message = messages::get(&mut tx, id)
        .await
        .map_err(|_| HttpError::Internal)?
        .filter(|msg| msg.deleted_at.is_none())
        .ok_or(HttpError::NotFound)?;
    visible(state, user, message.channel_id)?;
    let card = crate::previews::current_cards(&mut tx, &message)
        .await
        .map_err(|_| HttpError::Internal)?
        .into_iter()
        .find(|card| card.url == page)
        .ok_or(HttpError::NotFound)?;
    let details = card.details.unwrap_or_default();
    let mut images: Vec<_> = match query.slot {
        0 => card.image_url.into_iter().collect(),
        slot @ (1 | 2) => details
            .images
            .get(usize::from(slot - 1))
            .cloned()
            .into_iter()
            .collect(),
        3 => details.avatar.into_iter().collect(),
        4 => details.icon.into_iter().collect(),
        _ => Vec::new(),
    };
    if images.is_empty() {
        return Err(HttpError::NotFound);
    }
    if query.slot == 0 {
        images.extend(card.alternates);
        if query.alone {
            images.extend(details.images);
        }
    }
    Ok(images)
}

#[derive(Deserialize)]
struct PageQuery {
    before: Option<String>,
    after: Option<String>,
    limit: Option<u32>,
}

#[derive(Deserialize)]
struct LimitQuery {
    limit: Option<u32>,
}

async fn page(
    State(state): State<HistoryState>,
    Path(channel_id): Path<String>,
    Query(query): Query<PageQuery>,
    headers: HeaderMap,
) -> Result<Response, HttpError> {
    let user = caller(&state.auth, &headers).await?.user.id;
    let channel_id = parse_id(&channel_id)?;
    visible(&state, user, channel_id)?;
    let before = query.before.as_deref().map(parse_id).transpose()?;
    let after = query.after.as_deref().map(parse_id).transpose()?;
    if before.is_some() && after.is_some() {
        return Err(HttpError::BadRequest(
            "before and after are mutually exclusive",
        ));
    }
    let limit = page_limit(query.limit)?;
    let mut conn = state
        .perms
        .pool()
        .read()
        .await
        .map_err(|_| HttpError::Internal)?;
    // Read content and offsets from one snapshot even if an edit commits
    // between selecting the messages and loading their references.
    let mut conn = conn.begin().await.map_err(|_| HttpError::Internal)?;
    let page = if let Some(after) = after {
        messages::page_after(&mut conn, channel_id, after, limit).await
    } else {
        messages::page_before(&mut conn, channel_id, before, limit).await
    }
    .map_err(|_| HttpError::Internal)?;
    let keep = if after.is_some() {
        Keep::Oldest
    } else {
        Keep::Newest
    };
    wires(&mut conn, &page, user, keep).await
}

async fn around(
    State(state): State<HistoryState>,
    Path((channel_id, message_id)): Path<(String, String)>,
    Query(query): Query<LimitQuery>,
    headers: HeaderMap,
) -> Result<Response, HttpError> {
    let user = caller(&state.auth, &headers).await?.user.id;
    let channel_id = parse_id(&channel_id)?;
    let message_id = parse_id(&message_id)?;
    visible(&state, user, channel_id)?;
    let limit = page_limit(query.limit)?;
    let mut conn = state
        .perms
        .pool()
        .read()
        .await
        .map_err(|_| HttpError::Internal)?;
    let mut conn = conn.begin().await.map_err(|_| HttpError::Internal)?;
    let page = messages::page_around(&mut conn, channel_id, message_id, limit)
        .await
        .map_err(|_| HttpError::Internal)?;
    wires(&mut conn, &page, user, Keep::Around(message_id)).await
}

async fn wires(
    conn: &mut sqlx::SqliteConnection,
    page: &[db::Message],
    viewer: Id,
    keep: Keep,
) -> Result<Response, HttpError> {
    let ids = page.iter().map(|m| m.id).collect::<Vec<_>>();
    let mut refs = db::emoji_refs::load(conn, &ids)
        .await
        .map_err(|_| HttpError::Internal)?;
    let mut wires = Vec::with_capacity(page.len());
    for message in page {
        wires.push(
            crate::handlers::messages::to_proto_with_refs(
                conn,
                message,
                refs.remove(&message.id).unwrap_or_default(),
            )
            .await
            .map_err(|_| HttpError::Internal)?,
        );
    }
    crate::reactions::attach(conn, &mut wires, viewer)
        .await
        .map_err(|_| HttpError::Internal)?;
    if let Some(channel) = page.first().map(|message| message.channel_id) {
        let pinned = db::pins::ids(conn, channel)
            .await
            .map_err(|_| HttpError::Internal)?;
        for (wire, message) in wires.iter_mut().zip(page) {
            wire.pinned = pinned.contains(&message.id);
        }
    }
    let values: Vec<Value> = wires.iter().map(message_json).collect();
    let (values, partial) = within_budget(values, keep, PAGE_BYTES);
    let mut response = Json(values).into_response();
    response.headers_mut().insert(
        "x-sideband-emoji-version",
        axum::http::HeaderValue::from_static("2"),
    );
    if partial {
        response
            .headers_mut()
            .insert(PARTIAL, axum::http::HeaderValue::from_static("1"));
    }
    Ok(response)
}

/// The messages of `values` (ascending) that fit `budget` bytes as a JSON
/// array, chosen by `keep`, and whether any were left out. One message is
/// always kept.
fn within_budget(values: Vec<Value>, keep: Keep, budget: usize) -> (Vec<Value>, bool) {
    let sizes: Vec<usize> = values
        .iter()
        .map(|value| serde_json::to_vec(value).map_or(usize::MAX, |bytes| bytes.len()))
        .collect();
    // Brackets, then each message and its comma.
    let total = sizes.iter().fold(2_usize, |sum, size| {
        sum.saturating_add(size.saturating_add(1))
    });
    if total <= budget || values.len() <= 1 {
        return (values, false);
    }
    let start = match keep {
        Keep::Newest => values.len() - 1,
        Keep::Oldest => 0,
        Keep::Around(target) => values
            .iter()
            .position(|value| value["id"] == json!(b64(&target.as_bytes())))
            .unwrap_or(values.len() / 2),
    };
    let (mut from, mut to) = (start, start);
    let mut used = 2_usize.saturating_add(sizes[start].saturating_add(1));
    loop {
        // Grow toward older messages for `Newest`, newer for `Oldest`, and
        // alternately both ways around a target.
        let older = from.checked_sub(1);
        let newer = (to + 1 < values.len()).then_some(to + 1);
        let next = match keep {
            Keep::Newest => older.map(|at| (at, true)),
            Keep::Oldest => newer.map(|at| (at, false)),
            Keep::Around(_) => {
                let before = start - from;
                let after = to - start;
                match (older, newer) {
                    (Some(at), Some(_)) if before <= after => Some((at, true)),
                    (_, Some(at)) => Some((at, false)),
                    (Some(at), None) => Some((at, true)),
                    (None, None) => None,
                }
            }
        };
        let Some((at, is_older)) = next else { break };
        let grown = used.saturating_add(sizes[at].saturating_add(1));
        if grown > budget {
            break;
        }
        used = grown;
        if is_older {
            from = at;
        } else {
            to = at;
        }
    }
    let kept: Vec<Value> = values.into_iter().skip(from).take(to - from + 1).collect();
    (kept, true)
}

fn visible(state: &HistoryState, user: Id, channel: Id) -> Result<(), HttpError> {
    match state
        .perms
        .check(user, Some(channel), ss_core::Permissions::VIEW_CHANNEL)
    {
        Ok(()) => Ok(()),
        Err(AccessError::NotFound | AccessError::Forbidden) => Err(HttpError::NotFound),
    }
}

fn parse_id(text: &str) -> Result<Id, HttpError> {
    text.parse()
        .map_err(|_| HttpError::BadRequest("id must be a ULID"))
}

fn page_limit(limit: Option<u32>) -> Result<u32, HttpError> {
    match limit.unwrap_or(50) {
        value if value > 100 => Err(HttpError::BadRequest("limit must be at most 100")),
        value => Ok(value),
    }
}

pub(super) fn message_json(message: &v1::Message) -> Value {
    let mut value = Map::new();
    value.insert("id".into(), json!(b64(&message.id)));
    value.insert("channelId".into(), json!(b64(&message.channel_id)));
    if let Some(author) = &message.author {
        value.insert("author".into(), user_json(author));
    }
    value.insert("content".into(), json!(message.content));
    if let Some(id) = &message.gif_id {
        value.insert("gifId".into(), json!(id));
    }
    if !message.card.is_empty() {
        value.insert("card".into(), json!(message.card));
    }
    if let Some(topic) = &message.topic {
        value.insert("topic".into(), json!(topic));
    }
    if let Some(group) = &message.group {
        value.insert("group".into(), json!(group));
    }
    if let Some(post) = &message.app_post {
        value.insert(
            "appPost".into(),
            json!({ "appId": b64(&post.app_id), "round": post.round }),
        );
    }
    if let Some(about) = &message.about {
        value.insert(
            "about".into(),
            json!({ "list": about.list, "entryId": b64(&about.entry_id), "row": about.row }),
        );
    }
    if let Some(reply) = &message.reply_to {
        value.insert("replyTo".into(), json!(b64(reply)));
    }
    if !message.attachments.is_empty() {
        value.insert("attachments".into(), json!(message.attachments));
    }
    if !message.link_previews.is_empty() {
        value.insert(
            "linkPreviews".into(),
            json!(
                message
                    .link_previews
                    .iter()
                    .map(preview_json)
                    .collect::<Vec<_>>()
            ),
        );
    }
    if !message.mentions.is_empty() {
        value.insert(
            "mentions".into(),
            json!(
                message
                    .mentions
                    .iter()
                    .map(|id| b64(id))
                    .collect::<Vec<_>>()
            ),
        );
    }
    value.insert("createdAt".into(), json!(message.created_at.to_string()));
    if let Some(edited) = message.edited_at {
        value.insert("editedAt".into(), json!(edited.to_string()));
    }
    if let Some(webhook) = &message.webhook_id {
        value.insert("webhookId".into(), json!(b64(webhook)));
    }
    if let Some(name) = &message.webhook_name {
        value.insert("webhookName".into(), json!(name));
    }
    if message.pinned {
        value.insert("pinned".into(), json!(true));
    }
    if message.test {
        value.insert("test".into(), json!(true));
    }
    if !message.emoji_refs.is_empty() {
        value.insert("emojiRefs".into(), json!(message.emoji_refs));
    }
    if !message.reactions.is_empty() {
        put_reactions(&mut value, &message.reactions, 0);
    }
    Value::Object(value)
}

// Splitting a pre-v2 counter can push a message above the normal ceiling.
// Page only that exceptional case. Bind the cursor to the entire viewer-specific
// summary so a removal cannot silently shift a row across a page boundary.
const SUMMARY_PAGE: usize = 100;

fn fingerprint(all: &[v1::ReactionSummary]) -> String {
    use sha2::{Digest, Sha256};
    let mut digest = Sha256::new();
    for r in all {
        if let Ok(bytes) = serde_json::to_vec(r) {
            digest.update(bytes);
        }
    }
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(digest.finalize())
}

pub(super) fn put_reactions(
    value: &mut Map<String, Value>,
    all: &[v1::ReactionSummary],
    start: usize,
) {
    let end = (start + SUMMARY_PAGE).min(all.len());
    value.insert("reactions".into(), reactions_json(&all[start..end]));
    if end < all.len() {
        value.insert(
            "nextReactions".into(),
            json!(format!("{end}.{}", fingerprint(all))),
        );
    }
}

#[derive(Deserialize)]
struct SummaryQuery {
    cursor: String,
}

async fn more_reactions(
    State(state): State<HistoryState>,
    Path((channel, message)): Path<(String, String)>,
    Query(query): Query<SummaryQuery>,
    headers: HeaderMap,
) -> Result<Response, HttpError> {
    let user = caller(&state.auth, &headers).await?.user.id;
    let channel = parse_id(&channel)?;
    let message = parse_id(&message)?;
    visible(&state, user, channel)?;
    let (offset, version) = query
        .cursor
        .split_once('.')
        .ok_or(HttpError::BadRequest("invalid cursor"))?;
    let offset = offset
        .parse::<usize>()
        .map_err(|_| HttpError::BadRequest("invalid cursor"))?;
    if offset == 0 || !offset.is_multiple_of(SUMMARY_PAGE) {
        return Err(HttpError::BadRequest("invalid cursor"));
    }
    let mut conn = state
        .perms
        .pool()
        .read()
        .await
        .map_err(|_| HttpError::Internal)?;
    let mut conn = conn.begin().await.map_err(|_| HttpError::Internal)?;
    let row = messages::get(&mut conn, message)
        .await
        .map_err(|_| HttpError::Internal)?
        .ok_or(HttpError::NotFound)?;
    if row.channel_id != channel || row.deleted_at.is_some() {
        return Err(HttpError::NotFound);
    }
    let mut groups = crate::reactions::summaries(&mut conn, &[message], user)
        .await
        .map_err(|_| HttpError::Internal)?;
    let all = crate::reactions::wire_summaries(&groups.remove(&message).unwrap_or_default());
    if offset >= all.len() || version != fingerprint(&all) {
        return Ok(StatusCode::CONFLICT.into_response());
    }
    let mut value = Map::new();
    put_reactions(&mut value, &all, offset);
    Ok(Json(value).into_response())
}

/// `Message.reactions` as protobuf JSON: `[{emoji: {unicode | customId},
/// count, me}]`, `me` left out when false.
pub(crate) fn reactions_json(reactions: &[v1::ReactionSummary]) -> Value {
    Value::Array(
        reactions
            .iter()
            .map(|summary| {
                let mut value = Map::new();
                let emoji = match summary.emoji.as_ref().and_then(|emoji| emoji.kind.as_ref()) {
                    Some(v1::reaction_emoji::Kind::Unicode(text)) => json!({ "unicode": text }),
                    Some(v1::reaction_emoji::Kind::CustomId(custom)) => json!({"customId": custom}),
                    Some(v1::reaction_emoji::Kind::Custom(name)) => json!({ "custom": name }),
                    None => json!({}),
                };
                value.insert("emoji".into(), emoji);
                value.insert("count".into(), json!(summary.count));
                if summary.me {
                    value.insert("me".into(), json!(true));
                }
                Value::Object(value)
            })
            .collect(),
    )
}

fn user_json(user: &v1::User) -> Value {
    let mut value = Map::new();
    value.insert("id".into(), json!(b64(&user.id)));
    value.insert("username".into(), json!(user.username));
    value.insert("displayName".into(), json!(user.display_name));
    if let Some(avatar) = &user.avatar_attachment_id {
        value.insert("avatarAttachmentId".into(), json!(b64(avatar)));
    }
    value.insert("kind".into(), json!(kind_name(user.kind)));
    Value::Object(value)
}

fn preview_json(preview: &v1::LinkPreview) -> Value {
    let mut value = Map::new();
    value.insert("url".into(), json!(preview.url));
    if let Some(title) = &preview.title {
        value.insert("title".into(), json!(title));
    }
    if let Some(description) = &preview.description {
        value.insert("description".into(), json!(description));
    }
    if let Some(image) = &preview.image_url {
        value.insert("imageUrl".into(), json!(image));
    }
    if let Some(details) = &preview.details {
        value.insert("details".into(), json!(details));
    }
    if let Some(site) = &preview.site_name {
        value.insert("siteName".into(), json!(site));
    }
    Value::Object(value)
}

fn kind_name(kind: i32) -> &'static str {
    match v1::UserKind::try_from(kind) {
        Ok(v1::UserKind::Bot) => "USER_KIND_BOT",
        Ok(v1::UserKind::User) => "USER_KIND_USER",
        _ => "USER_KIND_UNSPECIFIED",
    }
}

fn b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

#[cfg(test)]
mod preview_tests {
    use super::*;
    use ss_core::{ChannelKind, Timestamp};

    #[test]
    fn a_reader_can_only_ask_for_a_fixed_size() {
        let size = |query: &str| {
            let uri = format!("/thumbnail?slot=1&size={query}").parse().unwrap();
            Query::<ThumbnailQuery>::try_from_uri(&uri)
                .ok()
                .map(|query| query.0.size)
        };
        assert_eq!(size("small"), Some(Size::Small));
        assert_eq!(size("large"), Some(Size::Large));
        assert_eq!(size("viewer"), Some(Size::Viewer));
        assert_eq!(size("1600x1200"), None);
    }

    #[tokio::test]
    async fn thumbnail_authorization_tracks_membership_message_and_current_link() {
        let dir = tempfile::tempdir().unwrap();
        let pool = Arc::new(db::Pool::open(dir.path().join("test.db")).await.unwrap());
        let page = "https://example.com/story";
        let image = "https://cdn.example.com/cover.jpg";
        let small = "https://cdn.example.com/small.jpg";
        let second = "https://example.org/second.jpg";
        let icon = "https://example.com/icon.png";
        let mut conn = pool.write().await;
        let user = db::testing::user(&mut conn, 1).await.id;
        let channel = db::testing::text_channel(&mut conn, 2, user).await.id;
        let id = db::testing::message(&mut conn, 3, channel, user).await.id;
        messages::edit(&mut conn, id, page, &[], false, Timestamp::now())
            .await
            .unwrap();
        db::link_previews::upsert(
            &mut conn,
            db::NewLinkPreview {
                url: page.to_string(),
                status: db::PreviewStatus::Ready,
                title: Some("Story".to_string()),
                description: None,
                image_url: Some(image.to_string()),
                alternates: vec![small.to_string()],
                site_name: None,
                details: Some(v1::LinkDetails {
                    images: vec![second.into()],
                    icon: Some(icon.into()),
                    ..Default::default()
                }),
                expires_at: Timestamp::now(),
            },
        )
        .await
        .unwrap();
        db::link_previews::link(&mut conn, id, page, 0)
            .await
            .unwrap();
        drop(conn);
        let state = HistoryState {
            auth: Arc::new(Auth::new(pool.clone())),
            perms: Arc::new(PermissionService::open(pool.clone()).await.unwrap()),
            thumbnails: Arc::default(),
        };
        let slot = |slot, alone| ThumbnailQuery {
            slot,
            alone,
            size: Size::default(),
        };
        let main = slot(0, false);
        let lookup = |selector| authorized_images(&state, user, id, selector, &main);
        let shown = || Some(vec![image.to_owned(), small.to_owned()]);
        assert_eq!(lookup(page).await.ok(), shown());
        assert!(lookup(image).await.is_err());
        for (query, expected) in [
            (slot(0, true), Some(vec![image, small, second])),
            (slot(1, false), Some(vec![second])),
            (slot(1, true), Some(vec![second])),
            (slot(2, false), None),
            (slot(3, true), None),
            (slot(4, true), Some(vec![icon])),
            (slot(5, true), None),
        ] {
            let found = authorized_images(&state, user, id, page, &query).await.ok();
            let expected = expected.map(|v| v.into_iter().map(ToOwned::to_owned).collect());
            assert_eq!(found, expected, "slot {}", query.slot);
        }
        state.perms.set_direct(channel, ChannelKind::Dm, &[]);
        assert!(lookup(page).await.is_err());
        state.perms.set_direct(channel, ChannelKind::Dm, &[user]);
        assert_eq!(lookup(page).await.ok(), shown());
        // A card is shown instead of the text, so its links have no previews.
        let part = v1::CardPart {
            text: Some("a".into()),
            ..Default::default()
        };
        for (card, shown) in [(vec![part], false), (vec![], true)] {
            let body = messages::Body {
                content: page,
                card: &card,
                mentions: &[],
                mentions_everyone: false,
            };
            messages::edit_bound(&mut *pool.write().await, id, body, Timestamp::now(), None)
                .await
                .unwrap();
            assert_eq!(lookup(page).await.is_ok(), shown);
        }
        messages::soft_delete(&mut *pool.write().await, id, Timestamp::now())
            .await
            .unwrap();
        assert!(lookup(page).await.is_err());
    }

    #[tokio::test]
    async fn card_picture_authorization_tracks_membership_and_the_current_card() {
        let dir = tempfile::tempdir().unwrap();
        let pool = Arc::new(db::Pool::open(dir.path().join("test.db")).await.unwrap());
        let mut conn = pool.write().await;
        let user = db::testing::user(&mut conn, 1).await.id;
        let channel = db::testing::text_channel(&mut conn, 2, user).await.id;
        let id = db::testing::message(&mut conn, 3, channel, user).await.id;
        let picture = v1::CardPart {
            picture: Some("https://films.example/a.png".into()),
            alt: Some("a".into()),
            ..Default::default()
        };
        let body = |card| messages::Body {
            content: "x",
            card,
            mentions: &[],
            mentions_everyone: false,
        };
        let edited = Timestamp::now();
        let card = std::slice::from_ref(&picture);
        messages::edit_bound(&mut conn, id, body(card), edited, None)
            .await
            .unwrap();
        drop(conn);
        let state = HistoryState {
            auth: Arc::new(Auth::new(pool.clone())),
            perms: Arc::new(PermissionService::open(pool.clone()).await.unwrap()),
            thumbnails: Arc::default(),
        };
        let lookup = |index| authorized_picture(&state, user, id, index);
        assert_eq!(lookup(0).await.ok(), picture.picture);
        assert!(lookup(1).await.is_err());
        state.perms.set_direct(channel, ChannelKind::Dm, &[]);
        assert!(lookup(0).await.is_err());
        state.perms.set_direct(channel, ChannelKind::Dm, &[user]);
        assert!(lookup(0).await.is_ok());
        messages::edit_bound(&mut *pool.write().await, id, body(&[]), edited, None)
            .await
            .unwrap();
        assert!(lookup(0).await.is_err());
        messages::edit_bound(&mut *pool.write().await, id, body(card), edited, None)
            .await
            .unwrap();
        messages::soft_delete(&mut *pool.write().await, id, edited)
            .await
            .unwrap();
        assert!(lookup(0).await.is_err());
    }
}
