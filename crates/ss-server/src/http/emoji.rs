//! `POST /api/v1/emoji` and `GET /api/v1/emoji/images/{attachment_id}`.
//!
//! Both take a member's `Authorization: Bearer <session>` or a bot's
//! `Authorization: Bot <token>`; nothing about emoji is served without one,
//! and the image route takes no signed links.
//!
//! Adding is one multipart request of exactly two fields: `name`, then
//! `file`. A first field that is not `name` is refused without reading its
//! body. The permission, the name, the hold on removed names, the
//! per-server count, the per-member add rate and the open transfers are
//! checked before the upload spends any of the upload rate it shares with
//! attachments, and all of them before any image byte is read; the image
//! then streams to disk, capped by the image limit read from the settings on
//! this request. The image is checked without decoding, and what could
//! expose personal information is removed with everything that changes how
//! it looks kept, the EXIF orientation included ([`crate::emoji::image`]).
//! The result is stored as an attachment no message, avatar or icon may use.
//! The permission, name, hold and count are checked again under the write
//! lock. The upload rate and open transfers are the ones attachments spend;
//! the image route has its own transfer allowance.
//!
//! Every refusal these routes make answers `{"error", "code", "field"}`:
//! `code` names the rule and `field` is `name` or `file` when one field is
//! at fault (otherwise `null`). A `429` also carries `Retry-After`. The
//! listener's own limits in front of every route (the per-address request
//! rate and the request deadline) answer as they do everywhere, without a
//! `code`.

use std::{sync::Arc, time::Duration};

use axum::{
    Json, Router,
    body::Body,
    extract::{
        DefaultBodyLimit, Multipart, Path, State,
        multipart::{Field, MultipartError, MultipartRejection},
    },
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde_json::json;
use sqlx::Connection;
use ss_core::{Id, Permissions, Timestamp, emoji::NameError};
use ss_proto::v1::{self, server_envelope};

use crate::{
    auth,
    connection::Server,
    db::{self, attachments, custom_emoji},
    emoji::{
        self, Limits,
        image::{Checked, ImageError, Prepared},
    },
    storage::{Incoming, Saved},
};

use super::attachments::{
    HttpError, Shared, TransferGate, blob_body, etag_matches, hex, read_limited, save_error,
};

/// Longest `name` field, in bytes. A longer one is refused as too long.
const MAX_NAME_FIELD: usize = 256;
/// Multipart framing allowed beyond the largest image ceiling.
const FRAMING: usize = 64 * 1024;
/// How long a busy transfer gate asks the client to wait.
const BUSY_RETRY: Duration = Duration::from_secs(1);
/// How long a spent daily upload quota asks the client to wait.
const QUOTA_RETRY: Duration = Duration::from_hours(24);

#[derive(Clone)]
struct EmojiState {
    server: Arc<Server>,
    shared: Shared,
    images: Arc<TransferGate>,
}

/// The add and image routes. `shared` is the attachment routes' upload rate
/// and transfer gate.
pub fn router(server: Arc<Server>, shared: Shared) -> Router {
    let files = server.files();
    let limit = usize::try_from(files.emoji_ceilings().image_bytes)
        .unwrap_or(usize::MAX)
        .saturating_add(FRAMING);
    let images = Arc::new(TransferGate::new(files.transfers_per_account()));
    Router::new()
        .route("/api/v1/emoji", post(add))
        .route("/api/v1/emoji/images/{attachment_id}", get(image))
        .layer(DefaultBodyLimit::max(limit))
        .with_state(EmojiState {
            server,
            shared,
            images,
        })
}

/// A refusal: status, a stable `code`, the field at fault, a message, and
/// for a `429` how long to wait.
struct Failure {
    status: StatusCode,
    code: &'static str,
    field: Option<&'static str>,
    message: &'static str,
    retry: Option<Duration>,
}

impl Failure {
    fn new(status: StatusCode, code: &'static str, message: &'static str) -> Self {
        Self {
            status,
            code,
            field: None,
            message,
            retry: None,
        }
    }

    fn on(mut self, field: &'static str) -> Self {
        self.field = Some(field);
        self
    }

    fn retry(code: &'static str, message: &'static str, wait: Duration) -> Self {
        Self {
            retry: Some(wait),
            ..Self::new(StatusCode::TOO_MANY_REQUESTS, code, message)
        }
    }

    fn unauthorized() -> Self {
        Self::new(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "a session or bot token is required",
        )
    }

    fn internal() -> Self {
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal",
            "internal error",
        )
    }

    fn invalid_upload() -> Self {
        Self::new(
            StatusCode::BAD_REQUEST,
            "upload_invalid",
            "upload is not valid multipart/form-data",
        )
    }

    fn too_large() -> Self {
        Self::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "image_too_large",
            "image is larger than this server allows",
        )
        .on("file")
    }
}

