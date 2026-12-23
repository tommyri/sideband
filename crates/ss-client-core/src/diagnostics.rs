//! On-demand diagnostics shared by desktop and headless hosts. No identities or secrets.
use crate::{Client, ConnectionState, v1};
use serde::{Deserialize, Serialize};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

/// Link history lives with the client, across session resumes. Raw server
/// explanations can contain arbitrary text and never enter this structure.
#[derive(Default)]
pub(crate) struct History {
    reconnects: u64,
    last_disconnect: Option<&'static str>,
    traffic: Option<Traffic>,
    last_request: Option<Instant>,
    pending: bool,
    peer: Option<(Instant, v1::ConnectionStats)>,
}

#[derive(Clone, Copy)]
struct Traffic {
    at: Instant,
    sent: u64,
    received: u64,
}

impl History {
    pub(crate) fn disconnected(&mut self, cause: &'static str) {
        *self = Self {
            reconnects: self.reconnects,
            last_disconnect: Some(cause),
            ..Self::default()
        };
    }

    pub(crate) fn reconnected(&mut self) {
        self.reconnects += 1;
    }

    // Require two timely, monotonic samples. Never average in the time when
    // the diagnostics window was closed or the machine was asleep.
    fn rates(&mut self, sample: Traffic) -> Option<(f64, f64)> {
        let previous = self.traffic.replace(sample)?;
        let elapsed = sample.at.saturating_duration_since(previous.at);
        if elapsed.is_zero() || elapsed > Duration::from_secs(2) {
            return None;
        }
        let bps = |bytes: u64| {
            #[allow(
                clippy::cast_precision_loss,
                reason = "display-only rate over a short interval"
            )]
            let bits = bytes as f64 * 8.0;
            bits / elapsed.as_secs_f64()
        };
        Some((
            bps(sample.sent.checked_sub(previous.sent)?),
            bps(sample.received.checked_sub(previous.received)?),
        ))
    }

    fn request_due(&mut self, now: Instant) -> bool {
        if self.pending
            || self
                .last_request
                .is_some_and(|last| now.duration_since(last) < Duration::from_secs(1))
        {
            return false;
        }
        self.pending = true;
        self.last_request = Some(now);
        true
    }
}

/// A safe summary, also available during a reconnect.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionDiagnostics {
    /// Current connection phase without failure details.
    pub status: &'static str,
    /// Protocol selected when sending Hello.
    pub protocol_version: u32,
    /// Successful automatic resumes since the client was opened.
    pub reconnects: u64,
    /// A fixed category, never server- or OS-supplied text.
    pub last_disconnect: Option<&'static str>,
}

/// Current QUIC path counters; loss is packets, not audio frames.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransportDiagnostics {
    /// Smoothed network round trip, in milliseconds.
    pub rtt_ms: f64,
    /// Cumulative lost packets on the current path.
    pub lost_packets: u64,
    /// Cumulative packets sent on the current path.
    pub sent_packets: u64,
    /// UDP datagrams sent, including coalesced QUIC packets.
    pub sent_datagrams: u64,
    /// UDP datagrams received, including coalesced QUIC packets.
    pub received_datagrams: u64,
    /// Sent UDP bytes including transport overhead.
    pub sent_bytes: u64,
    /// Received UDP bytes including transport overhead.
    pub received_bytes: u64,
    /// Outgoing bits per second over the last sampling interval.
    pub send_bps: Option<f64>,
    /// Incoming bits per second over the last sampling interval.
    pub receive_bps: Option<f64>,
    /// QUIC packets sent by the server on this connection.
    pub peer_sent_packets: Option<u64>,
    /// QUIC packets the server marked lost on this connection.
    pub peer_lost_packets: Option<u64>,
    /// Current congestion window, in bytes.
    pub congestion_window_bytes: u64,
    /// Largest supported UDP payload, in bytes; not application datagram size.
    pub path_mtu_bytes: u16,
    /// QUIC application's current datagram ceiling, in bytes.
    pub max_datagram_bytes: Option<usize>,
}

/// Cumulative counters for a slow background reading of the current path.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkCounters {
    /// Smoothed network round trip, in milliseconds.
    pub rtt_ms: f64,
    /// Packets lost on the current path.
    pub lost_packets: u64,
    /// Packets sent on the current path.
    pub sent_packets: u64,
    /// Sent UDP bytes including transport overhead.
    pub sent_bytes: u64,
    /// Received UDP bytes including transport overhead.
    pub received_bytes: u64,
}

