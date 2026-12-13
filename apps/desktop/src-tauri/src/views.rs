//! Additive desktop contract. The legacy ss://event feed stays live through
//! the switch to scoped reads. See docs/plan/tasks/T-137-versioned-client-views.md.

use crate::state::AppState;
use serde::{Deserialize, Serialize};
use ss_client_core::state::views::{Change, Cursor, Revisions, View};
use ss_net::pins::ServerId;
use std::sync::{Arc, Weak};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::broadcast;
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub enum ViewKey {
    Reset,
    Status,
    Unread,
    Channels,
    Members,
    Call,
    Permissions,
    Conversation { channel: String },
    Revoked { channel: String },
}

impl From<View> for ViewKey {
    fn from(value: View) -> Self {
        match value {
            View::Reset => Self::Reset,
            View::Status => Self::Status,
            View::Unread => Self::Unread,
            View::Channels => Self::Channels,
            View::Members => Self::Members,
            View::Call => Self::Call,
            View::Permissions => Self::Permissions,
            View::Conversation(id) => Self::Conversation {
                channel: id.to_string(),
            },
            View::Revoked(id) => Self::Revoked {
                channel: id.to_string(),
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ViewRevision {
    key: ViewKey,
    #[ts(type = "number")]
    revision: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ViewStamp {
    server_id: String,
    account_id: Option<String>,
    #[ts(type = "number")]
    generation: u64,
    #[ts(type = "number")]
    sequence: u64,
    views: Vec<ViewRevision>,
}

impl ViewStamp {
    fn new(server: &ServerId, cursor: Cursor, views: Vec<ViewRevision>) -> Self {
        Self {
            server_id: server.as_str().to_owned(),
            account_id: cursor.account.map(|id| id.to_string()),
            generation: cursor.generation,
            sequence: cursor.sequence,
            views,
        }
    }

    pub fn snapshot(server: &ServerId, versions: &Revisions, keys: &[View]) -> Self {
        Self::new(
            server,
            versions.cursor(),
            keys.iter()
                .map(|&key| ViewRevision {
                    key: key.into(),
                    revision: versions.revision(key),
                })
                .collect(),
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
enum ViewEvent {
    Directory {
        #[ts(type = "number")]
        revision: u64,
    },
    Server {
        stamp: ViewStamp,
    },
}

impl ViewEvent {
    fn server(server: &ServerId, change: Change) -> Self {
        let views = change
            .views
            .into_iter()
            .map(|key| ViewRevision {
                key: key.into(),
                revision: change.cursor.sequence,
            })
            .collect();
        Self::Server {
            stamp: ViewStamp::new(server, change.cursor, views),
        }
    }
}

pub fn watch_directory(app: AppHandle) {
    let mut changes = app.state::<AppState>().directory.subscribe();
    tauri::async_runtime::spawn(async move {
        while changes.changed().await.is_ok() {
            let revision = *changes.borrow_and_update();
            let _ = app.emit("ss://view-change", ViewEvent::Directory { revision });
        }
    });
}

async fn next(
    changes: &mut broadcast::Receiver<Change>,
    cursor: impl FnOnce() -> Option<Cursor>,
) -> Option<Change> {
    match changes.recv().await {
        Ok(change) => Some(change),
        Err(broadcast::error::RecvError::Closed) => None,
        Err(broadcast::error::RecvError::Lagged(_)) => {
            // Subscribe BEFORE reading. A concurrent commit may be delivered
            // twice, but can never fall between the read and the subscription.
            *changes = changes.resubscribe();
            Some(Change {
                cursor: cursor()?,
                views: vec![View::Reset],
            })
        }
    }
}

pub fn watch_server(
    app: AppHandle,
    server: ServerId,
    source: Weak<ss_client_core::Client>,
    mut changes: broadcast::Receiver<Change>,
) {
    tauri::async_runtime::spawn(async move {
        while let Some(change) = next(&mut changes, || {
            Some(source.upgrade()?.state().read().views.cursor())
        })
        .await
        {
            let Some(active) = app.state::<AppState>().client(&server) else {
                break;
            };
            if !source.ptr_eq(&Arc::downgrade(&active)) {
                break;
            }
            let _ = app.emit("ss://view-change", ViewEvent::server(&server, change));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn directory_snapshot_covers_coalesced_renames() {
        use crate::{commands::get_snapshot, onboarding::rename_server};
        use ss_client_core::{ServerAddr, storage::Storage};

        let dir = tempfile::tempdir().unwrap();
        let app = tauri::test::mock_app();
        app.manage(AppState::open(dir.path()).unwrap());
        let state = app.state::<AppState>();
        let server = ServerAddr::new("example.org", 443).unwrap();
        state.storage.save_last_server(&server).unwrap();
        let mut changes = state.directory.subscribe();
        let initial = get_snapshot(app.state()).await.unwrap();
        assert_eq!(initial.directory_revision, *changes.borrow());
        assert!(initial.servers[0].stamp.is_none());
        for name in ["Friday", "Friday Games"] {
            rename_server(
                app.state(),
                initial.servers[0].id.clone(),
                Some(name.into()),
            )
            .await
            .unwrap();
        }
        assert!(changes.has_changed().unwrap());
        let latest = get_snapshot(app.state()).await.unwrap();
        assert_eq!(latest.directory_revision, initial.directory_revision + 2);
        assert_eq!(latest.directory_revision, *changes.borrow_and_update());
        assert_eq!(
            latest.servers[0].local_name.as_deref(),
            Some("Friday Games")
        );
        assert!(!changes.has_changed().unwrap());
    }

    #[tokio::test]
    async fn lag_discards_the_buffer_and_reports_the_current_generation() {
        let (tx, mut rx) = broadcast::channel(1);
        let cursor = Cursor {
            account: Some(ss_core::Id::nil()),
            generation: 2,
            sequence: 8,
        };
        for sequence in 2..=6 {
            tx.send(Change {
                cursor: Cursor {
                    generation: 1,
                    sequence,
                    ..cursor
                },
                views: vec![View::Call],
            })
            .unwrap();
        }
        let reset = next(&mut rx, || Some(cursor)).await.unwrap();
        assert_eq!(reset.cursor, cursor);
        assert_eq!(reset.views, [View::Reset]);
        let change = Change {
            cursor: Cursor {
                sequence: 9,
                ..cursor
            },
            views: vec![View::Conversation(ss_core::Id::from_bytes(
                1_u128.to_be_bytes(),
            ))],
        };
        tx.send(change.clone()).unwrap();
        assert_eq!(next(&mut rx, || None).await, Some(change.clone()));
        let server = ServerId::new("example.org", 443).unwrap();
        let expected = [
            ViewEvent::server(&server, reset),
            ViewEvent::server(&server, change),
            ViewEvent::Directory { revision: 4 },
        ];
        let fixture = include_str!("../../src/lib/fixtures/view-events.json");
        assert_eq!(
            serde_json::from_str::<Vec<ViewEvent>>(fixture).unwrap(),
            expected
        );
        assert_eq!(
            serde_json::to_value(expected).unwrap(),
            serde_json::from_str::<serde_json::Value>(fixture).unwrap()
        );
    }
}
