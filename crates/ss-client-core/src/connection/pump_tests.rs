//! Real QUIC against a scripted server: audio keeps flowing while the control
//! stream is slow, and a reconnect resumes audio before the message resync.
use super::*;
use ss_net::{
    pins::{MemoryPinStore, PinStore},
    server::Endpoint,
    tls,
};
use std::{path::PathBuf, time::Instant as StdInstant};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

const FRAME: Duration = Duration::from_millis(20);
const WAIT: Duration = Duration::from_secs(8);

mod leaving;
mod paging;

/// One accepted, welcomed connection as the scripted server sees it.
struct Session {
    hello: v1::Hello,
    connection: ss_net::Connection,
    events: UnboundedSender<v1::ServerEnvelope>,
    /// Paged scripts also expose idle Ping and let the test answer pages.
    commands: UnboundedReceiver<v1::ClientEnvelope>,
}

/// QUIC server that answers Hello with a fixed snapshot and acknowledges
/// every command after `ack_delay`. Datagrams are left to the test.
struct Peer {
    endpoint: Endpoint,
    address: ServerAddr,
    pins: Arc<MemoryPinStore>,
    channels: Vec<ss_core::Id>,
    sessions: UnboundedReceiver<Session>,
    /// Errors to answer the next `Hello`s with, in order; then Welcome.
    refusals: Arc<parking_lot::Mutex<VecDeque<v1::Error>>>,
    /// When each `Hello` arrived, refused or not.
    hellos: UnboundedReceiver<StdInstant>,
    task: JoinHandle<()>,
    dir: PathBuf,
}

impl Peer {
    async fn new(ack_delay: Duration, text_channels: usize) -> Self {
        Self::start(ack_delay, text_channels, false).await
    }

