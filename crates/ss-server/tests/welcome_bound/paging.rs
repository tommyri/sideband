//! Exercise the negotiated path on the same authenticated listener as T-139.
use super::{
    Bytes, Cmd, Connection, Event, Guild, Live, MAX_FRAME_LEN, Strings, Topics, WAIT, common, db,
    id_to_bytes, limits, screen, snapshot, timeout, v1,
};
use prost::Message as _;

struct Viewer {
    conn: Connection,
    stream: common::Stream,
    paging: v1::WelcomePaging,
    resume_token: String,
    initial: v1::Snapshot,
    events: Vec<Event>,
    request: u32,
    largest: usize,
}

impl Viewer {
    async fn open(live: &Live) -> Self {
        Self::sign_in(live, common::member("viewer", "", "viewer")).await
    }

    async fn sign_in(live: &Live, mut hello: v1::Hello) -> Self {
        hello.paged_welcome = true;
        let (conn, stream, reply) = live.sign_in(hello).await;
        let bytes = reply.encoded_len();
        let Some(Event::Welcome(w)) = reply.msg else {
            panic!("expected paged Welcome")
        };
        assert!(bytes <= MAX_FRAME_LEN);
        assert_eq!(w.user.unwrap().id, id_to_bytes(live.viewer));
        assert_eq!(w.conn_id.len(), 16);
        assert!(w.profile_grant_generation.is_some());
        assert_ne!(w.resume_token, "");
        let initial = w.snapshot.unwrap();
        assert_eq!(initial.members.len(), 1);
        assert_eq!(
            initial.members[0].user.as_ref().unwrap().id,
            id_to_bytes(live.viewer)
        );
        assert!(
            initial
                .channels
                .iter()
                .all(|c| c.effective_permissions.is_some())
        );
        assert!(
            initial
                .tracks
                .iter()
                .all(|t| t.kind == i32::from(v1::TrackKind::Audio))
        );
        assert!(initial.emoji_revision.is_some());
        let paging = w.paging.unwrap();
        assert_eq!(paging.generation.len(), 16);
        assert_eq!(paging.member_cursor.len(), 16);
        eprintln!("paged Welcome: {bytes} B");
        Self {
            conn,
            stream,
            paging,
            resume_token: w.resume_token,
            initial,
            events: Vec::new(),
            request: 1,
            largest: 0,
        }
    }

    async fn request(&mut self, generation: Bytes, cursor: Bytes) -> Event {
        self.request += 1;
        self.stream
            .send(&v1::ClientEnvelope {
                request_id: self.request,
                msg: Some(Cmd::ListWelcomePage(v1::ListWelcomePage {
                    generation,
                    cursor,
                })),
            })
            .await
            .unwrap();
        timeout(WAIT, async {
            loop {
                let frame = self.stream.recv().await.unwrap();
                assert!(frame.encoded_len() <= MAX_FRAME_LEN);
                if frame.request_id == self.request {
                    let size = frame.encode_to_vec().len();
                    assert!(size <= 128 * 1024);
                    self.largest = self.largest.max(size);
                    return frame.msg.unwrap();
                }
                assert_eq!(frame.request_id, 0);
                self.events.push(frame.msg.unwrap());
            }
        })
        .await
        .unwrap()
    }

    async fn page(&mut self, cursor: Bytes) -> v1::WelcomePage {
        let event = self.request(self.paging.generation.clone(), cursor).await;
        let Event::Ack(v1::Ack {
            result: Some(v1::ack::Result::WelcomePage(page)),
            ..
        }) = event
        else {
            panic!("expected a page")
        };
        assert_eq!(page.generation, self.paging.generation);
        page
    }

    async fn stale(&mut self, generation: Bytes, cursor: Bytes) {
        let Event::Error(error) = self.request(generation, cursor).await else {
            panic!("accepted a stale cursor")
        };
        assert_eq!(error.code, i32::from(v1::ErrorCode::Conflict));
    }

