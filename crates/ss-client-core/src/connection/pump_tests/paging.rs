//! Script sign-in pages independently of commands on the real QUIC router.
use super::*;
use crate::state::views::View;
use ss_core::Id;
use ss_proto::validate::id_to_bytes as wire;

const ROSTER: Bytes = Bytes::from_static(b"members");
const VIDEO: Bytes = Bytes::from_static(b"video");
const ROLE: Bytes = Bytes::from_static(&[8; 16]);

pub(super) fn select(w: &mut v1::Welcome) {
    w.paging = Some(v1::WelcomePaging {
        generation: wire(Id::generate()),
        member_cursor: ROSTER,
        track_cursor: Some(VIDEO),
    });
    let snapshot = w.snapshot.as_mut().unwrap();
    let user = w.user.as_ref().unwrap();
    snapshot.members.push(v1::Member {
        user: Some(user.clone()),
        ..Default::default()
    });
    snapshot.roles.push(v1::Role {
        id: ROLE,
        ..Default::default()
    });
    for channel in &mut snapshot.channels[1..] {
        channel.kind = v1::ChannelKind::Voice.into();
    }
    let channel = snapshot.channels[1].id.clone();
    snapshot.voice_states.push(v1::VoiceState {
        conn_id: w.conn_id.clone(),
        user_id: user.id.clone(),
        channel_id: Some(channel.clone()),
        ..Default::default()
    });
    snapshot.tracks.push(v1::Track {
        track_id: 1,
        kind: v1::TrackKind::Audio.into(),
        conn_id: w.conn_id.clone(),
        user_id: user.id.clone(),
        channel_id: channel,
        ..Default::default()
    });
}

struct Request {
    id: u32,
    page: v1::ListWelcomePage,
}

impl Session {
    async fn request_page(&mut self, cursor: Bytes) -> Request {
        let frame = timeout(WAIT, self.commands.recv()).await.unwrap().unwrap();
        let Some(Msg::ListWelcomePage(page)) = frame.msg else {
            panic!("expected page request")
        };
        assert_eq!(page.cursor, cursor);
        Request {
            id: frame.request_id,
            page,
        }
    }

    fn answer(&self, request: &Request, mut page: v1::WelcomePage) {
        page.generation.clone_from(&request.page.generation);
        self.events
            .send(v1::ServerEnvelope::ack(
                request.id,
                v1::ack::Result::WelcomePage(page),
            ))
            .unwrap();
    }

    fn push(&self, msg: Event) {
        self.events
            .send(v1::ServerEnvelope {
                request_id: 0,
                msg: Some(msg),
            })
            .unwrap();
    }
}

fn member(user: Id) -> v1::Member {
    v1::Member {
        user: Some(v1::User {
            id: wire(user),
            ..Default::default()
        }),
        roles: vec![ROLE],
        presence: None,
    }
}

#[tokio::test]
async fn an_older_server_ignores_the_offer_and_gets_no_page_commands() {
    let mut peer = Peer::new(Duration::ZERO, 1).await;
    let client = peer.client().await;
    let mut session = peer.session().await;
    assert!(session.hello.paged_welcome);
    assert_eq!(client.state().read().channels.len(), 1);
    assert!(matches!(
        client
            .command(Msg::ListWelcomePage(v1::ListWelcomePage::default()))
            .await,
        Err(Error::Protocol(_))
    ));
    client
        .command(Msg::ListSessions(v1::ListSessions {}))
        .await
        .unwrap();
    assert!(matches!(
        session.commands.recv().await.unwrap().msg,
        Some(Msg::ListSessions(_))
    ));
}

#[tokio::test]
async fn transient_refusal_retries_the_cursor_but_conflict_restarts_the_session() {
    let mut peer = Peer::start(Duration::ZERO, 3, true).await;
    let client = peer.client().await;
    let mut first = peer.session().await;
    let pending = first.request_page(VIDEO).await;
    first
        .events
        .send(v1::ServerEnvelope::rate_limited(
            pending.id,
            "retry",
            Duration::from_millis(120),
        ))
        .unwrap();
    let retry = first.request_page(VIDEO).await;
    assert_eq!(retry.page, pending.page);
    assert_ne!(retry.id, pending.id);
    first
        .events
        .send(v1::ServerEnvelope::error(
            retry.id,
            v1::ErrorCode::Conflict,
            "expired",
        ))
        .unwrap();
    let mut resumed = peer.session().await;
    assert!(matches!(
        resumed.hello.auth,
        Some(v1::hello::Auth::ResumeToken(_))
    ));
    let fresh = resumed.request_page(VIDEO).await;
    assert_ne!(fresh.page.generation, pending.page.generation);
    resumed.answer(&fresh, v1::WelcomePage::default());
    let roster = resumed.request_page(ROSTER).await;
    assert_eq!(roster.page.generation, fresh.page.generation);
    assert_eq!(client.state().read().generation, 2);
}

#[tokio::test]
async fn a_revoked_page_clears_access_without_waiting_for_a_kick_or_reconnecting() {
    let mut peer = Peer::start(Duration::ZERO, 3, true).await;
    let client = peer.client().await;
    let mut session = peer.session().await;
    let pending = session.request_page(VIDEO).await;
    let mut events = client.subscribe();
    session
        .events
        .send(v1::ServerEnvelope::error(
            pending.id,
            v1::ErrorCode::Unauthenticated,
            "session ended",
        ))
        .unwrap();
    let event = timeout(WAIT, events.recv()).await.unwrap().unwrap();
    assert!(matches!(event, ClientEvent::Removed { banned: false, .. }));
    until_state(&client, &mut events, |s| {
        *s == ConnectionState::Disconnected
    })
    .await;
    let store = client.state();
    assert!(store.read().own_user.is_none());
    assert_eq!(store.read().members.len(), 0);
    assert_eq!(store.read().tracks.len(), 0);
}

