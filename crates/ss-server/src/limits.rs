//! Rate limits shared by the control stream and the public HTTP listener.
//!
//! Every quota is an in-memory GCRA bucket (`governor`) that lives for the
//! process. A rejection carries how long the caller must wait; the control
//! stream sends it as `Error.retry_after_ms` and HTTP as `Retry-After`.
//! `docs/security.md` has the full table, including the per-feature limits
//! that live next to their handlers.

use std::{
    collections::HashMap,
    hash::Hash,
    net::IpAddr,
    num::NonZeroU32,
    sync::{
        Arc,
        atomic::{AtomicU64, AtomicUsize, Ordering},
    },
    time::Duration,
};

use governor::{
    Quota, RateLimiter,
    clock::{Clock, DefaultClock},
    state::keyed::DefaultKeyedStateStore,
};
use parking_lot::Mutex;

/// Longest frame a connection may send before it has signed in. A `Hello` holds
/// names, keys and a password: a few hundred bytes.
pub const HELLO_FRAME: usize = 64 * 1024;

/// Every `Hello` from one address, whatever the credential: a burst of 30,
/// then one every two seconds. Profile sign-ins also pay the stricter
/// quota in `auth`.
pub const HELLO_BURST: u32 = 30;
/// Refill interval for [`HELLO_BURST`].
pub const HELLO_PERIOD: Duration = Duration::from_secs(2);
/// Control commands per account, across its connections: a burst of 100,
/// then twenty a second. `Ping` is exempt so keepalive never fails.
pub const COMMAND_BURST: u32 = 100;
/// Refill interval for [`COMMAND_BURST`].
pub const COMMAND_PERIOD: Duration = Duration::from_millis(50);
/// Requests per bot account, QUIC commands and HTTPS calls together: a
/// burst of 50, then five a second. On top of the per-account command
/// budget and each command's own quota, so a bot is never looser than a
/// member (T-080).
pub const BOT_REQUEST_BURST: u32 = 50;
/// Refill interval for [`BOT_REQUEST_BURST`].
pub const BOT_REQUEST_PERIOD: Duration = Duration::from_millis(200);
/// HTTPS event streams open at once with one bot token. Each holds a bus
/// subscription and was sent a full snapshot.
pub const BOT_STREAMS: usize = 2;
/// Concurrent QUIC sessions, pending handshakes included, from one address.
pub const SESSIONS_PER_IP: usize = 32;
/// Connections accepted from one address, whether or not they sign in: a
/// burst of 64, then one a second. That is twice [`SESSIONS_PER_IP`], so a
/// full address can lose every session and get them all back at once, and
/// twice the [`HELLO_BURST`] quota at both ends, so people who sign in meet
/// that one first, with its answer of when to retry. A refused connection
/// costs nothing, so waiting always helps.
pub const CONNECT_BURST: u32 = 64;
/// Refill interval for [`CONNECT_BURST`].
pub const CONNECT_PERIOD: Duration = Duration::from_secs(1);
/// Public HTTP requests from one address: a burst of 200, then fifty a second.
pub const HTTP_BURST: u32 = 200;
/// Refill interval for [`HTTP_BURST`].
pub const HTTP_PERIOD: Duration = Duration::from_millis(20);
/// Uploads per account: a burst of ten, then one every six seconds. The
/// rolling daily byte quota in `storage` still applies.
pub const UPLOAD_BURST: u32 = 10;
/// Refill interval for [`UPLOAD_BURST`].
pub const UPLOAD_PERIOD: Duration = Duration::from_secs(6);
/// New conversations per account: a burst of ten, then one every six
/// seconds. Reopening an existing 1:1 conversation is free.
pub const DM_CREATE_BURST: u32 = 10;
/// Refill interval for [`DM_CREATE_BURST`].
pub const DM_CREATE_PERIOD: Duration = Duration::from_secs(6);
/// Live group conversations one account may have started, whether or not it
/// is still in them. One that everybody left is deleted and does not count.
pub const GROUP_DMS_PER_CREATOR: usize = 100;
/// Live group conversations one account may be in. Leaving frees a slot.
pub const GROUP_DMS_PER_MEMBER: usize = 200;
/// Conversations a `Welcome` carries, most recently active first. The rest
/// load with `ListDms`.
pub const WELCOME_DMS: usize = 100;
/// Largest `ListDms` page.
pub const DM_PAGE: usize = 100;
/// Roles on one server, counting `@everyone` and Admin. Every `Welcome`
/// carries all of them (at most about 435 bytes each), and a `MoveRole`
/// publishes one update per role, so this stays well under one frame and the
/// 1024-event bus.
pub const MAX_ROLES: usize = 250;
/// Live guild channels on one server, categories included. Every `Welcome`
/// carries all of them (at most about 390 bytes each without the topic, read
/// state included), and deleting a category publishes one event per child,
/// so this stays under the 1024-event bus. Deleted channels and DMs do not
/// count.
pub const MAX_CHANNELS: usize = 500;
/// UTF-8 bytes of topic across every live guild channel. Member grants and
/// visible video tracks can still fill a `Welcome` at this cap. See
/// `docs/security.md` section 7 for measured envelopes.
pub const CHANNEL_TOPIC_BYTES: usize = 64 * 1024;