    async fn start(ack_delay: Duration, text_channels: usize, paged: bool) -> Self {
        let dir = std::env::temp_dir().join(format!("ss-client-core-{}", ss_core::Id::generate()));
        let identity = tls::generate_self_signed(&dir).await.unwrap();
        let fingerprint = tls::fingerprint(identity.certificates[0].as_ref());
        let endpoint = Endpoint::bind("127.0.0.1:0".parse().unwrap(), identity).unwrap();
        let address = ServerAddr::new("127.0.0.1", endpoint.local_addr().unwrap().port()).unwrap();
        let pins = Arc::new(MemoryPinStore::default());
        pins.set(&address.id().unwrap(), fingerprint).unwrap();
        let channels: Vec<_> = (0..text_channels)
            .map(|_| ss_core::Id::generate())
            .collect();
        let snapshot = v1::Snapshot {
            channels: channels
                .iter()
                .enumerate()
                .map(|(position, id)| v1::Channel {
                    id: id.as_bytes().to_vec().into(),
                    kind: v1::ChannelKind::Text.into(),
                    name: format!("text-{position}"),
                    position: i32::try_from(position).unwrap(),
                    effective_permissions: Some(ss_core::Permissions::EVERYONE.bits()),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
        let (found, sessions) = unbounded_channel();
        let (hello_times, hellos) = unbounded_channel();
        let refusals = Arc::new(parking_lot::Mutex::new(VecDeque::new()));
        let task = tokio::spawn(serve(
            endpoint.clone(),
            Script {
                paged,
                ack_delay,
                snapshot,
                found,
                refusals: refusals.clone(),
                hellos: hello_times,
            },
        ));
        Self {
            endpoint,
            address,
            pins,
            channels,
            sessions,
            refusals,
            hellos,
            task,
            dir,
        }
    }

    async fn client(&self) -> Client {
        Client::connect(
            self.address.clone(),
            Credentials::Session("scripted-session".into()),
            self.pins.clone(),
        )
        .await
        .unwrap()
    }

    async fn session(&mut self) -> Session {
        timeout(WAIT, self.sessions.recv())
            .await
            .expect("client did not connect")
            .unwrap()
    }
}

impl Drop for Peer {
    fn drop(&mut self) {
        self.endpoint.close(0, b"test done");
        self.task.abort();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

struct Script {
    paged: bool,
    ack_delay: Duration,
    snapshot: v1::Snapshot,
    found: UnboundedSender<Session>,
    refusals: Arc<parking_lot::Mutex<VecDeque<v1::Error>>>,
    hellos: UnboundedSender<StdInstant>,
}

async fn serve(endpoint: Endpoint, script: Script) {
    let Script {
        paged,
        ack_delay,
        snapshot,
        found,
        refusals,
        hellos,
    } = script;
    let user = ss_core::Id::generate();
    while let Some(incoming) = endpoint.accept().await {
        let Ok(mut connection) = incoming.accept().await else {
            continue;
        };
        let Ok(stream) = connection.accept_control().await else {
            continue;
        };
        let (mut sender, mut receiver) = stream.split();
        let Ok(first) = receiver.recv().await else {
            continue;
        };
        let Some(Msg::Hello(hello)) = first.msg else {
            continue;
        };
        let _ = hellos.send(StdInstant::now());
        let refusal = refusals.lock().pop_front();
        if let Some(mut error) = refusal {
            // As the real server does: the Error, then close.
            error.request_id = first.request_id;
            let _ = sender
                .send(&v1::ServerEnvelope {
                    request_id: first.request_id,
                    msg: Some(Event::Error(error)),
                })
                .await;
            let _ = timeout(Duration::from_secs(1), connection.quic().closed()).await;
            connection.close(0, b"hello refused");
            continue;
        }
        let (events, mut outbound) = unbounded_channel::<v1::ServerEnvelope>();
        let mut welcome = v1::Welcome {
            user: Some(v1::User {
                id: user.as_bytes().to_vec().into(),
                username: "scripted".into(),
                display_name: "Scripted".into(),
                ..Default::default()
            }),
            resume_token: "scripted-resume".into(),
            snapshot: Some(snapshot.clone()),
            conn_id: ss_core::Id::generate().as_bytes().to_vec().into(),
            ..Default::default()
        };
        if paged && hello.paged_welcome {
            paging::select(&mut welcome);
        }
        let _ = events.send(v1::ServerEnvelope {
            request_id: first.request_id,
            msg: Some(Event::Welcome(welcome)),
        });
        tokio::spawn(async move {
            while let Some(envelope) = outbound.recv().await {
                if sender.send(&envelope).await.is_err() {
                    break;
                }
            }
        });
        let acks = events.clone();
        let (seen, commands) = unbounded_channel();
        tokio::spawn(async move {
            while let Ok(envelope) = receiver.recv().await {
                if !paged && matches!(envelope.msg, Some(Msg::Ping(_))) {
                    continue;
                }
                let _ = seen.send(envelope.clone());
                if matches!(envelope.msg, Some(Msg::Ping(_) | Msg::ListWelcomePage(_))) {
                    continue;
                }
                let acks = acks.clone();
                tokio::spawn(async move {
                    tokio::time::sleep(ack_delay).await;
                    let _ = acks.send(v1::ServerEnvelope::ack(
                        envelope.request_id,
                        v1::ack::Result::Empty(v1::Empty {}),
                    ));
                });
            }
        });
        if found
            .send(Session {
                hello,
                connection,
                events,
                commands,
            })
            .is_err()
        {
            return;
        }
    }
}

/// Per-packet delay in each direction, measured against the send instant.
struct Exchange {
    upstream: Vec<Duration>,
    downstream: Vec<Duration>,
    max_tick_delay: Duration,
}

impl Exchange {
    /// (95th percentile, maximum) one-way delay.
    fn spread(delays: &[Duration]) -> (Duration, Duration) {
        let mut sorted = delays.to_vec();
        sorted.sort();
        let at = |q: usize| sorted.get(sorted.len() * q / 100).copied();
        (
            at(95).unwrap_or(Duration::MAX),
            sorted.last().copied().unwrap_or(Duration::MAX),
        )
    }
}

/// Sends one datagram per frame interval in both directions for `frames`
/// frames and runs `during` from the tenth frame on. Downstream delay uses the
/// arrival stamp the voice worker sees, not the time the test read it.
async fn exchange<T>(
    client: &Client,
    session: &Session,
    frames: u32,
    during: impl std::future::Future<Output = T>,
) -> (Exchange, T) {
    // Receivers stop at this deadline: a datagram may be lost even on loopback.
    let end = Instant::now() + FRAME * frames + Duration::from_secs(2);
    let up_sent = Arc::new(parking_lot::Mutex::new(BTreeMap::<u32, StdInstant>::new()));
    let down_sent = Arc::new(parking_lot::Mutex::new(BTreeMap::<u32, StdInstant>::new()));
    let mut arrivals = client.media.subscribe();
    let server = session.connection.quic().clone();

    let upstream = {
        let sent = up_sent.clone();
        let server = server.clone();
        tokio::spawn(async move {
            let mut delays = Vec::new();
            while delays.len() < frames as usize {
                let Ok(Ok(packet)) = tokio::time::timeout_at(end, server.read_datagram()).await
                else {
                    break;
                };
                let now = StdInstant::now();
                let seq = u32::from_be_bytes(packet[..4].try_into().unwrap());
                if let Some(at) = sent.lock().get(&seq) {
                    delays.push(now.duration_since(*at));
                }
            }
            delays
        })
    };
    let downstream = {
        let sent = down_sent.clone();
        tokio::spawn(async move {
            let mut delays = Vec::new();
            while delays.len() < frames as usize {
                let Ok(Ok(packet)) = tokio::time::timeout_at(end, arrivals.recv()).await else {
                    break;
                };
                let seq = u32::from_be_bytes(packet.bytes[..4].try_into().unwrap());
                if let Some(at) = sent.lock().get(&seq) {
                    delays.push(packet.at.saturating_duration_since(*at));
                }
            }
            delays
        })
    };
    let media = client.media.clone();
    let senders = tokio::spawn(async move {
        let mut tick = tokio::time::interval(FRAME);
        let mut max_tick_delay = Duration::ZERO;
        for seq in 0..frames {
            let due = tick.tick().await;
            max_tick_delay = max_tick_delay.max(due.elapsed());
            let packet = Bytes::copy_from_slice(&seq.to_be_bytes());
            let now = StdInstant::now();
            up_sent.lock().insert(seq, now);
            down_sent.lock().insert(seq, now);
            media.send(packet.clone());
            let _ = server.send_datagram(packet);
        }
        max_tick_delay
    });
    tokio::time::sleep(FRAME * 10).await;
    let output = during.await;
    let max_tick_delay = senders.await.unwrap();
    let upstream = timeout(WAIT, upstream).await.unwrap().unwrap();
    let downstream = timeout(WAIT, downstream).await.unwrap().unwrap();
    (
        Exchange {
            upstream,
            downstream,
            max_tick_delay,
        },
        output,
    )
}

/// Datagrams normally cross loopback within one frame interval. The maximum
/// allows scheduler noise from tests running in parallel in a debug build, and
/// as much again as the machine held up the sender's own timer. A paused pump
/// holds 25 frames back by up to the 500 ms Ack delay, so p95 catches it on any
/// machine. Loopback UDP can still drop a datagram under load, so two may go
/// missing.
fn assert_no_gap(exchange: &Exchange, frames: u32) {
    for (direction, delays) in [
        ("upstream", &exchange.upstream),
        ("downstream", &exchange.downstream),
    ] {
        assert!(
            delays.len() + 2 >= frames as usize,
            "{direction} lost {} of {frames} datagrams",
            frames as usize - delays.len()
        );
        let (p95, max) = Exchange::spread(delays);
        assert!(
            p95 < FRAME && max < FRAME * 3 + exchange.max_tick_delay,
            "{direction} datagrams were held back: p95 {p95:?}, max {max:?}, \
             maximum sender tick delay {:?}, samples {delays:?}",
            exchange.max_tick_delay
        );
    }
}

async fn until_connected(client: &Client, events: &mut broadcast::Receiver<ClientEvent>) {
    timeout(WAIT, async {
        while client.state().read().connection != ConnectionState::Connected {
            let _ = events.recv().await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("state: {:?}", client.state().read().connection));
}

async fn reconnecting_within(
    events: &mut broadcast::Receiver<ClientEvent>,
    window: Duration,
) -> bool {
    timeout(window, async {
        loop {
            match events.recv().await {
                Ok(ClientEvent::Connection(ConnectionState::Reconnecting { .. })) => break,
                Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(broadcast::error::RecvError::Closed) => std::future::pending().await,
            }
        }
    })
    .await
    .is_ok()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_slow_ack_does_not_pause_datagrams_in_either_direction() {
    let mut peer = Peer::new(Duration::from_millis(500), 1).await;
    let client = peer.client().await;
    let session = peer.session().await;
    let channel = peer.channels[0];
    let frames = 60;
    let (exchange, waited) = exchange(&client, &session, frames, async {
        let started = StdInstant::now();
        client
            .command(Msg::SendMessage(v1::SendMessage {
                channel_id: channel.as_bytes().to_vec().into(),
                content: "while talking".into(),
                ..Default::default()
            }))
            .await
            .unwrap();
        started.elapsed()
    })
    .await;
    assert!(waited >= Duration::from_millis(450), "Ack was not delayed");
    assert_no_gap(&exchange, frames);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_slow_ack_does_not_reconnect_a_healthy_connection() {
    let mut peer = Peer::new(Duration::from_secs(4), 1).await;
    let client = peer.client().await;
    let _session = peer.session().await;
    let mut events = client.subscribe();
    client
        .command(Msg::Typing(v1::Typing {
            channel_id: peer.channels[0].as_bytes().to_vec().into(),
        }))
        .await
        .unwrap();
    assert!(
        !reconnecting_within(&mut events, Duration::from_millis(1500)).await,
        "a 4 s Ack made the heartbeat reconnect"
    );
    assert_eq!(client.state().read().connection, ConnectionState::Connected);
    assert!(peer.sessions.try_recv().is_err(), "client reconnected");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn reconnect_resumes_audio_before_a_slow_resync_and_drains_events() {
    // History requests are accepted and never answered.
    let history = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let history_port = history.local_addr().unwrap().port();
    let attempts = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let stalled = {
        let attempts = attempts.clone();
        tokio::spawn(async move {
            let mut held = Vec::new();
            while let Ok((socket, _)) = history.accept().await {
                attempts.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                held.push(socket);
            }
        })
    };
    let mut peer = Peer::new(Duration::ZERO, 10).await;
    peer.address.https_port = history_port;
    let client = peer.client().await;
    let first = peer.session().await;
    let mut events = client.subscribe();
    for channel in &peer.channels {
        let _ = first.events.send(v1::ServerEnvelope {
            request_id: 0,
            msg: Some(Event::MessageCreated(v1::MessageCreated {
                message: Some(v1::Message {
                    id: ss_core::Id::generate().as_bytes().to_vec().into(),
                    channel_id: channel.as_bytes().to_vec().into(),
                    content: "cached".into(),
                    ..Default::default()
                }),
                nonce: None,
                followed: false,
            })),
        });
    }
    timeout(WAIT, async {
        while client.state().resync_floors().len() < 10 {
            let _ = events.recv().await;
        }
    })
    .await
    .expect("messages were not cached");

    first.connection.close(0, b"scripted restart");
    let second = peer.session().await;
    assert!(matches!(
        second.hello.auth,
        Some(v1::hello::Auth::ResumeToken(_))
    ));
    // More events than the control router buffers (256), trickling in over
    // about a second while the resync is stalled. A single burst is covered
    // by `an_event_burst_while_a_command_is_pending_keeps_the_connection`.
    let flood = {
        let events = second.events.clone();
        let channel = peer.channels[0].as_bytes().to_vec();
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(Duration::from_micros(2500));
            for _ in 0..400 {
                tick.tick().await;
                let _ = events.send(v1::ServerEnvelope {
                    request_id: 0,
                    msg: Some(Event::TypingStarted(v1::TypingStarted {
                        channel_id: channel.clone().into(),
                        user_id: ss_core::Id::generate().as_bytes().to_vec().into(),
                    })),
                });
            }
        })
    };
    until_connected(&client, &mut events).await;
    let frames = 30;
    let (exchange, ()) = exchange(&client, &second, frames, async {}).await;
    flood.await.unwrap();
    assert_no_gap(&exchange, frames);
    assert!(
        attempts.load(std::sync::atomic::Ordering::SeqCst) >= 1,
        "resync did not start"
    );
    assert!(
        second.connection.quic().close_reason().is_none(),
        "connection closed: {:?}",
        second.connection.quic().close_reason()
    );
    assert!(
        peer.sessions.try_recv().is_err(),
        "client reconnected again"
    );
    assert_eq!(client.state().read().connection, ConnectionState::Connected);
    client.close().await;
    stalled.abort();
}

/// A burst of events far past the router's 256-event queue, written in one
/// go while a command waits for its Ack: the connection stays up, the event
/// written after the burst arrives, and the command completes. Before the
/// router waited for room, this closed with "control reader stopped".
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_event_burst_while_a_command_is_pending_keeps_the_connection() {
    const BURST: usize = 3000;
    let mut peer = Peer::new(Duration::from_millis(300), 1).await;
    let client = peer.client().await;
    let mut session = peer.session().await;
    let mut events = client.subscribe();
    let channel = peer.channels[0];
    let typing = v1::ServerEnvelope {
        request_id: 0,
        msg: Some(Event::TypingStarted(v1::TypingStarted {
            channel_id: channel.as_bytes().to_vec().into(),
            user_id: ss_core::Id::generate().as_bytes().to_vec().into(),
        })),
    };
    let command = client.command(Msg::SendMessage(v1::SendMessage {
        channel_id: channel.as_bytes().to_vec().into(),
        content: "pending".into(),
        ..Default::default()
    }));
    let burst = async {
        // The command is on the wire; its Ack follows the burst.
        timeout(WAIT, session.commands.recv())
            .await
            .unwrap()
            .unwrap();
        for _ in 0..BURST {
            session.events.send(typing.clone()).unwrap();
        }
        session
            .events
            .send(v1::ServerEnvelope {
                request_id: 0,
                msg: Some(Event::ServerNotice(v1::ServerNotice {
                    text: "after the burst".into(),
                })),
            })
            .unwrap();
    };
    let watch = timeout(WAIT, async {
        loop {
            match events.recv().await {
                Ok(ClientEvent::Notice(text)) if text == "after the burst" => break,
                Ok(ClientEvent::Connection(state)) => panic!("connection changed to {state:?}"),
                Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(broadcast::error::RecvError::Closed) => panic!("client stopped"),
            }
        }
    });
    let (acked, (), seen) = tokio::join!(timeout(WAIT, command), burst, watch);
    seen.expect("the event after the burst never arrived");
    acked.expect("the command never completed").unwrap();
    assert!(
        session.connection.quic().close_reason().is_none(),
        "connection closed: {:?}",
        session.connection.quic().close_reason()
    );
    assert!(peer.sessions.try_recv().is_err(), "client reconnected");
    assert_eq!(client.state().read().connection, ConnectionState::Connected);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_wall_clock_jump_reconnects_with_the_resume_token() {
    let mut peer = Peer::new(Duration::ZERO, 1).await;
    let client = peer.client().await;
    let _first = peer.session().await;
    let mut events = client.subscribe();
    // Let the heartbeat take its baseline sample first.
    tokio::time::sleep(Duration::from_millis(1200)).await;
    // A machine that slept: `Instant` saw a second, the wall clock a minute.
    client
        .clock
        .wall_skew
        .store(60, std::sync::atomic::Ordering::Relaxed);
    assert!(
        reconnecting_within(&mut events, Duration::from_secs(3)).await,
        "the heartbeat missed the wall-clock jump"
    );
    let second = peer.session().await;
    assert!(matches!(
        second.hello.auth,
        Some(v1::hello::Auth::ResumeToken(_))
    ));
    until_connected(&client, &mut events).await;
}

fn refusal(code: v1::ErrorCode, retry_after_ms: Option<u32>) -> v1::Error {
    v1::Error {
        request_id: 0,
        code: code.into(),
        message: format!("scripted {code:?}"),
        min_version: None,
        max_version: None,
        retry_after_ms,
    }
}

/// The next `Reconnecting` state the client reports.
async fn next_reconnecting(events: &mut broadcast::Receiver<ClientEvent>) -> (u32, Duration) {
    timeout(WAIT, async {
        loop {
            if let Ok(ClientEvent::Connection(ConnectionState::Reconnecting { attempt, delay })) =
                events.recv().await
            {
                return (attempt, delay);
            }
        }
    })
    .await
    .expect("client did not start reconnecting")
}

async fn until_state(
    client: &Client,
    events: &mut broadcast::Receiver<ClientEvent>,
    done: impl Fn(&ConnectionState) -> bool,
) {
    timeout(WAIT, async {
        while !done(&client.state().read().connection) {
            let _ = events.recv().await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("state: {:?}", client.state().read().connection));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_rate_limited_resume_is_retried_after_the_stated_wait() {
    let mut peer = Peer::new(Duration::ZERO, 1).await;
    let client = peer.client().await;
    let first = peer.session().await;
    let _ = timeout(WAIT, peer.hellos.recv()).await.unwrap();
    let mut events = client.subscribe();
    // Thirty clients behind one NAT came back first: this one is told to wait.
    peer.refusals
        .lock()
        .push_back(refusal(v1::ErrorCode::RateLimited, Some(1000)));
    first.connection.close(1, b"server shutting down");
    let refused = timeout(WAIT, peer.hellos.recv()).await.unwrap().unwrap();
    let second = peer.session().await;
    let retried = timeout(WAIT, peer.hellos.recv()).await.unwrap().unwrap();
    let waited = retried.duration_since(refused);
    assert!(
        waited >= Duration::from_millis(1000),
        "retried after {waited:?}, before the stated wait"
    );
    // The stated wait, not the next backoff step (4 s or more).
    assert!(waited < Duration::from_secs(3), "retried after {waited:?}");
    assert!(matches!(
        second.hello.auth,
        Some(v1::hello::Auth::ResumeToken(_))
    ));
    until_connected(&client, &mut events).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_banned_resume_is_terminal() {
    let mut peer = Peer::new(Duration::ZERO, 1).await;
    let client = peer.client().await;
    let first = peer.session().await;
    let _ = timeout(WAIT, peer.hellos.recv()).await.unwrap();
    let mut events = client.subscribe();
    peer.refusals
        .lock()
        .push_back(refusal(v1::ErrorCode::Banned, None));
    first.connection.close(0, b"scripted restart");
    until_state(&client, &mut events, |state| {
        matches!(state, ConnectionState::Failed(_))
    })
    .await;
    let _ = timeout(WAIT, peer.hellos.recv()).await.unwrap();
    assert!(
        timeout(Duration::from_secs(3), peer.hellos.recv())
            .await
            .is_err(),
        "a banned client tried again"
    );
}

/// Closes the connection with `code` and no event in front of it, the way a
/// close can overtake a queued `Kicked`. Returns whether the client came back.
async fn reconnects_after_close(code: u32) -> bool {
    let mut peer = Peer::new(Duration::ZERO, 1).await;
    let client = peer.client().await;
    let first = peer.session().await;
    let mut events = client.subscribe();
    first.connection.close(code, b"scripted close");
    let back = timeout(Duration::from_secs(4), peer.sessions.recv())
        .await
        .is_ok();
    if !back {
        assert_eq!(
            client.state().read().connection,
            ConnectionState::Disconnected,
            "close code {code}"
        );
        let mut removed = false;
        while let Ok(event) = events.try_recv() {
            removed |= matches!(event, ClientEvent::Removed { .. });
        }
        assert!(
            removed,
            "close code {code} ended the session without Removed"
        );
    }
    back
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn close_codes_tell_kicks_and_sign_outs_from_restarts() {
    let (shutdown, slow, kicked, banned, signed_out) = tokio::join!(
        reconnects_after_close(1),
        reconnects_after_close(2),
        reconnects_after_close(3),
        reconnects_after_close(4),
        reconnects_after_close(6),
    );
    assert!(shutdown, "a server shutdown must be reconnected");
    assert!(slow, "a slow-consumer close must be reconnected");
    assert!(!kicked, "a kick reconnected");
    assert!(!banned, "a ban reconnected");
    assert!(!signed_out, "a sign-out reconnected");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_session_that_dies_right_after_resume_backs_off_further() {
    let mut peer = Peer::new(Duration::ZERO, 1).await;
    let client = peer.client().await;
    let first = peer.session().await;
    let mut events = client.subscribe();
    first.connection.close(0, b"scripted restart");
    let (_, delay) = next_reconnecting(&mut events).await;
    assert!(delay <= Duration::from_millis(2500), "{delay:?}");
    let second = peer.session().await;
    until_connected(&client, &mut events).await;
    // Resumed, then lost again at once: the next wait must grow.
    second.connection.close(0, b"scripted restart");
    let (_, delay) = next_reconnecting(&mut events).await;
    assert!(
        delay >= Duration::from_secs(4),
        "a session that lasted no time was retried after {delay:?}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_announced_shutdown_starts_the_backoff_over() {
    let mut peer = Peer::new(Duration::ZERO, 1).await;
    let client = peer.client().await;
    let first = peer.session().await;
    let mut events = client.subscribe();
    first.connection.close(0, b"scripted restart");
    let _ = next_reconnecting(&mut events).await;
    let second = peer.session().await;
    until_connected(&client, &mut events).await;
    // Short-lived too, but the server said it is restarting.
    second.connection.close(1, b"server shutdown");
    let (_, delay) = next_reconnecting(&mut events).await;
    assert!(
        delay <= Duration::from_millis(2500),
        "a restart announced by the server was retried after {delay:?}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_send_older_than_the_nonce_window_is_not_replayed() {
    // Acks never arrive in time: the send is still in flight when the
    // connection drops.
    let mut peer = Peer::new(Duration::from_secs(60), 1).await;
    let client = Arc::new(peer.client().await);
    let mut first = peer.session().await;
    let mut events = client.subscribe();
    let send = {
        let client = client.clone();
        let channel = peer.channels[0];
        tokio::spawn(async move {
            client
                .command(Msg::SendMessage(v1::SendMessage {
                    channel_id: channel.as_bytes().to_vec().into(),
                    content: "maybe stored".into(),
                    ..Default::default()
                }))
                .await
        })
    };
    let first_send = timeout(WAIT, first.commands.recv()).await.unwrap().unwrap();
    assert!(matches!(first_send.msg, Some(Msg::SendMessage(_))));
    // Six minutes pass before the client is back, as in a long outage or a
    // laptop asleep: the server no longer remembers the nonce (5 min).
    client
        .clock
        .wall_skew
        .store(360, std::sync::atomic::Ordering::Relaxed);
    first.connection.close(0, b"scripted restart");
    let mut second = peer.session().await;
    let replayed = timeout(Duration::from_secs(2), second.commands.recv()).await;
    assert!(
        !matches!(
            replayed,
            Ok(Some(v1::ClientEnvelope {
                msg: Some(Msg::SendMessage(_)),
                ..
            }))
        ),
        "a send whose nonce the server forgot was replayed"
    );
    until_connected(&client, &mut events).await;
    let outcome = timeout(WAIT, send).await.unwrap().unwrap();
    assert!(matches!(outcome, Err(Error::Timeout)), "{outcome:?}");
}

#[tokio::test(flavor = "current_thread")]
async fn resync_builds_history_off_the_media_worker_and_retries_a_setup_failure() {
    let worker = std::thread::current().id();
    let (started, mut builders) = unbounded_channel();
    let (events, mut notices) = broadcast::channel(1);
    let mut resync = Resync::start(
        move || {
            started.send(std::thread::current().id()).unwrap();
            Err(Error::Timeout)
        },
        StateStore::default(),
        vec![(ss_core::Id::generate(), ss_core::Id::generate())],
        events,
    );
    assert_ne!(
        timeout(WAIT, builders.recv()).await.unwrap().unwrap(),
        worker
    );
    assert!(matches!(
        timeout(WAIT, notices.recv()).await.unwrap().unwrap(),
        ClientEvent::Notice(text) if text.contains("Message resync deferred")
    ));
    assert!(timeout(WAIT, builders.recv()).await.unwrap().is_some());
    assert!(resync.pages.try_recv().is_err());
    // Dropping it, as the end of a connection does, ends the retries.
    drop(resync);
    assert!(timeout(WAIT, builders.recv()).await.unwrap().is_none());
}

#[test]
fn catch_up_asks_for_the_displayed_channel_then_the_least_failed() {
    let store = StateStore::default();
    let mut channels: Vec<_> = (0..4).map(|_| ss_core::Id::generate()).collect();
    channels.sort();
    for channel in &channels {
        let info = v1::Channel {
            id: channel.as_bytes().to_vec().into(),
            effective_permissions: Some(ss_core::Permissions::EVERYONE.bits()),
            ..Default::default()
        };
        let message = v1::Message {
            id: ss_core::Id::generate().as_bytes().to_vec().into(),
            channel_id: channel.as_bytes().to_vec().into(),
            ..Default::default()
        };
        for event in [
            Event::ChannelCreated(v1::ChannelCreated {
                channel: Some(info),
            }),
            Event::MessageCreated(v1::MessageCreated {
                message: Some(message),
                nonce: None,
                followed: false,
            }),
        ] {
            store.apply(event).unwrap();
        }
    }
    let [first, second, third, fourth] = channels[..] else {
        unreachable!()
    };
    let floors = store.resync_floors();
    assert_eq!(floors.len(), 4);
    let mut catch_up = CatchUp {
        build_history: || Err(Error::Timeout),
        history: None,
        store: store.clone(),
        pages: mpsc::channel(1).0,
        live: LiveChanges::default(),
        missed: floors.into_iter().map(Missed::new).collect(),
        failures: 0,
    };
    // The order of a round in which every channel fails.
    let mut round = || {
        let mut order = Vec::new();
        while let Some(mut missed) = catch_up.next() {
            order.push(missed.channel);
            missed.tried = true;
            missed.failures += u32::from(missed.channel == first || missed.channel == third);
            catch_up.missed.push(missed);
        }
        for missed in &mut catch_up.missed {
            missed.tried = false;
        }
        order
    };
    store.retain_loaded_messages(fourth);
    store.retain_loaded_messages(third);
    store.retain_loaded_messages(third);
    assert_eq!(round(), [third, fourth, first, second]);
    // `first` failed, so it no longer goes before `second`. The displayed
    // channel leads although it failed too.
    assert_eq!(round(), [third, fourth, second, first]);
    // The user moves to another channel and loses access to a third one.
    store.retain_loaded_messages(second);
    store
        .apply(Event::ChannelDeleted(v1::ChannelDeleted {
            channel: Some(v1::Channel {
                id: fourth.as_bytes().to_vec().into(),
                ..Default::default()
            }),
        }))
        .unwrap();
    assert_eq!(round(), [second, third, first]);
}

#[test]
fn resync_pages_yield_to_live_edits_and_deletes() {
    let channel = ss_core::Id::generate();
    let message = |content: &str| v1::Message {
        id: ss_core::Id::generate().as_bytes().to_vec().into(),
        channel_id: channel.as_bytes().to_vec().into(),
        content: content.into(),
        ..Default::default()
    };
    let (kept, edited, deleted) = (message("kept"), message("old"), message("deleted"));
    let live = LiveChanges::default();
    let deletion = v1::ServerEnvelope {
        request_id: 0,
        msg: Some(Event::MessageDeleted(v1::MessageDeleted {
            message: Some(kept.clone()),
            nonce: None,
        })),
    };
    // No page is outstanding: the next one is read after this change.
    live.observe(&deletion);
    live.begin();
    let mut newer = edited.clone();
    newer.content = "new".into();
    live.observe(&v1::ServerEnvelope {
        request_id: 0,
        msg: Some(Event::MessageUpdated(v1::MessageUpdated {
            message: Some(newer),
            nonce: None,
        })),
    });
    live.observe(&v1::ServerEnvelope {
        request_id: 0,
        msg: Some(Event::MessageDeleted(v1::MessageDeleted {
            message: Some(deleted.clone()),
            nonce: None,
        })),
    });
    let page = reconcile(&live.take(), vec![kept.clone(), edited, deleted]);
    assert_eq!(
        page.iter().map(|m| m.content.as_str()).collect::<Vec<_>>(),
        ["kept", "new"]
    );
}

/// What a newer server sends for an event this build does not know:
/// envelope field 2047 (`msg` variants are numbered from 2). Prost skips the
/// unknown field, so the envelope decodes with no message.
fn future_event() -> v1::ServerEnvelope {
    // Length prefix, then field 2047, wire type 2, two bytes of payload.
    let frame = [0, 0, 0, 5, 0xfa, 0x7f, 0x02, 0x08, 0x01];
    let envelope: v1::ServerEnvelope = ss_proto::decode(&frame).unwrap();
    assert_eq!(envelope.request_id, 0);
    assert!(envelope.msg.is_none());
    envelope
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn unsolicited_errors_and_unknown_events_keep_the_connection() {
    let mut peer = Peer::new(Duration::ZERO, 1).await;
    let client = peer.client().await;
    let session = peer.session().await;
    let mut events = client.subscribe();
    // As `ss-server` sends it before a media rate-limit close.
    let wait = Duration::from_millis(1500);
    session
        .events
        .send(v1::ServerEnvelope::rate_limited(
            0,
            "media bitrate exceeded",
            wait,
        ))
        .unwrap();
    session.events.send(future_event()).unwrap();
    session
        .events
        .send(v1::ServerEnvelope {
            request_id: 0,
            msg: Some(Event::ServerNotice(v1::ServerNotice {
                text: "still here".into(),
            })),
        })
        .unwrap();
    let (error, notice) = timeout(WAIT, async {
        let mut error = None;
        loop {
            match events.recv().await {
                Ok(ClientEvent::ServerError(e)) => error = Some(e),
                Ok(ClientEvent::Notice(text)) => return (error, text),
                Ok(ClientEvent::Connection(state)) if state != ConnectionState::Connected => {
                    panic!("connection changed to {state:?}")
                }
                Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(broadcast::error::RecvError::Closed) => panic!("client stopped"),
            }
        }
    })
    .await
    .expect("events after the error did not arrive");
    let error = error.expect("the unsolicited error did not reach the application");
    assert_eq!(error.code, i32::from(v1::ErrorCode::RateLimited));
    assert_eq!(error.retry_after_ms, Some(1500));
    assert_eq!(notice, "still here");
    assert_eq!(client.state().read().connection, ConnectionState::Connected);
    assert!(
        session.connection.quic().close_reason().is_none(),
        "connection closed: {:?}",
        session.connection.quic().close_reason()
    );
    assert!(peer.sessions.try_recv().is_err(), "client reconnected");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn leave_during_retry_resumes_chat_and_releases_the_seat() {
    let mut peer = Peer::new(Duration::ZERO, 1).await;
    let client = peer.client().await;
    let first = peer.session().await;
    let mut events = client.subscribe();
    client
        .join_voice(v1::JoinVoice {
            channel_id: ss_core::Id::generate().as_bytes().to_vec().into(),
            ..Default::default()
        })
        .await
        .unwrap();
    first.connection.close(0, b"test outage");
    next_reconnecting(&mut events).await;
    client.defer_voice_leave();
    let mut next = peer.session().await;
    until_connected(&client, &mut events).await;
    assert!(matches!(
        timeout(WAIT, next.commands.recv())
            .await
            .unwrap()
            .unwrap()
            .msg,
        Some(Msg::LeaveVoice(_))
    ));
    client
        .command(Msg::Typing(v1::Typing {
            channel_id: peer.channels[0].as_bytes().to_vec().into(),
        }))
        .await
        .unwrap();
    assert!(matches!(
        timeout(WAIT, next.commands.recv())
            .await
            .unwrap()
            .unwrap()
            .msg,
        Some(Msg::Typing(_))
    ));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn authenticated_resume_accepts_a_reply_before_voice_is_ready() {
    let mut peer = Peer::new(Duration::from_secs(1), 1).await;
    let client = peer.client().await;
    let first = peer.session().await;
    let mut events = client.subscribe();
    client
        .join_voice(v1::JoinVoice {
            channel_id: ss_core::Id::generate().as_bytes().to_vec().into(),
            ..Default::default()
        })
        .await
        .unwrap();
    first.connection.close(0, b"resume");
    next_reconnecting(&mut events).await;
    let mut next = peer.session().await;
    until_state(&client, &mut events, |s| *s == ConnectionState::Restoring).await;
    let reply = v1::SendMessage {
        channel_id: peer.channels[0].as_bytes().to_vec().into(),
        reply_to: Some(ss_core::Id::generate().as_bytes().to_vec().into()),
        content: "Still here".into(),
        ..Default::default()
    };
    let send_reply = client.command(Msg::SendMessage(reply.clone()));
    let acknowledge_chat = async {
        assert!(matches!(
            next.commands.recv().await.unwrap().msg,
            Some(Msg::JoinVoice(_))
        ));
        let envelope = timeout(WAIT, next.commands.recv()).await.unwrap().unwrap();
        assert!(
            matches!(envelope.msg, Some(Msg::SendMessage(sent)) if sent.content == reply.content && sent.reply_to == reply.reply_to && sent.nonce.is_some())
        );
        assert_eq!(client.state().read().connection, ConnectionState::Restoring);
        next.events
            .send(v1::ServerEnvelope::ack(
                envelope.request_id,
                v1::ack::Result::Empty(v1::Empty {}),
            ))
            .unwrap();
    };
    let (result, ()) = tokio::join!(send_reply, acknowledge_chat);
    result.unwrap();
    assert_eq!(client.state().read().connection, ConnectionState::Restoring);
    until_connected(&client, &mut events).await;
}

/// Announce a voice room the client may join, and wait until it knows it.
async fn voice_room(client: &Client, session: &Session) -> ss_core::Id {
    let room = ss_core::Id::generate();
    let mut events = client.subscribe();
    session
        .events
        .send(v1::ServerEnvelope {
            request_id: 0,
            msg: Some(Event::ChannelCreated(v1::ChannelCreated {
                channel: Some(v1::Channel {
                    id: room.as_bytes().to_vec().into(),
                    kind: v1::ChannelKind::Voice.into(),
                    name: "room".into(),
                    effective_permissions: Some(ss_core::Permissions::EVERYONE.bits()),
                    ..Default::default()
                }),
            })),
        })
        .unwrap();
    timeout(WAIT, async {
        while !client.state().read().channels.contains_key(&room) {
            let _ = events.recv().await;
        }
    })
    .await
    .unwrap();
    room
}

/// More events than the channel holds arrive while a join waits for its own
/// track. The join looks at the state again instead of failing.
#[tokio::test]
async fn a_voice_join_survives_lagging_behind_the_events() {
    let mut peer = Peer::new(Duration::ZERO, 1).await;
    let client = peer.client().await;
    let mut session = peer.session().await;
    let room = voice_room(&client, &session).await;
    let event = |msg| v1::ServerEnvelope {
        request_id: 0,
        msg: Some(msg),
    };
    let joining = crate::VoiceSession::start(
        &client,
        room,
        crate::AudioConfig {
            source: crate::AudioSource::Silent,
            ..Default::default()
        },
    );
    let seated = async {
        assert!(matches!(
            timeout(WAIT, session.commands.recv())
                .await
                .unwrap()
                .unwrap()
                .msg,
            Some(Msg::JoinVoice(_))
        ));
        // Let the join reach its wait, then overrun it without yielding.
        tokio::time::sleep(Duration::from_millis(200)).await;
        for _ in 0..300 {
            let _ = client.events.send(ClientEvent::VoiceChanged);
        }
        let (user, conn) = {
            let state = client.state();
            let state = state.read();
            (
                state.own_user.as_ref().unwrap().id.clone(),
                state.own_conn.unwrap(),
            )
        };
        tokio::time::sleep(Duration::from_millis(100)).await;
        session
            .events
            .send(event(Event::TrackAdded(v1::TrackAdded {
                track_id: 7,
                media_id: 7,
                user_id: user,
                conn_id: conn.as_bytes().to_vec().into(),
                kind: v1::TrackKind::Audio.into(),
                channel_id: room.as_bytes().to_vec().into(),
                ..Default::default()
            })))
            .unwrap();
    };
    let (voice, ()) = tokio::join!(joining, seated);
    voice.unwrap().leave().await.unwrap();
}
