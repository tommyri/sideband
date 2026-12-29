//! QUIC transport shared by the server and the client.
//!
//! Endpoint setup, trust-on-first-use certificate pinning, the control
//! stream, and media datagram headers live here. No accounts, channels, or
//! forwarding policy.

pub mod client;
mod connection;
pub mod control;
mod error;
pub mod media;
pub mod pins;
pub mod server;
pub mod tls;

pub use connection::{Connection, ConnectionStats};
pub use error::Error;

/// Ephemeral HTTPS grant for this exact QUIC connection. Never persist it
/// with the session token. It expires when the control connection closes.
pub fn http_grant(quic: &quinn::Connection) -> Option<String> {
    use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
    let mut grant = [0; 32];
    quic.export_keying_material(&mut grant, b"EXPORTER-Sideband-HTTP-grant-v1", &[])
        .ok()?;
    Some(URL_SAFE_NO_PAD.encode(grant))
}

/// Negotiated application protocol, shared by every endpoint.
pub const ALPN: &[u8] = b"socialspeak/1";
/// Default server UDP port.
pub const DEFAULT_PORT: u16 = 443;

// A receive ceiling, never an assumed path MTU. Discovery starts at Quinn's
// safe 1200-byte default and only grows after acknowledged probes. This lets
// capable LAN/loopback links coalesce frames without delaying audio or changing
// the 1150-byte per-frame payload limit. Smaller peers/paths remain supported.
const MAX_UDP_PAYLOAD: u16 = 8192;
/// Largest packet that path-MTU discovery tries. A probe counts as in flight,
/// and Quinn sends no datagram, nor an acknowledgement waiting with it, unless
/// one more full packet fits the congestion window. With larger probes, both
/// sides of a new connection could wait for each other until the retransmission
/// timer, about 36 ms on loopback.
const MAX_PROBED_PAYLOAD: u16 = 4096;
/// Quinn's initial congestion window: ten packets of 1200 bytes.
const INITIAL_WINDOW: u16 = 12_000;
// Two of the largest packets fit, with room for the handshake's own.
const _: () = assert!(2 * MAX_PROBED_PAYLOAD + 3 * 1200 < INITIAL_WINDOW);

// Every session shares the server's one socket. When many clients connect or
// leave together, they fill the 128 KiB that Windows gives it. A lost goodbye
// is never repeated, so that session keeps its place until it times out.
const SERVER_RECEIVE_BUFFER: usize = 1024 * 1024;

fn bind_endpoint(
    address: std::net::SocketAddr,
    server: Option<quinn::ServerConfig>,
) -> Result<quinn::Endpoint, Error> {
    let mut config = quinn::EndpointConfig::default();
    config
        .max_udp_payload_size(MAX_UDP_PAYLOAD)
        .map_err(|_| Error::Config("invalid UDP receive ceiling"))?;
    let socket = if server.is_none() && address.is_ipv6() {
        let socket = socket2::Socket::new(
            socket2::Domain::IPV6,
            socket2::Type::DGRAM,
            Some(socket2::Protocol::UDP),
        )?;
        // Match Quinn's client constructor: try dual stack before binding so
        // mapped IPv4 destinations work on hosts whose default is V6ONLY.
        let _ = socket.set_only_v6(false);
        socket.bind(&address.into())?;
        std::net::UdpSocket::from(socket)
    } else {
        std::net::UdpSocket::bind(address)?
    };
    if server.is_some() {
        let socket = socket2::SockRef::from(&socket);
        // Best effort. Linux caps this at net.core.rmem_max.
        if socket.recv_buffer_size()? < SERVER_RECEIVE_BUFFER {
            let _ = socket.set_recv_buffer_size(SERVER_RECEIVE_BUFFER);
        }
    }
    socket.set_nonblocking(true)?;
    Ok(quinn::Endpoint::new(
        config,
        server,
        socket,
        std::sync::Arc::new(quinn::TokioRuntime),
    )?)
}

