#![no_main]

//! A colour profile through `ss_server::emoji::icc::sanitize`, which every
//! custom emoji upload with an `iCCP` chunk or `ICC_PROFILE` segments
//! reaches.
//!
//! The input is the profile. Whatever is kept must be a profile that
//! passes again unchanged and stays within the size its kept tags allow.

use libfuzzer_sys::fuzz_target;
use ss_server::emoji::icc::{MAX_CURVE, sanitize};

/// The largest profile kept: header and table, four curves at their
/// largest, the fixed-size tags and the two text tags.
const BOUND: usize = 132 + 14 * 12 + 4 * (12 + 2 * MAX_CURVE) + 8 * 44 + 2 * 120;

fuzz_target!(|data: &[u8]| {
    let Ok(Some(kept)) = sanitize(data) else {
        return;
    };
    assert!(kept.len() <= BOUND);
    assert_eq!(&kept[36..40], b"acsp");
    let again = sanitize(&kept).expect("a kept profile passes again");
    assert_eq!(again.as_deref(), Some(&kept[..]));
});