impl Client {
    /// Counters without a rate or a server request. Unlike
    /// [`Self::diagnostics`] this leaves the previous rate sample alone, so
    /// a second, slower reader does not disturb the live rates.
    pub fn link_counters(&self) -> Option<LinkCounters> {
        let connection = self.media.quic()?;
        if connection.close_reason().is_some() {
            return None;
        }
        let stats = connection.stats();
        Some(LinkCounters {
            rtt_ms: stats.path.rtt.as_secs_f64() * 1000.0,
            lost_packets: stats.path.lost_packets,
            sent_packets: stats.path.sent_packets,
            sent_bytes: stats.udp_tx.bytes,
            received_bytes: stats.udp_rx.bytes,
        })
    }

    /// Read connection state without exposing the text of an authentication failure.
    pub fn connection_diagnostics(&self) -> ConnectionDiagnostics {
        let status = match self.store.read().connection {
            ConnectionState::Disconnected => "Disconnected",
            ConnectionState::Connecting => "Connecting",
            ConnectionState::Connected => "Connected",
            ConnectionState::Reconnecting { .. } => "Reconnecting",
            ConnectionState::Restoring => "Restoring",
            ConnectionState::Failed(_) => "Failed",
        };
        let history = self.media.diagnostics.lock();
        ConnectionDiagnostics {
            status,
            protocol_version: ss_proto::PROTOCOL_VERSION,
            reconnects: history.reconnects,
            last_disconnect: history.last_disconnect,
        }
    }

    /// Refresh the remote loss counters at most once per second while polled.
    /// A delayed server must not delay local measurements or queue a backlog.
    pub fn request_peer_stats(self: &Arc<Self>) {
        if self.store.read().connection != ConnectionState::Connected {
            return;
        }
        let now = Instant::now();
        if !self.media.diagnostics.lock().request_due(now) {
            return;
        }
        let client = self.clone();
        tokio::spawn(async move {
            let result = client.get_connection_stats(v1::GetConnectionStats {}).await;
            let mut history = client.media.diagnostics.lock();
            // A disconnect resets the request marker before a new session starts.
            if history.last_request == Some(now) {
                history.pending = false;
                history.peer = result.ok().map(|stats| (now, stats));
            }
        });
    }

    /// Missing during disconnect/reconnect; never substitutes stale zero counters.
    pub fn diagnostics(&self) -> Option<TransportDiagnostics> {
        let connection = self.media.quic()?;
        if connection.close_reason().is_some() {
            return None;
        }
        let stats = connection.stats();
        let path = stats.path;
        let now = Instant::now();
        let mut history = self.media.diagnostics.lock();
        let rates = history.rates(Traffic {
            at: now,
            sent: stats.udp_tx.bytes,
            received: stats.udp_rx.bytes,
        });
        let peer = history
            .peer
            .as_ref()
            .filter(|(at, _)| now.saturating_duration_since(*at) < Duration::from_secs(2))
            .map(|(_, stats)| stats);
        Some(TransportDiagnostics {
            rtt_ms: path.rtt.as_secs_f64() * 1000.0,
            lost_packets: path.lost_packets,
            sent_packets: path.sent_packets,
            sent_datagrams: stats.udp_tx.datagrams,
            received_datagrams: stats.udp_rx.datagrams,
            sent_bytes: stats.udp_tx.bytes,
            received_bytes: stats.udp_rx.bytes,
            send_bps: rates.map(|pair| pair.0),
            receive_bps: rates.map(|pair| pair.1),
            peer_sent_packets: peer.map(|p| p.sent_packets),
            peer_lost_packets: peer.map(|p| p.lost_packets),
            congestion_window_bytes: path.cwnd,
            path_mtu_bytes: path.current_mtu,
            max_datagram_bytes: connection.max_datagram_size(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_exclude_resets_gaps_and_first_samples() {
        let mut history = History::default();
        let start = Instant::now();
        let mut sample = |ms, sent, received| {
            history.rates(Traffic {
                at: start + Duration::from_millis(ms),
                sent,
                received,
            })
        };
        assert_eq!(sample(0, 100, 1000), None);
        assert_eq!(sample(500, 150, 1200), Some((800., 3200.)));
        assert_eq!(sample(500, 155, 1300), None);
        assert_eq!(sample(1000, 20, 1301), None);
        assert_eq!(sample(4000, 100, 1310), None);
    }

    #[test]
    fn at_most_one_request_per_second_and_no_counters_across_resumes() {
        let mut history = History::default();
        let start = Instant::now();
        assert!(history.request_due(start));
        assert!(!history.request_due(start + Duration::from_secs(4)));
        history.pending = false;
        history.peer = Some((
            start,
            v1::ConnectionStats {
                sent_packets: 12,
                lost_packets: 1,
            },
        ));
        assert!(!history.request_due(start + Duration::from_millis(500)));
        assert!(history.request_due(start + Duration::from_secs(1)));
        history.disconnected("Network interrupted");
        assert!(history.peer.is_none());
        assert!(history.last_request.is_none());
        history.reconnected();
        assert_eq!(history.reconnects, 1);
        assert_eq!(history.last_disconnect, Some("Network interrupted"));
    }
}
