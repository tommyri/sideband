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
