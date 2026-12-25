//! Per-connection keyset walks. A cursor holds no rows and grants no access.
//! Each request sees a fresh read point. Live events after Welcome win by id.
use super::{Answer, AuthedContext, Server};
use crate::{auth, db, perms::PermissionService, snapshot};
use bytes::Bytes;
use prost::Message;
use sqlx::Connection as _;
use ss_core::{Id, Permissions, Timestamp};
use ss_proto::{
    v1::{self, ErrorCode, ServerEnvelope, WelcomePage, ack, server_envelope::Msg},
    validate::{id_from_bytes, id_to_bytes},
};
use std::{collections::HashSet, time::Duration};
use tokio::time::Instant;

const LIFETIME: Duration = Duration::from_secs(300);
const MEMBER_BATCH: u32 = 128;
// One maximum-size video description fits. Limit queued replies as well as
// the number of grants read from SQLite, even for a slow viewer.
const PAGE_BYTES: usize = 128 * 1024;
const _: () = assert!(PAGE_BYTES <= ss_proto::MAX_FRAME_LEN);

fn token() -> Bytes {
    id_to_bytes(Id::generate())
}

pub(super) fn select(frame: &mut ServerEnvelope) {
    let Some(Msg::Welcome(welcome)) = &mut frame.msg else {
        return;
    };
    let Some(snapshot) = &mut welcome.snapshot else {
        return;
    };
    // Seats and their audio tracks are bounded by MAX_CONNECTIONS. Keep all
    // of them so a resumed call never depends on a video or roster request.
    let count = snapshot.tracks.len();
    snapshot
        .tracks
        .retain(|t| t.kind == i32::from(v1::TrackKind::Audio));
    welcome.paging = Some(v1::WelcomePaging {
        generation: token(),
        member_cursor: token(),
        track_cursor: (snapshot.tracks.len() != count).then(token),
    });
}

pub(super) struct Pager {
    generation: Bytes,
    expires: Instant,
    members: Option<Bytes>,
    tracks: Option<Bytes>,
    after_user: Option<Id>,
    after_track: u32,
    /// Rooms whose tracks a page left out because the member had no access.
    pub(super) hidden: HashSet<Id>,
}

impl Pager {
    pub(super) fn new(start: &v1::WelcomePaging) -> Self {
        Self {
            generation: start.generation.clone(),
            expires: Instant::now() + LIFETIME,
            members: Some(start.member_cursor.clone()),
            tracks: start.track_cursor.clone(),
            after_user: None,
            after_track: 0,
            hidden: HashSet::new(),
        }
    }

    pub(super) async fn reply(
        &mut self,
        server: &Server,
        context: &AuthedContext,
        id: u32,
        request: &v1::ListWelcomePage,
    ) -> Answer {
        let frame = match self.fetch(server, context, id, request).await {
            Ok(frame) => frame,
            Err(error) => {
                tracing::debug!(%error, "welcome page read failed");
                ServerEnvelope::error(id, ErrorCode::Internal, "welcome page unavailable")
            }
        };
        Answer {
            frames: vec![frame],
            events: Vec::new(),
        }
    }

    fn accepts(&self, request: &v1::ListWelcomePage, now: Instant) -> bool {
        request.generation == self.generation
            && now < self.expires
            && (self.members.as_ref() == Some(&request.cursor)
                || self.tracks.as_ref() == Some(&request.cursor))
    }