/// Keys are pruned once this many checks have passed since the last prune.
const PRUNE_EVERY: u64 = 4096;

/// The address a per-address quota is keyed by.
///
/// An IPv6 host usually controls a whole /64, so IPv6 addresses are reduced
/// to their /64 prefix; otherwise one machine could rotate through 2^64
/// "addresses". IPv4-mapped IPv6 addresses count as the IPv4 address.
#[must_use]
pub fn peer_key(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V4(_) => ip,
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or_else(
            || {
                let [a, b, c, d, ..] = v6.segments();
                IpAddr::V6(std::net::Ipv6Addr::new(a, b, c, d, 0, 0, 0, 0))
            },
            IpAddr::V4,
        ),
    }
}

/// A quota of `burst` immediate cells that refill one per `period`.
///
/// # Panics
///
/// Never for the constants in this module: `burst` is checked to be nonzero
/// and `period` is nonzero.
#[must_use]
pub fn quota(burst: u32, period: Duration) -> Quota {
    let burst = NonZeroU32::new(burst.max(1)).unwrap_or(NonZeroU32::MIN);
    // `with_period` is `None` only for a zero period.
    Quota::with_period(period.max(Duration::from_nanos(1)))
        .unwrap_or_else(|| Quota::per_second(NonZeroU32::MAX))
        .allow_burst(burst)
}

/// One keyed bucket per `K`. Idle keys are dropped as the map grows.
pub struct KeyedLimiter<K: Hash + Eq + Clone> {
    inner: RateLimiter<K, DefaultKeyedStateStore<K>, DefaultClock>,
    checks: AtomicU64,
}

impl<K: Hash + Eq + Clone> KeyedLimiter<K> {
    /// A limiter with `quota` for every key.
    #[must_use]
    pub fn new(quota: Quota) -> Self {
        Self {
            inner: RateLimiter::keyed(quota),
            checks: AtomicU64::new(0),
        }
    }

    /// Spends one cell for `key`. `Err` is how long until one is available.
    pub fn check(&self, key: &K) -> Result<(), Duration> {
        if self.checks.fetch_add(1, Ordering::Relaxed) % PRUNE_EVERY == PRUNE_EVERY - 1 {
            self.inner.retain_recent();
            self.inner.shrink_to_fit();
        }
        self.inner
            .check_key(key)
            .map_err(|denied| denied.wait_time_from(DefaultClock::default().now()))
    }
}