#[tokio::test]
async fn idle_ping_and_logout_proceed_while_a_page_is_pending() {
    let mut peer = Peer::start(Duration::ZERO, 3, true).await;
    let client = peer.client().await;
    let mut session = peer.session().await;
    let _held = session.request_page(VIDEO).await;
    let frame = timeout(Duration::from_secs(20), session.commands.recv())
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(frame.msg, Some(Msg::Ping(_))));
    client.logout().await.unwrap();
    assert!(matches!(
        session.commands.recv().await.unwrap().msg,
        Some(Msg::Logout(_))
    ));
    timeout(WAIT, session.connection.quic().closed())
        .await
        .unwrap();
    assert_eq!(
        client.state().read().connection,
        ConnectionState::Disconnected
    );
    assert!(session.commands.recv().await.is_none());
}

fn live_changes(s: &Session, client: &Client, channels: &[Id], other: Id, gone: Id) {
    let state = client.store.read();
    let user = state.own_user.as_ref().unwrap().id.clone();
    let conn_id = wire(state.own_conn.unwrap());
    s.push(Event::MessageCreated(v1::MessageCreated {
        nonce: None,
        message: Some(v1::Message {
            id: wire(Id::generate()),
            channel_id: wire(channels[0]),
            author: member(other).user,
            mentions: vec![user.clone()],
            ..Default::default()
        }),
        followed: false,
    }));
    s.push(Event::MemberRolesUpdated(v1::MemberRolesUpdated {
        user_id: wire(other),
        role_ids: vec![],
    }));
    s.push(Event::PresenceUpdated(v1::PresenceUpdated {
        user_id: wire(other),
        activity: "in the call".into(),
        game_since_ms: None,
        status: v1::PresenceStatus::Online.into(),
    }));
    s.push(Event::MemberLeft(v1::MemberLeft {
        member: Some(member(gone)),
    }));
    s.push(Event::TrackRemoved(v1::TrackRemoved { track_id: 2 }));
    s.push(Event::VoiceStateUpdated(v1::VoiceStateUpdated {
        conn_id,
        user_id: user,
        channel_id: Some(wire(channels[2])),
        server_mute: true,
        ..Default::default()
    }));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn resumed_audio_chat_and_a_move_win_while_the_last_page_waits() {
    let mut peer = Peer::start(Duration::ZERO, 3, true).await;
    let client = peer.client().await;
    let mut first = peer.session().await;
    let abandoned = first.request_page(VIDEO).await;
    client
        .join_voice(v1::JoinVoice {
            channel_id: wire(peer.channels[1]),
            ..Default::default()
        })
        .await
        .unwrap();
    first.connection.close(1, b"restart during paging");
    let mut resumed = peer.session().await;
    let request = resumed.request_page(VIDEO).await;
    assert_ne!(request.page.generation, abandoned.page.generation);
    let store = client.state();
    let conn = store.read().own_conn.unwrap();
    let audio = store.read().tracks[&1].clone();
    assert_eq!(audio.conn_id, wire(conn));
    assert_eq!(store.read().voice_states.len(), 1);
    let mut updates = store.subscribe_views();
    resumed.push(Event::TrackRemoved(v1::TrackRemoved { track_id: 3 }));
    let screen = |track_id| v1::Track {
        track_id,
        kind: v1::TrackKind::Screen.into(),
        ..audio.clone()
    };
    resumed.answer(
        &request,
        v1::WelcomePage {
            tracks: vec![screen(2), screen(3)],
            ..Default::default()
        },
    );
    let held = resumed.request_page(ROSTER).await;
    assert!(store.read().tracks.contains_key(&2));
    assert!(!store.read().tracks.contains_key(&3));
    assert_eq!(updates.recv().await.unwrap().views, [View::Call]);
    let (other, gone) = (Id::generate(), Id::generate());
    let frames = 40;
    let (timing, ()) = exchange(&client, &resumed, frames, async {
        live_changes(&resumed, &client, &peer.channels, other, gone);
        client
            .command(Msg::ListSessions(v1::ListSessions {}))
            .await
            .unwrap();
    })
    .await;
    assert_no_gap(&timing, frames);
    timeout(WAIT, async {
        while !store.read().voice_states[&conn].server_mute {
            updates.recv().await.unwrap();
        }
    })
    .await
    .unwrap();
    assert_eq!(store.read().members.len(), 1);
    let mut last = store.subscribe_views();
    resumed.answer(
        &held,
        v1::WelcomePage {
            members: vec![member(other), member(gone)],
            ..Default::default()
        },
    );
    let change = timeout(WAIT, last.recv()).await.unwrap().unwrap();
    assert_eq!(change.views, [View::Members]);
    let state = store.read();
    assert_eq!(state.members.len(), 2);
    assert!(!state.members.contains_key(&gone));
    assert_eq!(state.members[&other].roles, Vec::<Bytes>::new());
    assert_eq!(
        state.members[&other].presence.as_ref().unwrap().activity,
        "in the call"
    );
    assert_eq!(state.tracks.len(), 1);
    assert_eq!(
        state.voice_states[&conn].channel_id,
        Some(wire(peer.channels[2]))
    );
    assert_eq!(state.messages[&peer.channels[0]].ordered().len(), 1);
    assert_eq!(state.read_states[&peer.channels[0]].mention_count, 1);
}
