//! Narrow commands for upload administration. Only the native session sees credentials.
use crate::{
    commands::{api_error, parse_server_id},
    server_settings::{SettingsChangeView, settings_error},
    state::AppState,
    types::ApiError,
};
use serde::Serialize;
use ss_client_core::{
    attachments::AttachmentSession,
    upload_storage::{EffectivePeriod, Overview, Review},
};
use ss_core::uploads::{Bucket, Change, File, Group, Policy, Sort, Usage};
use tauri::State;

#[derive(Serialize)]
pub struct StorageView {
    policy: Policy,
    usage: Usage,
    change: Option<SettingsChangeView>,
}

impl From<Overview> for StorageView {
    fn from(value: Overview) -> Self {
        Self {
            policy: value.policy,
            usage: value.usage,
            change: value.change.map(Into::into),
        }
    }
}

async fn session(state: &AppState, server_id: &str) -> Result<AttachmentSession, ApiError> {
    state
        .client(&parse_server_id(server_id)?)
        .ok_or_else(|| ApiError::new("disconnected", "Server is disconnected"))?
        .attachment_session()
        .await
        .map_err(api_error)
}

#[tauri::command]
pub async fn get_upload_storage(
    state: State<'_, AppState>,
    server_id: String,
) -> Result<StorageView, ApiError> {
    session(&state, &server_id)
        .await?
        .upload_storage()
        .await
        .map(Into::into)
        .map_err(settings_error)
}

#[tauri::command]
pub async fn upload_period(
    state: State<'_, AppState>,
    server_id: String,
) -> Result<EffectivePeriod, ApiError> {
    session(&state, &server_id)
        .await?
        .upload_period()
        .await
        .map_err(settings_error)
}

#[tauri::command]
pub async fn upload_files(
    state: State<'_, AppState>,
    server_id: String,
    sort: Sort,
    offset: u32,
    limit: u32,
) -> Result<Vec<File>, ApiError> {
    session(&state, &server_id)
        .await?
        .upload_files(sort, offset, limit)
        .await
        .map_err(settings_error)
}

#[tauri::command]
pub async fn upload_breakdown(
    state: State<'_, AppState>,
    server_id: String,
    group: Group,
    offset: u32,
    limit: u32,
) -> Result<Vec<Bucket>, ApiError> {
    session(&state, &server_id)
        .await?
        .upload_breakdown(group, offset, limit)
        .await
        .map_err(settings_error)
}

#[tauri::command]
pub async fn review_uploads(
    state: State<'_, AppState>,
    server_id: String,
    change: Change,
) -> Result<Review, ApiError> {
    session(&state, &server_id)
        .await?
        .review_uploads(&change)
        .await
        .map_err(settings_error)
}

#[tauri::command]
pub async fn apply_uploads(
    state: State<'_, AppState>,
    server_id: String,
    change: Change,
    token: String,
) -> Result<Review, ApiError> {
    session(&state, &server_id)
        .await?
        .apply_uploads(&change, &token)
        .await
        .map_err(settings_error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, to_value};
    use ss_client_core::v1;
    use ss_core::uploads::Rule;

    #[test]
    fn storage_preserves_attribution_and_numeric_counts() {
        let view = StorageView::from(Overview {
            usage: Usage {
                stored_bytes: 42,
                ..Usage::default()
            },
            policy: Policy {
                period: None,
                revision: "7".into(),
                needs_choice: false,
            },
            change: Some(v1::SettingsChange {
                actor_name: "Mina".into(),
                changed_at_ms: 812,
                revision: "7".into(),
            }),
        });
        let result = to_value(view).unwrap();
        assert_eq!(result["usage"]["storedBytes"], 42);
        assert_eq!(
            result["policy"],
            json!({"period":null,"revision":"7","needsChoice":false})
        );
        assert_eq!(
            result["change"],
            json!({"actorName":"Mina","changedAtMs":812})
        );
        let conflict = v1::Error {
            code: v1::ErrorCode::Conflict.into(),
            ..Default::default()
        };
        assert_eq!(settings_error(conflict.into()).code, "conflict");
    }

    #[test]
    fn server_wide_cleanup_requires_explicit_scope_and_an_age_or_size_rule() {
        let rule = json!({"kind":"largerThan","bytes":4096,"serverWide":true});
        let input = json!({"kind":"cleanup","rule":rule});
        let change: Change = serde_json::from_value(input.clone()).unwrap();
        assert_eq!(to_value(change).unwrap(), input);
        for invalid in [
            json!({"kind":"olderThan","beforeMs":12345}),
            json!({"kind":"selection","ids":[],"serverWide":true}),
        ] {
            assert!(serde_json::from_value::<Rule>(invalid).is_err());
        }
    }
}