/// The shared attachment errors, each with its code here.
impl From<HttpError> for Failure {
    fn from(error: HttpError) -> Self {
        match error {
            HttpError::Unauthorized => Self::unauthorized(),
            HttpError::NotFound => Self::new(StatusCode::NOT_FOUND, "not_found", "not found"),
            HttpError::Forbidden(message) => Self::new(StatusCode::FORBIDDEN, "forbidden", message),
            HttpError::BadRequest(_) => Self::invalid_upload(),
            HttpError::Payload(_) => Self::too_large(),
            HttpError::Unsupported(_) => Self::new(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "image_type",
                "image must be PNG, JPEG or GIF",
            )
            .on("file"),
            HttpError::Quota(message) => Self::retry("upload_quota", message, QUOTA_RETRY),
            HttpError::RateLimited(wait) => Self::retry("rate_limited", "rate limited", wait),
            HttpError::Busy => Self::retry(
                "too_many_transfers",
                "too many concurrent transfers",
                BUSY_RETRY,
            ),
            HttpError::Internal => Self::internal(),
        }
    }
}

impl From<db::Error> for Failure {
    fn from(error: db::Error) -> Self {
        tracing::debug!(%error, "emoji request failed");
        Self::internal()
    }
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        let mut response = (
            self.status,
            Json(json!({ "error": self.message, "code": self.code, "field": self.field })),
        )
            .into_response();
        if let Some(wait) = self.retry {
            let seconds = wait.as_millis().div_ceil(1000).max(1);
            if let Ok(value) = HeaderValue::from_str(&seconds.to_string()) {
                response.headers_mut().insert(header::RETRY_AFTER, value);
            }
        }
        response
    }
}

fn refused(
    status: StatusCode,
    code: &'static str,
    field: &'static str,
    message: &'static str,
) -> Failure {
    Failure::new(status, code, message).on(field)
}

/// A multipart read error: the body cap is `image_too_large`, anything else
/// a broken upload.
fn multipart_failure(error: &MultipartError) -> Failure {
    if error.status() == StatusCode::PAYLOAD_TOO_LARGE {
        Failure::too_large()
    } else {
        Failure::invalid_upload()
    }
}

async fn next_field(multipart: &mut Multipart) -> Result<Option<Field<'_>>, Failure> {
    multipart
        .next_field()
        .await
        .map_err(|error| multipart_failure(&error))
}

/// The member behind a session bearer, or the bot behind a bot token, which
/// also spends the bot's request budget.
async fn caller(server: &Server, headers: &HeaderMap) -> Result<Id, Failure> {
    let value = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    if let Some(token) = super::attachments::bearer(headers) {
        return match server.auth().authenticate_bearer(token).await {
            Ok(authed) => Ok(authed.user.id),
            Err(
                auth::Error::Unauthenticated | auth::Error::Disabled | auth::Error::Banned { .. },
            ) => Err(Failure::unauthorized()),
            Err(error) => {
                tracing::debug!(%error, "emoji sign-in failed");
                Err(Failure::internal())
            }
        };
    }
    let Some(token) = value.strip_prefix("Bot ").filter(|token| !token.is_empty()) else {
        return Err(Failure::unauthorized());
    };
    let bot = match server.bot_caller(token).await {
        Ok(bot) => bot,
        Err(auth::Error::Unauthenticated | auth::Error::Disabled | auth::Error::Banned { .. }) => {
            return Err(Failure::unauthorized());
        }
        Err(error) => {
            tracing::debug!(%error, "emoji bot sign-in failed");
            return Err(Failure::internal());
        }
    };
    server
        .spend_bot(bot.user.id)
        .map_err(|wait| Failure::retry("rate_limited", "rate limited", wait))?;
    Ok(bot.user.id)
}

/// What the name field admitted the upload under.
struct Admitted {
    name: String,
    limits: Limits,
}

