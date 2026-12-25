//! Topics members follow, and the posts behind a grouped message.
//! `docs/plan/notes/groups-and-topics.md` has the rules.
use crate::{
    commands::{api_error, parse_server_id},
    state::AppState,
    types::ApiError,
};
use serde::Serialize;
use ss_client_core::{Client, v1};
use ss_core::Id;
use std::sync::Arc;
use tauri::State;
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct BridgeTopic {
    pub id: String,
    pub name: String,
}

/// The posts behind one message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct BridgeGroup {
    /// How many there were. One shows its line and no number.
    pub count: u32,
    /// Words after the number, in the sender's language.
    pub label: String,
    /// One for each post, in order. The server sends 20 at most.
    pub lines: Vec<String>,
}

/// A topic this member follows. Nobody else can see it.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct FollowedTopicView {
    pub id: String,
    pub name: String,
    pub channel_id: String,
    /// Name of the webhook or bot that posts about it.
    pub sender: String,
}

impl From<v1::PostGroup> for BridgeGroup {
    fn from(group: v1::PostGroup) -> Self {
        Self {
            count: group.count,
            label: group.label,
            lines: group.lines,
        }
    }
}

fn shown(id: &[u8]) -> Result<String, ApiError> {
    Id::try_from(id)
        .map(|id| id.to_string())
        .map_err(|error| ApiError::new("invalid_id", error.to_string()))
}

pub(crate) fn topic(topic: &v1::Topic) -> Result<BridgeTopic, ApiError> {
    Ok(BridgeTopic {
        id: shown(&topic.id)?,
        name: topic.name.clone(),
    })
}

fn client(state: &AppState, server: &str) -> Result<Arc<Client>, ApiError> {
    state
        .client(&parse_server_id(server)?)
        .ok_or_else(|| ApiError::new("disconnected", "That server is not connected."))
}

#[tauri::command]
pub async fn followed_topics(
    state: State<'_, AppState>,
    server_id: String,
) -> Result<Vec<FollowedTopicView>, ApiError> {
    let list = client(&state, &server_id)?
        .list_followed_topics(v1::ListFollowedTopics {})
        .await
        .map_err(api_error)?;
    list.topics
        .into_iter()
        .filter_map(|row| Some((row.topic?, row.channel_id, row.sender)))
        .map(|(topic, channel, sender)| {
            Ok(FollowedTopicView {
                id: shown(&topic.id)?,
                name: topic.name,
                channel_id: shown(&channel)?,
                sender,
            })
        })
        .collect()
}

#[tauri::command]
pub async fn follow_topic(
    state: State<'_, AppState>,
    server_id: String,
    topic_id: String,
    followed: bool,
) -> Result<(), ApiError> {
    let topic: Id = topic_id
        .parse()
        .map_err(|_| ApiError::new("invalid_id", "Identifier must be a ULID"))?;
    client(&state, &server_id)?
        .set_topic_followed(v1::SetTopicFollowed {
            topic_id: topic.as_bytes().to_vec().into(),
            followed,
        })
        .await
        .map_err(api_error)
}
