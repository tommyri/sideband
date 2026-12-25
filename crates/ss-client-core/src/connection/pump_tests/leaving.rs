//! A leave and a join that cross on the wire. The scripted server answers
//! only when the test says so.
use super::*;

/// The scripted server never answers by itself.
const NEVER: Duration = Duration::from_hours(1);

fn join(client: &Client) -> impl Future<Output = Result<(), Error>> {
    client.join_voice(v1::JoinVoice {
        channel_id: ss_core::Id::generate().as_bytes().to_vec().into(),
        ..Default::default()
    })
}

fn typing(client: &Client) -> impl Future<Output = Result<(), Error>> {
    client.typing(v1::Typing {
        channel_id: ss_core::Id::generate().as_bytes().to_vec().into(),
    })
}

/// Run `future` until it waits, which queues its command.
async fn queue(mut future: Pin<&mut impl Future<Output = Result<(), Error>>>) {
    tokio::select! {
        biased;
        result = &mut future => panic!("nothing was answered: {result:?}"),
        () = std::future::ready(()) => {}
    }
}

async fn received(session: &mut Session) -> v1::ClientEnvelope {
    timeout(WAIT, session.commands.recv())
        .await
        .expect("the client sent nothing")
        .unwrap()
}

fn answer(session: &Session, request: &v1::ClientEnvelope) {
    session
        .events
        .send(v1::ServerEnvelope::ack(
            request.request_id,
            v1::ack::Result::Empty(v1::Empty {}),
        ))
        .unwrap();
}

/// The leave comes while the join still has someone waiting for its answer.
#[tokio::test]
async fn a_join_accepted_after_a_leave_is_taken_back() {
    let mut peer = Peer::new(NEVER, 1).await;
    let client = peer.client().await;
    let mut session = peer.session().await;
    let mut joining = std::pin::pin!(join(&client));
    queue(joining.as_mut()).await;
    let request = received(&mut session).await;
    assert!(matches!(request.msg, Some(Msg::JoinVoice(_))));

    client.defer_voice_leave();
    answer(&session, &request);
    joining.await.unwrap();
    let next = received(&mut session).await;
    assert!(matches!(next.msg, Some(Msg::LeaveVoice(_))), "{next:?}");
}

/// Two joins with a leave between them: the last one is what stays.
#[tokio::test]
async fn a_join_requested_after_a_leave_stays() {
    let mut peer = Peer::new(NEVER, 1).await;
    let client = peer.client().await;
    let mut session = peer.session().await;
    let mut first = std::pin::pin!(join(&client));
    queue(first.as_mut()).await;
    let request = received(&mut session).await;
    client.defer_voice_leave();
    let mut last = std::pin::pin!(join(&client));
    queue(last.as_mut()).await;

    answer(&session, &request);
    first.await.unwrap();
    let next = received(&mut session).await;
    assert!(matches!(next.msg, Some(Msg::LeaveVoice(_))), "{next:?}");
    answer(&session, &next);
    let next = received(&mut session).await;
    assert!(matches!(next.msg, Some(Msg::JoinVoice(_))), "{next:?}");
    answer(&session, &next);
    last.await.unwrap();

    // No further leave: the next command is this one.
    let mut other = std::pin::pin!(typing(&client));
    queue(other.as_mut()).await;
    let next = received(&mut session).await;
    assert!(matches!(next.msg, Some(Msg::Typing(_))), "{next:?}");
}

/// Joining is abandoned while its request still waits behind another one.
#[tokio::test]
async fn an_abandoned_start_never_takes_a_seat() {
    let mut peer = Peer::new(NEVER, 1).await;
    let client = peer.client().await;
    let mut session = peer.session().await;
    let room = voice_room(&client, &session).await;
    let mut other = std::pin::pin!(typing(&client));
    queue(other.as_mut()).await;
    let request = received(&mut session).await;
    {
        let config = crate::AudioConfig {
            source: crate::AudioSource::Silent,
            ..Default::default()
        };
        let mut starting = std::pin::pin!(async {
            crate::VoiceSession::start(&client, room, config)
                .await
                .map(drop)
        });
        queue(starting.as_mut()).await;
    }
    answer(&session, &request);
    other.await.unwrap();
    let next = received(&mut session).await;
    assert!(matches!(next.msg, Some(Msg::LeaveVoice(_))), "{next:?}");
    answer(&session, &next);

    let mut other = std::pin::pin!(typing(&client));
    queue(other.as_mut()).await;
    let next = received(&mut session).await;
    assert!(matches!(next.msg, Some(Msg::Typing(_))), "{next:?}");
}