// Outbound datagrams wait here for the congestion window. Quinn's
// `send_datagram` drops the oldest queued datagram only once this buffer is
// full (quinn-proto 0.11.19 `DatagramState::make_space_for`), so the size is
// the worst-case queueing delay on a congested link. Each queued frame costs
// its payload, a header of at most 10 bytes, and quinn's 32-byte entry. One
// sender's 3 KiB holds about 240 ms at the voice profile's 80 kb/s, 160 ms of
// music at 128 kb/s and 100 ms at its 192 kb/s maximum, 250 ms low-latency.
const CLIENT_DATAGRAM_SEND_BUFFER: usize = 3 * 1024;
// The server multiplexes every speaker in a channel onto each member's
// connection: about 200 ms for six default-profile speakers.
const SERVER_DATAGRAM_SEND_BUFFER: usize = 16 * 1024;
// Inbound bursts are drained by the media pump; keep that side large.
const CLIENT_DATAGRAM_RECEIVE_BUFFER: usize = 4 * 1024 * 1024;
// One client sends its microphone and one app's audio. The server forwards a
// burst of at most 2 s of each at 36 kB/s, 144 kB, so this holds three times
// what could still be used.
const SERVER_DATAGRAM_RECEIVE_BUFFER: usize = 512 * 1024;
// Quinn rejects a datagram larger than the send buffer minus one entry.
const _: () = assert!(
    CLIENT_DATAGRAM_SEND_BUFFER
        > media::MAX_AUDIO_PAYLOAD + 10 + 2 * std::mem::size_of::<bytes::Bytes>()
);
const _: () = assert!(SERVER_DATAGRAM_SEND_BUFFER > CLIENT_DATAGRAM_SEND_BUFFER);

// Receive limits of a server connection. The highest screen-share preset is
// 16 Mb/s (2 MB/s), and a window caps throughput at window / round trip.
//
// One stream: at a 300 ms round trip a 16 Mb/s share has 600 kB in flight.
// Twice that lets a group catch up after a keyframe or a stall. This is also
// Quinn's default, so one group is as fast as with no setting.
const SERVER_STREAM_WINDOW: u32 = 1_250_000;
// All streams: a share has at most four groups in flight, the end of one and
// the start of the next in each of two renditions, and the low rendition is
// 0.3 Mb/s. This holds three full stream windows, and still allows 67 Mb/s at
// a 500 ms round trip. The server reads every group as it arrives, so the
// window is normally almost empty.
const SERVER_RECEIVE_WINDOW: u32 = 4 * 1024 * 1024;
// Before media is allowed there is only the control stream, which carries one
// `Hello` of a few kilobytes. A longer one still arrives, a window at a time.
const SIGN_IN_RECEIVE_WINDOW: u32 = 64 * 1024;
/// Incoming unidirectional streams a connection may have open. A server allows
/// none until [`Connection::allow_media`].
const MAX_VIDEO_STREAMS: u32 = 64;
const _: () = assert!(SERVER_RECEIVE_WINDOW > 3 * SERVER_STREAM_WINDOW);

fn transport_config(client: bool) -> quinn::TransportConfig {
    let mut config = quinn::TransportConfig::default();
    let mut discovery = quinn::MtuDiscoveryConfig::default();
    discovery.upper_bound(MAX_PROBED_PAYLOAD);
    config.mtu_discovery_config(Some(discovery));
    config.max_idle_timeout(Some(quinn::VarInt::from_u32(30_000).into()));
    config.keep_alive_interval(None);
    config.datagram_receive_buffer_size(Some(if client {
        CLIENT_DATAGRAM_RECEIVE_BUFFER
    } else {
        SERVER_DATAGRAM_RECEIVE_BUFFER
    }));
    config.datagram_send_buffer_size(if client {
        CLIENT_DATAGRAM_SEND_BUFFER
    } else {
        SERVER_DATAGRAM_SEND_BUFFER
    });
    // Only clients initiate the single control stream. Video uses uni streams.
    config.max_concurrent_bidi_streams(u32::from(!client).into());
    if client {
        // A client chose its server, which sends up to 16 shares at once.
        config.max_concurrent_uni_streams(MAX_VIDEO_STREAMS.into());
    } else {
        config.max_concurrent_uni_streams(0_u32.into());
        config.stream_receive_window(SERVER_STREAM_WINDOW.into());
        config.receive_window(SIGN_IN_RECEIVE_WINDOW.into());
    }
    config
}

