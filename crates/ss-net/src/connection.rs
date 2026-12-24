//! A negotiated connection and its control-stream ownership.

use std::time::Duration;

use crate::{
    Error,
    control::{ClientStream, ControlStream, ServerStream},
};
use bytes::Bytes;

/// Snapshot of Quinn's transport diagnostics.
#[derive(Debug, Clone, Copy)]
pub struct ConnectionStats {
    /// Smoothed round-trip time.
    pub rtt: Duration,
    /// Packets declared lost by QUIC (not an audio-frame loss counter).
    pub lost_packets: u64,
    /// Congestion window in bytes.
    pub congestion_window: u64,
}

/// A connection retaining its endpoint and allowing one control stream.
/// Low-level QUIC access is provided for future unidirectional video streams.
pub struct Connection {
    pub(crate) inner: quinn::Connection,
    pub(crate) endpoint: quinn::Endpoint,
    pub(crate) is_client: bool,
    pub(crate) control_taken: bool,
    pub(crate) trust: Option<crate::pins::TrustPolicy>,
    pub(crate) peer_fingerprint: Option<crate::tls::Fingerprint>,
}

impl Connection {
    /// Policy verified at the handshake, independent of subsequent store edits.
    pub fn trust_policy(&self) -> Option<crate::pins::TrustPolicy> {
        self.trust
    }
    /// Observed leaf, for diagnostics only.
    pub fn peer_fingerprint(&self) -> Option<crate::tls::Fingerprint> {
        self.peer_fingerprint
    }

    pub(crate) fn new(
        inner: quinn::Connection,
        endpoint: quinn::Endpoint,
        is_client: bool,
    ) -> Result<Self, Error> {
        if inner.max_datagram_size().is_none() {
            inner.close(1_u32.into(), b"datagrams required");
            return Err(Error::DatagramsRequired);
        }
        Ok(Self {
            inner,
            endpoint,
            is_client,
            control_taken: false,
            trust: None,
            peer_fingerprint: None,
        })
    }

    /// Opens the only client-initiated control stream. Sending the first frame
    /// makes it visible to the server; the application sends `Hello` first.
    pub async fn open_control(&mut self) -> Result<ClientStream, Error> {
        if !self.is_client {
            return Err(Error::Config("only clients open control streams"));
        }
        if self.control_taken {
            return Err(Error::ControlAlreadyTaken);
        }
        let (send, recv) = self.inner.open_bi().await?;
        self.control_taken = true;
        Ok(ControlStream::new(send, recv, self.inner.clone()))
    }

    /// Accepts the only control stream on the server side.
    pub async fn accept_control(&mut self) -> Result<ServerStream, Error> {
        if self.is_client {
            return Err(Error::Config("only servers accept control streams"));
        }
        if self.control_taken {
            return Err(Error::ControlAlreadyTaken);
        }
        let (send, recv) = self.inner.accept_bi().await?;
        self.control_taken = true;
        Ok(ControlStream::new(send, recv, self.inner.clone()))
    }

    /// Lets a server's peer open video streams and send at full speed. Until
    /// this is called it can open none, and 64 KiB may wait unread. Call it
    /// once the peer has signed in. Clients have no such limits.
    pub fn allow_media(&self) {
        if self.is_client {
            return;
        }
        self.inner
            .set_receive_window(crate::SERVER_RECEIVE_WINDOW.into());
        self.inner
            .set_max_concurrent_uni_streams(crate::MAX_VIDEO_STREAMS.into());
    }

    /// Reads and drops datagrams, so that none wait in the receive buffer
    /// while nothing else reads them. Never completes: run it beside the work
    /// it covers and drop it afterwards.
    pub fn discard_datagrams(&self) -> impl Future<Output = std::convert::Infallible> + use<> {
        let connection = self.inner.clone();
        async move {
            while connection.read_datagram().await.is_ok() {
                // A steady flow must not keep the task from its other work.
                tokio::task::yield_now().await;
            }
            std::future::pending().await
        }
    }

    /// Sends opaque media without waiting; Quinn may drop older queued datagrams.
    pub fn send_datagram(&self, bytes: Bytes) -> Result<(), quinn::SendDatagramError> {
        self.inner.send_datagram(bytes)
    }

    /// Receives one opaque datagram. Delivery is unreliable and unordered.
    pub async fn read_datagram(&self) -> Result<Bytes, quinn::ConnectionError> {
        self.inner.read_datagram().await
    }

    /// Current path-dependent datagram limit, which may change after migration.
    pub fn max_datagram_size(&self) -> Option<usize> {
        self.inner.max_datagram_size()
    }

    /// Reads current RTT, loss, and congestion-window counters.
    pub fn stats(&self) -> ConnectionStats {
        let path = self.inner.stats().path;
        ConnectionStats {
            rtt: self.inner.rtt(),
            lost_packets: path.lost_packets,
            congestion_window: path.cwnd,
        }
    }

    /// Rebinds the client endpoint to a replacement UDP socket. Quinn validates
    /// the new path before switching traffic, preserving streams and datagrams.
    pub fn rebind(&self, socket: std::net::UdpSocket) -> Result<(), Error> {
        if !self.is_client {
            return Err(Error::Config("only clients migrate connections"));
        }
        self.endpoint.rebind(socket)?;
        Ok(())
    }

    /// Access for future video streams; callers must not open extra bi streams.
    pub const fn quic(&self) -> &quinn::Connection {
        &self.inner
    }

    /// Closes immediately with an application code and reason.
    pub fn close(&self, code: u32, reason: &[u8]) {
        self.inner.close(code.into(), reason);
    }

    /// Waits for endpoint connections to drain after closing them.
    pub async fn wait_idle(&self) {
        self.endpoint.wait_idle().await;
    }
}