    async fn complete(&mut self) -> v1::Snapshot {
        let mut merged = self.initial.clone();
        let mut tracks = self.paging.track_cursor.clone();
        while let Some(key) = tracks {
            let page = self.page(key).await;
            assert_eq!(page.members, []);
            merged.tracks.extend(page.tracks);
            tracks = page.next;
        }
        let mut roster = Some(self.paging.member_cursor.clone());
        while let Some(key) = roster {
            let page = self.page(key).await;
            assert_eq!(page.tracks, []);
            merged.members.extend(page.members);
            roster = page.next;
        }
        eprintln!(
            "{} pages, largest {} B, {} members, {} tracks",
            self.request - 1,
            self.largest,
            merged.members.len(),
            merged.tracks.len()
        );
        merged
    }
}

fn small(members: usize) -> Guild {
    Guild {
        strings: Strings::Typical,
        members,
        roles: 2,
        held: 1,
        channels: 5,
        topics: Topics::Absent,
    }
}

async fn expected(live: &Live) -> v1::Snapshot {
    snapshot::build_with(&live.seeded.perms, live.viewer, |id| {
        live.server.registry().presence(id)
    })
    .await
    .unwrap()
}

fn ordered(snapshot: &mut v1::Snapshot) {
    snapshot.members.sort_by(|a, b| {
        a.user
            .as_ref()
            .unwrap()
            .id
            .cmp(&b.user.as_ref().unwrap().id)
    });
    snapshot
        .read_states
        .sort_by(|a, b| a.channel_id.cmp(&b.channel_id));
}

#[tokio::test]
async fn negotiated_limit_cases_keep_every_authorized_row_and_full_screen() {
    for held in [5, 14, 18] {
        let live = Live::at_caps(held).await;
        let mut sender = live.join().await;
        if held == 18 {
            compare_without_video(&live, 1, 0).await;
            live.add_dms().await;
            compare_without_video(&live, 1, limits::WELCOME_DMS).await;
        }
        let start = screen(true);
        let v1::ack::Result::TrackId(track_id) =
            sender.command(Cmd::StartStream(start.clone())).await
        else {
            panic!("expected screen")
        };
        if held == 14 {
            let before_dms = Viewer::open(&live).await.complete().await;
            assert_eq!(before_dms.members.len(), 1_000);
            assert_eq!(before_dms.direct_messages, []);
            assert!(before_dms.tracks.iter().any(|t| t.track_id == track_id));
        }
        if held != 18 {
            live.add_dms().await;
        }
        let mut viewer = Viewer::open(&live).await;
        assert_eq!(viewer.initial.roles.len(), limits::MAX_ROLES);
        assert_eq!(viewer.initial.channels.len(), limits::MAX_CHANNELS);
        assert_eq!(viewer.initial.direct_messages.len(), limits::WELCOME_DMS);
        assert_eq!(viewer.initial.voice_states.len(), 1);
        assert_eq!(viewer.initial.tracks.len(), 1);
        let mut full = expected(&live).await;
        let mut merged = viewer.complete().await;
        let seat = &viewer.initial.tracks[0];
        assert_eq!(seat.user_id, id_to_bytes(live.publisher));
        assert_eq!(seat.channel_id, id_to_bytes(live.room));
        full.voice_states.clone_from(&viewer.initial.voice_states);
        full.tracks = vec![
            seat.clone(),
            v1::Track {
                track_id,
                kind: start.kind,
                codec: start.codec,
                media_id: track_id,
                app_audio: start.app_audio,
                renditions: start.renditions,
                ..seat.clone()
            },
        ];
        ordered(&mut full);
        ordered(&mut merged);
        assert_eq!(merged, full);
        if held == 18 {
            sender.access(false).await;
            compare_without_video(&live, 0, limits::WELCOME_DMS).await;
        }
    }
}