/// Package name. Dependents reference this so the crate graph stays linked.
pub const NAME: &str = "ss-net";

/// Crates this layer is built on.
#[must_use]
pub const fn foundation() -> &'static [&'static str] {
    &[ss_core::NAME, ss_proto::NAME]
}

#[cfg(test)]
mod tests {
    #[test]
    fn name_matches_package() {
        assert_eq!(crate::NAME, env!("CARGO_PKG_NAME"));
    }

    /// `MAX_PROBED_PAYLOAD` depends on this Quinn default.
    #[test]
    fn a_new_connection_starts_with_the_expected_window() {
        use quinn::congestion::{ControllerFactory, CubicConfig};
        let cubic = std::sync::Arc::new(CubicConfig::default());
        let window = cubic.build(std::time::Instant::now(), 1200).window();
        assert_eq!(window, u64::from(crate::INITIAL_WINDOW));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_uses_batched_udp_io() {
        let socket = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let state = quinn_udp::UdpSocketState::new((&socket).into()).unwrap();
        assert!(
            state.max_gso_segments() > 1,
            "macOS socket batching must stay enabled"
        );
    }

    /// Milliseconds of one sender's audio the client send buffer holds.
    fn buffered_ms(profile: ss_core::VoiceProfile, bitrate_bps: u32) -> u128 {
        let frame = profile.encoder_params().frame_size;
        let payload = usize::try_from(u128::from(bitrate_bps) * frame.as_millis() / 8000).unwrap();
        let per_frame = payload + 10 + 32;
        (super::CLIENT_DATAGRAM_SEND_BUFFER / per_frame) as u128 * frame.as_millis()
    }

    #[test]
    fn client_send_buffer_holds_a_quarter_second_of_audio_at_most() {
        for profile in [
            ss_core::VoiceProfile::Voice,
            ss_core::VoiceProfile::Music,
            ss_core::VoiceProfile::LowLatency,
        ] {
            let params = profile.encoder_params();
            let default = buffered_ms(profile, params.default_bitrate_bps);
            let max = buffered_ms(profile, params.max_bitrate_bps);
            assert!((100..=250).contains(&default), "{profile:?}: {default} ms");
            assert!(max >= 100, "{profile:?} at max bitrate: {max} ms");
        }
    }

    #[test]
    fn sits_on_proto() {
        assert_eq!(crate::foundation(), ["ss-core", "ss-proto"]);
    }
}

/// Public-network address and hostname policy for untrusted URLs.
pub mod public_address;

/// Construct a bounded public NIP-01 query from a NIP-21 URI. Relay hints
/// in the identifier must never select network destinations inside Sideband.
#[cfg(feature = "nostr")]
pub fn public_nostr_filter(uri: &str) -> Option<nostr::filter::Filter> {
    use nostr::prelude::{Filter, FromBech32, Kind, Nip19};
    let value = uri.strip_prefix("nostr:")?;
    if value.len() > 2048
        || !["npub1", "nprofile1", "note1", "nevent1", "naddr1"]
            .iter()
            .any(|p| value.starts_with(p))
    {
        return None;
    }
    let query = Filter::new().limit(1);
    let posts = [Kind::TextNote, Kind::LongFormTextNote];
    match Nip19::from_bech32(value).ok()? {
        Nip19::Pubkey(key) => Some(query.author(key).kind(Kind::Metadata)),
        Nip19::Profile(p) => Some(query.author(p.public_key).kind(Kind::Metadata)),
        Nip19::EventId(id) => Some(query.id(id).kinds(posts)),
        Nip19::Event(e) => {
            let mut query = query.id(e.event_id);
            if let Some(key) = e.author {
                query = query.author(key);
            }
            match e.kind {
                Some(kind) if posts.contains(&kind) => Some(query.kind(kind)),
                None => Some(query.kinds(posts)),
                _ => None,
            }
        }
        Nip19::Coordinate(a) if a.coordinate.kind == Kind::LongFormTextNote => Some(
            query
                .author(a.coordinate.public_key)
                .kind(a.coordinate.kind)
                .identifier(a.coordinate.identifier),
        ),
        _ => None,
    }
}