async fn add(
    State(state): State<EmojiState>,
    headers: HeaderMap,
    multipart: Result<Multipart, MultipartRejection>,
) -> Result<Json<serde_json::Value>, Failure> {
    let server = &state.server;
    let user = caller(server, &headers).await?;
    let mut multipart = multipart.map_err(|_| Failure::invalid_upload())?;

    let admitted = read_name(server, user, &mut multipart).await?;

    let (mut incoming, slot, _transfer) = {
        let Some(mut field) = next_field(&mut multipart).await? else {
            return Err(refused(
                StatusCode::BAD_REQUEST,
                "file_missing",
                "file",
                "file is required",
            ));
        };
        if field.name() != Some("file") {
            return Err(refused(
                StatusCode::BAD_REQUEST,
                "field_order",
                "file",
                "the file field must follow the name",
            ));
        }
        // The slot is taken before the first image byte and given back if
        // the add fails, as is the transfer.
        let slot = server
            .emoji_adds()
            .reserve(user, admitted.limits.adds_per_10_minutes)
            .map_err(|wait| {
                Failure::retry(
                    "emoji_rate_limited",
                    "too many emoji added; try again later",
                    wait,
                )
            })?;
        let transfer = state.shared.transfers.enter(user)?;
        // Only an add that passed every check so far spends the upload rate
        // it shares with attachments.
        state.shared.uploads.check(&user).map_err(|wait| {
            Failure::retry(
                "upload_rate_limited",
                "too many uploads; try again later",
                wait,
            )
        })?;
        let incoming = stream_image(server, &mut field, admitted.limits.image_bytes).await?;
        (incoming, slot, transfer)
    };
    // Nothing may follow the file, and the body must close properly.
    if next_field(&mut multipart).await?.is_some() {
        return Err(Failure::new(
            StatusCode::BAD_REQUEST,
            "field_unexpected",
            "an emoji upload has only a name and a file",
        ));
    }

    let prepared = prepare_image(&mut incoming, admitted.limits.frames).await?;
    drop(incoming);
    // Rewriting can grow a file a little (a colour profile's neutral name
    // and text, or its compression): the limit holds for what is stored.
    if u64::try_from(prepared.bytes.len()).unwrap_or(u64::MAX) > admitted.limits.image_bytes {
        return Err(Failure::too_large());
    }
    let checked = prepared.checked;
    let filename = format!("{}.{}", admitted.name, checked.format.extension());
    // The file without its metadata is stored: its bytes, size and SHA-256.
    let saved = server
        .files()
        .save(user, &filename, &prepared.bytes)
        .await
        .map_err(save_error)?;
    let created = match store(server, user, &admitted.name, &saved, &checked).await {
        Ok(created) => created,
        Err(failure) => {
            discard(server, saved.id).await;
            return Err(failure);
        }
    };
    slot.keep();
    server.publish_event(server_envelope::Msg::EmojiCreated(created.clone()));
    serde_json::to_value(&created)
        .map(Json)
        .map_err(|_| Failure::internal())
}

/// Reads the `name` field, which must come first (any other first field is
/// refused unread), and admits the add under it.
async fn read_name(
    server: &Server,
    user: Id,
    multipart: &mut Multipart,
) -> Result<Admitted, Failure> {
    let Some(mut field) = next_field(multipart).await? else {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "name_missing",
            "name",
            "name is required",
        ));
    };
    if field.name() != Some("name") {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "field_order",
            "name",
            "the name field must come first",
        ));
    }
    let raw = match read_limited(&mut field, MAX_NAME_FIELD).await {
        Ok(raw) => raw,
        Err(HttpError::Payload(_)) => return Err(name_error(NameError::Length)),
        Err(_) => return Err(Failure::invalid_upload()),
    };
    let raw = String::from_utf8(raw).map_err(|_| name_error(NameError::Shape))?;
    admit(server, user, raw.trim()).await
}

/// Streams the `file` field to disk, refusing more than `limit` bytes.
async fn stream_image(
    server: &Server,
    field: &mut Field<'_>,
    limit: u64,
) -> Result<Incoming, Failure> {
    let mut incoming = server
        .files()
        .incoming_capped(limit)
        .await
        .map_err(save_error)?;
    let mut size = 0_u64;
    while let Some(chunk) = field
        .chunk()
        .await
        .map_err(|error| multipart_failure(&error))?
    {
        size = size.saturating_add(u64::try_from(chunk.len()).unwrap_or(u64::MAX));
        if size > limit {
            return Err(Failure::too_large());
        }
        incoming.write(&chunk).await.map_err(save_error)?;
    }
    if size == 0 {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "image_unreadable",
            "file",
            "file is empty",
        ));
    }
    Ok(incoming)
}