/// This is the case that the legacy listener has to refuse even after
/// deferring every DM. Exercise the actual client, including its view feed.
#[tokio::test]
async fn client_recovers_the_complete_snapshot_after_a_legacy_refusal() {
    use ss_client_core::{Client, ServerAddr, state::views::View};
    use ss_proto::validate::id_from_bytes;
    let live = Live::at_caps(18).await;
    let mut sender = live.join().await;
    sender.command(Cmd::StartStream(screen(true))).await;
    live.add_dms().await;
    let (_conn, _, legacy) = live.hello("viewer").await;
    assert!(
        matches!(legacy.msg, Some(Event::Error(e)) if e.code == i32::from(v1::ErrorCode::Invalid))
    );
    let address = ServerAddr::new("127.0.0.1", live.endpoint.local_addr().unwrap().port()).unwrap();
    let client = Client::connect(
        address.clone(),
        common::credentials(&address, "viewer", ""),
        live.pins.clone(),
    )
    .await
    .unwrap();
    let store = client.state();
    let mut updates = store.subscribe_views();
    let mut expected = expected(&live).await;
    let fresh = Viewer::open(&live).await.complete().await;
    expected.voice_states = fresh.voice_states;
    expected.tracks = fresh.tracks;
    assert_eq!(expected.members.len(), 1_000);
    assert_eq!(expected.tracks.len(), 2);
    timeout(WAIT, async {
        loop {
            {
                let state = store.read();
                if state.members.len() == expected.members.len()
                    && state.tracks.len() == expected.tracks.len()
                {
                    break;
                }
            }
            let _ = updates.recv().await.unwrap();
        }
    })
    .await
    .unwrap();
    let state = store.read();
    assert_eq!(state.voice_states.len(), expected.voice_states.len());
    assert_eq!(state.channels.len(), expected.channels.len());
    assert_eq!(state.roles.len(), expected.roles.len());
    assert_eq!(state.read_states.len(), expected.read_states.len());
    assert_eq!(state.direct_messages.len(), expected.direct_messages.len());
    assert_eq!(state.views.cursor().account, Some(live.viewer));
    assert!(state.views.revision(View::Call) > 1);
    assert!(state.views.revision(View::Members) > state.views.revision(View::Call));
    assert_eq!(state.views.revision(View::Unread), 1);
    let key = |raw: &[u8]| id_from_bytes(raw).unwrap();
    for member in &expected.members {
        assert_eq!(
            &state.members[&key(&member.user.as_ref().unwrap().id)],
            member
        );
    }
    for track in &expected.tracks {
        assert_eq!(&state.tracks[&track.track_id], track);
    }
    for seat in &expected.voice_states {
        assert_eq!(&state.voice_states[&key(&seat.conn_id)], seat);
    }
    for channel in &expected.channels {
        assert_eq!(&state.channels[&key(&channel.id)], channel);
    }
    for role in &expected.roles {
        assert_eq!(&state.roles[&key(&role.id)], role);
    }
    for dm in &expected.direct_messages {
        assert_eq!(&state.direct_messages[&key(&dm.id)], dm);
    }
    for read in &expected.read_states {
        assert_eq!(&state.read_states[&key(&read.channel_id)], read);
    }
}

async fn compare_without_video(live: &Live, seats: usize, dms: usize) {
    let mut viewer = Viewer::open(live).await;
    assert!(viewer.paging.track_cursor.is_none());
    assert_eq!(viewer.initial.voice_states.len(), seats);
    assert_eq!(viewer.initial.tracks.len(), seats);
    assert_eq!(viewer.initial.direct_messages.len(), dms);
    let mut full = expected(live).await;
    let mut merged = viewer.complete().await;
    // The database snapshot excludes live voice state.
    full.voice_states.clone_from(&viewer.initial.voice_states);
    full.tracks.clone_from(&viewer.initial.tracks);
    ordered(&mut full);
    ordered(&mut merged);
    assert_eq!(merged, full);
}

#[tokio::test]
async fn typical_eight_thousand_members_and_dense_role_grants_are_bounded() {
    for guild in [
        Guild {
            members: 7998,
            roles: limits::MAX_ROLES - 3,
            held: 2,
            channels: 200,
            ..small(0)
        },
        Guild {
            members: 260,
            roles: limits::MAX_ROLES - 3,
            held: limits::MAX_ROLES - 3,
            ..small(0)
        },
    ] {
        let live = Live::open(guild).await;
        let mut viewer = Viewer::open(&live).await;
        let mut full = expected(&live).await;
        let mut merged = viewer.complete().await;
        ordered(&mut merged);
        ordered(&mut full);
        assert_eq!(merged, full);
    }
}

