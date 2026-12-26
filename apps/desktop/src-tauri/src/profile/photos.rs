//! One explicit publication decision per portable profile. A server keeps
//! the last successful revision even when the user has removed the picture.
use super::{ApiError, AppState, ProfileDetails, Record, catalog, record, selection};
use crate::commands::{api_error, parse_server_id};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use ss_client_core::{Client, ConnectionState, v1};
use ss_core::{Id, Timestamp, photo};
use ss_net::pins::ServerId;
use std::{path::Path, sync::Arc, time::Duration};
use tauri::{AppHandle, Manager, State};

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    KeepPrivate,
    Publish,
    Remove,
}

pub(super) fn changed() -> ApiError {
    ApiError::new(
        "profile_changed",
        "This profile has changed. Open it again to see the latest photo.",
    )
}

pub(super) fn apply(
    current: &mut Record,
    photo: Option<String>,
    action: Option<Action>,
) -> Result<(), ApiError> {
    let previous = current.photo_revision.unwrap_or(0);
    match action {
        None if photo == current.profile.photo => return Ok(()),
        Some(Action::KeepPrivate)
            if previous == 0 && photo.is_some() && photo == current.profile.photo =>
        {
            current.photo_revision = Some(0);
            return Ok(());
        }
        Some(Action::Publish) if photo.is_some() => {}
        Some(Action::Remove)
            if photo.is_none() && current.profile.photo.is_some() && previous > 0 => {}
        _ => return Err(changed()),
    }
    let revision = Timestamp::now()
        .as_millis()
        .max(previous.checked_add(1).ok_or_else(changed)?);
    current.profile.photo = photo;
    current.photo_revision = Some(revision);
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Delivery {
    name: String,
    pub(super) status: &'static str,
}

fn matches_member(client: &Client, member: &catalog::Membership) -> bool {
    let store = client.state();
    let view = store.read();
    view.connection == ConnectionState::Connected
        && view
            .own_user
            .as_ref()
            .and_then(|user| Id::try_from(user.id.as_ref()).ok())
            .is_some_and(|user| user.to_string() == member.user_id)
}

struct Publication {
    client: Arc<Client>,
    revision: i64,
    member: catalog::Membership,
    key_id: String,
}

impl Publication {
    // The slot can have been removed or reinstalled while a transfer was
    // running. Check both the current account and the current saved decision.
    fn current(&self, path: &Path) -> Result<(), ApiError> {
        let local = record(path)?.ok_or_else(catalog::missing)?;
        if self.key_id != local.profile.key_id
            || Some(self.revision) != local.photo_revision
            || !matches_member(&self.client, &self.member)
            || local
                .profile
                .membership(&self.member.server_id()?)
                .is_none_or(|m| m.user_id != self.member.user_id)
        {
            return Err(changed());
        }
        Ok(())
    }

    async fn send(&self, path: &Path, photo: Option<&str>) -> Result<(), ApiError> {
        let http = self.client.attachment_session().await.map_err(api_error)?;
        let version = http.photo_revision().await.map_err(api_error)?;
        if version > self.revision {
            return Err(changed());
        }
        if version == self.revision {
            return Ok(());
        }
        self.current(path)?;
        let id = if let Some(photo) = photo {
            let jpeg = STANDARD
                .decode(
                    photo
                        .strip_prefix("data:image/jpeg;base64,")
                        .ok_or_else(changed)?,
                )
                .map_err(|_| changed())?;
            let id = http.upload_photo(jpeg).await.map_err(api_error)?;
            self.current(path)?;
            bytes::Bytes::copy_from_slice(&id.as_bytes())
        } else {
            bytes::Bytes::new()
        };
        self.client
            .update_profile(v1::UpdateProfile {
                display_name: String::new(),
                avatar_attachment_id: Some(id),
                avatar_revision: self.revision,
            })
            .await
            .map_err(api_error)?;
        Ok(())
    }
}

pub(super) async fn deliver(
    state: &AppState,
    slot: &str,
    current: &Record,
    only: Option<&ServerId>,
) -> Result<Vec<Delivery>, ApiError> {
    let Some(revision) = current.photo_revision.filter(|revision| *revision > 0) else {
        return Ok(Vec::new());
    };
    let path = selection::path_for(&state.profile_path, slot)?;
    let mut results = Vec::new();
    let mut pending = tokio::task::JoinSet::new();
    for member in &current.profile.memberships {
        let id = member.server_id()?;
        if only.is_some_and(|server| *server != id) {
            continue;
        }
        let index = results.len();
        results.push(Delivery {
            name: member.name.clone(),
            status: "offline",
        });
        let Some(session) = state.clients().session(&id).cloned() else {
            continue;
        };
        if session.profile_id.as_deref() != Some(slot) || !matches_member(&session.client, member) {
            continue;
        }
        let publication = Publication {
            client: session.client,
            revision,
            member: member.clone(),
            key_id: current.profile.key_id.clone(),
        };
        let path = path.clone();
        let photo = current.profile.photo.clone();
        results[index].status = "failed";
        pending.spawn(async move {
            let updated = tokio::time::timeout(
                Duration::from_secs(15),
                publication.send(&path, photo.as_deref()),
            )
            .await;
            (index, matches!(updated, Ok(Ok(()))))
        });
    }
    while let Some(result) = pending.join_next().await {
        if let Ok((index, true)) = result {
            results[index].status = "updated";
        }
    }
    Ok(results)
}

#[tauri::command]
pub async fn retry_profile_photo(
    state: State<'_, AppState>,
    profile_id: String,
    editor_revision: String,
) -> Result<Vec<Delivery>, ApiError> {
    let path = selection::path_for(&state.profile_path, &profile_id)?;
    let current = record(&path)?.ok_or_else(catalog::missing)?;
    if ProfileDetails::read(&current).editor_revision != editor_revision {
        return Err(changed());
    }
    deliver(&state, &profile_id, &current, None).await
}

// Photo transfer never delays sign-in or changes its outcome.
pub(crate) fn on_connect(app: &AppHandle, id: &ServerId) {
    let app = app.clone();
    let server = id.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let slot = state
            .clients()
            .session(&server)
            .and_then(|session| session.profile_id.clone());
        let Some(slot) = slot else { return };
        let Ok(path) = selection::path_for(&state.profile_path, &slot) else {
            return;
        };
        let Ok(Some(current)) = record(&path) else {
            return;
        };
        let _ = deliver(&state, &slot, &current, Some(&server)).await;
    });
}