/// Every check the name field allows before the image: the bit, the name,
/// the hold, the count. Returns the limits in force for this request.
async fn admit(server: &Server, user: Id, raw: &str) -> Result<Admitted, Failure> {
    let perms = server.permissions();
    may_create(server, user)?;
    let name = ss_core::emoji::normalize_name(raw).map_err(name_error)?;
    if emoji::is_built_in(&name) {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "name_built_in",
            "name",
            "a built-in emoji already has this name",
        ));
    }
    let manager = perms.holds(user, None, Permissions::MANAGE_EMOJI);
    let mut conn = perms.pool().read().await?;
    let limits = emoji::limits(&mut conn, server.files().emoji_ceilings()).await?;
    available(&mut conn, &name, manager, limits).await?;
    Ok(Admitted { name, limits })
}

/// The name is free and not held (unless `manager`), and the server is
/// under its emoji count.
async fn available(
    conn: &mut sqlx::SqliteConnection,
    name: &str,
    manager: bool,
    limits: Limits,
) -> Result<(), Failure> {
    if custom_emoji::name_taken(conn, name).await? {
        return Err(refused(
            StatusCode::CONFLICT,
            "name_taken",
            "name",
            "an emoji with this name already exists",
        ));
    }
    let hold = i64::try_from(emoji::NAME_HOLD.as_millis()).unwrap_or(i64::MAX);
    let since = Timestamp::now().as_millis().saturating_sub(hold);
    if !manager && custom_emoji::held_since(conn, name, since).await? {
        return Err(refused(
            StatusCode::CONFLICT,
            "name_held",
            "name",
            "this name was removed less than 30 days ago; only emoji managers can reuse it yet",
        ));
    }
    let count = custom_emoji::count(conn).await?;
    if count >= i64::from(limits.emoji) {
        return Err(Failure::new(
            StatusCode::CONFLICT,
            "emoji_limit_reached",
            "this server has as many emoji as it allows",
        ));
    }
    Ok(())
}

/// The caller holds `CREATE_EMOJI` (a bot only with it in its scopes).
fn may_create(server: &Server, user: Id) -> Result<(), Failure> {
    server
        .permissions()
        .check(user, None, Permissions::CREATE_EMOJI)
        .map_err(|_| Failure::new(StatusCode::FORBIDDEN, "forbidden", "missing create emoji"))
}

fn name_error(error: NameError) -> Failure {
    let (code, message) = match error {
        NameError::Length => ("name_length", "name must be 2 to 32 characters"),
        NameError::Shape => (
            "name_invalid",
            "name may use a-z, 0-9, _, + and -, must start and end with a letter or digit, and must contain a letter",
        ),
        NameError::Reserved => ("name_reserved", "this name is reserved"),
    };
    refused(StatusCode::BAD_REQUEST, code, "name", message)
}

/// Reads the streamed image, checks it and removes its metadata.
async fn prepare_image(incoming: &mut Incoming, max_frames: u32) -> Result<Prepared, Failure> {
    let path = incoming.written().await.map_err(save_error)?;
    let prepared = tokio::task::spawn_blocking(move || {
        let bytes = std::fs::read(path).map_err(|_| ImageError::Unreadable)?;
        emoji::image::prepare(&bytes, max_frames)
    })
    .await
    .map_err(|_| Failure::internal())?;
    prepared.map_err(|error| {
        let (status, code) = match error {
            ImageError::Format => (StatusCode::UNSUPPORTED_MEDIA_TYPE, "image_type"),
            ImageError::AnimatedPng => (StatusCode::UNSUPPORTED_MEDIA_TYPE, "image_animated_png"),
            ImageError::Dimensions => (StatusCode::BAD_REQUEST, "image_dimensions"),
            ImageError::Frames => (StatusCode::BAD_REQUEST, "image_frames"),
            ImageError::Unreadable => (StatusCode::BAD_REQUEST, "image_unreadable"),
        };
        let message = match error {
            ImageError::Format => "image must be PNG, JPEG or GIF",
            ImageError::AnimatedPng => "animated PNG is not supported; use a GIF",
            ImageError::Dimensions => {
                "image must be at most 128 pixels on each side and at least 32 on the longer side"
            }
            ImageError::Frames => "animated image has more frames than this server allows",
            ImageError::Unreadable => {
                "image could not be read: truncated, with bytes after its end, without image data, or with a structure whose size, end or orientation cannot be read"
            }
        };
        refused(status, code, "file", message)
    })
}