/// The server may have accepted a join whose answer was lost. Nobody is in
/// that session, so the seat goes as soon as the connection is back.
#[tokio::test]
async fn a_start_that_lost_its_answer_gives_the_seat_back() {
    let mut peer = Peer::new(NEVER, 1).await;
    let client = peer.client().await;
    let mut session = peer.session().await;
    let room = voice_room(&client, &session).await;
    let config = crate::AudioConfig {
        source: crate::AudioSource::Silent,
        ..Default::default()
    };
    let (started, ()) = tokio::join!(crate::VoiceSession::start(&client, room, config), async {
        let request = received(&mut session).await;
        assert!(matches!(request.msg, Some(Msg::JoinVoice(_))));
        session.connection.close(0, b"test outage");
    });
    assert!(started.is_err());
    let mut next = peer.session().await;
    let first = received(&mut next).await;
    assert!(matches!(first.msg, Some(Msg::LeaveVoice(_))), "{first:?}");
}

#[tokio::test]
async fn a_leave_that_is_rate_limited_is_sent_again() {
    let mut peer = Peer::new(NEVER, 1).await;
    let client = peer.client().await;
    let mut session = peer.session().await;
    client.defer_voice_leave();
    for _ in 0..2 {
        let leave = received(&mut session).await;
        assert!(matches!(leave.msg, Some(Msg::LeaveVoice(_))), "{leave:?}");
        let refused = v1::ServerEnvelope {
            request_id: leave.request_id,
            msg: Some(Event::Error(v1::Error {
                request_id: leave.request_id,
                code: v1::ErrorCode::RateLimited.into(),
                retry_after_ms: Some(20),
                ..Default::default()
            })),
        };
        session.events.send(refused).unwrap();
    }
    let leave = received(&mut session).await;
    assert!(matches!(leave.msg, Some(Msg::LeaveVoice(_))), "{leave:?}");
}

/// Chat goes on while the client waits to repeat a leave.
#[tokio::test]
async fn a_rate_limited_leave_holds_up_no_other_command() {
    let mut peer = Peer::new(NEVER, 1).await;
    let client = peer.client().await;
    let mut session = peer.session().await;
    client.defer_voice_leave();
    let leave = received(&mut session).await;
    assert!(matches!(leave.msg, Some(Msg::LeaveVoice(_))), "{leave:?}");
    let mut refused = refusal(v1::ErrorCode::RateLimited, Some(1000));
    refused.request_id = leave.request_id;
    session
        .events
        .send(v1::ServerEnvelope {
            request_id: leave.request_id,
            msg: Some(Event::Error(refused)),
        })
        .unwrap();
    let mut other = std::pin::pin!(typing(&client));
    queue(other.as_mut()).await;
    let next = received(&mut session).await;
    assert!(matches!(next.msg, Some(Msg::Typing(_))), "{next:?}");
    answer(&session, &next);
    other.await.unwrap();
    let next = received(&mut session).await;
    assert!(matches!(next.msg, Some(Msg::LeaveVoice(_))), "{next:?}");
}

#[derive(Debug, Clone, Copy)]
enum Removal {
    Kicked,
    SignedOut,
    /// The close overtook its event.
    Closed,
}

/// The state in which the client stopped.
async fn stopped(client: &Client) -> ConnectionState {
    timeout(WAIT, client.commands.closed())
        .await
        .expect("the client went on");
    client.state().read().connection.clone()
}

fn remove(session: &Session, removal: Removal) {
    let event = match removal {
        Removal::Kicked => Event::Kicked(v1::Kicked::default()),
        Removal::SignedOut => Event::SessionRevoked(v1::SessionRevoked::default()),
        Removal::Closed => return session.connection.close(CLOSE_KICKED, b"kicked"),
    };
    session
        .events
        .send(v1::ServerEnvelope {
            request_id: 0,
            msg: Some(event),
        })
        .unwrap();
}

/// Being removed is not a failure, also when the leave gets no answer.
#[tokio::test]
async fn a_removal_during_a_leave_ends_the_session() {
    for removal in [Removal::Kicked, Removal::SignedOut, Removal::Closed] {
        let mut peer = Peer::new(NEVER, 1).await;
        let client = peer.client().await;
        let mut session = peer.session().await;
        client.defer_voice_leave();
        let leave = received(&mut session).await;
        assert!(matches!(leave.msg, Some(Msg::LeaveVoice(_))), "{leave:?}");
        remove(&session, removal);
        let state = stopped(&client).await;
        assert_eq!(state, ConnectionState::Disconnected, "{removal:?}");
    }
}