    async fn fetch(
        &mut self,
        server: &Server,
        context: &AuthedContext,
        id: u32,
        request: &v1::ListWelcomePage,
    ) -> Result<ServerEnvelope, db::Error> {
        let roster = self.members.as_ref() == Some(&request.cursor);
        if !self.accepts(request, Instant::now()) {
            return Ok(ServerEnvelope::error(
                id,
                ErrorCode::Conflict,
                "stale welcome cursor",
            ));
        }
        let mut pooled = server.pool.read().await?;
        let mut conn = pooled.begin().await?;
        if !authorized(&mut conn, context).await? {
            self.members = None;
            self.tracks = None;
            return Ok(ServerEnvelope::error(
                id,
                ErrorCode::Unauthenticated,
                "session ended",
            ));
        }
        let mut page = WelcomePage {
            generation: self.generation.clone(),
            ..Default::default()
        };
        if roster {
            page.members = snapshot::member_page(
                &mut conn,
                context.user_id,
                self.after_user,
                MEMBER_BATCH + 1,
                |user| server.registry.presence(user),
            )
            .await?;
            if page.members.len() > MEMBER_BATCH as usize {
                page.members.pop();
                page.next = Some(token());
            }
        } else {
            // Only the current set of authorized, still-published tracks.
            // Voice::fill applies the same room checks as at sign-in.
            let mut visible = v1::Snapshot::default();
            let filled = server.voice.fill(&mut visible, context.user_id);
            self.hidden.extend(filled.hidden);
            page.tracks = visible
                .tracks
                .into_iter()
                .filter(|t| {
                    t.track_id > self.after_track && t.kind != i32::from(v1::TrackKind::Audio)
                })
                .collect();
            page.tracks.sort_unstable_by_key(|t| t.track_id);
        }
        conn.commit().await?;
        let mut frame = ServerEnvelope::ack(id, ack::Result::WelcomePage(page));
        while frame.encoded_len() > PAGE_BYTES {
            let page = payload(&mut frame);
            if page.members.len() > 1 {
                page.members.truncate(page.members.len() / 2);
            } else if page.tracks.len() > 1 {
                page.tracks.truncate(page.tracks.len() / 2);
            } else {
                return Ok(ServerEnvelope::error(
                    id,
                    ErrorCode::Invalid,
                    "welcome entry too large",
                ));
            }
            page.next = Some(token());
        }

        // Advance only across rows in the encoded reply. Neither a bad
        // request nor a transient database error consumes a valid cursor.
        let sent = payload(&mut frame);
        if roster {
            self.members.clone_from(&sent.next);
            self.after_user = sent
                .members
                .last()
                .and_then(|m| m.user.as_ref())
                .and_then(|u| id_from_bytes(&u.id).ok());
        } else {
            self.tracks.clone_from(&sent.next);
            if let Some(track) = sent.tracks.last() {
                self.after_track = track.track_id;
            }
        }
        Ok(frame)
    }
}

// A permission change can overtake a page while it waits in the outbound
// queue. Remove any newly hidden media at the last point before encoding.
pub(super) fn filter_queued_tracks(
    frame: &mut ServerEnvelope,
    perms: &PermissionService,
    user: Id,
) {
    if let Some(Msg::Ack(v1::Ack {
        result: Some(ack::Result::WelcomePage(page)),
        ..
    })) = &mut frame.msg
    {
        page.tracks.retain(|track| {
            id_from_bytes(&track.channel_id)
                .is_ok_and(|channel| perms.holds(user, Some(channel), Permissions::VIEW_CHANNEL))
        });
    }
}

fn payload(frame: &mut ServerEnvelope) -> &mut WelcomePage {
    let Some(Msg::Ack(v1::Ack {
        result: Some(ack::Result::WelcomePage(page)),
        ..
    })) = &mut frame.msg
    else {
        unreachable!("constructed a WelcomePage ack")
    };
    page
}

// Bots keep their existing exchange. Only an active member session can page.
async fn authorized(
    conn: &mut sqlx::SqliteConnection,
    context: &AuthedContext,
) -> Result<bool, db::Error> {
    let now = Timestamp::now();
    let user = context.user_id;
    let alive = db::sessions::get(conn, context.session_id)
        .await?
        .is_some_and(|s| s.user_id == user && auth::session_alive(&s, now));
    if !alive {
        return Ok(false);
    }
    match auth::load_person(conn, user).await {
        Ok(account) => Ok(account.deleted_at.is_none()),
        Err(auth::Error::Database(error)) => Err(error),
        Err(_) => Ok(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_walks_expire_at_the_original_deadline() {
        let start = v1::WelcomePaging {
            generation: token(),
            member_cursor: token(),
            track_cursor: Some(token()),
        };
        let pager = Pager::new(&start);
        for cursor in [start.member_cursor, start.track_cursor.unwrap()] {
            let request = v1::ListWelcomePage {
                generation: start.generation.clone(),
                cursor,
            };
            assert!(pager.accepts(&request, Instant::now()));
            assert!(!pager.accepts(&request, pager.expires));
        }
    }
}