#[tokio::test]
async fn cursors_are_single_use_and_do_not_resume_on_a_new_connection() {
    let live = Live::open(small(150)).await;
    let mut first = Viewer::open(&live).await;
    let start = first.paging.clone();
    first
        .stale(start.generation.clone(), Bytes::from_static(b"unknown"))
        .await;
    let first_page = first.page(start.member_cursor.clone()).await;
    first
        .stale(start.generation.clone(), start.member_cursor)
        .await;
    let abandoned = first_page.next.unwrap();
    let mut second = Viewer::open(&live).await;
    assert_ne!(start.generation, second.paging.generation);
    second
        .stale(start.generation.clone(), abandoned.clone())
        .await;
    second
        .stale(second.paging.generation.clone(), abandoned.clone())
        .await;
    first.conn.close(0, b"abandon walk");
    let mut restarted = Viewer::sign_in(
        &live,
        v1::Hello {
            protocol_version: ss_proto::PROTOCOL_VERSION,
            auth: Some(v1::hello::Auth::ResumeToken(first.resume_token)),
            ..Default::default()
        },
    )
    .await;
    assert_ne!(start.generation, restarted.paging.generation);
    restarted.stale(start.generation, abandoned).await;
    assert_eq!(restarted.complete().await.members.len(), 152);
}

#[tokio::test]
async fn pages_observe_changed_grants_and_room_access_without_replaying_mentions() {
    let live = Live::open(small(6)).await;
    let mut sender = live.join().await;
    sender.command(Cmd::StartStream(screen(false))).await;
    let mut viewer = Viewer::open(&live).await;
    let channel = viewer.initial.read_states[0].channel_id.clone();
    assert_eq!(viewer.initial.read_states[0].mention_count, 0);
    let target = live.seeded.viewer;
    sender
        .command(Cmd::SendMessage(v1::SendMessage {
            channel_id: channel.clone(),
            content: format!("hi <@{}>", live.viewer),
            ..Default::default()
        }))
        .await;
    sender
        .command(Cmd::SetUserRoles(v1::SetUserRoles {
            expected: None,
            user_id: id_to_bytes(target),
            role_ids: vec![],
        }))
        .await;
    sender.access(false).await;
    let media = viewer
        .page(viewer.paging.track_cursor.clone().unwrap())
        .await;
    assert!(media.tracks.is_empty() && media.next.is_none());
    let roster = viewer.page(viewer.paging.member_cursor.clone()).await;
    let changed = roster
        .members
        .iter()
        .find(|m| m.user.as_ref().unwrap().id == id_to_bytes(target))
        .unwrap();
    assert_eq!(changed.roles, [id_to_bytes(db::EVERYONE_ROLE_ID)]);
    assert_eq!(
        viewer
            .events
            .iter()
            .filter(|e| matches!(e, Event::MessageCreated(_)))
            .count(),
        1
    );
    let current = expected(&live).await;
    assert_eq!(
        current
            .read_states
            .iter()
            .find(|r| r.channel_id == channel)
            .unwrap()
            .mention_count,
        1
    );
    let mut hidden = Viewer::open(&live).await;
    assert!(hidden.paging.track_cursor.is_none());
    let snapshot = hidden.complete().await;
    assert!(snapshot.tracks.is_empty() && snapshot.voice_states.is_empty());
    assert!(
        !snapshot
            .channels
            .iter()
            .any(|c| c.id == id_to_bytes(live.room))
    );
    sender.access(true).await;
    let restored = Viewer::open(&live).await.complete().await;
    assert_eq!(restored.voice_states.len(), 1);
    assert_eq!(restored.tracks.len(), 2);
}