fn is_current_photo(client: &Client, member: Id, avatar: Id) -> bool {
    let store = client.state();
    let view = store.read();
    view.connection == ConnectionState::Connected
        && view
            .members
            .get(&member)
            .and_then(|member| member.user.as_ref())
            .filter(|user| !user.deleted)
            .and_then(|user| user.avatar_attachment_id.as_deref())
            == Some(&avatar.as_bytes())
}

#[tauri::command]
pub async fn load_member_photo(
    state: State<'_, AppState>,
    server_id: String,
    member_id: String,
    avatar_id: String,
) -> Result<String, ApiError> {
    let server = parse_server_id(&server_id)?;
    let member = member_id.parse().map_err(|_| changed())?;
    let avatar = avatar_id.parse().map_err(|_| changed())?;
    let client = state.client(&server).ok_or_else(changed)?;
    if !is_current_photo(&client, member, avatar) {
        return Err(changed());
    }
    let session = client.attachment_session().await.map_err(api_error)?;
    let jpeg = session
        .download_with_progress(avatar, "photo.jpg", photo::MAX_STORED, |_| {})
        .await
        .map_err(api_error)?;
    let reader =
        image::ImageReader::with_format(std::io::Cursor::new(&jpeg), image::ImageFormat::Jpeg);
    if !matches!(reader.into_dimensions(), Ok((w,h)) if w == h && (1..=photo::MAX_SIDE).contains(&w))
        || state
            .client(&server)
            .is_none_or(|active| !Arc::ptr_eq(&active, &client))
        || !is_current_photo(&client, member, avatar)
    {
        return Err(changed());
    }
    Ok(format!("data:image/jpeg;base64,{}", STANDARD.encode(jpeg)))
}
