use super::*;

#[test]
fn a_server_is_asked_every_ten_minutes_and_right_after_deleting() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("profile.json");
    let stats = Stats::new(path.clone());
    let start = Instant::now();
    let due = |relay, minutes: u64| {
        stats.exchange_due(&path, relay, start + Duration::from_secs(minutes * 60))
    };
    assert!(due("one", 0));
    assert!(due("two", 5));
    assert!(!due("one", 9));
    assert!(due("one", 10));
    assert!(!due("two", 14));
    stats.exchange_soon(&path);
    assert!(due("one", 14) && due("two", 14));

    // Only the first failure in a row is worth a note.
    let notes = [true, true, false, true].map(|failed| {
        due("one", 14);
        stats.exchanged(&path, "one", failed)
    });
    assert_eq!(notes, [true, false, false, true]);
}