#[tokio::test]
async fn a_kick_ends_the_walk_before_another_page_can_be_read() {
    let live = Live::open(small(150)).await;
    let mut sender = live.join().await;
    let mut viewer = Viewer::open(&live).await;
    let next = viewer
        .page(viewer.paging.member_cursor.clone())
        .await
        .next
        .unwrap();
    sender
        .command(Cmd::KickUser(v1::KickUser {
            user_id: id_to_bytes(live.viewer),
            reason: "test".into(),
        }))
        .await;
    let _ = viewer
        .stream
        .send(&v1::ClientEnvelope {
            request_id: 3,
            msg: Some(Cmd::ListWelcomePage(v1::ListWelcomePage {
                generation: viewer.paging.generation,
                cursor: next,
            })),
        })
        .await;
    timeout(WAIT, async {
        while let Ok(frame) = viewer.stream.recv().await {
            assert!(!matches!(frame.msg, Some(Event::Ack(_))));
        }
        viewer.conn.quic().closed().await;
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn two_full_screens_page_separately_while_both_audio_seats_arrive_first() {
    let live = Live::open(small(6)).await;
    let mut first = live.join().await;
    let mut second = live.join_as("viewer").await;
    let mut ids = Vec::new();
    for sender in [&mut first, &mut second] {
        let v1::ack::Result::TrackId(id) = sender.command(Cmd::StartStream(screen(true))).await
        else {
            panic!("expected screen")
        };
        ids.push(id);
    }
    let mut viewer = Viewer::open(&live).await;
    assert_eq!(viewer.initial.voice_states.len(), 2);
    assert!(
        viewer
            .initial
            .voice_states
            .iter()
            .any(|s| s.user_id == id_to_bytes(live.viewer))
    );
    assert_eq!(viewer.initial.tracks.len(), 2);
    let first_page = viewer
        .page(viewer.paging.track_cursor.clone().unwrap())
        .await;
    assert_eq!(first_page.tracks.len(), 1);
    assert_eq!(first_page.tracks[0].track_id, ids[0]);
    let _ = viewer.page(viewer.paging.member_cursor.clone()).await;
    let last = viewer.page(first_page.next.unwrap()).await;
    assert_eq!(last.tracks.len(), 1);
    assert_eq!(last.tracks[0].track_id, ids[1]);
    assert!(last.next.is_none());
}

#[tokio::test]
async fn revoked_sessions_cannot_read_either_walk_even_without_a_kick_notice() {
    let live = Live::open(small(6)).await;
    let mut sender = live.join().await;
    sender.command(Cmd::StartStream(screen(false))).await;
    let mut viewer = Viewer::open(&live).await;
    let start = viewer.paging.clone();
    db::sessions::delete_for_user(&mut *live.seeded.pool.write().await, live.viewer)
        .await
        .unwrap();
    let Event::Error(error) = viewer
        .request(start.generation.clone(), start.member_cursor)
        .await
    else {
        panic!("revoked session received a member page")
    };
    assert_eq!(error.code, i32::from(v1::ErrorCode::Unauthenticated));
    viewer
        .stale(start.generation, start.track_cursor.unwrap())
        .await;
}

#[tokio::test]
async fn a_legacy_connection_never_accepts_a_paging_request() {
    let live = Live::open(small(6)).await;
    let owner = Viewer::open(&live).await;
    let (_conn, mut stream, reply) = live.hello("viewer").await;
    let Some(Event::Welcome(w)) = reply.msg else {
        panic!("legacy sign-in failed")
    };
    assert!(w.paging.is_none());
    assert_eq!(w.snapshot.unwrap().members.len(), 8);
    stream
        .send(&v1::ClientEnvelope {
            request_id: 2,
            msg: Some(Cmd::ListWelcomePage(v1::ListWelcomePage {
                generation: owner.paging.generation,
                cursor: owner.paging.member_cursor,
            })),
        })
        .await
        .unwrap();
    let frame = timeout(WAIT, stream.recv()).await.unwrap().unwrap();
    let Some(Event::Error(error)) = frame.msg else {
        panic!("unexpected legacy page")
    };
    assert_eq!(error.code, i32::from(v1::ErrorCode::Invalid));
}