/// Counts live sessions per address and refuses past a cap.
pub struct PeerSessions {
    max: AtomicUsize,
    counts: Arc<Mutex<HashMap<IpAddr, usize>>>,
}

impl Default for PeerSessions {
    fn default() -> Self {
        Self {
            max: AtomicUsize::new(SESSIONS_PER_IP),
            counts: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}

impl PeerSessions {
    /// Changes the cap for later sessions. Live sessions are not closed.
    pub fn set_max(&self, max: usize) {
        self.max.store(max, Ordering::Relaxed);
    }

    /// A slot for `peer`, released on drop. `None` when `peer` is at the cap.
    #[must_use]
    pub fn acquire(&self, peer: IpAddr) -> Option<PeerSlot> {
        let peer = peer_key(peer);
        let max = self.max.load(Ordering::Relaxed);
        let mut counts = self.counts.lock();
        let count = counts.entry(peer).or_insert(0);
        if *count >= max {
            return None;
        }
        *count += 1;
        Some(PeerSlot {
            peer,
            counts: Arc::clone(&self.counts),
        })
    }
}

/// One counted session. Dropping it frees the slot.
pub struct PeerSlot {
    peer: IpAddr,
    counts: Arc<Mutex<HashMap<IpAddr, usize>>>,
}

impl Drop for PeerSlot {
    fn drop(&mut self) {
        let mut counts = self.counts.lock();
        if let Some(count) = counts.get_mut(&self.peer) {
            *count = count.saturating_sub(1);
            if *count == 0 {
                counts.remove(&self.peer);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{net::IpAddr, time::Duration};

    use super::{KeyedLimiter, PeerSessions, peer_key, quota};

    #[test]
    fn ipv6_peers_are_keyed_by_their_slash_64() {
        let a: IpAddr = "2001:db8:1:2:aaaa::1".parse().unwrap();
        let b: IpAddr = "2001:db8:1:2:bbbb::2".parse().unwrap();
        let other: IpAddr = "2001:db8:1:3::1".parse().unwrap();
        assert_eq!(peer_key(a), peer_key(b));
        assert_ne!(peer_key(a), peer_key(other));
        let mapped: IpAddr = "::ffff:192.0.2.7".parse().unwrap();
        assert_eq!(peer_key(mapped), "192.0.2.7".parse::<IpAddr>().unwrap());
        let v4: IpAddr = "192.0.2.7".parse().unwrap();
        assert_eq!(peer_key(v4), v4);
    }

    #[test]
    fn a_rejection_says_how_long_to_wait() {
        let limiter = KeyedLimiter::new(quota(2, Duration::from_secs(10)));
        assert!(limiter.check(&1).is_ok());
        assert!(limiter.check(&1).is_ok());
        let wait = limiter.check(&1).unwrap_err();
        assert!(
            wait > Duration::from_secs(9) && wait <= Duration::from_secs(10),
            "{wait:?}"
        );
        assert!(limiter.check(&2).is_ok(), "keys are independent");
    }

    #[test]
    fn pruning_keeps_busy_keys_limited() {
        let limiter = KeyedLimiter::new(quota(1, Duration::from_secs(60)));
        assert!(limiter.check(&0_u64).is_ok());
        for key in 1..5000_u64 {
            let _ = limiter.check(&key);
        }
        assert!(limiter.check(&0).is_err());
    }

    #[test]
    fn peer_slots_are_counted_per_address_and_released_on_drop() {
        let sessions = PeerSessions::default();
        sessions.set_max(2);
        let local: IpAddr = "127.0.0.1".parse().unwrap();
        let other: IpAddr = "192.0.2.1".parse().unwrap();
        let first = sessions.acquire(local).unwrap();
        let _second = sessions.acquire(local).unwrap();
        assert!(sessions.acquire(local).is_none());
        assert!(sessions.acquire(other).is_some());
        drop(first);
        assert!(sessions.acquire(local).is_some());
    }
}
