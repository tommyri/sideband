#![no_main]

//! The custom emoji image check and metadata removal
//! (`ss_server::emoji::image::prepare`).
//!
//! The first byte picks the frame limit, the rest is the upload. Whatever
//! passes must be PNG, JPEG or GIF by content, within the size box as shown
//! and the frame limit, and must pass again unchanged: removing metadata
//! twice removes nothing more.

use libfuzzer_sys::fuzz_target;
use ss_server::emoji::{
    MAX_SIDE, MIN_LONGER_SIDE,
    image::{prepare, sniff},
};

fuzz_target!(|data: &[u8]| {
    let Some((&selector, upload)) = data.split_first() else {
        return;
    };
    let max_frames = 1 + u32::from(selector % 100);
    let Ok(prepared) = prepare(upload, max_frames) else {
        return;
    };
    let checked = prepared.checked;
    assert_eq!(sniff(&prepared.bytes), Some(checked.format));
    assert!(checked.width <= MAX_SIDE && checked.height <= MAX_SIDE);
    assert!(checked.width.max(checked.height) >= MIN_LONGER_SIDE);
    assert!((1..=max_frames).contains(&checked.frames));
    let again = prepare(&prepared.bytes, max_frames).expect("a prepared image passes again");
    assert_eq!(again.checked, checked);
    assert_eq!(again.bytes, prepared.bytes);
});