/// Checks the permission, name, hold and count again under the write lock
/// (they may have changed while the image streamed), then inserts the emoji,
/// changes the marker and writes the audit entry in one transaction.
async fn store(
    server: &Server,
    user: Id,
    name: &str,
    saved: &Saved,
    checked: &Checked,
) -> Result<v1::EmojiCreated, Failure> {
    if saved.mime != checked.format.mime() {
        return Err(refused(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "image_type",
            "file",
            "image must be PNG, JPEG or GIF",
        ));
    }
    // The stored measurement must agree with the check, so no emoji is
    // listed with another size, or none. Both are the size as shown, after
    // the EXIF orientation kept in the file.
    if saved.width != Some(checked.width) || saved.height != Some(checked.height) {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "image_unreadable",
            "file",
            "image could not be read",
        ));
    }
    let perms = server.permissions();
    let mut guard = perms.pool().write().await;
    // The permission may have gone while the image streamed.
    may_create(server, user)?;
    let manager = perms.holds(user, None, Permissions::MANAGE_EMOJI);
    let mut tx = guard.begin().await.map_err(db::Error::from)?;
    let limits = emoji::limits(&mut tx, server.files().emoji_ceilings()).await?;
    available(&mut tx, name, manager, limits).await?;
    let stored = custom_emoji::insert(
        &mut tx,
        custom_emoji::NewEmoji {
            id: Id::generate(),
            name: name.to_owned(),
            attachment_id: saved.id,
            created_by: user,
            animated: checked.animated(),
        },
    )
    .await?;
    let revision = emoji::bump_revision(&mut tx).await?;
    crate::handlers::emoji::audit(&mut tx, user, "emoji.create", stored.id, &stored.name).await?;
    tx.commit().await.map_err(db::Error::from)?;
    Ok(v1::EmojiCreated {
        emoji: Some(emoji::to_proto(&stored)),
        revision: revision.current.into(),
        previous_revision: revision.previous.into(),
    })
}

/// Deletes the attachment row of an add that failed after the image was
/// stored, and its blob when no other row shares it.
async fn discard(server: &Server, id: Id) {
    let removed = async {
        let mut guard = server.permissions().pool().write().await;
        let Some(file) = attachments::get(&mut guard, id).await? else {
            return Ok::<_, db::Error>(None);
        };
        attachments::delete(&mut guard, id).await?;
        let orphaned = attachments::path_count(&mut guard, &file.storage_path).await? == 0;
        Ok(orphaned.then_some(file.storage_path))
    }
    .await;
    match removed {
        Ok(Some(path)) => server.files().remove_stored(&path).await,
        Ok(None) => {}
        // The orphan sweep deletes the unlinked row later.
        Err(error) => tracing::debug!(%error, "failed emoji upload was not removed"),
    }
}

async fn image(
    State(state): State<EmojiState>,
    Path(attachment_id): Path<String>,
    headers: HeaderMap,
) -> Result<Response, Failure> {
    let server = &state.server;
    let user = caller(server, &headers).await?;
    let id: Id = attachment_id.parse().map_err(|_| {
        Failure::new(
            StatusCode::BAD_REQUEST,
            "invalid_id",
            "attachment id must be a ULID",
        )
    })?;
    let (found, sha) = {
        let mut conn = server.permissions().pool().read().await?;
        let Some(found) = custom_emoji::by_attachment(&mut conn, id).await? else {
            return Err(HttpError::NotFound.into());
        };
        let file = attachments::get(&mut conn, id)
            .await?
            .ok_or(HttpError::NotFound)?;
        (found, file.sha256)
    };
    let etag = format!("\"{}\"", hex(&sha));
    if headers
        .get(header::IF_NONE_MATCH)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| etag_matches(value, &etag))
    {
        return Response::builder()
            .status(StatusCode::NOT_MODIFIED)
            .header(header::ETAG, etag)
            .body(Body::empty())
            .map_err(|_| HttpError::Internal.into());
    }
    let permit = state.images.enter(user)?;
    let files = server.files();
    let (blob, len) = match files.open_blob(&found.storage_path).await {
        Ok(opened) => opened,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(HttpError::NotFound.into());
        }
        Err(error) => {
            tracing::debug!(%error, "emoji image read failed");
            return Err(HttpError::Internal.into());
        }
    };
    // Only the three image types are ever stored for an emoji.
    let mime = match found.mime.as_str() {
        "image/png" | "image/jpeg" | "image/gif" => found.mime.clone(),
        _ => return Err(HttpError::NotFound.into()),
    };
    Response::builder()
        .header(header::CONTENT_TYPE, mime)
        .header(header::ETAG, etag)
        .header(header::CONTENT_DISPOSITION, "inline")
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(header::CONTENT_SECURITY_POLICY, super::hardening::CSP)
        // An emoji's image never changes; a removed one is refused here.
        .header(header::CACHE_CONTROL, "private, max-age=86400")
        .header(header::CONTENT_LENGTH, len)
        .body(blob_body(blob, len, permit, files.transfer_timeout()))
        .map_err(|_| HttpError::Internal.into())
}