/// The same for a leave that waited for the connection to come back.
#[tokio::test]
async fn a_removal_during_a_leave_after_a_reconnect_ends_the_session() {
    for removal in [Removal::Kicked, Removal::SignedOut] {
        let mut peer = Peer::new(NEVER, 1).await;
        let client = peer.client().await;
        let mut events = client.subscribe();
        let first = peer.session().await;
        first.connection.close(0, b"test outage");
        next_reconnecting(&mut events).await;
        client.defer_voice_leave();
        let mut session = peer.session().await;
        let leave = received(&mut session).await;
        assert!(matches!(leave.msg, Some(Msg::LeaveVoice(_))), "{leave:?}");
        remove(&session, removal);
        let state = stopped(&client).await;
        assert_eq!(state, ConnectionState::Disconnected, "{removal:?}");
    }
}

/// What [`Client::connect`] builds, before it starts the connection loop.
async fn connection_loop(peer: &Peer) -> (Runner, Live, watch::Sender<u64>) {
    let storage: Arc<dyn Storage> = Arc::new(MemoryStorage::default());
    let auth = v1::hello::Auth::SessionToken("scripted-session".into());
    let (live, welcome) = establish(
        &peer.address,
        peer.pins.clone(),
        Handshake::Ready(auth),
        &storage,
        false,
    )
    .await
    .unwrap();
    let store = StateStore::default();
    let pages = store.welcome(&welcome).unwrap();
    let leaves = watch::Sender::new(0);
    let runner = Runner {
        pages,
        leaves: leaves.subscribe(),
        left: 0,
        address: peer.address.clone(),
        pins: peer.pins.clone(),
        storage,
        store,
        events: broadcast::channel(16).0,
        auth: Arc::default(),
        desired_voice: None,
        typing: HashMap::new(),
        pending: VecDeque::new(),
        media: MediaLink::new(),
        clock: Clock::default(),
    };
    (runner, live, leaves)
}

/// An edit arrives while the server has yet to answer the leave, and after it
/// an older copy of the message in a resync page. Drives the connection loop
/// itself, to have the page come exactly then.
#[tokio::test]
async fn a_resync_page_never_reverts_an_edit_that_came_during_a_leave() {
    let mut peer = Peer::new(NEVER, 1).await;
    let channel = peer.channels[0];
    let (mut runner, mut live, leaves) = connection_loop(&peer).await;
    let mut session = peer.session().await;
    let store = runner.store.clone();
    let (_commands, mut command_rx) = mpsc::channel(1);
    let (page, pages) = mpsc::channel(1);
    let changes = LiveChanges::default();
    let resync = Resync {
        generation: store.read().generation,
        pages,
        task: tokio::spawn(async {}),
        live: changes.clone(),
    };

    let old = v1::Message {
        id: ss_core::Id::generate().as_bytes().to_vec().into(),
        channel_id: channel.as_bytes().to_vec().into(),
        content: "old".into(),
        ..Default::default()
    };
    let new = v1::Message {
        content: "new".into(),
        edited_at: Some(1),
        ..old.clone()
    };
    let shown = || {
        let state = store.read();
        let message = state.messages.get(&channel).and_then(|cache| {
            let shown = cache.segment(None).messages;
            shown.last().map(|message| message.content.clone())
        });
        message.unwrap_or_default()
    };
    let until = async |content: &str| {
        timeout(WAIT, async {
            while shown() != content {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        })
        .await
        .unwrap_or_else(|_| panic!("{content:?} did not arrive"));
    };
    let outgoing = session.events.clone();
    let announce = |event| {
        let envelope = v1::ServerEnvelope {
            request_id: 0,
            msg: Some(event),
        };
        outgoing.send(envelope).unwrap();
    };
    let script = async {
        announce(Event::MessageCreated(v1::MessageCreated {
            message: Some(old.clone()),
            ..Default::default()
        }));
        until("old").await;
        // The page is asked for here, so it predates the edit.
        changes.begin();
        leaves.send_modify(|leaves| *leaves += 1);
        let leave = received(&mut session).await;
        assert!(matches!(leave.msg, Some(Msg::LeaveVoice(_))), "{leave:?}");
        announce(Event::MessageUpdated(v1::MessageUpdated {
            message: Some(new),
            nonce: None,
        }));
        until("new").await;
        answer(&session, &leave);
        let (merged, done) = oneshot::channel();
        let span = crate::state::Span {
            from: None,
            before: None,
        };
        let messages = vec![old.clone()];
        let sent = page.send(ResyncPage {
            channel,
            span,
            messages,
            merged,
        });
        assert!(sent.await.is_ok());
        assert!(done.await.unwrap());
        assert_eq!(shown(), "new");
    };
    tokio::select! {
        ended = runner.connected(&mut live, &mut command_rx, Some(resync)) => {
            panic!("the connection ended: {ended:?}")
        }
        () = script => {}
    }
}
