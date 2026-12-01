//! Profile sign-in and registration quota.
//!
//! Per address: five attempts may proceed immediately, then one every 12
//! seconds. Every profile sign-in, registration and recovery pays it.
//!
//! Presenting an existing session token or a bot token consumes none of this.

use std::{net::IpAddr, time::Duration};

use crate::limits::{KeyedLimiter, peer_key, quota};

/// Immediate attempts per address.
pub(crate) const IP_BURST: u32 = 5;
/// One more attempt per address after this long.
pub(crate) const IP_PERIOD: Duration = Duration::from_secs(12);

/// In-memory sign-in quota. One process, no persistence.
pub(crate) struct SignInLimiter {
    by_ip: KeyedLimiter<IpAddr>,
}

impl SignInLimiter {
    pub(crate) fn new() -> Self {
        Self {
            by_ip: KeyedLimiter::new(quota(IP_BURST, IP_PERIOD)),
        }
    }

    /// Records one attempt from `peer`. `Err` is how long until the next one.
    pub(crate) fn check(&self, peer: IpAddr) -> Result<(), Duration> {
        self.by_ip.check(&peer_key(peer))
    }
}

#[cfg(test)]
mod tests {
    use std::net::IpAddr;

    use super::{IP_BURST, SignInLimiter};

    #[test]
    fn an_address_is_held_back_after_its_burst_and_others_are_not() {
        let limiter = SignInLimiter::new();
        let noisy = IpAddr::from([198, 51, 100, 1]);
        for attempt in 0..IP_BURST {
            assert!(limiter.check(noisy).is_ok(), "attempt {attempt}");
        }
        assert!(limiter.check(noisy).is_err());
        assert!(limiter.check(IpAddr::from([198, 51, 100, 2])).is_ok());
    }
}
