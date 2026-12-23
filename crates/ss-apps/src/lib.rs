//! PROOF OF CONCEPT, never merged. The rules behind Sideband Apps.
//!
//! The server and the desktop app's test room both use this, so an app is
//! tested against the rules it will meet. App code never runs here: an app
//! declares its data, sends changes, and gets back what one member may see.
#![allow(clippy::all, clippy::pedantic, missing_docs)]

mod file;
mod rules;
mod state;

pub use file::{Manifest, Package};
pub use rules::{Kept, Rules, When, Who};
pub use state::{App, Env, Member, Post};

pub(crate) fn random(sides: u64) -> u64 {
    // Rejection sampling, so every side is equally likely.
    let limit = u64::MAX - u64::MAX % sides.max(1);
    loop {
        let mut bytes = [0; 8];
        getrandom::fill(&mut bytes).expect("system randomness");
        let n = u64::from_le_bytes(bytes);
        if n < limit {
            return n % sides.max(1);
        }
    }
}
pub(crate) fn new_id() -> String {
    format!("{:016x}", random(u64::MAX))
}
/// This computer's clock: Unix milliseconds and minutes ahead of UTC.
pub fn clock() -> (i64, i32) {
    let now = chrono::Local::now();
    (now.timestamp_millis(), now.offset().local_minus_utc() / 60)
}
