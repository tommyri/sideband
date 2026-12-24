//! Connections that never sign in stay within a fixed resident-memory bound,
//! whatever they send. This is its own test binary, so no other test runs in
//! the process whose RSS it samples.
#![cfg(unix)]

use std::{process::Command, sync::Arc, time::Duration};

use bytes::Bytes;
use ss_net::{
    client,
    pins::{MemoryPinStore, PinStore, ServerId},
    server::Endpoint,
    tls,
};
use ss_server::db;
use tokio::{task::JoinSet, time::timeout};

const PEERS: usize = 4;
/// Streams each peer tries to fill, and what it offers on each.
const STREAMS: usize = 64;
const STREAM_BYTES: usize = 1_200_000;
/// Datagrams each peer sends: more than the receive buffer holds.
const DATAGRAMS: usize = 8 * 1024;
/// Allowed RSS growth for every peer together, in KiB, from streams and then
/// from datagrams. It covers both ends of each connection and the
/// allocator's slack.
const BOUND_KIB: u64 = 10 * 1024;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn peers_that_do_not_sign_in_hold_little_memory() {
    let dir = tempfile::tempdir().unwrap();
    let pool = Arc::new(
        db::Pool::open(dir.path().join("socialspeak.db"))
            .await
            .unwrap(),
    );
    let identity = tls::generate_self_signed(dir.path()).await.unwrap();
    let fingerprint = tls::fingerprint(identity.certificates[0].as_ref());
    let endpoint = Endpoint::bind("127.0.0.1:0".parse().unwrap(), identity).unwrap();
    let port = endpoint.local_addr().unwrap().port();
    let pins = Arc::new(MemoryPinStore::default());
    pins.set(&ServerId::new("127.0.0.1", port).unwrap(), fingerprint)
        .unwrap();
    let server = Arc::new(ss_server::connection::Server::open(pool).await.unwrap());
    let task = tokio::spawn(server.run(endpoint.clone()));

    let mut peers = Vec::new();
    for _ in 0..PEERS {
        peers.push(
            client::connect("127.0.0.1", port, pins.clone())
                .await
                .unwrap(),
        );
    }
    tokio::time::sleep(Duration::from_millis(200)).await;
    let baseline = rss_kib();

    let mut senders = JoinSet::new();
    let chunk = Bytes::from(vec![0x5a; STREAM_BYTES]);
    for peer in &peers {
        for _ in 0..STREAMS {
            let quic = peer.quic().clone();
            let chunk = chunk.clone();
            senders.spawn(async move {
                let _ = timeout(Duration::from_secs(4), async {
                    let mut stream = quic.open_uni().await.unwrap();
                    stream.write_chunk(chunk).await.unwrap();
                    // Keep the stream open, unfinished, until the end.
                    std::future::pending::<()>().await;
                })
                .await;
            });
        }
    }
    tokio::time::sleep(Duration::from_secs(3)).await;
    let streams = rss_kib().saturating_sub(baseline);
    senders.shutdown().await;

    let before = rss_kib();
    let payload = Bytes::from_static(&[0x5a; 1000]);
    for peer in &peers {
        let quic = peer.quic().clone();
        let payload = payload.clone();
        senders.spawn(async move {
            for _ in 0..DATAGRAMS {
                quic.send_datagram_wait(payload.clone()).await.unwrap();
            }
        });
    }
    while let Some(sent) = senders.join_next().await {
        sent.unwrap();
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    let datagrams = rss_kib().saturating_sub(before);

    println!("{PEERS} peers: streams {streams} KiB, datagrams {datagrams} KiB");
    assert!(
        peers
            .iter()
            .all(|peer| peer.quic().close_reason().is_none()),
        "the server closed a peer before it was measured"
    );
    endpoint.close(0, b"test ended");
    task.abort();
    assert!(
        streams < BOUND_KIB && datagrams < BOUND_KIB,
        "{PEERS} peers grew RSS by {streams} KiB with streams and {datagrams} KiB \
         with datagrams (bound {BOUND_KIB} KiB each)"
    );
}

fn rss_kib() -> u64 {
    let output = Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .unwrap();
    String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse()
        .unwrap()
}
